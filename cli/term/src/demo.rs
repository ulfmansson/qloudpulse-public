//! Made-up data, the mock-ups' own (D-94): the company, figures, teams and account ids are invented. `--demo` shows
//! every screen with it, without a token or a network.

use jiff::Timestamp;
use jiff::civil::{Date, date};

use crate::model::*;

fn at(s: &str) -> Timestamp {
    s.parse().expect("a demo time")
}

fn dec(day: i8) -> Date {
    date(2026, 12, day)
}

pub fn cost() -> CostNow {
    let per_day = [
        1102.0, 1110.4, 1108.9, 1115.2, 1120.7, 1131.3, 1140.8, 1180.5, 1195.1, 1210.6, 1230.2, 1380.9, 1520.3, 1612.0,
    ];
    CostNow {
        currency: "USD".into(),
        company: Some("Fjord Freight".into()),
        from: dec(1),
        to: dec(19),
        updated_at: Some(at("2026-12-19T14:00:00Z")),
        through: None,
        month_to_date: 22_419.70,
        forecast: Some(42_400.0),
        today: Some(Today {
            label: "today so far".into(),
            amount: 931.90,
            change_pct: Some(40.0),
            compared_with: "the same hours last Saturday".into(),
        }),
        per_day: per_day
            .iter()
            .enumerate()
            .map(|(i, &amount)| DayCost {
                date: dec(5 + i as i8),
                amount,
            })
            .collect(),
        providers: vec![
            ProviderCost {
                provider: "aws".into(),
                this_month: 16_540.10,
                vs_last_month_pct: Some(9.0),
                share_pct: 74.0,
                problem: None,
            },
            ProviderCost {
                provider: "azure".into(),
                this_month: 3_846.50,
                vs_last_month_pct: Some(-3.0),
                share_pct: 17.0,
                problem: None,
            },
            ProviderCost {
                provider: "datadog".into(),
                this_month: 2_033.10,
                vs_last_month_pct: Some(2.0),
                share_pct: 9.0,
                problem: Some(SourceProblem {
                    last_read: Some(at("2026-12-19T11:00:00Z")),
                    status: Status::Failing,
                }),
            },
        ],
        top_services: vec![
            svc("Amazon EC2", Some("eu-north-1"), 7_204.30),
            svc("Amazon RDS", Some("us-west-2"), 2_918.60),
            svc("Azure Virtual Machines", Some("westeurope"), 2_236.40),
            svc("Datadog infrastructure hosts", Some("datadoghq.eu"), 1_610.00),
            svc("NAT gateway", Some("us-west-2"), 1_342.80),
        ],
        week: Some(WeekChange {
            change_pct: 18.0,
            service: "Amazon EC2".into(),
            region: Some("eu-north-1".into()),
        }),
        other_currencies: Vec::new(),
    }
}

fn svc(service: &str, region: Option<&str>, amount: f64) -> ServiceCost {
    ServiceCost {
        service: service.into(),
        region: region.map(Into::into),
        amount,
    }
}

pub fn changes() -> Changes {
    let small = |amount: f64, what: &str, started: &str, owner: &str| Cause {
        amount,
        what: what.into(),
        short: None,
        provider: None,
        before: None,
        after: None,
        trend: Some(Trend::Rising),
        started: Some(started.into()),
        event: None,
        owner: Some(owner.into()),
        action: None,
    };
    Changes {
        currency: "USD".into(),
        from: dec(12),
        to: dec(18),
        baseline_from: dec(5),
        baseline_to: dec(11),
        before: 7_850.20,
        after: 9_263.00,
        other_currencies: Vec::new(),
        causes: vec![
            Cause {
                amount: 968.40,
                what: "Amazon EC2, eu-north-1: 6 more c7g.2xlarge nodes".into(),
                short: Some("6 more EC2 nodes".into()),
                provider: None,
                before: None,
                after: None,
                trend: Some(Trend::Step),
                started: Some("2026-12-16T09:12:00Z".into()),
                event: Some("deploy of api v4.12".into()),
                owner: Some("team-checkout".into()),
                action: Some(Action {
                    text: "Scale api nodes back to 4".into(),
                    saves_per_month: Some(4_150.0),
                }),
            },
            Cause {
                amount: 301.10,
                what: "NAT gateway data, us-west-2".into(),
                short: Some("NAT gateway data".into()),
                provider: None,
                before: None,
                after: None,
                trend: Some(Trend::Rising),
                started: Some("2026-12-14".into()),
                event: None,
                owner: Some("team-data".into()),
                action: Some(Action {
                    text: "Add an S3 gateway endpoint".into(),
                    saves_per_month: Some(1_180.0),
                }),
            },
            Cause {
                amount: 98.20,
                what: "Azure Blob Storage, westeurope".into(),
                short: None,
                provider: None,
                before: None,
                after: None,
                trend: Some(Trend::Steady),
                started: Some("2026-12-01".into()),
                event: None,
                owner: Some("team-search".into()),
                action: Some(Action {
                    text: "Cool tier for blobs over 30 days".into(),
                    saves_per_month: Some(210.0),
                }),
            },
            small(
                14.20,
                "Amazon CloudWatch logs, eu-north-1",
                "2026-12-15",
                "team-checkout",
            ),
            small(9.80, "Amazon S3 requests, eu-north-1", "2026-12-13", "team-data"),
            small(7.30, "Azure Monitor, westeurope", "2026-12-12", "team-search"),
            small(6.10, "Amazon EBS gp3, us-west-2", "2026-12-14", "team-data"),
            small(
                4.60,
                "Datadog custom metrics, datadoghq.eu",
                "2026-12-16",
                "team-platform",
            ),
            small(3.10, "AWS data transfer, eu-north-1", "2026-12-17", "team-checkout"),
        ],
    }
}

