//! Dumps a build entry's command plan as a `solidcraft-cli run` script.
//!
//! `dump-plan [ring|lid] [inner_id] [outer_id] [extra JSON overrides]`
//! The last argument merges into the selection fields:
//! `{"height": 24, "skirt_height": 21, "inner_clearance": 0}`.
//! `instance: N` emits the Nth build's namespaced names (`_2`, `_3`, …).

use din168::plan::{self, Selection, Topology};
use serde_json::{json, Value};

fn main() {
    let mut args = std::env::args().skip(1);
    let topology = match args.next().as_deref() {
        None | Some("ring") => Topology::Ring,
        Some("lid") => Topology::Lid,
        Some(other) => {
            eprintln!("topology must be ring or lid, not {other}");
            std::process::exit(2);
        }
    };
    let mut sel = Selection::defaults(topology);
    if let Some(v) = args.next() {
        sel.inner_id = v;
    }
    if let Some(v) = args.next() {
        sel.outer_id = v;
    }
    let mut instance = 0;
    if let Some(v) = args.next() {
        let o: Value = serde_json::from_str(&v).expect("overrides must be JSON");
        if let Some(n) = o["instance"].as_u64() {
            instance = n as u32;
        }
        if let Some(n) = o["height"].as_f64() {
            sel.height = n;
        }
        if let Some(n) = o["skirt_height"].as_f64() {
            sel.skirt_height = n;
        }
        if let Some(n) = o["plate_thickness"].as_f64() {
            sel.plate_thickness = n;
        }
        if let Some(with_neck) = o["with_neck"].as_bool() {
            sel.with_neck = with_neck;
        }
        if let Some(n) = o["opening_diameter"].as_f64() {
            sel.opening_diameter = n;
        }
        if let Some(n) = o["riser_height"].as_f64() {
            sel.riser_height = n;
        }
        if let Some(n) = o["cap_wall"].as_f64() {
            sel.cap_wall = n;
        }
        if let Some(n) = o["riser_wall"].as_f64() {
            sel.riser_wall = n;
        }
        if let Some(n) = o["inner_clearance"].as_f64() {
            sel.inner_clearance = n;
        }
        if let Some(n) = o["outer_clearance"].as_f64() {
            sel.outer_clearance = n;
        }
        if let Some(n) = o["inner_starts"].as_u64() {
            sel.inner_starts = n as u32;
        }
        if let Some(n) = o["outer_starts"].as_u64() {
            sel.outer_starts = n as u32;
        }
    }
    match plan::plan(&sel, topology, instance, &[]) {
        Ok(mut plan) => {
            eprintln!("{}", plan.meta);
            // storage.* only run inside a plugin call, not `solidcraft-cli run`.
            plan.commands
                .retain(|c| c["command"].as_str() != Some("storage.set"));
            println!("{}", json!({"commands": plan.commands}));
        }
        Err(problems) => {
            eprintln!("refused: {}", problems.join("; "));
            std::process::exit(1);
        }
    }
}
