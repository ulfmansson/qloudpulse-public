//! EC2 instances in every state, read beside the running ones, and the spot prices each of the two asks for, as the
//! packed bundle has them. Two regions of a fake AWS, no network.

use anyhow::{Result, bail};
use aws_credential_types::Credentials;
use qloudpulse_collect::access::{Kind, Purpose};
use qloudpulse_collect::aws::caller::Account;
use qloudpulse_collect::aws::credentials::{CredentialSource, Roles};
use qloudpulse_collect::aws::{Caller, HttpRequest, HttpResponse, Transport};
use qloudpulse_collect::bundle::{self, Opened};
use qloudpulse_collect::callplan::CallPlan;
use qloudpulse_collect::collect::Run;
use qloudpulse_collect::config::Config;
use qloudpulse_collect::pseudonym::Pseudonymizer;
use qloudpulse_collect::record::Record;
use qloudpulse_collect::run::Client;
use qloudpulse_collect::snapshot::{Snapshot, SnapshotMeta};
use qloudpulse_collect::window::Window;
use std::collections::{BTreeMap, BTreeSet};

const ACCOUNT: &str = "111122223333";
const ROLE: &str = "arn:aws:iam::111122223333:role/reader";
const REGIONS: [&str; 2] = ["eu-north-1", "us-east-1"];

type Form = BTreeMap<String, String>;

fn form(body: &str) -> Form {
    url::form_urlencoded::parse(body.as_bytes()).into_owned().collect()
}

struct Instance {
    state: &'static str,
    kind: &'static str,
    platform: &'static str,
    spot: bool,
}

fn on_demand(state: &'static str, kind: &'static str) -> Instance {
    Instance {
        state,
        kind,
        platform: "Linux/UNIX",
        spot: false,
    }
}

/// A call that fails in `eu-north-1`.
#[derive(Clone, Copy)]
struct Fail {
    operation: &'static str,
    /// Only what is asked for the instances in every state, not what is asked for the running ones.
    every_state: bool,
    /// The spot price query that starts then; any when `None`.
    start: Option<&'static str>,
    page: usize,
    /// The status and error code; `None` when AWS gives no answer.
    with: Option<(u16, &'static str)>,
}

const THROTTLED: Option<(u16, &str)> = Some((503, "RequestLimitExceeded"));
const DENIED: Option<(u16, &str)> = Some((403, "UnauthorizedOperation"));

impl Fail {
    fn of(operation: &'static str, page: usize, with: Option<(u16, &'static str)>) -> Option<Fail> {
        Some(Fail {
            operation,
            every_state: true,
            start: None,
            page,
            with,
        })
    }

    fn starting(self, start: &'static str) -> Option<Fail> {
        Some(Fail {
            start: Some(start),
            ..self
        })
    }

    fn hits(&self, form: &Form) -> bool {
        form["Action"] == self.operation
            && (!self.every_state || of_every_state(form))
            && self.start.is_none_or(|s| form["StartTime"] == s)
            && form.get("NextToken").map_or(1, |t| t.parse::<usize>().unwrap() + 1) == self.page
    }
}

/// Whether a request is one the running instances alone would not lead to. Those of `eu-north-1` are all `m5.large`.
fn of_every_state(form: &Form) -> bool {
    match form["Action"].as_str() {
        "DescribeInstances" => !form.contains_key("Filter.1.Name"),
        _ => form
            .iter()
            .any(|(k, v)| k.starts_with("InstanceType.") && v != "m5.large"),
    }
}

/// The instances of each region. Spot prices come in two pages. The answer for every state comes one instance a page and last one first, so it is
/// never in the running answer's order.
#[derive(Default)]
struct FakeEc2 {
    regions: BTreeMap<&'static str, Vec<Instance>>,
    fail: Option<Fail>,
}

fn answer(status: u16, body: String) -> Result<HttpResponse> {
    Ok(HttpResponse {
        status,
        headers: vec![],
        body: body.into_bytes(),
    })
}

