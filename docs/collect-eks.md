# qloudpulse-collect on EKS

From an empty namespace to every AWS account read, for a pod that reads several accounts through a role in each. At the
end is [what the log says when something is missing](#when-something-is-missing), and what to change.

[In Kubernetes](collect.md#in-kubernetes) has the rest: what the chart installs, its settings, the UI, and the plain
YAML.

## How the pod gets to your accounts

```text
pod → service account qloudpulse-collect → the pod's role → a reader role in each account
                                           111122223333      444455556666, 123456789012
```

Three things have to be right, and each fails in its own way:

1. **The service account has a role.** Without one, the pod has no AWS credentials at all.
2. **The pod's role may assume the reader roles**, and each reader role **trusts the pod's role**. AWS wants both, as
   they are in different accounts.
3. **The reader roles may read** what `qloudpulse-collect policy` prints.

**Is everything in one AWS Organization, with no reader roles yet?** Then
[one stack makes them all](collect.md#a-whole-aws-organization): do steps 1 and 4 here, with the stack's hub role as the
only one in `runner-policy.json`, and give the stack the pod's role as `RUNNER`. With the template of 0.6.2 or earlier,
use IRSA in step 1, or add `--disable-session-tags` to the Pod Identity association: its roles do not allow
`sts:TagSession` yet.

The commands use these names. Set them in the shell you use, with your own values, and again in each new one:

```bash
export CLUSTER=my-cluster REGION=eu-west-1 CLUSTER_ACCOUNT=111122223333 RUNNER_NAME=qloudpulse-collect-runner READER=qloudpulse-collect-reader
```

```bash
export RUNNER="arn:aws:iam::${CLUSTER_ACCOUNT}:role/${RUNNER_NAME}"
```

Each step says which account it is for. This shows the one you are signed in to:

```bash
aws sts get-caller-identity
```

Do you keep your roles in Terraform, CloudFormation or Pulumi? Make them there, with the same policies. A role changed
by hand is set back the next time that code is applied.

## 1. The pod's role

In the cluster's account. EKS has two ways to give a service account a role. Use the one your cluster uses already; if
it uses neither, Pod Identity takes less to set up.

### With EKS Pod Identity

The cluster needs the add-on `eks-pod-identity-agent`. This shows its status, or that it is not there
([install it](https://docs.aws.amazon.com/eks/latest/userguide/pod-id-agent-setup.html)):

```bash
aws eks describe-addon --region "$REGION" --cluster-name "$CLUSTER" --addon-name eks-pod-identity-agent --query addon.status
```

Make the role, and tie it to the service account:

```bash
cat > runner-trust.json <<'EOF'
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Effect": "Allow",
      "Principal": { "Service": "pods.eks.amazonaws.com" },
      "Action": ["sts:AssumeRole", "sts:TagSession"]
    }
  ]
}
EOF
```

```bash
aws iam create-role --role-name "$RUNNER_NAME" --assume-role-policy-document file://runner-trust.json
```

```bash
aws eks create-pod-identity-association --region "$REGION" --cluster-name "$CLUSTER" --namespace qloudpulse --service-account qloudpulse-collect --role-arn "$RUNNER"
```

Pod Identity puts tags on the pod's session, and they follow it into the roles it assumes. That is why the policies
below allow `sts:TagSession` too, as
[AWS's own example](https://docs.aws.amazon.com/eks/latest/userguide/pod-id-assign-target-role.html) does.

### With IRSA

The cluster's OIDC provider has to be in IAM. The first command reads its address, and the second finds it among the
providers IAM has. If the second prints nothing,
[create the provider](https://docs.aws.amazon.com/eks/latest/userguide/enable-iam-roles-for-service-accounts.html):

```bash
export OIDC="$(aws eks describe-cluster --region "$REGION" --name "$CLUSTER" --query cluster.identity.oidc.issuer --output text | sed 's|^https://||')"
```

```bash
aws iam list-open-id-connect-providers --output text | grep -F "$OIDC"
```

Make the role. Its trust policy names the provider, the namespace and the service account:

```bash
cat > runner-trust.json <<EOF
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Effect": "Allow",
      "Principal": { "Federated": "arn:aws:iam::${CLUSTER_ACCOUNT}:oidc-provider/${OIDC}" },
      "Action": "sts:AssumeRoleWithWebIdentity",
      "Condition": {
        "StringEquals": {
          "${OIDC}:aud": "sts.amazonaws.com",
          "${OIDC}:sub": "system:serviceaccount:qloudpulse:qloudpulse-collect"
        }
      }
    }
  ]
}
EOF
```

```bash
aws iam create-role --role-name "$RUNNER_NAME" --assume-role-policy-document file://runner-trust.json
```

The chart puts the role on the service account in step 4.

### Let it assume the reader roles

Either way, name the reader role of every account the pod is to read, one line each. The cluster's own account is one of
them, if it is to be read: with accounts in the config, the pod reads those and no other.

```bash
cat > runner-policy.json <<EOF
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Effect": "Allow",
      "Action": ["sts:AssumeRole", "sts:TagSession"],
      "Resource": [
        "arn:aws:iam::444455556666:role/${READER}",
        "arn:aws:iam::123456789012:role/${READER}"
      ]
    }
  ]
}
EOF
```

```bash
aws iam put-role-policy --role-name "$RUNNER_NAME" --policy-name assume-readers --policy-document file://runner-policy.json
```

## 2. A reader role in each account

Repeat this step in every account. Sign in to it first, and check with `aws sts get-caller-identity`. The pod's role has
to be there already: IAM refuses a trust policy that names a role it cannot find.

The policy, the same for each account. Use the newest client to print it, as an older one can lack an action:

```bash
qloudpulse-collect policy > reader-policy.json
```

Each release has the same policy as the file `qloudpulse-collect-policy.json`, for a machine without the client.

### A new role

```bash
cat > reader-trust.json <<EOF
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Sid": "QloudpulseCollect",
      "Effect": "Allow",
      "Principal": { "AWS": "${RUNNER}" },
      "Action": ["sts:AssumeRole", "sts:TagSession"]
    }
  ]
}
EOF
```

```bash
aws iam create-role --role-name "$READER" --assume-role-policy-document file://reader-trust.json
```

```bash
aws iam put-role-policy --role-name "$READER" --policy-name qloudpulse-collect-read --policy-document file://reader-policy.json
```

### A role you have already

Set `READER` to its name, without a path. `update-assume-role-policy` replaces the whole trust policy, so add to the one
that is there. `jq` is in AWS CloudShell:

```bash
aws iam get-role --role-name "$READER" --query Role.AssumeRolePolicyDocument --output json > trust-before.json
```

```bash
jq --arg runner "$RUNNER" '.Statement = ([.Statement] | flatten) + [{Sid: "QloudpulseCollect", Effect: "Allow", Principal: {AWS: $runner}, Action: ["sts:AssumeRole", "sts:TagSession"]}]' trust-before.json > trust-after.json
```

See that it adds one statement and changes nothing else. `trust-before.json` is your way back:

```bash
jq . trust-before.json | diff - trust-after.json
```

```bash
aws iam update-assume-role-policy --role-name "$READER" --policy-document file://trust-after.json
```

Then add the reads, in a policy of its own beside those the role has:

```bash
aws iam put-role-policy --role-name "$READER" --policy-name qloudpulse-collect-read --policy-document file://reader-policy.json
```

A role under a path, such as `role/devops/reader`, has that path in its ARN, in `runner-policy.json` and in the config.

### The account with the bill

The role that reads the bill needs more: Athena, the Glue table and two buckets. [The bill](collect.md#the-bill) lists
it. With `[cur]` in the config, `qloudpulse-collect policy` prints that too; put your two buckets' names in it.

## 3. The config

With a [setup code](collect.md#from-a-setup-code) there is no file to write: enter the accounts and their roles on
qloudpulse's setup page, and it makes the code. The config is then on the pod's volume, where the UI and the web can
change it.

Without one, this is the part of `qloudpulse-collect.toml` that names the roles. Step 2 of
[In Kubernetes](collect.md#in-kubernetes) puts the file in the cluster:

```toml
[[accounts]]
id = "444455556666"
role_arn = "arn:aws:iam::444455556666:role/qloudpulse-collect-reader"

[[accounts]]
id = "123456789012"
role_arn = "arn:aws:iam::123456789012:role/qloudpulse-collect-reader"

[cur]                        # the bill, in the payer account
account = "123456789012"
```

## 4. Install

Download the chart and check it, as in [In Kubernetes](collect.md#in-kubernetes), step 4. With a setup code and IRSA:

```bash
helm upgrade --install qloudpulse-collect qloudpulse-collect-chart-<version>.tgz --namespace qloudpulse --create-namespace --set setup.code=<code> --set serviceAccount.roleArn="$RUNNER"
```

- **With Pod Identity**, leave `serviceAccount.roleArn` out.
- **With a config of your own**, leave `setup.code` out.

**EKS gives a pod its role when the pod is made.** A pod that was there before the association or the annotation never
gets the role, however often its container restarts. Make a new one:

```bash
kubectl -n qloudpulse rollout restart deploy/qloudpulse-collect
```

A change to a role's trust or permissions needs no new pod.

## 5. See that it works

```bash
kubectl -n qloudpulse logs deploy/qloudpulse-collect --tail=30
```

`access checked` says that what every run depends on works. This tries every account, and names each one that fails:

```bash
kubectl -n qloudpulse exec deploy/qloudpulse-collect -- qloudpulse-collect check
```

It ends with the accounts that can be read. It does not try every read: after the first run, **AWS accounts** in
[the UI](collect.md#aws-accounts-and-the-setup) shows **Works** for each account, or the reads its role lacks.

## When something is missing

`kubectl -n qloudpulse get pods` shows `CrashLoopBackOff` when the check at the start fails. The reason is in the log of
the container that ended:

```bash
kubectl -n qloudpulse logs deploy/qloudpulse-collect --previous
```

AWS's own words are in the same line, after `error=`. They name who was refused, and what.

| The log or `check` says | What is wrong | What to change |
|---|---|---|
| `no AWS credentials were found in this pod`. Up to 0.6.2: `no AWS credentials were found: sign in to AWS, or give the machine the client runs on a role` | The service account has no role, or got it after the pod was made | [Step 1](#1-the-pods-role), then `rollout restart` |
| `AWS did not give this pod the role …`. Up to 0.6.2: `your AWS credentials could not be read`, with `AssumeRoleWithWebIdentity` or `OpenIDConnect` after it | IRSA: the trust policy of the pod's role names another cluster, namespace or service account, or IAM lacks the provider | The trust policy in [With IRSA](#with-irsa) |
| `account skipped` or `the account's role could not be assumed`, with `not authorized to perform: sts:AssumeRole` | The reader role is not there or does not trust the pod's role, or the pod's role may not assume it. AWS answers the same for all three | The role's name, its trust ([step 2](#2-a-reader-role-in-each-account)), then [the pod's role](#let-it-assume-the-reader-roles) |
| The same, with `not authorized to perform: sts:TagSession` | Pod Identity: one of the two policies allows `sts:AssumeRole` alone | Add `sts:TagSession` beside it, in both |
| `AWS refused the role …, which reads the management account` or `reads the bill` | The same as `account skipped`, for a role every run needs, so the pod ends | As above. The pod goes on at its next restart |
| `AWS refused <action> to …`, or **N reads missing** in the UI | The reader role lacks that action. A policy printed by 0.6.1 or earlier lacks some | Put what the newest `qloudpulse-collect policy` prints in the role |
| `daily part given up until tomorrow`, or `OOMKilled` in `kubectl describe pod` | The pod ran out of memory as it read the bill | [Memory in a pod](collect.md#memory-in-a-pod) |

And where the log says nothing:

| What you see | Why | What to do |
|---|---|---|
| `grep 'token='` prints nothing | The UI starts after the check, so a pod that fails it has none. Nor is a [token of your own](collect.md#the-local-ui) printed | Look at the log without `grep` |
| `connection refused` in `port-forward` or the browser | The pod is restarting, or the ports are the wrong way round: 7781 is the pod's, and the browser takes yours | `port-forward deploy/qloudpulse-collect 8080:7781`, then `http://localhost:8080` |
| The image has no shell, and the config is wrong | It is built that way | With a setup code: **Change setup** in the UI, or the AWS accounts page in qloudpulse. Otherwise: change the ConfigMap, then `rollout restart` |
| `aws` answers `AccessDenied` or `NoSuchEntity` in step 2 | Most often the wrong account, or a sign-in that may not change IAM | `aws sts get-caller-identity` |
