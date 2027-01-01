//! When `run` reads the daily part (the bill and what goes with it), against a fake AWS and a fake STS that can be
//! made to refuse or to be out of reach. No network.

use anyhow::{Result, bail};
use aws_credential_types::Credentials;
use jiff::Timestamp;
use qloudpulse_collect::aws::credentials::{CredentialSource, Roles};
use qloudpulse_collect::aws::{HttpRequest, HttpResponse, Transport};
use qloudpulse_collect::config::Config;
use qloudpulse_collect::run::{Bill, Client, Turn};
use std::path::Path;
use std::sync::{Arc, Mutex};

const ACCOUNT: &str = "111122223333";

#[derive(Default)]
struct State {
    /// No role can be assumed: the network is down.
    offline: bool,
    /// Athena refuses the query.
    refused: bool,
    queries: usize,
    carbon: usize,
}

#[derive(Clone, Default)]
struct World(Arc<Mutex<State>>);

impl World {
    fn set(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.0.lock().unwrap());
    }
    /// How often the bill and the carbon estimate were asked for since the last time this was.
    fn asked(&self) -> (usize, usize) {
        let mut s = self.0.lock().unwrap();
        (std::mem::take(&mut s.queries), std::mem::take(&mut s.carbon))
    }
}

impl Roles for World {
    fn ambient(&self) -> Result<Credentials> {
        bail!("the account has a role")
    }
    fn assume(&self, _: Option<&Credentials>, _: &str, _: Option<&str>) -> Result<Credentials> {
        if self.0.lock().unwrap().offline {
            bail!("dispatch failure");
        }
        Ok(Credentials::new("role", "s", None, None, "fake"))
    }
}

