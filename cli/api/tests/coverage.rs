//! Every operation of the contract has a command, and each command matches its operation: the help is the
//! operation's summary, a path parameter is a positional argument, a query parameter is a flag (required when the
//! parameter is), a request body can be given with `--body`, and the token is the kind the operation's security
//! names. A route added to `sdk/contract/openapi.json` fails here until it has its command.

use std::collections::BTreeSet;
use std::path::PathBuf;

use clap::CommandFactory as _;
use serde_json::Value;

use qloudpulse_api_cli::cli::{Cli, EXCLUDED_TAG, OPERATIONS, Token};

const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

fn contract() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sdk/contract/openapi.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("the contract is JSON")
}

/// The contract's operations the CLI calls: every one but offline collection's.
fn operations(contract: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for (path, item) in contract["paths"].as_object().expect("paths") {
        for method in METHODS {
            let Some(op) = item.get(method) else { continue };
            let tags: Vec<&str> = op["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if tags.contains(&EXCLUDED_TAG) {
                continue;
            }
            let mut op = op.clone();
            // Parameters may sit on the path item too, or be references.
            let mut params: Vec<Value> = item
                .get("parameters")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            params.extend(
                op.get("parameters")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            );
            let params = params
                .into_iter()
                .map(|p| match p.get("$ref").and_then(Value::as_str) {
                    Some(r) => contract["components"]["parameters"][r.rsplit('/').next().unwrap()].clone(),
                    None => p,
                })
                .collect();
            op["parameters"] = Value::Array(params);
            op["x-route"] = Value::String(format!("{} {path}", method.to_uppercase()));
            out.push((op["operationId"].as_str().expect("operationId").to_owned(), op));
        }
    }
    out
}

fn kebab(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            s.push('-');
            s.push(c.to_ascii_lowercase());
        } else {
            s.push(c);
        }
    }
    s
}

fn find<'a>(root: &'a clap::Command, words: &[&str]) -> Option<&'a clap::Command> {
    words.iter().try_fold(root, |cmd, word| cmd.find_subcommand(word))
}

#[test]
fn every_operation_has_a_command() {
    let contract = contract();
    let ids: BTreeSet<String> = operations(&contract).into_iter().map(|(id, _)| id).collect();
    let covered: BTreeSet<String> = OPERATIONS.iter().map(|o| o.id.to_owned()).collect();
    let missing: Vec<_> = ids.difference(&covered).collect();
    let stale: Vec<_> = covered.difference(&ids).collect();
    assert!(
        missing.is_empty(),
        "operations of the contract with no command (add them to cli.rs): {missing:?}"
    );
    assert!(
        stale.is_empty(),
        "commands for operations the contract no longer has: {stale:?}"
    );
}

#[test]
fn every_command_is_an_operation() {
    let root = Cli::command();
    let mut leaves = Vec::new();
    for group in root.get_subcommands() {
        if group.get_name() == "completions" || group.get_name() == "help" {
            continue;
        }
        for leaf in group.get_subcommands() {
            if leaf.get_name() != "help" {
                leaves.push(vec![group.get_name().to_owned(), leaf.get_name().to_owned()]);
            }
        }
    }
    for leaf in leaves {
        assert!(
            OPERATIONS
                .iter()
                .any(|o| o.command == leaf.iter().map(String::as_str).collect::<Vec<_>>()),
            "`{}` calls no operation in OPERATIONS",
            leaf.join(" ")
        );
    }
}

#[test]
fn each_command_matches_its_operation() {
    let contract = contract();
    let root = Cli::command();
    let mut wrong = Vec::new();
    for (id, op) in operations(&contract) {
        let Some(entry) = OPERATIONS.iter().find(|o| o.id == id) else {
            continue;
        };
        let route = op["x-route"].as_str().unwrap().to_owned();
        let name = entry.command.join(" ");
        let Some(cmd) = find(&root, entry.command) else {
            wrong.push(format!("{route} ({id}): no command `{name}`"));
            continue;
        };

        // The help is the contract's summary.
        let summary = op["summary"].as_str().unwrap_or_default().trim_end_matches('.');
        let about = cmd.get_about().map(|a| a.to_string()).unwrap_or_default();
        if about != summary {
            wrong.push(format!(
                "`{name}`: help is {about:?}, the contract's summary is {summary:?}"
            ));
        }

        // Path parameters are positional, in order; query parameters are flags.
        let positional: Vec<String> = cmd.get_positionals().map(|a| a.get_id().to_string()).collect();
        let path_params: Vec<String> = op["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["in"] == "path")
            .map(|p| p["name"].as_str().unwrap().to_owned())
            .collect();
        if positional != path_params {
            wrong.push(format!(
                "`{name}`: positional arguments {positional:?}, path parameters {path_params:?}"
            ));
        }
        for p in op["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["in"] == "query")
        {
            let flag = kebab(p["name"].as_str().unwrap());
            match cmd.get_arguments().find(|a| a.get_long() == Some(flag.as_str())) {
                None => wrong.push(format!("`{name}`: no --{flag} for the query parameter {}", p["name"])),
                Some(a) if a.is_required_set() != (p["required"] == true) => wrong.push(format!(
                    "`{name}`: --{flag} required is {}, the contract says {}",
                    a.is_required_set(),
                    p["required"] == true
                )),
                Some(_) => {}
            }
        }

        // A request body can come from a file or stdin.
        if op.get("requestBody").is_some() && !cmd.get_arguments().any(|a| a.get_long() == Some("body")) {
            wrong.push(format!("`{name}`: {route} takes a body, and the command has no --body"));
        }

        // The token is the kind the operation's security names.
        let schemes: Vec<String> = op
            .get("security")
            .or(contract.get("security"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .flat_map(|o| o.keys().cloned())
            .collect();
        let expected = match schemes.as_slice() {
            [] => Token::Open,
            [s] if s == "apiKey" => Token::ApiKey,
            [s] if s == "sourceToken" => Token::SourceToken,
            other => panic!("{id}: security {other:?} is new to the CLI"),
        };
        if entry.token != expected {
            wrong.push(format!(
                "`{name}`: token {:?}, the contract's security says {expected:?}",
                entry.token
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "commands that do not match the contract:\n  {}",
        wrong.join("\n  ")
    );
}

#[test]
fn the_command_line_is_well_formed() {
    Cli::command().debug_assert();
}