fn page(instances: &[&Instance], token: Option<usize>) -> String {
    let items: String = instances
        .iter()
        .map(|i| {
            let lifecycle = if i.spot {
                "<instanceLifecycle>spot</instanceLifecycle>"
            } else {
                ""
            };
            format!(
                "<item><instanceState><name>{}</name></instanceState><instanceType>{}</instanceType>\
                 <platformDetails>{}</platformDetails>{lifecycle}</item>",
                i.state, i.kind, i.platform
            )
        })
        .collect();
    let token = token.map(|t| format!("<nextToken>{t}</nextToken>")).unwrap_or_default();
    format!(
        "<DescribeInstancesResponse><reservationSet><item><instancesSet>{items}</instancesSet></item>\
         </reservationSet>{token}</DescribeInstancesResponse>"
    )
}

impl Transport for FakeEc2 {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let json = request
            .headers
            .iter()
            .any(|(k, v)| k == "content-type" && v.contains("json"));
        if json || request.method == "GET" {
            return answer(200, "{}".into());
        }
        let form = form(&String::from_utf8_lossy(&request.body));
        let action = form.get("Action").map(String::as_str).unwrap_or_default();
        if let Some(fail) = &self.fail
            && request.url.contains("ec2.eu-north-1.")
            && fail.hits(&form)
        {
            let Some((status, code)) = fail.with else {
                bail!("connection reset");
            };
            let error = format!("<Response><Errors><Error><Code>{code}</Code></Error></Errors></Response>");
            return answer(status, error);
        }
        let at: usize = form.get("NextToken").map_or(0, |t| t.parse().unwrap());
        if action == "DescribeSpotPriceHistory" {
            let token = if at == 0 { "<nextToken>1</nextToken>" } else { "" };
            return answer(
                200,
                format!("<{action}Response><spotPriceHistorySet/>{token}</{action}Response>"),
            );
        }
        if action != "DescribeInstances" {
            return answer(200, format!("<{action}Response/>"));
        }
        let region = self.regions.iter().find(|(r, _)| request.url.contains(*r));
        let instances = region.map(|(_, i)| i.as_slice()).unwrap_or_default();
        if !of_every_state(&form) {
            let running: Vec<_> = instances.iter().filter(|i| i.state == "running").collect();
            return answer(200, page(&running, None));
        }
        let one: Vec<_> = instances.iter().rev().skip(at).take(1).collect();
        answer(200, page(&one, (at + 1 < instances.len()).then_some(at + 1)))
    }
}

const NOW: &str = "2026-11-21T07:05:00Z";

fn config(dir: &std::path::Path) -> (Config, String) {
    let text = format!(
        "source_id = \"main\"\nregions = [\"{}\", \"{}\"]\noutput_dir = \"{}\"\nwork_dir = \"{}\"\ncarbon = false\n\
         [[accounts]]\nid = \"{ACCOUNT}\"\nrole_arn = \"{ROLE}\"\n",
        REGIONS[0],
        REGIONS[1],
        dir.join("out").display(),
        dir.join("work").display()
    );
    let config: Config = toml::from_str(&text).unwrap();
    config.check().unwrap();
    (config, text)
}

/// Packs `snapshot` and reads the bundle back, which checks each file's checksum, and its count here.
fn packed(config: &Config, text: &str, snapshot: &Snapshot) -> Opened {
    let pseudonyms = Pseudonymizer::new(vec![3; 32], false);
    let path = bundle::pack(config, text.as_bytes(), &pseudonyms, snapshot.clone(), false).unwrap();
    let opened = bundle::open(&path).unwrap();
    let counted: usize = opened.manifest.files.iter().map(|f| f.records).sum();
    assert_eq!(counted, opened.records.len());
    opened
}

/// The failures in the manifest and the records of the bundle.
fn collect(aws: &FakeEc2, spot_history: bool) -> (Vec<String>, Vec<Record>) {
    let mut caller = Caller::new(CallPlan::embedded(), aws, vec![]);
    caller.backoff = std::time::Duration::ZERO;
    let now = NOW.parse().unwrap();
    let window = Window::last_full_hour(now);
    let run = Run {
        caller: &caller,
        window,
        spot_history,
        progress: None,
        parallel: 1,
        names: Default::default(),
    };
    let account = Account {
        id: ACCOUNT.into(),
        credentials: Credentials::new("AKID", "secret", None, None, "test").into(),
    };
    let (accounts, regions) = ([account], REGIONS.map(str::to_string));
    let (mut outcome, stopped) = run.collect(&accounts, &regions);
    run.try_again(&accounts, &regions, &mut outcome, stopped);
    let dir = tempfile::tempdir().unwrap();
    let meta = SnapshotMeta {
        tool_version: "test".into(),
        call_plan_version: CallPlan::embedded().version.clone(),
        window,
        collected_at: now,
        outcome,
    };
    let snapshot = Snapshot::write(dir.path().join("work/raw/x"), meta, caller.into_records()).unwrap();
    let (config, text) = config(dir.path());
    let opened = packed(&config, &text, &snapshot);
    (opened.manifest.failures, opened.records)
}

