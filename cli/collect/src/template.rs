//! `qloudpulse-collect template organization`: the CloudFormation template that lets the client read a whole AWS
//! Organization, deployed once in its management account.
//!
//! It is generated from the compiled-in call plan, as `policy` is, so the roles it makes allow exactly the read-only
//! calls this release makes, and no second copy can drift. The release attaches it as
//! `qloudpulse-collect-organization.yaml` and attests it with the binaries.
//!
//! The client itself never writes to AWS: the roles and the stack set are CloudFormation's, deployed by the
//! organization's administrator with their own rights, from a template they can read first.

use crate::config::{CUR_DATABASE, ORGANIZATION_ROLE};
use crate::policy::{BillPlace, bill_statements};
use serde_json::{Value, json};
use std::fmt::Write as _;

/// The largest template `aws cloudformation deploy --template-file` takes without an S3 bucket.
pub const DEPLOY_LIMIT: usize = 51_200;

/// The file name the release attaches it as.
pub const FILE_NAME: &str = "qloudpulse-collect-organization.yaml";

/// What a role's trust policy allows whoever assumes it, and what the hub may do to the members' roles. EKS Pod Identity
/// tags the pod's session, and the tags follow it into each role it assumes: AWS then asks for `sts:TagSession` as well,
/// in both policies. It gives no session by itself.
const ASSUME: [&str; 2] = ["sts:AssumeRole", "sts:TagSession"];

/// The hub role's extra statement: assume `qloudpulse-collect` in any account of its own organization, and no other.
pub fn hub_statement() -> Value {
    json!({
        "Version": "2012-10-17",
        "Statement": [{
            "Sid": "QloudpulseCollectMembers",
            "Effect": "Allow",
            "Action": ASSUME,
            "Resource": format!("arn:aws:iam::*:role/{ORGANIZATION_ROLE}"),
            "Condition": {"StringEquals": {"aws:ResourceOrgID": "${aws:PrincipalOrgID}"}},
        }],
    })
}

/// The hub's only policy when the stack's `MemberRole` names a role of the company's own: list the organization's
/// accounts, the one call the hub then makes. The client reads every account through that role, assumed with its own
/// credentials, so the hub neither reads nor assumes anything.
pub fn list_statement() -> Value {
    json!({
        "Version": "2012-10-17",
        "Statement": [{
            "Sid": "QloudpulseCollectListAccounts",
            "Effect": "Allow",
            "Action": "organizations:ListAccounts",
            "Resource": "*",
        }],
    })
}

/// What the hub needs besides [`crate::policy::policy`] to read the bill, when the management account is the payer:
/// [`bill_statements`] on the places the stack's parameters name.
pub fn bill_policy() -> Value {
    let mut statements = bill_statements(&BillPlace {
        // The stack may be in another region than the bill.
        region: "*",
        account: "${AWS::AccountId}",
        database: "${BillDatabase}",
        table: "*",
        export: "${BillBucket}",
        results: "${Results}",
    });
    for resource in statements
        .iter_mut()
        .flat_map(|s| s["Resource"].as_array_mut())
        .flatten()
    {
        *resource = match resource.as_str() {
            Some(arn) if arn.contains("${Results}") => {
                let bucket =
                    json!({"Fn::If": ["BillResultsApart", {"Ref": "BillResultsBucket"}, {"Ref": "BillBucket"}]});
                json!({"Fn::Sub": [arn, {"Results": bucket}]})
            }
            arn => json!({"Fn::Sub": arn}),
        };
    }
    json!({"Version": "2012-10-17", "Statement": statements})
}

/// `PolicyDocument:` at `indent` spaces, then `doc` as indented JSON: a flow mapping, which YAML reads as it is.
fn policy_document(out: &mut String, indent: usize, doc: &Value) {
    let pad = " ".repeat(indent);
    let _ = writeln!(out, "{pad}PolicyDocument:");
    let text = serde_json::to_string_pretty(doc).expect("a policy is JSON");
    for line in text.lines() {
        let _ = writeln!(out, "{pad}  {line}");
    }
}

/// [`ASSUME`] as a YAML list at `indent` spaces. Not in brackets: some parsers take no unquoted `:` there.
fn actions(indent: usize) -> String {
    ASSUME
        .iter()
        .map(|a| format!("{}- {a}\n", " ".repeat(indent)))
        .collect()
}

