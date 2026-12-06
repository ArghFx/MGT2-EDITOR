// SPDX-License-Identifier: GPL-3.0-or-later
//! Preset files (.mgtpreset): only game-mode variables, never company, people or progress.

use anyhow::{anyhow, Context, Result};
use serde_json::{json, Map, Value};

use crate::{data, save::Save};

pub const EXT: &str = "mgtpreset";
const FORMAT: &str = "mgt-editor-preset";

struct IntField {
    name: &'static str,
    key: &'static str,
    idx: usize,
    min: i64,
    max: i64,
}

const INT_FIELDS: [IntField; 6] = [
    IntField { name: "difficulty", key: "globals_int", idx: 13, min: 0, max: 5 },
    IntField { name: "competition", key: "globals_int", idx: 93, min: 0, max: 2 },
    IntField { name: "competitors", key: "globals_int", idx: 14, min: 1, max: 99_999 },
    IntField { name: "dev_time", key: "globals_int", idx: 76, min: 0, max: 2 },
    IntField { name: "review_level", key: "globals_int", idx: 95, min: 1, max: 4 },
    IntField { name: "popularity_level", key: "globals_int", idx: 96, min: 1, max: 4 },
];

pub fn export(save: &Save, name: &str) -> Value {
    let mut vals = Map::new();
    for f in INT_FIELDS.iter() {
        if let Some(v) = save.int(f.key, f.idx) {
            vals.insert(f.name.to_string(), json!(v));
        }
    }
    if let Some(v) = save.float("globals_float", 6) {
        vals.insert("game_speed".to_string(), json!(v));
    }
    for (field, _desc, slot) in data::MODIFIERS.iter() {
        vals.insert(field.to_string(), json!(save.flag("globals_bool", *slot)));
    }
    json!({
        "format": FORMAT,
        "version": 1,
        "name": name,
        "note": "Settings only. To share an exact game, share the .sav file itself.",
        "values": Value::Object(vals)
    })
}

/// Applies a preset to the open save. Returns (applied count, ignored field names).
pub fn apply(save: &mut Save, v: &Value) -> Result<(usize, Vec<String>)> {
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(anyhow!("this is not a preset file"));
    }
    let vals = v
        .get("values")
        .and_then(Value::as_object)
        .context("preset has no values")?;
    let mut applied = 0;
    let mut skipped = Vec::new();
    for (k, val) in vals {
        if let Some(f) = INT_FIELDS.iter().find(|f| f.name == k.as_str()) {
            match val.as_i64() {
                Some(x) if x >= f.min && x <= f.max => {
                    save.set_int(f.key, f.idx, x)?;
                    applied += 1;
                }
                _ => skipped.push(k.clone()),
            }
        } else if k == "game_speed" {
            match val.as_f64() {
                Some(x) if (0.001..=1.0).contains(&x) => {
                    save.set_float("globals_float", 6, x)?;
                    applied += 1;
                }
                _ => skipped.push(k.clone()),
            }
        } else if let Some(m) = data::MODIFIERS.iter().find(|m| m.0 == k.as_str()) {
            match val.as_bool() {
                Some(b) => {
                    save.set_flag("globals_bool", m.2, b)?;
                    applied += 1;
                }
                None => skipped.push(k.clone()),
            }
        } else {
            skipped.push(k.clone());
        }
    }
    Ok((applied, skipped))
}
