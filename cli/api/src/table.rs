//! `--output table`: an answer as aligned columns, for reading rather than for scripts.
//!
//! The rows are the answer's list: the answer itself when it is an array, else its first field that holds an array
//! of objects (`reports`, `rows`, `exports`, `connections` and so on). Each object is a row and each key a column, in
//! the order they first appear; an object one level down is spread into `parent.child` columns, and anything deeper
//! is shown as compact JSON. An answer with no list, such as one export, is shown as its fields, one per line.

use serde_json::{Map, Value};

/// The answer as a table. `None` when it is not JSON.
pub fn render(body: &[u8]) -> Option<String> {
    let answer: Value = serde_json::from_slice(body).ok()?;
    let list = match &answer {
        Value::Array(items) => Some(items),
        Value::Object(fields) => fields.values().find_map(|v| match v {
            Value::Array(items) if items.iter().any(Value::is_object) => Some(items),
            _ => None,
        }),
        _ => None,
    };
    Some(match (list, &answer) {
        (Some(items), _) => rows(items),
        (None, Value::Object(fields)) => fields_table(fields),
        (None, other) => format!("{}\n", cell(other)),
    })
}

fn rows(items: &[Value]) -> String {
    let flat: Vec<Vec<(String, String)>> = items.iter().map(flatten).collect();
    let mut columns: Vec<String> = Vec::new();
    for row in &flat {
        for (key, _) in row {
            if !columns.contains(key) {
                columns.push(key.clone());
            }
        }
    }
    let header: Vec<String> = columns.iter().map(|c| c.to_uppercase()).collect();
    let body: Vec<Vec<String>> = flat
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|c| {
                    row.iter()
                        .find(|(k, _)| k == c)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect();
    aligned(&header, &body)
}

fn fields_table(fields: &Map<String, Value>) -> String {
    let flat = flatten(&Value::Object(fields.clone()));
    let header = vec!["FIELD".to_owned(), "VALUE".to_owned()];
    let body: Vec<Vec<String>> = flat.into_iter().map(|(k, v)| vec![k, v]).collect();
    aligned(&header, &body)
}

/// A row's cells: its scalar fields as they are, an object's fields as `parent.child`, anything deeper as JSON.
fn flatten(item: &Value) -> Vec<(String, String)> {
    let Value::Object(fields) = item else {
        return vec![("value".to_owned(), cell(item))];
    };
    let mut out = Vec::new();
    for (key, value) in fields {
        match value {
            Value::Object(inner) if !inner.is_empty() => {
                for (k, v) in inner {
                    out.push((format!("{key}.{k}"), cell(v)));
                }
            }
            _ => out.push((key.clone(), cell(value))),
        }
    }
    out
}

fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.replace(['\n', '\t'], " "),
        Value::Bool(_) | Value::Number(_) => value.to_string(),
        Value::Array(items) if items.iter().all(|i| !i.is_object() && !i.is_array()) => {
            items.iter().map(cell).collect::<Vec<_>>().join(",")
        }
        other => other.to_string(),
    }
}

fn aligned(header: &[String], body: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = header.iter().map(|h| h.chars().count()).collect();
    for row in body {
        for (i, c) in row.iter().enumerate() {
            widths[i] = widths[i].max(c.chars().count());
        }
    }
    let line = |cells: &[String]| -> String {
        let last = cells.len().saturating_sub(1);
        let mut s = String::new();
        for (i, c) in cells.iter().enumerate() {
            s.push_str(c);
            if i < last {
                s.push_str(&" ".repeat(widths[i] - c.chars().count() + 2));
            }
        }
        s.trim_end().to_owned() + "\n"
    };
    let mut out = line(header);
    for row in body {
        out.push_str(&line(row));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn a_list_is_rows_and_columns() {
        let body =
            br#"{"reports":[{"id":"cost","title":"Cost","dimensions":["service"]},{"id":"tags","title":"Tags"}]}"#;
        assert_eq!(
            render(body).unwrap(),
            "ID    TITLE  DIMENSIONS\ncost  Cost   service\ntags  Tags\n"
        );
    }

    #[test]
    fn an_object_one_level_down_is_spread_into_columns() {
        let body = br#"{"rows":[{"bucket":"2026-11-01","dimensions":{"service":"EC2"},"measures":{"cost":"1.50"}}]}"#;
        assert_eq!(
            render(body).unwrap(),
            "BUCKET      DIMENSIONS.SERVICE  MEASURES.COST\n2026-11-01  EC2                 1.50\n"
        );
    }

    #[test]
    fn an_answer_without_a_list_is_its_fields() {
        let body = br#"{"id":"exp_1","state":"ready","sizeBytes":42}"#;
        assert_eq!(
            render(body).unwrap(),
            "FIELD      VALUE\nid         exp_1\nstate      ready\nsizeBytes  42\n"
        );
    }

    #[test]
    fn not_json_is_none() {
        assert!(render(b"bucket,cost\n").is_none());
    }
}
