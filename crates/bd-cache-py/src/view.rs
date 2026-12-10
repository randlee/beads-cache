//! The 0.1 reply and request shapes over the contract JSON.
//!
//! `bd_cache_api::decode` accepts the request objects built here. The daemon
//! replies with the contract's `data`. These functions turn that `data` back
//! into the objects the 0.1 verbs return.

use std::time::Duration;

use serde_json::{Map, Value, json};

/// `as_millis` does not fit in `u64` only for a timeout of centuries.
pub(crate) fn millis(timeout: Duration) -> u64 {
    u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX)
}

/// `cache flush` bounds. A hard cap at or before the start gate stays a legal
/// pair (`deadline_ms` must be greater than `start_gate_ms`) whose deadline is
/// the caller's hard cap.
pub(crate) fn flush_bounds(start: Duration, hard: Duration) -> (u64, u64) {
    let start_ms = millis(start);
    let hard_ms = millis(hard);
    if start_ms == 0 && hard_ms == 0 {
        return (0, 1);
    }
    if hard_ms == 0 {
        return (0, 1);
    }
    if hard_ms <= start_ms {
        return (hard_ms.saturating_sub(1), hard_ms);
    }
    (start_ms, hard_ms)
}

/// `issues update`, `issues close` or `dependencies add` from the 0.1 args.
pub(crate) fn write_body(
    op: &str,
    id: &str,
    actor: &str,
    idempotency_key: &str,
    args: &Value,
    precondition: &Value,
) -> Value {
    let (expected_status, expected_assignee) = guards(precondition);
    let mut body = Map::new();
    body.insert("actor".to_owned(), json!(actor));
    body.insert("idempotency_key".to_owned(), json!(idempotency_key));
    if op != "dep_add" {
        body.insert("id".to_owned(), json!(id));
    }
    if let Some(status) = expected_status {
        body.insert("expected_status".to_owned(), status);
    }
    if let Some(assignee) = expected_assignee {
        body.insert("expected_assignee".to_owned(), assignee);
    }
    match op {
        "close" => {
            if let Some(reason) = args.get("reason").filter(|value| !value.is_null()) {
                body.insert("reason".to_owned(), reason.clone());
            }
        }
        "dep_add" => {
            body.insert("edges".to_owned(), edges(id, args));
        }
        _ => {
            body.insert("patch".to_owned(), patch(args));
        }
    }
    Value::Object(body)
}

fn guards(precondition: &Value) -> (Option<Value>, Option<Value>) {
    let Some(object) = precondition.as_object() else {
        return (None, None);
    };
    (
        object
            .get("status")
            .filter(|value| !value.is_null())
            .cloned(),
        object
            .get("assignee")
            .filter(|value| !value.is_null())
            .cloned(),
    )
}

fn patch(args: &Value) -> Value {
    let Some(object) = args.as_object() else {
        return json!({});
    };
    let mut patch = Map::new();
    for key in [
        "status",
        "assignee",
        "add_labels",
        "remove_labels",
        "append_notes",
        "metadata",
    ] {
        if let Some(value) = object.get(key).filter(|value| !value.is_null()) {
            patch.insert(key.to_owned(), value.clone());
        }
    }
    Value::Object(patch)
}