/// A YAML double-quoted scalar: JSON's escaping, which YAML shares.
fn quoted(s: &str) -> String {
    serde_json::to_string(s).expect("a string is JSON")
}

/// The member accounts' template, which the stack set deploys: the read-only role, trusted by the hub only.
fn member_template(read: &Value) -> String {
    let mut t = String::new();
    t.push_str("AWSTemplateFormatVersion: \"2010-09-09\"\n");
    let _ = writeln!(
        t,
        "Description: {}",
        quoted(&format!(
            "qloudpulse-collect {}: the read-only role the organization's hub role assumes",
            env!("CARGO_PKG_VERSION")
        ))
    );
    t.push_str(
        "Parameters:\n  HubRoleArn:\n    Type: String\nResources:\n  Role:\n    Type: AWS::IAM::Role\n    Properties:\n",
    );
    let _ = writeln!(t, "      RoleName: {ORGANIZATION_ROLE}");
    let _ = write!(
        t,
        "      MaxSessionDuration: 3600\n      AssumeRolePolicyDocument:\n        Version: \"2012-10-17\"\n        \
         Statement:\n          - Effect: Allow\n            Principal:\n              AWS: !Ref HubRoleArn\n            \
         Action:\n{}      Policies:\n        - PolicyName: qloudpulse-collect-read\n",
        actions(14)
    );
    policy_document(&mut t, 10, read);
    t
}