fn requests(records: &[Record], region: &str, operation: &str) -> Vec<Form> {
    records
        .iter()
        .filter(|r| r.region == region && r.operation == operation)
        .map(|r| form(&r.request.body))
        .collect()
}

/// How many pages were recorded of the running instances and of those in every state. The latter's requests have to be
/// free of any filter.
fn instance_pages(records: &[Record], region: &str) -> (usize, usize) {
    let (running, every_state): (Vec<_>, Vec<_>) = requests(records, region, "DescribeInstances")
        .into_iter()
        .partition(|f| f.contains_key("Filter.1.Name"));
    for f in &running {
        assert_eq!(f["Filter.1.Name"], "instance-state-name");
        assert_eq!(f["Filter.1.Value.1"], "running");
        assert!(!f.contains_key("Filter.1.Value.2") && !f.contains_key("Filter.2.Name"));
    }
    for f in &every_state {
        let other: Vec<_> = f
            .keys()
            .filter(|k| !["Action", "Version", "MaxResults", "NextToken"].contains(&k.as_str()))
            .collect();
        assert!(other.is_empty(), "{other:?}");
        assert_eq!(f["MaxResults"], "1000");
    }
    (running.len(), every_state.len())
}

/// Each spot price query as its start, its types and its platforms, in the order they were asked. One is there with
/// both its pages, unless its first is an error.
fn spot_queries(records: &[Record], region: &str) -> Vec<(String, BTreeSet<String>, BTreeSet<String>)> {
    let list = |f: &Form, name: &str| {
        f.iter()
            .filter(|(k, _)| k.starts_with(name))
            .map(|(_, v)| v.clone())
            .collect()
    };
    let asked = requests(records, region, "DescribeSpotPriceHistory");
    let (first, second): (Vec<_>, Vec<_>) = asked.iter().partition(|f| !f.contains_key("NextToken"));
    let errors = records
        .iter()
        .filter(|r| r.region == region && r.operation == "DescribeSpotPriceHistory" && r.error_code.is_some());
    assert_eq!(first.len(), second.len() + errors.count());
    first
        .iter()
        .map(|f| {
            (
                f["StartTime"].clone(),
                list(f, "InstanceType."),
                list(f, "ProductDescription."),
            )
        })
        .collect()
}

fn query(start: &str, types: &[&str], platforms: &[&str]) -> (String, BTreeSet<String>, BTreeSet<String>) {
    let set = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
    (start.to_string(), set(types), set(platforms))
}

const HOUR: &str = "2026-11-21T06:00:00Z";
const NINETY_DAYS: &str = "2026-08-23T06:00:00Z";
const LINUX: &[&str] = &["Linux/UNIX"];

/// A region where a Spot instance of another type and platform is gone, and one where everything runs.
fn one_gone() -> FakeEc2 {
    FakeEc2 {
        regions: BTreeMap::from([
            (
                "eu-north-1",
                vec![
                    on_demand("running", "m5.large"),
                    Instance {
                        state: "terminated",
                        kind: "c6g.xlarge",
                        platform: "Windows with SQL Server Standard",
                        spot: true,
                    },
                    on_demand("stopped", "t3.micro"),
                ],
            ),
            (
                "us-east-1",
                vec![on_demand("running", "m5.large"), on_demand("running", "r6i.large")],
            ),
        ]),
        fail: None,
    }
}

#[test]
fn an_instance_that_is_gone_is_recorded_with_its_spot_prices() {
    let (failures, records) = collect(&one_gone(), false);
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(instance_pages(&records, "eu-north-1"), (1, 3));
    let bodies: String = records.iter().map(|r| r.response.body.as_str()).collect();
    assert!(bodies.contains("<name>terminated</name>") && bodies.contains("<name>stopped</name>"));
    assert_eq!(
        spot_queries(&records, "eu-north-1"),
        [
            query(HOUR, &["m5.large"], LINUX),
            query(
                HOUR,
                &["m5.large", "c6g.xlarge", "t3.micro"],
                &["Linux/UNIX", "Windows with SQL Server Standard"]
            ),
        ],
        "the second is made from every page"
    );
}

