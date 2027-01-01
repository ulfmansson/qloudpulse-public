//! How much memory a cycle that reads the bill takes, against a fake AWS that makes a bill of any size up as it is
//! asked for it. Every byte on the heap is counted, so the figure is the same on each machine and each run; what the
//! operating system gives the process is more. No network, and no real data.
//!
//! The figures in docs/collect.md, "Memory", come from the big one:
//!
//!   BILL_ROWS=500000 /usr/bin/time -l cargo test --release --locked --test bill_memory -- --ignored --nocapture

use anyhow::{Result, bail};
use aws_credential_types::Credentials;
use qloudpulse_collect::aws::credentials::{CredentialSource, Roles};
use qloudpulse_collect::aws::{HttpRequest, HttpResponse, Transport};
use qloudpulse_collect::config::Config;
use qloudpulse_collect::run::{Bill, Client, Phase, Turn};
use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// The system's allocator, counting what is held and the most that was since the last [`peak_since`].
struct Counting;

fn grew(by: usize) {
    PEAK.fetch_max(LIVE.fetch_add(by, Relaxed) + by, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(p, layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // Both are there while the bytes are moved.
        grew(size);
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.realloc(p, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The most that was held since this was last called.
fn peak_since() -> usize {
    PEAK.swap(LIVE.load(Relaxed), Relaxed)
}

const ACCOUNTS: [&str; 3] = ["111122223333", "444455556666", "123456789012"];
/// As many as Athena gives at once.
const PAGE: usize = 1000;
const BILL: [&str; 21] = [
    "billing_period",
    "day",
    "account_id",
    "line_item_type",
    "product_code",
    "resource_id",
    "usage_type",
    "pricing_unit",
    "region",
    "operation",
    "resource_tags_user_name",
    "resource_tags_user_eks_cluster_name",
    "resource_tags_aws_eks_cluster_name",
    "scope_tag_0",
    "scope_tag_1",
    "usage_amount",
    "unblended_cost",
    "reservation_effective_cost",
    "savings_plan_effective_cost",
    "lines",
    "invoiced_lines",
];
const COVERAGE: [&str; 8] = [
    "billing_period",
    "day",
    "account_id",
    "line_item_type",
    "product_code",
    "usage_type",
    "operation",
    "on_demand_cost",
];

#[derive(Default)]
struct State {
    /// The columns of each query started, by its number.
    queries: Vec<&'static [&'static str]>,
    /// Bytes of the bill's result pages.
    bill_bytes: usize,
}

#[derive(Clone)]
struct World {
    rows: usize,
    state: Arc<Mutex<State>>,
}

impl World {
    /// The cells of row `n`: one of 9,000 volumes and pods, on a day from 1 November to 17 December. A row is about as
    /// long as a real bill's, 700 bytes.
    fn cells(&self, n: usize, columns: &[&str]) -> Vec<Option<String>> {
        let day = n * 60 / self.rows.max(1);
        let (month, day) = if day < 30 {
            (11, day + 1)
        } else {
            (12, (day - 30) % 17 + 1)
        };
        let resource = n.wrapping_mul(7919) % 9000;
        let volume = resource.is_multiple_of(3);
        columns
            .iter()
            .map(|c| {
                Some(match *c {
                    "billing_period" => format!("2026-{month}"),
                    "day" => format!("2026-{month}-{day:02}"),
                    "account_id" => ACCOUNTS[resource % 3].to_string(),
                    "line_item_type" => "Usage".into(),
                    "product_code" => "AmazonEC2".into(),
                    "resource_id" if volume => format!("vol-{resource:017x}"),
                    "resource_id" => format!(
                        "arn:aws:eks:eu-north-1:{}:pod/production-cluster/shop/worker-{resource}/{resource:032x}",
                        ACCOUNTS[resource % 3]
                    ),
                    "usage_type" if volume => "EUN1-EBS:VolumeUsage.gp3".into(),
                    "usage_type" => format!("EUN1-DataTransfer-Regional-Bytes-{}", n % 7),
                    "pricing_unit" => "GB-Mo".into(),
                    "region" => "eu-north-1".into(),
                    "operation" => "CreateVolume-Gp3".into(),
                    "resource_tags_user_name" => format!("production-cluster-worker-{}", resource % 400),
                    "scope_tag_0" => format!("team-{}", resource % 20),
                    "scope_tag_1" | "resource_tags_aws_eks_cluster_name" if resource.is_multiple_of(2) => {
                        "production".into()
                    }
                    "resource_tags_user_eks_cluster_name" | "scope_tag_1" | "resource_tags_aws_eks_cluster_name" => {
                        return None;
                    }
                    "lines" | "invoiced_lines" => "24".into(),
                    "reservation_effective_cost" => "0.0".into(),
                    _ => format!("0.{:016}", n.wrapping_mul(104_729) % 10_000_000_000),
                })
            })
            .collect()
    }

    fn page(&self, query: usize, columns: &[&str], from: usize) -> String {
        let rows = match columns.len() {
            21 => self.rows,
            8 => self.rows / 10,
            _ => 0,
        };
        let mut out = String::from(r#"{"ResultSet":{"ResultSetMetadata":{"ColumnInfo":["#);
        for (i, c) in columns.iter().enumerate() {
            let comma = if i > 0 { "," } else { "" };
            write!(
                out,
                r#"{comma}{{"CaseSensitive":true,"CatalogName":"hive","Label":"{c}","Name":"{c}","Nullable":"UNKNOWN","Precision":2147483647,"Scale":0,"SchemaName":"","TableName":"","Type":"varchar"}}"#
            )
            .unwrap();
        }
        out.push_str(r#"]},"Rows":["#);
        let header = columns.iter().map(|c| Some(c.to_string())).collect::<Vec<_>>();
        let to = (from + PAGE).min(rows);
        let data = (from..to).map(|n| self.cells(n, columns));
        for (i, row) in (from == 0).then_some(header).into_iter().chain(data).enumerate() {
            out.push_str(if i > 0 { r#",{"Data":["# } else { r#"{"Data":["# });
            for (j, cell) in row.iter().enumerate() {
                out.push_str(if j > 0 { "," } else { "" });
                match cell {
                    Some(v) => write!(out, r#"{{"VarCharValue":"{v}"}}"#).unwrap(),
                    None => out.push_str("{}"),
                }
            }
            out.push_str("]}");
        }
        out.push_str("]}");
        if to < rows {
            write!(out, r#","NextToken":"{query}/{to}""#).unwrap();
        }
        out.push('}');
        out.shrink_to_fit();
        out
    }
}

impl Roles for World {
    fn ambient(&self) -> Result<Credentials> {
        bail!("the account has a role")
    }
    fn assume(&self, _: Option<&Credentials>, _: &str, _: Option<&str>) -> Result<Credentials> {
        Ok(Credentials::new("role", "s", None, None, "fake"))
    }
}

impl Transport for World {
    fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
        let header = |name: &str| r.headers.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v);
        let json = !header("x-amz-target").is_empty() || header("content-type").contains("json");
        let asked = || serde_json::from_slice::<serde_json::Value>(&r.body).unwrap();
        let mut state = self.state.lock().unwrap();
        let body = match header("x-amz-target").rsplit('.').next().unwrap_or_default() {
            "StartQueryExecution" => {
                let sql = asked()["QueryString"].as_str().unwrap().to_string();
                state.queries.push(match sql {
                    s if s.contains("AS usage_amount") => &BILL,
                    s if s.contains("AS on_demand_cost") => &COVERAGE,
                    _ => &["commitment_id"],
                });
                format!(r#"{{"QueryExecutionId":"{}"}}"#, state.queries.len() - 1)
            }
            "GetQueryExecution" => r#"{"QueryExecution":{"Status":{"State":"SUCCEEDED"}}}"#.into(),
            "GetQueryResults" => {
                let asked = asked();
                let query = asked["QueryExecutionId"].as_str().unwrap().parse::<usize>().unwrap();
                let from = asked["NextToken"]
                    .as_str()
                    .and_then(|t| t.split_once('/')?.1.parse().ok());
                let page = self.page(query, state.queries[query], from.unwrap_or(0));
                state.bill_bytes += page.len();
                page
            }
            _ if json || r.method == "GET" => "{}".into(),
            _ => "<R/>".into(),
        };
        Ok(HttpResponse {
            status: 200,
            headers: vec![],
            body: body.into_bytes(),
        })
    }
}

/// The peak of one phase of a cycle.
type Phases = Arc<Mutex<Vec<(String, usize)>>>;

/// One cycle at a time: the counts are the whole process's.
static ALONE: Mutex<()> = Mutex::new(());

/// Runs a cycle that reads a bill of `rows` rows. How many bytes its result pages had, and the most the process held
/// in each phase.
fn cycle(rows: usize, more: &str) -> (usize, Vec<(String, usize)>) {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let world = World {
        rows,
        state: Default::default(),
    };
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-north-1\"]\ncarbon = false\n\
         [[accounts]]\nid = \"{0}\"\nrole_arn = \"arn:aws:iam::{0}:role/reader\"\n\
         [cur]\naccount = \"{0}\"\nscope_tag_keys = [\"Team\", \"Environment\"]\n{more}",
        ACCOUNTS[0]
    );
    let mut config: Config = toml::from_str(&text).unwrap();
    config.check().unwrap();
    config.output_dir = dir.path().join("bundles");
    config.work_dir = std::env::var_os("BILL_WORK_DIR").map_or(dir.path().join("work"), Into::into);
    config.run.keep_raw = std::env::var_os("BILL_WORK_DIR").is_some();
    config.key_file = dir.path().join("key");
    config.view_token_file = dir.path().join("view-token");
    qloudpulse_collect::pseudonym::Pseudonymizer::create_key(&config.key_file).unwrap();
    qloudpulse_collect::view_token::ViewToken::create(&config.view_token_file).unwrap();
    let phases = Phases::default();
    let (seen, now) = (phases.clone(), Mutex::new("start".to_string()));
    let client = Client {
        config,
        config_bytes: text.into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(world.clone())),
        transport: Box::new(world.clone()),
        force_daily: false,
        progress: Some(Box::new(move |phase| {
            let name = match phase {
                Phase::Collecting { .. } => "collecting".to_string(),
                other => other.to_string(),
            };
            let before = std::mem::replace(&mut *now.lock().unwrap(), name);
            seen.lock().unwrap().push((before, peak_since()));
        })),
        organization: Default::default(),
        access: Default::default(),
        missing: Default::default(),
    };
    peak_since();
    let turn = client.turn("2026-12-17T07:05:00Z".parse().unwrap()).unwrap();
    phases.lock().unwrap().push(("last".into(), peak_since()));
    assert!(matches!(turn, Turn::Packed(_)));
    assert_eq!(client.missing().bill, Bill::Read);
    let bytes = world.state.lock().unwrap().bill_bytes;
    (bytes, std::mem::take(&mut *phases.lock().unwrap()))
}

const MIB: f64 = 1024.0 * 1024.0;

/// The text of the answers is held until it is packed, and little more: no parsed page, no second copy. Between two
/// sizes, so what a cycle takes whatever the bill does not count. Each page kept parsed made this 28.
#[test]
fn a_larger_bill_takes_little_more_memory_than_its_text() {
    let peak = |rows| {
        let (bytes, phases) = cycle(rows, "");
        (bytes, phases.into_iter().map(|(_, peak)| peak).max().unwrap())
    };
    let (small, large) = (peak(2_000), peak(10_000));
    let ratio = (large.1 - small.1) as f64 / (large.0 - small.0) as f64;
    assert!(
        ratio < 2.0,
        "{ratio:.2} bytes held for each byte of the bill: {small:?} {large:?}"
    );
}

#[test]
#[ignore = "a measurement, not a check: BILL_ROWS says how large the bill is"]
fn measure() {
    let rows = std::env::var("BILL_ROWS").map_or(500_000, |v| v.parse().unwrap());
    let more = std::env::var("BILL_CONFIG").unwrap_or_default();
    let (bytes, phases) = cycle(rows, &more);
    println!("{rows} rows, {:.0} MiB of result pages", bytes as f64 / MIB);
    for (phase, peak) in phases {
        println!("{:>8.0} MiB  {phase}", peak as f64 / MIB);
    }
}