/// The template, from this binary's call plan.
pub fn organization() -> String {
    let read = crate::policy::policy(None);
    let version = env!("CARGO_PKG_VERSION");
    let mut t = String::new();
    let _ = write!(
        t,
        "\
# qloudpulse-collect {version}: the roles that let qloudpulse-collect read a whole AWS Organization.
#
# Generated by `qloudpulse-collect template organization` from the call plan of that release: the roles allow the
# read-only calls the binary makes and nothing else (compare `qloudpulse-collect policy`). Deploy it in the
# organization's management account, after `aws cloudformation activate-organizations-access`. It makes
#
#   - the hub role {ORGANIZATION_ROLE} in this account, trusted by RunnerPrincipal. It reads this account, lists
#     the organization's accounts, and assumes {ORGANIZATION_ROLE} in them, in this organization only;
#   - the stack set {ORGANIZATION_ROLE} (service-managed, automatic deployment), which makes {ORGANIZATION_ROLE},
#     trusted only by the hub, in every account of TargetOUs, now and as accounts join. An account that leaves
#     loses it.
#
# Each trust policy, and the hub's policy for the other accounts, allow sts:TagSession beside sts:AssumeRole: EKS Pod
# Identity tags a pod's session, and the tags follow it into the roles it assumes.
#
# With MemberRole set to a role the organization has in every account already (its name, and its path if it has
# one), it makes the hub alone, allowed to list the organization's accounts and nothing else; there is no stack set,
# and no activate-organizations-access is needed. The client reads every account, this one too, through MemberRole,
# assumed with its own credentials: that role's trust has to let them in.
#
# With BillBucket set, the hub may also read the bill: the CUR 2.0 export in that bucket, through Athena. For a
# management account that is the payer, read with [cur] and no role_arn. Not with MemberRole.
#
# Then the lines of qloudpulse-collect.toml, which the stack's outputs print:
#
#   [organization]
#   role_arn = \"arn:aws:iam::<this account>:role/{ORGANIZATION_ROLE}\"
#   member_role = \"<MemberRole>\"        # with MemberRole only
AWSTemplateFormatVersion: \"2010-09-09\"
Description: {description}
Parameters:
  RunnerPrincipal:
    Type: String
    Description: {runner}
    AllowedPattern: {pattern}
  TargetOUs:
    Type: CommaDelimitedList
    Default: \"\"
    Description: {targets}
  MemberRole:
    Type: String
    Default: \"\"
    Description: {member}
    AllowedPattern: {member_pattern}
  BillBucket:
    Type: String
    Default: \"\"
    Description: {bill_bucket}
    AllowedPattern: {bucket_pattern}
  BillResultsBucket:
    Type: String
    Default: \"\"
    Description: {results_bucket}
    AllowedPattern: {bucket_pattern}
  BillDatabase:
    Type: String
    Default: {CUR_DATABASE}
    Description: {bill_database}
Conditions:
  ReadsBill: !And [!Condition MakeMemberRoles, !Not [!Equals [!Ref BillBucket, \"\"]]]
  BillResultsApart: !Not [!Equals [!Ref BillResultsBucket, \"\"]]
  HubOnly: !Not [!Equals [!Ref MemberRole, \"\"]]
  MakeMemberRoles: !Equals [!Ref MemberRole, \"\"]
Resources:
  HubRole:
    Type: AWS::IAM::Role
    Properties:
      RoleName: {ORGANIZATION_ROLE}
      Description: !If [HubOnly, {hub_only}, {hub}]
      MaxSessionDuration: 3600
      AssumeRolePolicyDocument:
        Version: \"2012-10-17\"
        Statement:
          - Effect: Allow
            Principal:
              AWS: !Ref RunnerPrincipal
            Action:
{assume}      Policies: !If
        - HubOnly
        - - PolicyName: qloudpulse-collect-list
",
        assume = actions(14),
        description = quoted(&format!(
            "qloudpulse-collect {version}: read-only roles for every account of this AWS Organization"
        )),
        runner = quoted(
            "Who runs qloudpulse-collect: a role ARN (an instance or pod role, CI), or an account ID to let that \
             account's own IAM policies decide"
        ),
        pattern = quoted(r"^([0-9]{12}|arn:aws[a-z-]*:iam::[0-9]{12}:role/.+)$"),
        targets = quoted(
            "The organization's root (r-...) or the OUs (ou-...) whose accounts get the role; an account outside \
             them is not read. Not used with MemberRole"
        ),
        member = quoted(
            "Empty: the stack set makes qloudpulse-collect in every account of TargetOUs. Or the name (after its \
             path, if any: devops/reader) of a role every account has already, which the client assumes with its \
             own credentials: the stack then makes the hub alone, which only lists the accounts"
        ),
        bill_bucket =
            quoted("Empty: the hub does not read the bill. Or the bucket this account's CUR 2.0 export lands in"),
        results_bucket = quoted("The bucket the bill's Athena workgroup keeps its results in; empty: BillBucket"),
        bill_database = quoted("The Glue database of the bill's table"),
        bucket_pattern = quoted(r"^$|^[a-z0-9][a-z0-9.-]{1,61}[a-z0-9]$"),
        member_pattern = quoted(r"^$|^([\w+=,.@-]+/)*[\w+=,.@-]{1,64}$"),
        hub = quoted("qloudpulse-collect's hub: reads this account and the organization's, read-only"),
        hub_only = quoted("qloudpulse-collect's hub: lists the organization's accounts, and nothing else"),
    );
    policy_document(&mut t, 12, &list_statement());
    t.push_str("        - - PolicyName: qloudpulse-collect-read\n");
    policy_document(&mut t, 12, &read);
    t.push_str("          - PolicyName: qloudpulse-collect-organization\n");
    policy_document(&mut t, 12, &hub_statement());
    t.push_str(
        "  BillPolicy:\n    Type: AWS::IAM::Policy\n    Condition: ReadsBill\n    Properties:\n      \
         PolicyName: qloudpulse-collect-bill\n      Roles:\n        - !Ref HubRole\n",
    );
    policy_document(&mut t, 6, &bill_policy());
    let _ = write!(
        t,
        "  MemberRoles:
    Type: AWS::CloudFormation::StackSet
    Condition: MakeMemberRoles
    Properties:
      StackSetName: {ORGANIZATION_ROLE}
      Description: {members}
      PermissionModel: SERVICE_MANAGED
      AutoDeployment:
        Enabled: true
        RetainStacksOnAccountRemoval: false
      ManagedExecution:
        Active: true
      Capabilities:
        - CAPABILITY_NAMED_IAM
      OperationPreferences:
        FailureTolerancePercentage: 100
        MaxConcurrentPercentage: 100
      Parameters:
        - ParameterKey: HubRoleArn
          ParameterValue: !GetAtt HubRole.Arn
      StackInstancesGroup:
        - DeploymentTargets:
            OrganizationalUnitIds: !Ref TargetOUs
          # IAM is global: one region makes the role everywhere.
          Regions:
            - !Ref AWS::Region
      TemplateBody: |
",
        members = quoted("qloudpulse-collect's read-only role in every account of TargetOUs, trusted by the hub only"),
    );
    for line in member_template(&read).lines() {
        let _ = writeln!(t, "        {line}");
    }
    t.push_str(
        "\
Outputs:
  HubRoleArn:
    Description: The role_arn of [organization]
    Value: !GetAtt HubRole.Arn
  Config:
    Description: The lines of qloudpulse-collect.toml
    Value: !If
      - HubOnly
      - !Sub \"[organization]\\nrole_arn = \\\"${HubRole.Arn}\\\"\\nmember_role = \\\"${MemberRole}\\\"\"
      - !Sub \"[organization]\\nrole_arn = \\\"${HubRole.Arn}\\\"\"
  InitCommand:
    Description: Writes them
    Value: !If
      - HubOnly
      - !Sub \"qloudpulse-collect init --organization ${HubRole.Arn} --member-role ${MemberRole}\"
      - !Sub \"qloudpulse-collect init --organization ${HubRole.Arn}\"
",
    );
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `PolicyDocument`, parsed back from the template, in order.
    fn documents(text: &str) -> Vec<Value> {
        let lines: Vec<&str> = text.lines().collect();
        let indent = |l: &str| l.len() - l.trim_start().len();
        let mut docs = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if line.trim() == "PolicyDocument:" {
                let body: Vec<&str> = lines[i + 1..]
                    .iter()
                    .take_while(|l| indent(l) > indent(line))
                    .copied()
                    .collect();
                docs.push(serde_json::from_str(&body.join("\n")).expect("a policy document is JSON"));
            }
        }
        docs
    }

    #[test]
    fn the_roles_hold_what_policy_prints_and_the_hub_reaches_its_organization_only() {
        let text = organization();
        let docs = documents(&text);
        assert_eq!(
            docs.len(),
            5,
            "the hub-only list policy, the hub's read, members and bill policies, the members' read policy"
        );
        let policy = crate::policy::policy(None);
        assert_eq!(docs[0], list_statement(), "with MemberRole, the hub only lists");
        assert_eq!(docs[1], policy, "the hub reads what `policy` prints");
        assert_eq!(docs[3], bill_policy(), "the hub alone, and only with BillBucket");
        assert_eq!(docs[4], policy, "every member reads what `policy` prints");
        assert_eq!(docs[2], hub_statement());
        let s = &docs[2]["Statement"][0];
        assert_eq!(s["Action"], json!(["sts:AssumeRole", "sts:TagSession"]));
        assert_eq!(s["Resource"], "arn:aws:iam::*:role/qloudpulse-collect");
        assert_eq!(
            s["Condition"]["StringEquals"]["aws:ResourceOrgID"],
            "${aws:PrincipalOrgID}"
        );
        assert!(
            policy["Statement"][0]["Action"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == "organizations:ListAccounts")
        );
    }

    /// With `MemberRole`, the hub is all the stack makes, and it may list the accounts and nothing else: no read
    /// policy, no `sts:AssumeRole`, no stack set. Without it, everything is made as before.
    #[test]
    fn a_member_role_makes_the_hub_alone_allowed_to_list_the_accounts() {
        let text = organization();
        let list = list_statement();
        let statements = list["Statement"].as_array().unwrap();
        assert_eq!(statements.len(), 1);
        assert_eq!(statements[0]["Action"], "organizations:ListAccounts");
        assert_eq!(statements[0]["Effect"], "Allow");
        assert!(
            crate::policy::policy(None)["Statement"][0]["Action"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == "organizations:ListAccounts"),
            "the call the hub makes is in the call plan"
        );
        // Policies is an !If: [HubOnly, [list], [read, organization]].
        let policies = text.split("      Policies: !If\n").nth(1).unwrap();
        let policies = &policies[..policies.find("\n  BillPolicy:\n").unwrap()];
        let names: Vec<&str> = policies
            .lines()
            .filter_map(|l| l.split("PolicyName: ").nth(1))
            .collect();
        assert_eq!(
            names,
            [
                "qloudpulse-collect-list",
                "qloudpulse-collect-read",
                "qloudpulse-collect-organization"
            ]
        );
        assert!(policies.starts_with("        - HubOnly\n        - - PolicyName: qloudpulse-collect-list\n"));
        assert!(policies.contains("\n        - - PolicyName: qloudpulse-collect-read\n"));
        assert!(policies.contains("\n          - PolicyName: qloudpulse-collect-organization\n"));
        for needle in [
            "\n  MemberRole:\n    Type: String\n    Default: \"\"\n",
            "\n  TargetOUs:\n    Type: CommaDelimitedList\n    Default: \"\"\n",
            "  HubOnly: !Not [!Equals [!Ref MemberRole, \"\"]]\n",
            "  MakeMemberRoles: !Equals [!Ref MemberRole, \"\"]\n",
            "    Type: AWS::CloudFormation::StackSet\n    Condition: MakeMemberRoles\n",
            "member_role = \\\"${MemberRole}\\\"",
            "init --organization ${HubRole.Arn} --member-role ${MemberRole}",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
        // The parameter's pattern is the config's own check, read by CloudFormation.
        assert!(text.contains(r#"AllowedPattern: "^$|^([\\w+=,.@-]+/)*[\\w+=,.@-]{1,64}$""#));
    }

    #[test]
    fn the_hub_reads_the_bill_only_when_its_bucket_is_named() {
        let text = organization();
        assert!(text.contains(
            "\n  BillPolicy:\n    Type: AWS::IAM::Policy\n    Condition: ReadsBill\n    Properties:\n      \
             PolicyName: qloudpulse-collect-bill\n      Roles:\n        - !Ref HubRole\n      PolicyDocument:\n"
        ));
        assert!(text.contains("\n  BillBucket:\n    Type: String\n    Default: \"\"\n"));
        let bill = bill_policy().to_string();
        assert!(bill.contains(r#"{"Fn::Sub":"arn:aws:s3:::${BillBucket}/*"}"#), "{bill}");
        assert!(bill.contains(r#"{"Fn::Sub":"arn:aws:glue:*:${AWS::AccountId}:table/${BillDatabase}/*"}"#));
        assert!(!bill.contains(r#""*""#), "nothing on every resource");
        let members = text.split("TemplateBody: |\n").nth(1).unwrap();
        assert!(
            !members.contains("s3:GetObject") && !members.contains("glue:"),
            "the hub alone"
        );
    }

    /// Of a session with transitive tags, as EKS Pod Identity makes, AWS asks for `sts:TagSession` too, at each hop: of
    /// the hub's trust for the pod's role, and of the member's trust and the hub's policy for the hub.
    #[test]
    fn a_tagged_session_gets_through_both_hops() {
        let text = organization();
        let trusts: Vec<&str> = text
            .split("AssumeRolePolicyDocument:")
            .skip(1)
            .map(|t| &t[..t.find("Policies:").unwrap()])
            .collect();
        assert_eq!(trusts.len(), 2, "the hub and the member");
        for (trust, principal) in trusts.iter().zip(["RunnerPrincipal", "HubRoleArn"]) {
            assert_eq!(trust.matches("- Effect: Allow\n").count(), 1, "{trust}");
            assert!(trust.contains(&format!("AWS: !Ref {principal}\n")), "{trust}");
            let (_, actions) = trust.split_once("Action:\n").expect("the actions, as a list");
            let actions: Vec<&str> = actions.split_whitespace().filter(|w| *w != "-").collect();
            assert_eq!(actions, ["sts:AssumeRole", "sts:TagSession"], "{trust}");
        }
        assert_eq!(hub_statement()["Statement"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn deploys_without_a_bucket() {
        let text = organization();
        assert!(
            text.len() < DEPLOY_LIMIT,
            "{} bytes: aws cloudformation deploy --template-file takes {DEPLOY_LIMIT} without --s3-bucket",
            text.len()
        );
        assert!(!text.contains('\t'), "YAML indents with spaces");
    }

    #[test]
    fn the_member_role_trusts_the_hub_alone() {
        let text = organization();
        let body = text.split("TemplateBody: |\n").nth(1).unwrap();
        assert!(body.contains("AWS: !Ref HubRoleArn"));
        assert!(!body.contains("RunnerPrincipal"));
        for needle in [
            "\n  HubRole:\n",
            "\n  MemberRoles:\n",
            "PermissionModel: SERVICE_MANAGED",
            "Enabled: true",
            "RetainStacksOnAccountRemoval: false",
            "FailureTolerancePercentage: 100",
            "OrganizationalUnitIds: !Ref TargetOUs",
            "ParameterValue: !GetAtt HubRole.Arn",
            "init --organization ${HubRole.Arn}",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
    }

    /// An IAM role's inline policies may hold 10,240 characters in all, whitespace not counted.
    #[test]
    fn the_inline_policies_fit_a_role() {
        let docs = documents(&organization());
        let size = |d: &Value| serde_json::to_string(d).unwrap().len();
        assert!(size(&docs[0]) < 10_240, "hub alone");
        assert!(size(&docs[1]) + size(&docs[2]) + size(&docs[3]) < 10_240, "hub");
        assert!(size(&docs[4]) < 10_240, "member");
    }
}
