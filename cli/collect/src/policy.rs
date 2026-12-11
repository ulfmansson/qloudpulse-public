//! The read-only IAM policy the call plan needs: what `qloudpulse-collect policy` prints, and what the roles of
//! `qloudpulse-collect template organization` hold.

use crate::callplan::CallPlan;
use crate::config::Config;
use serde_json::{Value, json};

/// The policy for `config`: the call plan's reads, plus the bill's Glue reads and S3 delivery when it sets them.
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
        // Athena reads the table's definition with the caller's rights. Read on the CUR export bucket and write on
        // the workgroup's results location are the bucket owner's to grant; see the README.
        statements.push(json!({
            "Sid": "QloudpulseCollectBill",
            "Effect": "Allow",
            "Action": ["glue:GetDatabase", "glue:GetTable"],
            "Resource": [
                format!("arn:aws:glue:{}:{}:catalog", cur.region, cur.account),
                format!("arn:aws:glue:{}:{}:database/{}", cur.region, cur.account, cur.database),
                format!("arn:aws:glue:{}:{}:table/{}/{}", cur.region, cur.account, cur.database, cur.table),
            ],
        }));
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
