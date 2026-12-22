//! Checks generated request fields against the vendored bd schema.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "fixture failures should fail the test immediately"
)]
use sc_beads::v0::{self, Patch};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

fn visit(value: &Value, schemas: &serde_json::Map<String, Value>, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(name) = map
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|s| s.strip_prefix("#/components/schemas/"))
            {
                if found.insert(name.to_owned()) {
                    visit(&schemas[name], schemas, found);
                }
            }
            for child in map.values() {
                visit(child, schemas, found);
            }
        }
        Value::Array(values) => {
            for child in values {
                visit(child, schemas, found);
            }
        }
        _ => {}
    }
}

// Fail closed if the spec adds an inline object whose sensitive properties
// cannot be matched to one of the named generated structs below.
fn reject_untracked_inline_fields(value: &Value, context: &str) {
    match value {
        Value::Object(map) => {
            if map.contains_key("$ref") {
                return;
            }
            if let Some(properties) = map.get("properties").and_then(Value::as_object) {
                let required = map.get("required").and_then(Value::as_array);
                for (name, property) in properties {
                    let optional = !required
                        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(name)));
                    let sensitive = property.get("nullable") == Some(&Value::Bool(true))
                        || property.get("type").and_then(Value::as_str) == Some("array");
                    assert!(
                        !(optional && sensitive),
                        "inline request property {context}.{name} needs a generated presence check"
                    );
                }
            }
            for child in map.values() {
                reject_untracked_inline_fields(child, context);
            }
        }
        Value::Array(values) => {
            for child in values {
                reject_untracked_inline_fields(child, context);
            }
        }
        _ => {}
    }
}

#[test]
fn request_nullable_and_optional_arrays_preserve_presence() {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(include_str!("../openapi/openapi.v0.yaml")).unwrap();
    let doc = serde_json::to_value(yaml).unwrap();
    let schemas = doc["components"]["schemas"].as_object().unwrap();
    let mut request_schemas = BTreeSet::new();
    for path in doc["paths"]
        .as_object()
        .unwrap()
        .values()
        .filter_map(Value::as_object)
    {
        for operation in path.values().filter_map(Value::as_object) {
            if let Some(body) = operation.get("requestBody") {
                if let Some(content) = body.get("content").and_then(Value::as_object) {
                    for media in content.values() {
                        if let Some(schema) = media.get("schema") {
                            assert!(
                                schema.get("$ref").is_some(),
                                "inline request body needs presence analysis"
                            );
                        }
                    }
                }
                visit(body, schemas, &mut request_schemas);
            }
        }
    }
    let syntax = syn::parse_file(include_str!("../src/v0/generated.rs")).unwrap();
    let types: BTreeMap<_, _> = syntax
        .items
        .iter()
        .filter_map(|item| {
            if let syn::Item::Struct(item) = item {
                Some((item.ident.to_string(), item))
            } else {
                None
            }
        })
        .collect();
    let mut checked = 0;
    for name in &request_schemas {
        let schema = &schemas[name];
        let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
            continue;
        };
        let required = schema.get("required").and_then(Value::as_array);
        for (name_of_field, property) in properties {
            reject_untracked_inline_fields(property, name);
            if required.is_some_and(|r| r.iter().any(|v| v.as_str() == Some(name_of_field))) {
                continue;
            }
            if property.get("nullable") != Some(&Value::Bool(true))
                && property.get("type").and_then(Value::as_str) != Some("array")
            {
                continue;
            }
            let item = types
                .get(name)
                .unwrap_or_else(|| panic!("missing request schema {name}"));
            let field = item
                .fields
                .iter()
                .find(|f| {
                    f.ident
                        .as_ref()
                        .is_some_and(|id| id == name_of_field.as_str())
                })
                .unwrap_or_else(|| panic!("missing {name}.{name_of_field}"));
            let syn::Type::Path(path) = &field.ty else {
                panic!("{name}.{name_of_field} is not Patch<T>")
            };
            assert_eq!(
                path.path.segments.last().unwrap().ident,
                "Patch",
                "{name}.{name_of_field} loses omission"
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 30,
        "unexpectedly few request members checked: {checked}"
    );
}

#[test]
fn update_patch_round_trips_absent_null_and_empty_arrays() {
    let absent: v0::IssuePatchBody = serde_json::from_value(json!({})).unwrap();
    assert!(matches!(absent.due_at, Patch::Absent));
    assert!(matches!(absent.labels, Patch::Absent));
    let value = serde_json::to_value(absent).unwrap();
    assert!(value.get("due_at").is_none());
    assert!(value.get("labels").is_none());

    let cleared: v0::IssuePatchBody =
        serde_json::from_value(json!({"due_at": null, "labels": [], "waiters": []})).unwrap();
    assert!(matches!(cleared.due_at, Patch::Clear));
    assert!(matches!(&cleared.labels, Patch::Set(labels) if labels.is_empty()));
    let value = serde_json::to_value(cleared).unwrap();
    assert_eq!(value["due_at"], Value::Null);
    assert_eq!(value["labels"], json!([]));
    assert_eq!(value["waiters"], json!([]));

    let set: v0::IssuePatchBody =
        serde_json::from_value(json!({"due_at": "2026-01-01T00:00:00Z", "labels": ["team"]}))
            .unwrap();
    let value = serde_json::to_value(set).unwrap();
    assert_eq!(value["due_at"], "2026-01-01T00:00:00Z");
    assert_eq!(value["labels"], json!(["team"]));
    let batch: v0::ApplyLabelPatch = serde_json::from_value(json!({"replace": []})).unwrap();
    assert_eq!(serde_json::to_value(batch).unwrap()["replace"], json!([]));
}

#[test]
fn generated_v0_types_are_current() {
    let yaml = include_str!("../openapi/openapi.v0.yaml");
    let expected = v0_codegen::generate(yaml).expect("OpenAPI generates");
    assert_eq!(include_str!("../src/v0/generated.rs"), expected);
}