fn edges(id: &str, args: &Value) -> Value {
    if let Some(edges) = args.get("edges") {
        return edges.clone();
    }
    let depends_on = args
        .get("depends_on_id")
        .or_else(|| args.get("depends_on"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let kind = args.get("type").and_then(Value::as_str).unwrap_or("blocks");
    json!([{ "issue_id": id, "depends_on_id": depends_on, "type": kind }])
}

/// `{seq, duplicate}` from a write's `x_cache`.
pub(crate) fn write_receipt(data: &Value) -> Value {
    json!({
        "seq": data.pointer("/x_cache/seq").cloned().unwrap_or(Value::Null),
        "duplicate": data.pointer("/x_cache/duplicate").cloned().unwrap_or(Value::Bool(false)),
    })
}

/// `issues get` as `{row, scope_last_ok_at, pending, outage}`.
pub(crate) fn issues_get(data: &Value) -> Value {
    let bead = without_x_cache(data);
    let id = bead.get("id").and_then(Value::as_str).unwrap_or("");
    let facts = data.pointer(&format!("/x_cache/rows/{id}"));
    json!({
        "row": row_of(&bead, facts),
        "scope_last_ok_at": data.pointer("/x_cache/last_ok_at").cloned().unwrap_or(Value::Null),
        "pending": data.pointer("/x_cache/pending").cloned().unwrap_or(json!(0)),
        "outage": outage_value(data.pointer("/x_cache/outage")),
    })
}

/// `cache refresh issues` as a list of `{bead, stale, blocked}`.
pub(crate) fn refresh_issues(data: &Value) -> Value {
    let rows = data
        .get("issues")
        .and_then(Value::as_array)
        .map(|issues| {
            issues
                .iter()
                .map(|bead| {
                    let id = bead.get("id").and_then(Value::as_str).unwrap_or("");
                    let facts = data.pointer(&format!("/x_cache/rows/{id}"));
                    row_of(bead, facts)
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Value::Array(rows)
}

/// `issues list` as `{scope, last_ok_at, rows, outage}`.
pub(crate) fn issues_list(data: &Value) -> Value {
    let rows = data
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|bead| {
                    let id = bead.get("id").and_then(Value::as_str).unwrap_or("");
                    let facts = data.pointer(&format!("/x_cache/rows/{id}"));
                    row_of(bead, facts)
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    json!({
        "scope": data.pointer("/x_cache/scope").cloned().unwrap_or(Value::Null),
        "last_ok_at": data.pointer("/x_cache/last_ok_at").cloned().unwrap_or(Value::Null),
        "rows": rows,
        "outage": outage_value(data.pointer("/x_cache/outage")),
    })
}

/// `ready` as `{scope, last_ok_at, basis, locally_adjusted, ready, read_fallback, missing_rows}`.
pub(crate) fn ready(data: &Value) -> Value {
    let ready = data
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|bead| {
                    let id = bead.get("id").and_then(Value::as_str).unwrap_or("");
                    let facts = data.pointer(&format!("/x_cache/rows/{id}"));
                    row_of(bead, facts)
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    json!({
        "scope": data.pointer("/x_cache/scope").cloned().unwrap_or(Value::Null),
        "last_ok_at": data.pointer("/x_cache/last_ok_at").cloned().unwrap_or(Value::Null),
        "basis": data.pointer("/x_cache/basis").cloned().unwrap_or(json!({"kind": "unknown"})),
        "locally_adjusted": data.pointer("/x_cache/locally_adjusted").cloned().unwrap_or(Value::Bool(false)),
        "ready": ready,
        "read_fallback": match data
            .pointer("/x_cache/read_fallback_error")
            .and_then(Value::as_object)
        {
            Some(error) => Value::String(op_text(error)),
            None => data
                .pointer("/x_cache/read_fallback")
                .cloned()
                .unwrap_or(Value::Null),
        },
        "missing_rows": data.pointer("/x_cache/missing_rows").cloned().unwrap_or(json!([])),
    })
}

/// `cache flush`. Escalations use the 0.1 keys: `phase` and a `CODE: message` reason.
pub(crate) fn flush(data: &Value) -> Value {
    let mut out = data.clone();
    let Some(items) = out.get_mut("escalated").and_then(Value::as_array_mut) else {
        return out;
    };
    for item in items {
        let Some(map) = item.as_object_mut() else {
            continue;
        };
        if let Some(scope) = map.remove("scope") {
            map.insert("phase".to_owned(), scope);
        }
        if let Some(Value::Object(error)) = map.get("reason").cloned() {
            map.insert("reason".to_owned(), Value::String(op_text(&error)));
        }
    }
    out
}

/// The first `cache refresh scopes` result, flat.
pub(crate) fn refresh_scope(data: &Value) -> Value {
    let result = data.pointer("/results/0").cloned().unwrap_or(Value::Null);
    let scope = result.get("scope").cloned().unwrap_or(Value::Null);
    if let Some(report) = result.get("report").filter(|value| !value.is_null()) {
        return json!({
            "scope": scope,
            "rebuilt": report.get("rebuilt").cloned().unwrap_or(Value::Bool(false)),
            "model_current": report.get("model_current").cloned().unwrap_or(Value::Bool(false)),
            "stored": report.get("stored").cloned().unwrap_or(json!(0)),
            "blocked": report.get("blocked").cloned().unwrap_or(json!(0)),
            "deferred": report.get("deferred").cloned().unwrap_or(Value::Bool(false)),
            "outage": outage_value(report.get("outage")),
        });
    }
    json!({
        "scope": scope,
        "rebuilt": false,
        "model_current": false,
        "stored": 0,
        "blocked": 0,
        "deferred": true,
        "outage": outage_value(result.get("error")),
    })
}

/// One journal entry in the 0.1 key set.
pub(crate) fn journal_entry(entry: &Value) -> Value {
    let mut precondition = Map::new();
    if let Some(status) = entry
        .get("expected_status")
        .filter(|value| !value.is_null())
    {
        precondition.insert("status".to_owned(), status.clone());
    }
    if let Some(assignee) = entry
        .get("expected_assignee")
        .filter(|value| !value.is_null())
    {
        precondition.insert("assignee".to_owned(), assignee.clone());
    }
    json!({
        "seq": entry.get("seq").cloned().unwrap_or(Value::Null),
        "idem_key": entry.get("idempotency_key").cloned().unwrap_or(Value::Null),
        "phase": entry.get("scope").cloned().unwrap_or(Value::Null),
        "bead": entry.get("bead").cloned().unwrap_or(Value::Null),
        "op": entry.get("op").cloned().unwrap_or(Value::Null),
        "args": entry.get("args").cloned().unwrap_or(json!({})),
        "precondition": precondition,
        "actor": entry.get("actor").cloned().unwrap_or(Value::Null),
        "state": entry.get("state").cloned().unwrap_or(Value::Null),
        "attempts": entry.get("attempts").cloned().unwrap_or(json!(0)),
        "last_error": last_error(entry),
        "announced_at": entry.get("announced_at").cloned().unwrap_or(Value::Null),
        "created_at": entry.get("created_at").cloned().unwrap_or(Value::Null),
        "applied_at": entry.get("applied_at").cloned().unwrap_or(Value::Null),
    })
}

/// `cache journal get`.
pub(crate) fn journal_get(data: &Value) -> Value {
    journal_entry(data.get("entry").unwrap_or(&Value::Null))
}

/// `cache journal list` as a list of 0.1 entries.
pub(crate) fn journal_list(data: &Value) -> Value {
    data.get("entries")
        .and_then(Value::as_array)
        .map(|entries| Value::Array(entries.iter().map(journal_entry).collect()))
        .unwrap_or(json!([]))
}

/// `cache status` as `{meta, journal, phases, escalated, outage, stale}`.
pub(crate) fn status(data: &Value) -> Value {
    json!({
        "meta": status_meta(data),
        "journal": journal_counts(data.get("journal").unwrap_or(&Value::Null)),
        "phases": phases(data.get("scopes").unwrap_or(&Value::Null)),
        "escalated": data.get("escalated").cloned().unwrap_or(json!([])),
        "outage": outage_value(data.get("outage")),
        "stale": data.get("stale").cloned().unwrap_or(json!([])),
    })
}

/// The 0.1 `meta` object. `sc_cron_schedule_version` is the version this daemon
/// serves: it refuses to open a file that records another.
fn status_meta(data: &Value) -> Value {
    let mut meta = Map::new();
    meta.insert(
        "bd_schema_sha256".to_owned(),
        data.pointer("/backend/bd_schema_sha256")
            .cloned()
            .unwrap_or(Value::Null),
    );
    meta.insert(
        "bd_schema_version".to_owned(),
        data.pointer("/backend/bd_schema_version")
            .cloned()
            .unwrap_or(Value::Null),
    );
    meta.insert(
        "bd_version".to_owned(),
        data.pointer("/backend/bd_version")
            .cloned()
            .unwrap_or(Value::Null),
    );
    meta.insert(
        "dolt_database".to_owned(),
        data.pointer("/project/database")
            .cloned()
            .unwrap_or(Value::Null),
    );
    if let Some(outage) = data.get("outage").filter(|value| !value.is_null()) {
        if let Some(error) = outage.get("last_error") {
            let text = match error {
                Value::Object(map) => op_text(map),
                Value::String(text) => text.clone(),
                _ => String::new(),
            };
            if !text.is_empty() {
                meta.insert("outage_error".to_owned(), Value::String(text));
            }
        }
        if let Some(since) = outage.get("since") {
            meta.insert("outage_since".to_owned(), since.clone());
        }
    }
    meta.insert(
        "project_id".to_owned(),
        data.pointer("/project/project_id")
            .cloned()
            .unwrap_or(Value::Null),
    );
    meta.insert(
        "sc_cron_schedule_version".to_owned(),
        Value::String("2".to_owned()),
    );
    Value::Object(meta)
}

/// `cache health`'s `open_work`.
pub(crate) fn open_work(data: &Value) -> Value {
    data.get("open_work").cloned().unwrap_or(json!({
        "pending": 0,
        "escalated_unannounced": 0,
    }))
}

fn without_x_cache(data: &Value) -> Value {
    let mut bead = data.clone();
    if let Value::Object(map) = &mut bead {
        map.remove("x_cache");
    }
    bead
}

fn row_of(bead: &Value, facts: Option<&Value>) -> Value {
    let stale = facts
        .and_then(|facts| facts.get("stale"))
        .cloned()
        .unwrap_or(Value::Bool(false));
    let blocked = facts
        .and_then(|facts| facts.get("blocked_by"))
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    json!({ "bead": bead, "stale": stale, "blocked": blocked })
}

fn last_error(entry: &Value) -> Value {
    let text = match entry.get("last_error") {
        Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
        Some(Value::Object(map)) => {
            let text = op_text(map);
            (!text.is_empty()).then_some(text)
        }
        _ => None,
    };
    let note = entry
        .get("note")
        .and_then(Value::as_str)
        .filter(|note| !note.is_empty());
    match (text, note) {
        (Some(text), Some(note)) => Value::String(format!("{text} | {note}")),
        (Some(text), None) => Value::String(text),
        (None, Some(note)) => Value::String(note.to_owned()),
        (None, None) => Value::Null,
    }
}

/// `CODE: message` for a contract error object. A string is already that text.
fn op_text(map: &Map<String, Value>) -> String {
    match (
        map.get("code").and_then(Value::as_str),
        map.get("message").and_then(Value::as_str),
    ) {
        (Some(code), Some(message)) if !message.is_empty() => format!("{code}: {message}"),
        (Some(code), _) => code.to_owned(),
        (_, Some(message)) => message.to_owned(),
        _ => String::new(),
    }
}

/// A 0.1 outage: `last_error` is the stored `CODE: message` text.
fn outage_value(value: Option<&Value>) -> Value {
    let Some(value) = value.filter(|item| !item.is_null()) else {
        return Value::Null;
    };
    let mut outage = value.clone();
    if let Some(object) = outage.as_object_mut()
        && let Some(Value::Object(error)) = object.get("last_error").cloned()
    {
        object.insert("last_error".to_owned(), Value::String(op_text(&error)));
    }
    outage
}

fn journal_counts(journal: &Value) -> Value {
    let mut counts = Map::new();
    let Some(by_scope) = journal.get("by_scope").and_then(Value::as_object) else {
        return Value::Object(counts);
    };
    for (scope, states) in by_scope {
        let Some(states) = states.as_object() else {
            continue;
        };
        for state in ["pending", "applied", "escalated", "resolved"] {
            let count = states.get(state).and_then(Value::as_u64).unwrap_or(0);
            if count > 0 {
                counts.insert(format!("{scope}:{state}"), json!(count));
            }
        }
    }
    Value::Object(counts)
}

fn phases(scopes: &Value) -> Value {
    scopes
        .as_array()
        .map(|scopes| {
            Value::Array(
                scopes
                    .iter()
                    .map(|scope| {
                        json!({
                            "phase": scope.get("scope").cloned().unwrap_or(Value::Null),
                            "beads": scope.get("beads").cloned().unwrap_or(json!(0)),
                            "last_error": match scope.get("last_error") {
                                Some(Value::Object(error)) => Value::String(op_text(error)),
                                Some(other) => other.clone(),
                                None => Value::Null,
                            },
                            "last_ok_at": scope.get("last_ok_at").cloned().unwrap_or(Value::Null),
                            "last_started_at": scope.get("last_started_at").cloned().unwrap_or(Value::Null),
                        })
                    })
                    .collect(),
            )
        })
        .unwrap_or(json!([]))
}