#[test]
fn where_everything_runs_spot_prices_are_asked_for_once() {
    let (_, records) = collect(&one_gone(), true);
    assert_eq!(instance_pages(&records, "us-east-1"), (1, 2));
    let types = &["m5.large", "r6i.large"];
    assert_eq!(
        spot_queries(&records, "us-east-1"),
        [query(HOUR, types, LINUX), query(NINETY_DAYS, types, LINUX)],
        "the same types in another order are the same query"
    );
}

#[test]
fn the_90_days_are_read_for_both() {
    let (_, records) = collect(&one_gone(), true);
    let all = &["m5.large", "c6g.xlarge", "t3.micro"];
    let platforms = &["Linux/UNIX", "Windows with SQL Server Standard"];
    assert_eq!(
        spot_queries(&records, "eu-north-1"),
        [
            query(HOUR, &["m5.large"], LINUX),
            query(NINETY_DAYS, &["m5.large"], LINUX),
            query(HOUR, all, platforms),
            query(NINETY_DAYS, all, platforms),
        ]
    );
}

#[test]
fn a_region_where_nothing_runs_any_more_has_its_spot_prices() {
    let aws = FakeEc2 {
        regions: BTreeMap::from([("eu-north-1", vec![on_demand("terminated", "m5.large")])]),
        fail: None,
    };
    let (failures, records) = collect(&aws, false);
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(instance_pages(&records, "eu-north-1"), (1, 1));
    assert_eq!(
        spot_queries(&records, "eu-north-1"),
        [query(HOUR, &["m5.large"], LINUX)]
    );
    // And one that has no instances has none to ask for.
    assert_eq!(instance_pages(&records, "us-east-1"), (1, 1));
    assert!(spot_queries(&records, "us-east-1").is_empty());
}

/// Collects [`one_gone`] with `fail`, and checks that the bundle has no error in it, all of the running instances and
/// the region without a failure, and the rest of the other. Returns the failures and what `eu-north-1` has: the pages
/// of the instances in every state, and the spot price queries for them, by their start.
fn with(fail: Option<Fail>) -> (Vec<String>, usize, Vec<String>) {
    let (failures, records) = collect(&FakeEc2 { fail, ..one_gone() }, true);
    let errors: Vec<_> = records.iter().filter_map(|r| r.error_code.as_ref()).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let (running, every_state) = instance_pages(&records, "eu-north-1");
    assert_eq!(running, 1);
    let mut spot = spot_queries(&records, "eu-north-1");
    let own: Vec<_> = spot.drain(..2).collect();
    assert_eq!(
        own,
        [
            query(HOUR, &["m5.large"], LINUX),
            query(NINETY_DAYS, &["m5.large"], LINUX)
        ]
    );
    assert!(
        !requests(&records, "eu-north-1", "DescribeVolumes").is_empty(),
        "the collectors after it go on"
    );
    assert_eq!(instance_pages(&records, "us-east-1"), (1, 2));
    assert_eq!(spot_queries(&records, "us-east-1").len(), 2);
    (failures, every_state, spot.into_iter().map(|q| q.0).collect())
}

const INSTANCES: &str = "DescribeInstances";
const SPOT: &str = "DescribeSpotPriceHistory";

#[test]
fn every_state_is_left_out_whole_when_a_page_of_it_fails() {
    for page in [1, 2, 3] {
        for (with_, says) in [
            (THROTTLED, "AWS answered 503 RequestLimitExceeded"),
            (DENIED, "AWS answered 403 UnauthorizedOperation"),
            (None, "connection reset"),
        ] {
            let (failures, every_state, spot) = with(Fail::of(INSTANCES, page, with_));
            assert_eq!((every_state, spot.len()), (0, 0), "page {page}: {says}");
            assert_eq!(
                failures,
                [format!(
                    "{ACCOUNT} eu-north-1 ec2: DescribeInstances in every state: {says}"
                )]
            );
        }
    }
}

