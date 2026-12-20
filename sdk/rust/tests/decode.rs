//! Answers the library must survive, decoded with the generated models: the answers the ADR's trial used, and every
//! example in the contract.

use qloudpulse_api::models::{self, connection::Status};
use qloudpulse_api::problem_types;
use serde_json::{Value, json};

#[test]
fn an_export_with_null_fields_a_field_it_does_not_know_and_new_extensible_values() {
    let export: models::Export = serde_json::from_value(json!({
        "id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30",
        "kind": "parquet",
        "from": "2026-01",
        "to": "2026-10",
        "state": "archived",
        "reason": null,
        "requestedAt": "2026-11-17T09:12:03Z",
        "startedAt": null,
        "finishedAt": null,
        "expiresAt": "2026-11-24T09:12:03Z",
        "fileName": null,
        "sizeBytes": null,
        "file": null,
        "checksum": {"sha256": "added in a later /v1"}
    }))
    .expect("an export decodes");
    // x-extensible-enum fields are strings, so a value added later is kept as it came.
    assert_eq!(export.kind, "parquet");
    assert_eq!(export.state, "archived");
    // A field sent as null is Some(None); a field left out is None.
    assert_eq!(export.reason, Some(None));
    assert_eq!(export.file_name, Some(None));
    assert_eq!(export.size_bytes, Some(None));
    assert_eq!(export.finished_at, Some(None));
    // Dates and date-times are strings as the contract sends them (generated with useChrono=false).
    assert_eq!(export.requested_at, "2026-11-17T09:12:03Z");
}

#[test]
fn an_export_over_two_gib() {
    let export: models::Export = serde_json::from_value(json!({
        "id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "focus", "from": "2026-01", "to": "2026-10",
        "state": "ready", "requestedAt": "2026-11-17T09:12:03Z", "expiresAt": "2026-11-24T09:12:03Z",
        "sizeBytes": 5_368_709_120_i64
    }))
    .expect("an export over 2 GiB decodes");
    // sizeBytes is int64 in the contract: an export over 2 GiB is read whole.
    assert_eq!(export.size_bytes, Some(Some(5_368_709_120)));
}

#[test]
fn allocation_daily_with_bill_status_null_and_a_new_value() {
    let daily: models::AllocationDaily = serde_json::from_value(json!({
        "key": "Team",
        "value": "payments",
        "from": "2026-11-01",
        "to": "2026-11-04",
        "currency": "USD",
        "days": [
            {"day": "2026-11-01", "direct": "10.00", "shared": "1.935484", "total": "11.935484", "billStatus": null},
            {"day": "2026-11-02", "direct": "0", "shared": "1.935484", "total": "1.935484", "billStatus": "corrected"},
            {"day": "2026-11-03", "direct": "12.50", "shared": "2.580645", "total": "15.080645"}
        ]
    }))
    .expect("daily allocation decodes");
    let statuses: Vec<_> = daily.days.iter().map(|d| d.bill_status.clone()).collect();
    assert_eq!(statuses, [Some(None), Some(Some("corrected".to_owned())), None]);
    // Amounts are decimal strings, never rounded.
    assert_eq!(daily.days[0].shared, "1.935484");
}

