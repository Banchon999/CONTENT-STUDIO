use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};

const BUNDLE: &str = include_str!("../../../packages/contracts/dist/bundle.schema.json");

/// JSON Schema validation against the generated contract bundle.
pub struct Contracts {
    bundle: Value,
    cache: Mutex<HashMap<String, std::sync::Arc<jsonschema::Validator>>>,
}

impl Contracts {
    pub fn global() -> &'static Contracts {
        static C: OnceLock<Contracts> = OnceLock::new();
        C.get_or_init(|| Contracts { bundle: serde_json::from_str(BUNDLE).expect("bundle json"), cache: Mutex::default() })
    }

    /// Resolve `contracts://…` ids (from `x-schema-ids`) or a plain definition name.
    pub fn def_name(&self, schema_ref: &str) -> Option<String> {
        if let Some(name) = self.bundle["x-schema-ids"].get(schema_ref).and_then(Value::as_str) {
            return Some(name.to_string());
        }
        self.bundle["$defs"].get(schema_ref).map(|_| schema_ref.to_string())
    }

    /// A self-contained JSON Schema for `schema_ref`: its definition plus only the defs it references.
    pub fn schema_json(&self, schema_ref: &str) -> Option<Value> {
        let root = self.def_name(schema_ref)?;
        let all = &self.bundle["$defs"];
        let mut needed = vec![root.clone()];
        let mut defs = serde_json::Map::new();
        while let Some(name) = needed.pop() {
            if defs.contains_key(&name) {
                continue;
            }
            let def = all.get(&name)?.clone();
            collect_refs(&def, &mut needed);
            defs.insert(name, def);
        }
        Some(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$ref": format!("#/$defs/{root}"),
            "$defs": defs,
        }))
    }

    /// Ok(()) or the list of validation messages.
    pub fn validate(&self, schema_ref: &str, instance: &Value) -> Result<(), Vec<String>> {
        let name = self.def_name(schema_ref).ok_or_else(|| vec![format!("unknown schema {schema_ref}")])?;
        let validator = {
            let mut cache = self.cache.lock().unwrap();
            cache
                .entry(name.clone())
                .or_insert_with(|| {
                    let schema = json!({
                        "$schema": "https://json-schema.org/draft/2020-12/schema",
                        "$defs": self.bundle["$defs"],
                        "$ref": format!("#/$defs/{name}"),
                    });
                    std::sync::Arc::new(jsonschema::validator_for(&schema).expect("bundle schemas compile"))
                })
                .clone()
        };
        let errors: Vec<String> =
            validator.iter_errors(instance).map(|e| format!("{} at {}", e, e.instance_path)).collect();
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}

fn collect_refs(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k == "$ref" {
                    if let Some(name) = x.as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
                        out.push(name.to_string());
                    }
                } else {
                    collect_refs(x, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_refs(x, out)),
        _ => {}
    }
}
