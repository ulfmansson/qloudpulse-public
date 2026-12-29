//! The read-only IAM policy the call plan needs: what `qloudpulse-collect policy` prints, and what the roles of
//! `qloudpulse-collect template organization` hold.

use crate::callplan::CallPlan;
use crate::config::{Config, CurConfig};
use serde_json::{Value, json};
use std::collections::BTreeSet;

// What Athena does as the caller when it reads the bill, besides its own calls. The two Glue reads of the definition
// are what a run has been refused; the rest is no more than the reader role of qloudpulse's own bill script has. That
// each one is needed, and that nothing is missing, has not been tried against AWS.
const GLUE: &[&str] = &["glue:GetDatabase", "glue:GetPartitions", "glue:GetTable"];
const EXPORT: &[&str] = &["s3:GetBucketLocation", "s3:GetObject", "s3:ListBucket"];
const RESULTS: &[&str] = &["s3:GetBucketLocation", "s3:GetObject", "s3:ListBucket", "s3:PutObject"];

/// What `policy` prints for the two buckets, which the config does not name. No bucket can have such a name.
pub const EXPORT_BUCKET: &str = "YOUR-EXPORT-BUCKET";
pub const RESULTS_BUCKET: &str = "YOUR-ATHENA-RESULTS-BUCKET";

/// Where the bill is, as a policy's resources name it.
pub struct BillPlace<'a> {
    pub region: &'a str,
    pub account: &'a str,
    pub database: &'a str,
    pub table: &'a str,
    /// The bucket the CUR 2.0 export lands in.
    pub export: &'a str,
    /// The bucket the Athena workgroup keeps its results in.
    pub results: &'a str,
}

impl<'a> BillPlace<'a> {
    fn of(cur: &'a CurConfig) -> Self {
        BillPlace {
            region: &cur.region,
            account: &cur.account,
            database: &cur.database,
            table: &cur.table,
            export: EXPORT_BUCKET,
            results: RESULTS_BUCKET,
        }
    }
}

/// What reading the bill at `place` takes besides the call plan's own Athena calls, which every policy here allows
/// already. The one list: `policy`, the check of a pasted role ([`bill_actions`]) and the organization's template use
/// it, and a test holds the docs to it.
pub fn bill_statements(place: &BillPlace) -> Vec<Value> {
    let BillPlace {
        region,
        account,
        database,
        table,
        export,
        results,
    } = place;
    let statement = |sid: &str, actions: &[&str], resources: Vec<String>| json!({"Sid": sid, "Effect": "Allow", "Action": actions, "Resource": resources});
    let bucket = |name: &str| vec![format!("arn:aws:s3:::{name}"), format!("arn:aws:s3:::{name}/*")];
    vec![
        statement(
            "QloudpulseCollectBill",
            GLUE,
            vec![
                format!("arn:aws:glue:{region}:{account}:catalog"),
                format!("arn:aws:glue:{region}:{account}:database/{database}"),
                format!("arn:aws:glue:{region}:{account}:table/{database}/{table}"),
            ],
        ),
        statement("QloudpulseCollectBillExport", EXPORT, bucket(export)),
        statement("QloudpulseCollectBillResults", RESULTS, bucket(results)),
    ]
}

/// The IAM actions that reading the bill takes: its calls in the call plan, and those of [`bill_statements`].
pub fn bill_actions() -> BTreeSet<String> {
    let calls = CallPlan::embedded().operations.iter();
    let calls = calls.filter(|o| o.collector == crate::collect::cur::COLLECTOR);
    let mut out: BTreeSet<String> = calls.map(|o| o.iam_action.clone()).collect();
    out.extend([GLUE, EXPORT, RESULTS].concat().iter().map(|a| a.to_string()));
    out
}

/// Whether `action` is for the bill's own buckets, and so never to be allowed on every one.
pub fn on_bill_buckets(action: &str) -> bool {
    EXPORT.contains(&action) || RESULTS.contains(&action)
}