#[test]
fn a_problem_with_a_type_it_does_not_know() {
    let problem: models::Problem = serde_json::from_value(json!({
        "type": "https://qloudpulse.com/api-reference.html#problem-added-later",
        "title": "Something new",
        "status": 409,
        "detail": "What to change.",
        "instance": "/v1/exports",
        "retryable": false
    }))
    .expect("a problem decodes");
    assert!(!problem_types::ALL.contains(&problem.r#type.as_deref().unwrap()));
    // The contract's rule: a type you do not know is handled by its status.
    assert_eq!(problem.status, Some(409));
    assert_eq!(problem.detail.as_deref(), Some("What to change."));
}

/// A closed `enum` in an answer is a promise: /v1 never sends another value there (`Connection.status` maps a word
/// it adds later to `unknown`). The generated code makes such an enum a Rust enum, so a value outside it would fail
/// the whole answer. This test documents that, so that a change to it is seen.
#[test]
fn a_value_outside_a_closed_enum_fails_the_answer() {
    let connection = |status: &str| {
        serde_json::from_value::<models::Connection>(json!({
            "provider": "aws", "ref": "111122223333", "name": "prod", "status": status,
            "latest": null, "since": null, "checkedAt": null, "problem": null
        }))
    };
    assert_eq!(
        connection("unknown").expect("a listed value decodes").status,
        Status::Unknown
    );
    let err = connection("paused").expect_err("a value outside the closed enum fails");
    assert!(err.to_string().contains("paused"), "{err}");
}

#[test]
fn every_problem_type_in_the_contract_is_a_constant() {
    let contract = contract();
    let mut listed: Vec<&str> = contract["components"]["x-problems"]
        .as_object()
        .unwrap()
        .values()
        .map(|p| p["type"].as_str().unwrap())
        .collect();
    let mut constants = problem_types::ALL.to_vec();
    listed.sort_unstable();
    constants.sort_unstable();
    assert_eq!(listed, constants);
    assert_eq!(
        problem_types::NOT_AN_API_KEY,
        "https://qloudpulse.com/api-reference.html#problem-not-an-api-key"
    );
    assert_eq!(
        problem_types::RATE_LIMITED,
        "https://qloudpulse.com/api-reference.html#problem-rate-limited"
    );
}

/// Every example the contract gives for an operation the library has, decoded with the model it is generated for:
/// the answers as JSON, every refusal as a Problem.
#[test]
fn every_example_in_the_contract_decodes() {
    fn decode<T: serde::de::DeserializeOwned>(value: &Value) -> Result<(), String> {
        serde_json::from_value::<T>(value.clone())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    let contract = contract();
    let mut decoded = 0;
    for (path, item) in contract["paths"].as_object().unwrap() {
        for operation in item
            .as_object()
            .unwrap()
            .values()
            .filter(|o| o.get("operationId").is_some())
        {
            let id = operation["operationId"].as_str().unwrap();
            for (status, response) in operation["responses"].as_object().unwrap() {
                let Some(content) = response.get("content").and_then(Value::as_object) else {
                    continue;
                };
                for (media, body) in content {
                    let mut examples: Vec<&Value> = body.get("example").into_iter().collect();
                    if let Some(named) = body.get("examples").and_then(Value::as_object) {
                        examples.extend(named.values().map(|e| &e["value"]));
                    }
                    for example in examples {
                        let result = match (id, status.as_str(), media.as_str()) {
                            (_, _, "application/problem+json") => decode::<models::Problem>(example),
                            (_, _, "text/csv") => continue,
                            ("sendEvents", "202", _) => decode::<models::Ingested>(example),
                            ("estimateChange", "200", _) => decode::<models::EstimateResponse>(example),
                            ("estimateCatalogue", "200", _) => decode::<models::EstimateCatalogue>(example),
                            ("listReports", "200", _) => decode::<models::ListReports200Response>(example),
                            ("reportRows", "200", _) => decode::<models::Rows>(example),
                            ("allocationStatement", "200", _) => decode::<models::AllocationStatement>(example),
                            ("allocationDaily", "200", _) => decode::<models::AllocationDaily>(example),
                            ("costs", "200", _) => decode::<models::Costs>(example),
                            ("connections", "200", _) => decode::<models::Connections200Response>(example),
                            ("connection", "200", _) => decode::<models::ConnectionDetail>(example),
                            ("requestExport", "202", _) | ("getExport", "200", _) => decode::<models::Export>(example),
                            ("listExports", "200", _) => decode::<models::ListExports200Response>(example),
                            // The offline collection routes, which this library leaves out.
                            (_, _, _) if path.contains("collect") => continue,
                            other => panic!("an example this test does not know how to decode: {other:?}; add it"),
                        };
                        result.unwrap_or_else(|e| panic!("{id} {status} {media}: {e}"));
                        decoded += 1;
                    }
                }
            }
        }
    }
    assert!(decoded >= 60, "only {decoded} examples decoded");
}

fn contract() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../contract/openapi.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("sdk/contract/openapi.json")).unwrap()
}