impl Transport for World {
    fn send(&self, r: &HttpRequest) -> Result<HttpResponse> {
        let mut s = self.0.lock().unwrap();
        let target = r.headers.iter().find(|(k, _)| k == "x-amz-target").map(|(_, v)| v);
        let operation = target.and_then(|t| t.rsplit('.').next()).unwrap_or_default();
        s.carbon += usize::from(r.url.contains("estimated-carbon-emissions"));
        let (status, body) = match operation {
            "StartQueryExecution" => {
                s.queries += 1;
                match s.refused {
                    true => (400, r#"{"__type":"AccessDeniedException"}"#),
                    false => (200, r#"{"QueryExecutionId":"q"}"#),
                }
            }
            "GetQueryExecution" => (200, r#"{"QueryExecution":{"Status":{"State":"SUCCEEDED"}}}"#),
            "" if r.method != "GET" && !r.url.contains("carbon") => (200, "<R/>"),
            _ => (200, "{}"),
        };
        Ok(HttpResponse {
            status,
            headers: vec![],
            body: body.into(),
        })
    }
}

/// The client as `run` starts it, reading the config anew.
fn client(dir: &Path, world: &World, run: &str) -> Client {
    let text = format!(
        "source_id = \"main\"\nregions = [\"eu-west-1\"]\n\
         [[accounts]]\nid = \"{ACCOUNT}\"\nrole_arn = \"arn:aws:iam::{ACCOUNT}:role/reader\"\n\
         [cur]\naccount = \"{ACCOUNT}\"\n[run]\n{run}\n"
    );
    let mut config: Config = toml::from_str(&text).unwrap();
    config.check().unwrap();
    config.output_dir = dir.join("bundles");
    config.work_dir = dir.join("work");
    config.key_file = dir.join("key");
    config.view_token_file = dir.join("view-token");
    if !config.key_file.exists() {
        qloudpulse_collect::pseudonym::Pseudonymizer::create_key(&config.key_file).unwrap();
        qloudpulse_collect::view_token::ViewToken::create(&config.view_token_file).unwrap();
    }
    Client {
        config,
        config_bytes: text.into_bytes(),
        credentials: CredentialSource::from_roles(Box::new(world.clone())),
        transport: Box::new(world.clone()),
        force_daily: false,
        progress: None,
        organization: Default::default(),
        access: Default::default(),
        missing: Default::default(),
    }
}

fn at(time: &str) -> Timestamp {
    format!("2026-12-{time}:00Z").parse().unwrap()
}

const READ: (usize, usize) = (3, 1);
const NOT_READ: (usize, usize) = (0, 0);

#[test]
fn a_laptop_asleep_at_the_daily_hour_reads_the_bill_when_it_wakes() {
    let dir = tempfile::tempdir().unwrap();
    let world = World::default();
    let client = client(dir.path(), &world, "daily_hour = 7");
    // The first start before the hour waits for it.
    client.turn(at("17T05:20")).unwrap();
    client.turn(at("17T06:05")).unwrap();
    assert_eq!(world.asked(), NOT_READ);
    assert_eq!(client.missing().bill, Bill::NotDue);
    // Asleep from 06:30 to 11:10.
    let Turn::Packed(bundle) = client.turn(at("17T11:10")).unwrap() else {
        panic!("collected")
    };
    assert_eq!(world.asked(), READ);
    assert_eq!(client.missing().bill, Bill::Read);
    let manifest = qloudpulse_collect::bundle::read_manifest(&bundle).unwrap();
    assert!(manifest.cur.is_some(), "the bill is in that cycle's bundle");
    client.turn(at("17T12:05")).unwrap();
    // Nor does a `run` that starts again read it twice.
    self::client(dir.path(), &world, "daily_hour = 7")
        .turn(at("17T13:05"))
        .unwrap();
    assert_eq!(world.asked(), NOT_READ);
    client.turn(at("18T07:05")).unwrap();
    assert_eq!(world.asked(), READ, "the next day's");
}

#[test]
fn a_grid_that_misses_the_daily_hour_reads_the_bill_all_the_same() {
    for (run, hours) in [
        (
            "every_hours = 6\ndaily_hour = 7",
            [("00", false), ("06", false), ("12", true), ("18", false)],
        ),
        (
            "every_hours = 6\ndaily_hour = 20",
            [("00", false), ("06", false), ("12", false), ("18", true)],
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let world = World::default();
        let client = client(dir.path(), &world, run);
        for (hour, read) in hours {
            client.turn(at(&format!("17T{hour}:05"))).unwrap();
            assert_eq!(world.asked() == READ, read, "{run} at {hour}");
        }
    }
}

#[test]
fn a_refused_bill_is_asked_for_once_a_day() {
    let dir = tempfile::tempdir().unwrap();
    let world = World::default();
    world.set(|s| s.refused = true);
    let client = client(dir.path(), &world, "daily_hour = 7");
    client.turn(at("17T09:05")).unwrap();
    assert_eq!(world.asked(), (1, 1));
    assert!(matches!(client.missing().bill, Bill::Missing(_)));
    for hour in 10..24 {
        client.turn(at(&format!("17T{hour}:05"))).unwrap();
        assert_eq!(world.asked(), NOT_READ, "{hour}");
    }
    world.set(|s| s.refused = false);
    client.turn(at("18T07:05")).unwrap();
    assert_eq!(world.asked(), READ);
}

#[test]
fn a_cycle_that_could_read_nothing_leaves_the_day_to_the_next() {
    let dir = tempfile::tempdir().unwrap();
    let world = World::default();
    let client = client(dir.path(), &world, "daily_hour = 7");
    // Awake with no network yet, for more cycles than a day has tries.
    world.set(|s| s.offline = true);
    for hour in ["07", "08", "09", "10", "11"] {
        assert!(client.turn(at(&format!("17T{hour}:05"))).is_err());
    }
    assert_eq!(world.asked(), NOT_READ);
    world.set(|s| s.offline = false);
    client.turn(at("17T12:05")).unwrap();
    assert_eq!(world.asked(), READ);
}

#[test]
fn a_bundle_that_is_not_packed_does_not_pay_for_the_bill_again() {
    let dir = tempfile::tempdir().unwrap();
    let world = World::default();
    let mut client = client(dir.path(), &world, "daily_hour = 7");
    let key = std::mem::replace(&mut client.config.key_file, dir.path().join("gone"));
    assert!(client.turn(at("17T08:05")).is_err(), "packing fails");
    assert_eq!(world.asked(), READ);
    let raw = client.config.work_dir.join("raw").join("20261217T0700Z");
    assert!(raw.exists(), "and what was read is kept");
    client.config.key_file = key;
    client.turn(at("17T09:05")).unwrap();
    assert_eq!(world.asked(), NOT_READ);
}

#[test]
fn run_once_catches_up_only_where_an_earlier_one_left_its_state() {
    // A CronJob whose pod keeps nothing: the daily hour alone, not every hour of the day.
    let world = World::default();
    for (hour, read) in [("06", false), ("07", true), ("08", false), ("15", false)] {
        let dir = tempfile::tempdir().unwrap();
        let client = client(dir.path(), &world, "daily_hour = 7");
        client.cycle(at(&format!("17T{hour}:05"))).unwrap();
        assert_eq!(world.asked() == READ, read, "{hour}");
    }
    // Cron on a machine, every six hours.
    let dir = tempfile::tempdir().unwrap();
    for (hour, read) in [("06", false), ("12", true), ("18", false)] {
        let client = client(dir.path(), &world, "daily_hour = 7");
        client.cycle(at(&format!("17T{hour}:05"))).unwrap();
        assert_eq!(world.asked() == READ, read, "{hour}");
    }
}

#[test]
fn collect_and_the_uis_sample_never_catch_up_nor_count() {
    let dir = tempfile::tempdir().unwrap();
    let world = World::default();
    let mut client = client(dir.path(), &world, "daily_hour = 7");
    client.collect(at("17T09:05")).unwrap();
    client.collect_in_memory(at("17T09:05")).unwrap();
    assert_eq!(world.asked(), NOT_READ);
    client.force_daily = true;
    client.collect(at("17T10:05")).unwrap();
    assert_eq!(world.asked(), READ);
    client.force_daily = false;
    client.turn(at("17T11:05")).unwrap();
    assert_eq!(world.asked(), READ, "what collect read was never sent");
}

#[test]
fn a_day_that_was_given_up_can_still_be_collected_by_hand() {
    let dir = tempfile::tempdir().unwrap();
    let world = World::default();
    let mut client = client(dir.path(), &world, "daily_hour = 7");
    let mark = client.config.output_dir.join(".last-daily");
    let given_up = r#"{"day":"2026-12-17","tries":3,"read":false}"#;
    std::fs::create_dir_all(&client.config.output_dir).unwrap();
    std::fs::write(&mark, given_up).unwrap();
    client.turn(at("17T11:05")).unwrap();
    assert_eq!(world.asked(), NOT_READ);
    // `collect --daily` and then `upload` or `pack`: what the log says to do.
    client.force_daily = true;
    let snapshot = client.collect(at("17T11:20")).unwrap();
    assert_eq!(world.asked(), READ);
    let bundle = client.pack(snapshot, false).unwrap();
    assert!(
        qloudpulse_collect::bundle::read_manifest(&bundle)
            .unwrap()
            .cur
            .is_some()
    );
    assert_eq!(std::fs::read_to_string(&mark).unwrap(), given_up);
    // Or the file deleted: the next cycle that collects.
    client.force_daily = false;
    std::fs::remove_file(&mark).unwrap();
    client.turn(at("17T12:05")).unwrap();
    assert_eq!(world.asked(), READ);
}