/// The policy for `config`: the call plan's reads, plus the bill's ([`bill_statements`]) and S3 delivery when it sets
/// them.
/// With no config, the reads alone: what every account needs, and what the organization's roles hold.
pub fn policy(config: Option<&Config>) -> Value {
    let plan = CallPlan::embedded();
    let options = config.map(Config::options).unwrap_or_default();
    let mut statements = vec![json!({
        "Sid": "QloudpulseCollectRead",
        "Effect": "Allow",
        "Action": plan.iam_actions(&options),
        "Resource": "*",
    })];
    // Cloud Control reads a resource with the underlying service's own read actions, as the caller.
    let mut cc: Vec<&str> = crate::collect::infra::CLOUD_CONTROL_ACTIONS.to_vec();
    cc.sort();
    cc.dedup();
    statements.push(json!({
        "Sid": "QloudpulseCollectCloudControlReads",
        "Effect": "Allow",
        "Action": cc,
        "Resource": "*",
    }));
    if let Some(cur) = config.and_then(|c| c.cur.as_ref()) {
        statements.extend(bill_statements(&BillPlace::of(cur)));
    }
    if let Some(s3) = config.and_then(|c| c.deliver.s3.as_ref()) {
        statements.push(json!({
            "Sid": "QloudpulseCollectDeliver",
            "Effect": "Allow",
            "Action": ["s3:PutObject"],
            "Resource": format!("arn:aws:s3:::{}/{}*", s3.bucket, s3.prefix),
        }));
    }
    json!({"Version": "2012-10-17", "Statement": statements})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(more: &str) -> Config {
        toml::from_str(&format!("source_id = \"main\"\n{more}")).unwrap()
    }

    /// Each statement of the bill's in `policy`: its name and actions.
    fn bill_of(policy: &Value) -> Vec<(String, Vec<String>)> {
        let statements = policy["Statement"].as_array().unwrap().iter();
        let actions = |s: &Value| serde_json::from_value(s["Action"].clone()).unwrap();
        statements
            .filter_map(|s| Some((s["Sid"].as_str()?.to_string(), actions(s))))
            .filter(|(sid, _)| sid.starts_with("QloudpulseCollectBill"))
            .collect()
    }

    #[test]
    fn the_bill_takes_the_same_actions_everywhere() {
        let config = config("[cur]\naccount = \"111122223333\"\nregion = \"eu-north-1\"\ndatabase = \"billing\"\n");
        let printed = policy(Some(&config));
        // `policy`: with the call plan's own calls, all of them.
        let all: BTreeSet<String> = printed["Statement"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["Action"].as_array().unwrap())
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        assert!(bill_actions().is_subset(&all), "{:?}", bill_actions().difference(&all));
        let bill = bill_of(&printed);
        assert_eq!(bill.len(), 3);
        assert!(
            printed
                .to_string()
                .contains("arn:aws:glue:eu-north-1:111122223333:table/billing/cur2")
        );
        // The organization's template.
        assert_eq!(bill_of(&crate::template::bill_policy()), bill);
        // The check of a pasted role.
        let for_bill = crate::role_paste::Use {
            bill: true,
            ..Default::default()
        };
        let checked: BTreeSet<String> = crate::role_paste::reads(Some(&config), for_bill).into_iter().collect();
        assert_eq!(checked, bill_actions());
    }

    #[test]
    fn the_docs_list_what_the_bill_takes() {
        let docs = include_str!("../../../docs/collect.md");
        let list = docs
            .split("The role that reads the bill needs")
            .nth(1)
            .expect("the list");
        let list = &list[..list.find("You may name your own workgroup").expect("its end")];
        let action = regex::Regex::new(r"`((?:athena|glue|s3):[A-Za-z]+)`").unwrap();
        let named: BTreeSet<String> = action.captures_iter(list).map(|c| c[1].to_string()).collect();
        assert_eq!(named, bill_actions());
    }

    #[test]
    fn without_a_bill_the_policy_names_no_bucket() {
        for p in [policy(None), policy(Some(&config("")))] {
            assert!(bill_of(&p).is_empty());
            assert!(!p.to_string().contains("s3:GetObject"));
        }
    }

    #[test]
    fn lists_the_organization_and_nothing_that_writes() {
        let policy = policy(None);
        let actions = policy["Statement"][0]["Action"].as_array().unwrap();
        assert!(actions.iter().any(|a| a == "organizations:ListAccounts"));
        assert!(
            !actions
                .iter()
                .any(|a| a.as_str().unwrap().starts_with("sts:AssumeRole"))
        );
    }
}
