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
        company: "Fjord Freight".into(),
        from: dec(1),
        to: dec(19),
        updated_at: at("2026-12-19T14:00:00Z"),
        month_to_date: 22_419.70,
        forecast: 42_400.0,
        today: Today {
            amount: 931.90,
            change_pct: Some(40.0),
            compared_with: "the same hours last Saturday".into(),
        },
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
                    last_read: at("2026-12-19T11:00:00Z"),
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
        trend: Trend::Rising,
        started: started.into(),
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
        causes: vec![
            Cause {
                amount: 968.40,
                what: "Amazon EC2, eu-north-1: 6 more c7g.2xlarge nodes".into(),
                short: Some("6 more EC2 nodes".into()),
                trend: Trend::Step,
                started: "2026-12-16T09:12:00Z".into(),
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
                trend: Trend::Rising,
                started: "2026-12-14".into(),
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
                trend: Trend::Steady,
                started: "2026-12-01".into(),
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

pub fn connections() -> Connections {
    Connections {
        company: "Fjord Freight".into(),
        checked_at: at("2026-12-19T14:02:00Z"),
        connections: vec![
            Connection {
                provider: "datadog".into(),
                scope: "datadoghq.eu".into(),
                status: Status::Failing,
                since: Some(at("2026-12-19T11:40:00Z")),
                last_read: Some(at("2026-12-19T11:00:00Z")),
                due: None,
                details: vec!["The API key was revoked or deleted. Datadog answers 403 Forbidden.".into()],
                fix: Some(Fix {
                    text: "make an API key in Organization settings › API keys".into(),
                    command: Some("{bin} connections check datadog".into()),
                }),
            },
            Connection {
                provider: "aws".into(),
                scope: "4 accounts, 17 regions".into(),
                status: Status::Receiving,
                since: None,
                last_read: Some(at("2026-12-19T14:00:00Z")),
                due: None,
                details: vec![
                    "AWS Organizations, 4 accounts. 6 regions have resources, 11 are empty.".into(),
                    "Bill export found in the payer account, last file 06:10 UTC.".into(),
                ],
                fix: None,
            },
            Connection {
                provider: "azure".into(),
                scope: "2 subscriptions".into(),
                status: Status::Checked,
                since: None,
                last_read: Some(at("2026-12-19T06:00:00Z")),
                due: None,
                details: vec!["From the daily export: today's cost comes at 06:00 UTC tomorrow.".into()],
                fix: None,
            },
            Connection {
                provider: "kubernetes".into(),
                scope: "eks-prod-eu, eks-prod-us".into(),
                status: Status::Waiting,
                since: None,
                last_read: None,
                due: Some(at("2026-12-19T15:00:00Z")),
                details: vec![
                    "Kubernetes agent installed 13:51 UTC. 1 of 2 clusters reporting.".into(),
                    "eks-prod-us has not reported: check the agent pod in qloudpulse-agent.".into(),
                ],
                fix: None,
            },
        ],
    }
}

/// The watch after a new AWS account is connected, as far as it has got after `steps` of its steps; the whole watch
/// with its first figure once `steps` passes the last.
pub fn watch(account: &str, steps: usize) -> Watch {
    let step = |t: &str, state, text: &str, more: &[&str]| WatchStep {
        at: at(t),
        state,
        text: text.into(),
        more: more.iter().map(|s| s.to_string()).collect(),
    };
    let all = vec![
        step(
            "2026-12-19T14:05:02Z",
            StepState::Done,
            "Role qloudpulse-read found and can be assumed",
            &[],
        ),
        step(
            "2026-12-19T14:05:04Z",
            StepState::Done,
            "The role is read-only: no write permission found",
            &[],
        ),
        step(
            "2026-12-19T14:05:09Z",
            StepState::Done,
            "17 enabled regions found. Reading each one.",
            &[],
        ),
        step(
            "2026-12-19T14:05:31Z",
            StepState::Working,
            "Reading resources: 9 of 17 regions",
            &[],
        ),
        step(
            "2026-12-19T14:06:12Z",
            StepState::Done,
            "Resources read: 412 found in 6 regions, 11 regions empty",
            &[],
        ),
        step(
            "2026-12-19T14:06:13Z",
            StepState::Warning,
            "Bill export not found. Cost uses list prices until it is set up.",
            &["Set it up: {bin} connect aws --bill-export"],
        ),
        step(
            "2026-12-19T14:06:13Z",
            StepState::Working,
            "Waiting for first hourly costs, usually within the hour.",
            &["You can close this. We email you when the first figure is in."],
        ),
    ];
    let done = steps > all.len();
    Watch {
        currency: "USD".into(),
        provider: "aws".into(),
        account: account.into(),
        steps: all.into_iter().take(steps).collect(),
        first_figure: done.then(|| FirstFigure {
            at: at("2026-12-19T14:48:40Z"),
            per_hour: 41.20,
            basis: "estimated from list prices".into(),
        }),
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