pub fn savings() -> Savings {
    let s =
        |saving_per_month: f64, change: &str, resource: &str, provider: &str, account: &str, tags: [&str; 3], count| {
            Saving {
                saving_per_month,
                change: change.into(),
                resource: Some(resource.into()),
                provider: Some(provider.into()),
                account: Some(account.into()),
                effort: Some(tags[0].into()),
                disruption: Some(tags[1].into()),
                risk: Some(tags[2].into()),
                count,
            }
        };
    let changes = vec![
        s(
            1_180.00,
            "Add an S3 gateway endpoint",
            "vpc-data",
            "AWS",
            "production",
            ["Routine", "No downtime", "Low risk"],
            1,
        ),
        s(
            864.20,
            "Same size on Graviton",
            "api nodes",
            "AWS",
            "production",
            ["Planned", "Brief restart", "Medium risk"],
            10,
        ),
        s(
            365.00,
            "Leave extended support",
            "eks-staging",
            "AWS",
            "staging",
            ["Planned", "Brief restart", "High risk"],
            1,
        ),
        s(
            210.00,
            "Cool tier for blobs over 30 days",
            "searchindex",
            "Azure",
            "search",
            ["Planned", "No downtime", "Low risk"],
            1,
        ),
        s(
            142.60,
            "gp2 volumes to gp3",
            "orders-db volumes",
            "AWS",
            "production",
            ["Routine", "No downtime", "Low risk"],
            14,
        ),
        s(
            48.00,
            "Delete an unattached volume",
            "vol-0c41d7e2",
            "AWS",
            "staging",
            ["Routine", "No downtime", "Medium risk"],
            1,
        ),
        s(
            18.25,
            "Release idle Elastic IPs",
            "5 addresses",
            "AWS",
            "staging",
            ["Routine", "No downtime", "High risk"],
            5,
        ),
    ];
    Savings {
        currency: "USD".into(),
        day: Some(dec(19)),
        saving_per_month: 2_828.05,
        count: 33,
        saved_per_month: Some(1_940.00),
        done: Some(12),
        changes,
    }
}

pub fn waste() -> Waste {
    let w =
        |saving: f64, capacity: f64, stays: f64, category: &str, kind: &str, resource: &str, account: &str| WasteLine {
            amount_per_month: saving + capacity + stays,
            saving_per_month: saving,
            capacity_per_month: capacity,
            category: Some(category.into()),
            kind: Some(kind.into()),
            resource: Some(resource.into()),
            account: Some(account.into()),
        };
    Waste {
        currency: "USD".into(),
        day: Some(dec(19)),
        saving_per_month: 246.25,
        capacity_per_month: 612.40,
        stranded_per_month: 388.00,
        headroom_per_month: 540.00,
        not_measured_per_month: 0.0,
        lines: vec![
            w(
                180.00,
                0.0,
                0.0,
                "Unused",
                "Idle load balancer",
                "legacy-web",
                "production",
            ),
            w(
                48.00,
                0.0,
                0.0,
                "Unused",
                "Unattached volume",
                "vol-0c41d7e2",
                "staging",
            ),
            w(18.25, 0.0, 0.0, "Unused", "Idle Elastic IP", "5 addresses", "staging"),
            w(
                0.0,
                402.10,
                0.0,
                "Overprovisioned",
                "Requested but unused",
                "eks-prod/checkout/Deployment/api",
                "production",
            ),
            w(
                0.0,
                210.30,
                0.0,
                "Overprovisioned",
                "Requested but unused",
                "eks-prod/search/Deployment/indexer",
                "production",
            ),
            w(
                0.0,
                0.0,
                540.00,
                "Kept as headroom",
                "Kept as headroom",
                "eks-prod/general",
                "production",
            ),
            w(
                0.0,
                0.0,
                388.00,
                "Stranded",
                "Left over beside CPU",
                "eks-prod/general",
                "production",
            ),
        ],
    }
}

