//! The entries, host-side: everything `entry.execute` does, against a
//! `Host` trait instead of the wasm host functions, so the whole flow —
//! parameter parsing, the instance count in plugin storage, the command
//! loop — builds and tests natively. Only `src/plugin.rs` knows about
//! WebAssembly.

use crate::catalogue;
use crate::plan::{self, Selection, Topology};
use serde_json::{json, Value};

/// How a run can fail. `Host` means a SolidCraft command refused: the wasm
/// glue kept the original error and hands it back unchanged. `Invalid` is a
/// bad parameter and becomes an `invalid-input` error naming the field.
#[derive(Debug)]
pub enum Fail {
    Host,
    Invalid { field: &'static str, reason: String },
}

/// The piece of SolidCraft the plugin needs. `src/plugin.rs` implements it
/// over the `craft:plugin/commands` import; tests record and answer calls.
pub trait Host {
    /// Runs one host command; `args` is its `params` object.
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail>;
    /// Progress reported while a build runs.
    fn progress(&mut self, fraction: f32, label: &str);
}

fn invalid<T>(field: &'static str, reason: impl ToString) -> Result<T, Fail> {
    Err(Fail::Invalid {
        field,
        reason: reason.to_string(),
    })
}

/// `entry.execute`'s whole body: parses the params, runs the entry through
/// `host`, returns the reply JSON. Called by `src/plugin.rs` on wasm32 and
/// by tests on the host.
pub fn execute(host: &mut impl Host, entry: &str, params: &Value) -> Result<String, Fail> {
    match entry {
        "catalogue" => Ok(catalogue_reply()),
        "validate" => {
            let topology = topology(params)?;
            let sel = selection(params, topology)?;
            Ok(plan::validate(&sel, topology).to_string())
        }
        "build-ring" => build(host, params, Topology::Ring),
        "build-lid" => build(host, params, Topology::Lid),
        other => invalid("entry", format!("no entry `{other}`")),
    }
}

fn build(host: &mut impl Host, params: &Value, topology: Topology) -> Result<String, Fail> {
    let sel = selection(params, topology)?;
    let prior = stored_instances(host);
    let plan = plan::plan(&sel, topology, prior.len() as u32, &prior).map_err(|problems| {
        Fail::Invalid {
            field: "selection",
            reason: problems.join("; "),
        }
    })?;
    let total = plan.commands.len();
    let mut measure = Value::Null;
    for (step, cmd) in plan.commands.iter().enumerate() {
        if step % 8 == 0 {
            host.progress(step as f32 / total as f32, "building DIN 168 part");
        }
        let command = cmd["command"].as_str().unwrap_or_default();
        let reply = host.run(command, &cmd["params"])?;
        if command == "inspect.measure" {
            measure = reply;
        }
    }
    let mut result = plan.meta;
    result["measure"] = measure;
    Ok(result.to_string())
}

/// Instances this plugin already built in the open design, from its
/// stored document. A missing or unreadable document means none: the
/// run just gets the clean names, as before.
fn stored_instances(host: &mut impl Host) -> Vec<Value> {
    let doc = match host.run("storage.get", &json!({})) {
        Ok(doc) => doc,
        Err(_) => return Vec::new(),
    };
    if let Some(instances) = doc["document"]["instances"].as_array() {
        return instances.clone();
    }
    // Designs built before `instances` existed stored a lone `selection`.
    if doc["document"]["selection"].is_object() {
        return vec![json!({"selection": doc["document"]["selection"]})];
    }
    Vec::new()
}

fn catalogue_reply() -> String {
    let entries: Vec<Value> = catalogue::sizes()
        .iter()
        .map(|s| {
            let side = |t: &catalogue::ThreadSide| {
                json!({
                    "outer": t.outer,
                    "core": t.core,
                    "depth": (catalogue::mid(&t.outer) - catalogue::mid(&t.core)) / 2.0,
                })
            };
            let width = catalogue::k_for_pitch(s.pitch) * s.pitch;
            json!({
                "id": s.id,
                "designation": s.designation,
                "nominal": s.nominal,
                "pitch": s.pitch,
                "starts": s.starts,
                "male": s.male.as_ref().map(&side),
                "internal": s.internal.as_ref().map(side),
                "profile": {
                    "width": width,
                    "r1": 0.366 * width,
                    "r2": catalogue::r2_for_pitch(s.pitch),
                },
                "comment": s.comment,
                "note": s.note,
            })
        })
        .collect();
    json!({
        "standard": "DIN 168-1",
        "units": "mm",
        "hand": "right",
        "sizes": entries.len(),
        "profile": catalogue::profile_rules(),
        "sources": catalogue::sources(),
        "entries": entries,
    })
    .to_string()
}

fn topology(params: &Value) -> Result<Topology, Fail> {
    match params["topology"].as_str().unwrap_or("ring") {
        "ring" => Ok(Topology::Ring),
        "lid" => Ok(Topology::Lid),
        other => invalid(
            "topology",
            format!("`{other}` is not a topology: ring or lid"),
        ),
    }
}

fn selection(params: &Value, topology: Topology) -> Result<Selection, Fail> {
    let mut sel = Selection::defaults(topology);
    sel.inner_id = id(params, "inner_id", &sel.inner_id)?;
    sel.outer_id = id(params, "outer_id", &sel.outer_id)?;
    sel.inner_starts = uint(params, "inner_starts", sel.inner_starts)?;
    sel.outer_starts = uint(params, "outer_starts", sel.outer_starts)?;
    sel.inner_clearance = number(params, "inner_clearance", sel.inner_clearance, 0.0)?;
    sel.outer_clearance = number(params, "outer_clearance", sel.outer_clearance, 0.0)?;
    sel.height = number(params, "height", sel.height, 0.0)?;
    sel.outer_turns = number(params, "outer_turns", sel.outer_turns, 0.0)?;
    sel.skirt_height = number(params, "skirt_height", sel.skirt_height, 1.0)?;
    sel.plate_thickness = number(params, "plate_thickness", sel.plate_thickness, 1.0)?;
    sel.with_neck = boolean(params, "with_neck", sel.with_neck)?;
    sel.opening_diameter = number(params, "opening_diameter", sel.opening_diameter, 0.0)?;
    if sel.opening_diameter > 0.0 && sel.opening_diameter < 1.0 {
        return invalid(
            "opening_diameter",
            "must be 0 (closed top) or at least 1 mm",
        );
    }
    sel.riser_height = number(params, "riser_height", sel.riser_height, 0.0)?;
    sel.riser_turns = number(params, "riser_turns", sel.riser_turns, 0.0)?;
    sel.cap_wall = number(params, "cap_wall", sel.cap_wall, plan::MIN_RADIAL_WALL)?;
    sel.riser_wall = number(params, "riser_wall", sel.riser_wall, 0.5)?;
    sel.name = params["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok(sel)
}

fn id(params: &Value, field: &'static str, default: &str) -> Result<String, Fail> {
    match params.get(field).and_then(Value::as_str) {
        None => Ok(default.to_string()),
        Some(v) if catalogue::find(v).is_some() => Ok(v.to_string()),
        Some(v) => invalid(
            field,
            format!("`{v}` is not a DIN 168 catalogue id; see din168.catalogue"),
        ),
    }
}

/// A finite number at or above `min`, or its default when absent.
fn number(params: &Value, field: &'static str, default: f64, min: f64) -> Result<f64, Fail> {
    match params.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => match value.as_f64() {
            Some(n) if n.is_finite() && n >= min => Ok(n),
            _ => invalid(field, format!("must be a number >= {min}")),
        },
    }
}

fn uint(params: &Value, field: &'static str, default: u32) -> Result<u32, Fail> {
    match params.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => match value.as_u64() {
            Some(n) if (1..=plan::MAX_THREAD_STARTS as u64).contains(&n) => Ok(n as u32),
            _ => invalid(
                field,
                format!(
                    "must be an integer between 1 and {}",
                    plan::MAX_THREAD_STARTS
                ),
            ),
        },
    }
}

fn boolean(params: &Value, field: &'static str, default: bool) -> Result<bool, Fail> {
    match params.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value.as_bool().ok_or_else(|| Fail::Invalid {
            field,
            reason: "must be a boolean".into(),
        }),
    }
}
