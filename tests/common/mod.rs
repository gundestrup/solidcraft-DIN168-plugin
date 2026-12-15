//! A stand-in for SolidCraft's host side: it records every command a run
//! sends and answers the few the plugin reads — `storage.get`, `storage.set`
//! and `inspect.measure`; geometry commands pretend success. A command the
//! manifest does not whitelist panics: the installer would refuse the whole
//! package for it, so a plan must never emit one.

#![allow(dead_code)] // Each test file uses only a part of it.

/// Keep in step with `runtime.commands` in plugin.json.
const WHITELIST: &[&str] = &[
    "parameters.add",
    "sketch.create3d",
    "sketch.equation_curve",
    "construct.plane.along_path",
    "sketch.create",
    "sketch.arc.three_point",
    "sketch.line",
    "sketch.finish",
    "solid.cylinder",
    "solid.hole",
    "solid.sweep",
    "inspect.measure",
    "storage.get",
    "storage.set",
];

use din168::entry::{execute, Fail, Host};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Design {
    pub calls: Vec<(String, Value)>,
    /// `storage.get`'s reply; `storage.set` replaces its `document`.
    pub stored: Value,
    pub reports: usize,
}

impl Design {
    pub fn new() -> Design {
        Design {
            stored: json!({"document": null, "format": null, "read_only": false}),
            ..Default::default()
        }
    }

    /// Runs an entry as the real `entry.execute` export would.
    pub fn run(&mut self, entry: &str, params: Value) -> Result<Value, Fail> {
        self.calls.clear();
        execute(self, entry, &params).map(|text| serde_json::from_str(&text).unwrap())
    }

    /// The params of every call of `command`, in order.
    pub fn args(&self, command: &str) -> Vec<&Value> {
        self.calls
            .iter()
            .filter(|c| c.0 == command)
            .map(|c| &c.1)
            .collect()
    }

    /// The `name` of every `parameters.add` the run emitted.
    pub fn param_names(&self) -> Vec<&str> {
        self.args("parameters.add")
            .iter()
            .filter_map(|p| p["name"].as_str())
            .collect()
    }

    /// The stored `instances` array after the last `storage.set`.
    pub fn instances(&self) -> Vec<Value> {
        self.stored["document"]["instances"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }
}

impl Host for Design {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail> {
        assert!(
            WHITELIST.contains(&command),
            "plan emitted {command}, which plugin.json does not whitelist"
        );
        self.calls.push((command.to_owned(), args.clone()));
        Ok(match command {
            "storage.get" => self.stored.clone(),
            "storage.set" => {
                self.stored = json!({
                    "document": args["document"].clone(),
                    "format": 1,
                    "read_only": false,
                });
                json!({})
            }
            "inspect.measure" => {
                json!({"body_count": 1, "total": {"volume_mm3": 1.0}, "bodies": []})
            }
            _ => json!({}),
        })
    }

    fn progress(&mut self, _: f32, _: &str) {
        self.reports += 1;
    }
}