pub fn connections() -> Connections {
    let conn = |provider: &str, reference: &str, name: &str, status| Connection {
        provider: provider.into(),
        reference: reference.into(),
        name: name.into(),
        status,
        latest: None,
        since: None,
        checked_at: None,
        problem: None,
        details: Vec::new(),
        fix: None,
    };
    Connections {
        at: at("2026-12-19T14:02:00Z"),
        connections: vec![
            Connection {
                latest: Some(at("2026-12-19T11:00:00Z")),
                since: Some(at("2026-11-03T10:00:00Z")),
                problem: Some("refused".into()),
                details: vec!["The API key was revoked or deleted. Datadog answers 403 Forbidden.".into()],
                fix: Some(Fix {
                    text: "make an API key in Organization settings › API keys".into(),
                    command: Some("{bin} connections check datadog".into()),
                }),
                ..conn(
                    "datadog",
                    "6f1c1a52-0b4e-4d8e-9a7e-2f1d3c4b5a69",
                    "datadoghq.eu",
                    Status::Failing,
                )
            },
            Connection {
                latest: Some(at("2026-12-19T14:00:00Z")),
                since: Some(at("2026-10-14T09:00:00Z")),
                checked_at: Some(at("2026-12-19T06:00:00Z")),
                details: vec![
                    "AWS Organizations, 4 accounts. 6 regions have resources, 11 are empty.".into(),
                    "Bill export found in the payer account, last file 06:10 UTC.".into(),
                ],
                ..conn("aws", "111122223333", "4 accounts, 17 regions", Status::Receiving)
            },
            Connection {
                since: Some(at("2026-11-20T12:00:00Z")),
                checked_at: Some(at("2026-12-19T06:00:00Z")),
                details: vec!["From the daily export: today's cost comes at 06:00 UTC tomorrow.".into()],
                ..conn(
                    "azure",
                    "0b6e2f4a-azure-subscriptions",
                    "2 subscriptions",
                    Status::Checked,
                )
            },
            Connection {
                since: Some(at("2026-12-19T13:51:00Z")),
                details: vec![
                    "Kubernetes agent installed 13:51 UTC. 1 of 2 clusters reporting.".into(),
                    "eks-prod-us has not reported: check the agent pod in qloudpulse-agent.".into(),
                ],
                ..conn("kubernetes", "eks-prod-eu", "eks-prod-eu, eks-prod-us", Status::Waiting)
            },
        ],
    }
}

/// A new AWS account followed to its first figure, as `/v1/connections/aws/{ref}` answers it on the `tick`th read:
/// connected first, its role checked next, the first figure from the fourth read on.
pub fn watch(account: &str, tick: usize) -> Watch {
    let step = |name: &str, t: &str, done: bool| Step {
        name: name.into(),
        at: done.then(|| at(t)),
        done,
    };
    let done = tick >= 4;
    Watch {
        at: at(if done {
            "2026-12-19T14:48:40Z"
        } else {
            "2026-12-19T14:05:10Z"
        }),
        provider: "aws".into(),
        reference: account.into(),
        name: "staging".into(),
        status: if done { Status::Receiving } else { Status::Waiting },
        problem: None,
        latest: done.then(|| at("2026-12-19T14:00:00Z")),
        done,
        steps: vec![
            step("connected", "2026-12-19T14:05:02Z", tick >= 1),
            step("credential_checked", "2026-12-19T14:05:04Z", tick >= 2),
            step("first_figure", "2026-12-19T14:48:40Z", done),
        ],
        collect: None,
    }
}

pub fn diff(file: &str) -> Diff {
    Diff {
        currency: "USD".into(),
        file: file.into(),
        basis: "estimated from list prices".into(),
        before: 14_292.00,
        after: 15_378.20,
        items: vec![
            DiffItem {
                action: DiffAction::Add,
                address: "aws_instance.worker[3..5]".into(),
                what: "3 × c7g.2xlarge, eu-north-1".into(),
                monthly: Some(712.80),
            },
            DiffItem {
                action: DiffAction::Change,
                address: "aws_db_instance.orders".into(),
                what: "db.r6g.large → db.r6g.xlarge, us-west-2".into(),
                monthly: Some(420.40),
            },
            DiffItem {
                action: DiffAction::Remove,
                address: "aws_nat_gateway.legacy".into(),
                what: "removed, us-east-1".into(),
                monthly: Some(-47.00),
            },
            DiffItem {
                action: DiffAction::NotCounted,
                address: "aws_lambda_function.resize".into(),
                what: "depends on use".into(),
                monthly: None,
            },
        ],
        driver: Some("3 more worker nodes".into()),
    }
}
