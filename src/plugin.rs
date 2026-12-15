//! WASM guest glue: the `entry.execute` export SolidCraft calls. All the
//! real work is in `src/entry.rs` against the `Host` trait; this file only
//! forwards host commands and maps errors, so it stays thin — the rest
//! builds and tests natively.

use crate::entry::{self, Fail, Host};

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::{commands, control};
use exports::craft::plugin::entry::Guest;
use serde_json::Value;

/// Forwards to `craft:plugin/commands` and `control`. The error of a
/// refused host call is kept so `Fail::Host` can hand it back to
/// SolidCraft unchanged.
struct WasmHost {
    error: Option<PluginError>,
}

impl Host for WasmHost {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail> {
        if control::cancelled() {
            self.error = Some(PluginError::Cancelled);
            return Err(Fail::Host);
        }
        match commands::run(command, &args.to_string()) {
            Ok(reply) => Ok(serde_json::from_str(&reply).unwrap_or(Value::Null)),
            Err(e) => {
                self.error = Some(e);
                Err(Fail::Host)
            }
        }
    }

    fn progress(&mut self, fraction: f32, label: &str) {
        control::progress(fraction, label);
    }
}

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| {
            PluginError::InvalidInput(FieldFailure {
                field: "params".into(),
                reason: e.to_string(),
            })
        })?;
        let mut host = WasmHost { error: None };
        entry::execute(&mut host, &entry, &params).map_err(|fail| match fail {
            Fail::Invalid { field, reason } => PluginError::InvalidInput(FieldFailure {
                field: field.into(),
                reason,
            }),
            Fail::Host => host.error.unwrap_or(PluginError::Cancelled),
        })
    }
}

export!(Plugin);