#[test]
fn each_spot_query_for_every_state_is_left_out_whole_on_its_own() {
    for page in [1, 2] {
        let fail = Fail::of(SPOT, page, THROTTLED).unwrap();
        let hour = "DescribeSpotPriceHistory in every state: AWS answered 503 RequestLimitExceeded";
        let days = "DescribeSpotPriceHistory for 90 days in every state: AWS answered 503 RequestLimitExceeded";
        for (fail, kept, says) in [
            (fail.starting(HOUR), vec![NINETY_DAYS], hour.to_string()),
            (fail.starting(NINETY_DAYS), vec![HOUR], days.to_string()),
            (Some(fail), vec![], format!("{hour}; {days}")),
        ] {
            let (failures, every_state, spot) = with(fail);
            assert_eq!(every_state, 3, "the instances are kept");
            assert_eq!(spot, kept, "page {page}");
            assert_eq!(failures, [format!("{ACCOUNT} eu-north-1 ec2: {says}")]);
        }
    }
}

#[test]
fn an_error_for_the_running_instances_is_recorded_as_before() {
    let own = |operation, with| {
        Some(Fail {
            every_state: false,
            ..Fail::of(operation, 1, with).unwrap()
        })
    };
    let fail = own(INSTANCES, THROTTLED);
    let (failures, records) = collect(&FakeEc2 { fail, ..one_gone() }, true);
    assert_eq!(
        failures,
        [format!(
            "{ACCOUNT} eu-north-1 ec2: AWS answered 503 RequestLimitExceeded"
        )]
    );
    assert_eq!(instance_pages(&records, "eu-north-1"), (1, 0));
    let recorded = |operation: &str| {
        let of = |r: &&Record| r.region == "eu-north-1" && r.operation == operation && r.error_code.is_some();
        records.iter().filter(of).count()
    };
    assert_eq!(recorded(INSTANCES), 1);

    let fail = own(SPOT, THROTTLED);
    let (failures, records) = collect(&FakeEc2 { fail, ..one_gone() }, true);
    assert!(
        failures[0].starts_with(&format!(
            "{ACCOUNT} eu-north-1 ec2: AWS answered 503 RequestLimitExceeded; "
        )),
        "{failures:?}"
    );
    assert_eq!(instance_pages(&records, "eu-north-1"), (1, 3));
    let asked = requests(&records, "eu-north-1", SPOT);
    assert_eq!(asked.len(), 1, "the 90 days are not asked for after it: {asked:?}");
    assert!(!of_every_state(&asked[0]));
}

struct FakeSts;

impl Roles for FakeSts {
    fn ambient(&self) -> Result<Credentials> {
        Ok(Credentials::new("AKID", "secret", None, None, "test"))
    }

    fn assume(&self, _: Option<&Credentials>, _: &str, _: Option<&str>) -> Result<Credentials> {
        self.ambient()
    }
}

#[test]
fn a_permission_missing_for_every_state_alone_is_still_told() {
    for (operation, action) in [
        (INSTANCES, "ec2:DescribeInstances"),
        (SPOT, "ec2:DescribeSpotPriceHistory"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (config, text) = config(dir.path());
        let client = Client {
            config,
            config_bytes: text.clone().into_bytes(),
            credentials: CredentialSource::from_roles(Box::new(FakeSts)),
            transport: Box::new(FakeEc2 {
                fail: Fail::of(operation, 1, DENIED),
                ..one_gone()
            }),
            force_daily: false,
            progress: None,
            organization: Default::default(),
            access: Default::default(),
            missing: Default::default(),
        };
        let snapshot = client.collect(NOW.parse().unwrap()).unwrap();
        let opened = packed(&client.config, &text, &snapshot);
        assert!(opened.records.iter().all(|r| r.error_code.is_none()));
        assert_eq!(opened.manifest.failures.len(), 1, "{:?}", opened.manifest.failures);
        let access = client.access.lock().unwrap().take().unwrap();
        let problems: Vec<_> = access
            .problems
            .iter()
            .map(|p| (p.kind, p.purpose, p.role.as_deref(), p.action.as_deref()))
            .collect();
        assert_eq!(
            problems,
            [(Kind::Permission, Some(Purpose::Account), Some(ROLE), Some(action))]
        );
    }
}
