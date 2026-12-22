use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

// Translate OpenAPI 3.0 nullable and component references to JSON Schema.
fn normalize(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for value in map.values_mut() {
                normalize(value);
            }
            if let Some(Value::String(reference)) = map.get_mut("$ref") {
                if let Some(name) = reference.strip_prefix("#/components/schemas/") {
                    *reference = format!("#/definitions/{name}");
                }
            }
            // Keep wire timestamps as strings, avoiding an extra interpretation.
            if map.get("format").and_then(Value::as_str) == Some("date-time") {
                map.remove("format");
            }
            if map.remove("nullable") == Some(Value::Bool(true)) {
                let original = std::mem::take(map);
                *map = Map::from_iter([(
                    "anyOf".into(),
                    Value::Array(vec![
                        Value::Object(original),
                        serde_json::json!({"type":"null"}),
                    ]),
                )]);
            }
        }
        Value::Array(values) => {
            for value in values {
                normalize(value);
            }
        }
        _ => {}
    }
}

fn visit_refs(value: &Value, schemas: &Map<String, Value>, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(name) = map
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.strip_prefix("#/components/schemas/"))
            {
                if found.insert(name.to_owned()) {
                    if let Some(schema) = schemas.get(name) {
                        visit_refs(schema, schemas, found);
                    }
                }
            }
            for value in map.values() {
                visit_refs(value, schemas, found);
            }
        }
        Value::Array(values) => {
            for value in values {
                visit_refs(value, schemas, found);
            }
        }
        _ => {}
    }
}

// Preserve presence for every optional nullable or array property reachable
// from a request body, including arrays that a future schema may use as clears.
fn request_patch_fields(
    doc: &Value,
) -> Result<BTreeMap<String, BTreeMap<String, bool>>, Box<dyn std::error::Error>> {
    let schemas = doc["components"]["schemas"]
        .as_object()
        .ok_or("missing schemas")?;
    let paths = doc["paths"].as_object().ok_or("missing paths")?;
    let mut found = BTreeSet::new();
    for path in paths.values().filter_map(Value::as_object) {
        for operation in path.values().filter_map(Value::as_object) {
            if let Some(body) = operation.get("requestBody") {
                visit_refs(body, schemas, &mut found);
            }
        }
    }
    let mut result = BTreeMap::new();
    for name in found {
        let schema = &schemas[&name];
        let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
            continue;
        };
        let required = schema.get("required").and_then(Value::as_array);
        for (field, property) in properties {
            if required.is_some_and(|r| r.iter().any(|v| v.as_str() == Some(field))) {
                continue;
            }
            let nullable = property.get("nullable") == Some(&Value::Bool(true));
            let array = property.get("type").and_then(Value::as_str) == Some("array");
            if nullable || array {
                result
                    .entry(name.clone())
                    .or_insert_with(BTreeMap::new)
                    .insert(field.clone(), nullable);
            }
        }
    }
    Ok(result)
}

fn patch_presence(
    syntax: &mut syn::File,
    fields: &BTreeMap<String, BTreeMap<String, bool>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut patched = BTreeSet::new();
    for item in &mut syntax.items {
        let syn::Item::Struct(item) = item else {
            continue;
        };
        let name = item.ident.to_string();
        let Some(wanted) = fields.get(&name) else {
            continue;
        };
        for field in &mut item.fields {
            let Some(ident) = &field.ident else { continue };
            let field_name = ident.to_string();
            let Some(nullable) = wanted.get(&field_name) else {
                continue;
            };
            let original = field.ty.clone();
            let inner = if *nullable {
                let syn::Type::Path(path) = &original else {
                    return Err(format!("{name}.{field_name}: expected Option").into());
                };
                let segment = path.path.segments.last().ok_or("missing type")?;
                if segment.ident != "Option" {
                    return Err(format!("{name}.{field_name}: expected Option").into());
                }
                let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
                    return Err("missing Option argument".into());
                };
                let Some(syn::GenericArgument::Type(inner)) = args.args.first() else {
                    return Err("missing inner type".into());
                };
                inner.clone()
            } else {
                original
            };
            // Label replacement is a wire vector of strings. Other generated
            // constrained element types remain intact.
            let inner: syn::Type = if (name == "IssuePatchBody" && field_name == "labels")
                || (name == "ApplyLabelPatch" && field_name == "replace")
            {
                syn::parse_quote!(::std::vec::Vec<::std::string::String>)
            } else {
                inner
            };
            field.ty = syn::parse_quote!(crate::v0::Patch<#inner>);
            field.attrs.retain(|attr| !attr.path().is_ident("serde"));
            field.attrs.push(syn::parse_quote!(#[serde(default, skip_serializing_if = "crate::v0::Patch::is_absent")]));
            patched.insert((name.clone(), field_name));
        }
    }
    for (name, values) in fields {
        for field in values.keys() {
            if !patched.contains(&(name.clone(), field.clone())) {
                return Err(format!("missing generated field {name}.{field}").into());
            }
        }
    }
    Ok(())
}

/// Generates Rust types from the bd OpenAPI YAML document.
pub fn generate(yaml: &str) -> Result<String, Box<dyn std::error::Error>> {
    let doc: serde_yaml::Value = serde_yaml::from_str(yaml)?;
    let doc = serde_json::to_value(doc)?;
    let patch_fields = request_patch_fields(&doc)?;
    let mut schemas = doc["components"]["schemas"].clone();
    normalize(&mut schemas);
    let definitions: BTreeMap<String, schemars::schema::Schema> = serde_json::from_value(schemas)?;
    let settings = typify_impl::TypeSpaceSettings::default();
    let mut types = typify_impl::TypeSpace::new(&settings);
    types.add_ref_types(definitions)?;
    let tokens = types.to_stream()?;
    let mut syntax = syn::parse2(tokens)?;
    patch_presence(&mut syntax, &patch_fields)?;
    Ok(format!(
        "// Generated by tools/v0-codegen from bd v1.4.2 openapi.v0.yaml. Do not edit.\n{}",
        prettyplease::unparse(&syntax)
    ))
}
