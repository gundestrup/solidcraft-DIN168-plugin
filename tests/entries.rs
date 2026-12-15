//! Runs the entries against the recording host in `common`: checks the
//! command stream each one sends — including the storage round-trip a
//! repeat build depends on — without SolidCraft. The real geometry is
//! checked by `plugin test` (the cases in `dist/din168/tests`).

mod common;

use common::Design;
use din168::entry::Fail;
use serde_json::{json, Value};

fn ring_params() -> Value {
    json!({"inner_id": "GL36", "outer_id": "GL45"})
}

#[test]
fn first_build_has_clean_names() {
    let mut design = Design::new();
    let reply = design.run("build-ring", ring_params()).unwrap();
    assert_eq!(reply["instance"], json!(1));
    assert!(design
        .param_names()
        .iter()
        .all(|n| !n.ends_with("_2") && !n.ends_with("_3")));
    assert_eq!(design.instances().len(), 1);
}

#[test]
fn second_build_in_one_design_is_namespaced() {
    let mut design = Design::new();
    design.run("build-ring", ring_params()).unwrap();
    let reply = design.run("build-ring", ring_params()).unwrap();

    // The reply and body tell the two parts apart.
    assert_eq!(reply["instance"], json!(2));
    assert!(reply["name"].as_str().unwrap().ends_with(" 2"));

    // Every emitted parameter name is tagged; none collides with the
    // first run's, so a live `inner_clearance` edit reaches only one part.
    let names = design.param_names();
    assert!(!names.is_empty());
    assert!(names.iter().all(|n| n.ends_with("_2")));

    // Both runs are remembered; the second one's tag is `_2`.
    let instances = design.instances();
    assert_eq!(instances.len(), 2);
    assert_eq!(instances[0]["tag"], json!(""));
    assert_eq!(instances[1]["tag"], json!("_2"));
}

#[test]
fn bead_end_expression_floors_to_half_turns() {
    // Even when someone edits the height parameter of a built part, the
    // bead can never again end mid-face at an arbitrary phase.
    let mut design = Design::new();
    design.run("build-ring", ring_params()).unwrap();
    for args in design.args("sketch.equation_curve") {
        let end = args["end"].as_str().unwrap();
        if end.contains("floor") {
            assert!(end.contains("* 2 + 0.0001) / 2"), "{end}");
        }
    }
    // At least the two bead helices (one per start count of one) use it.
    assert!(design
        .args("sketch.equation_curve")
        .iter()
        .any(|a| a["end"].as_str().unwrap().contains("floor")));
}

#[test]
fn auto_ring_height_is_glassware_proportioned() {
    // GL45 is at the small-size boundary: 1.5 turns of pitch 4 plus margins.
    let mut design = Design::new();
    let reply = design.run("build-ring", ring_params()).unwrap();
    assert_eq!(reply["dimensions"]["outer_bead_turns"], json!(1.5));
    assert_eq!(reply["dimensions"]["height"], json!(9.081));
    // Explicit turns override, and validate refuses the impossible.
    let reply = design
        .run(
            "validate",
            json!({"topology": "ring", "inner_id": "GL36", "outer_id": "GL45", "outer_turns": 3.0}),
        )
        .unwrap();
    assert_eq!(reply["dimensions"]["height"], json!(15.081));
    let fail = design
        .run(
            "validate",
            json!({"topology": "ring", "inner_id": "GL36", "outer_id": "GL45", "outer_turns": 0.5}),
        )
        .unwrap();
    assert_eq!(fail["ok"], json!(false));
}

#[test]
fn standalone_cap_omits_the_neck_and_uses_the_drawing_opening() {
    let mut design = Design::new();
    let reply = design
        .run(
            "build-lid",
            json!({
                "inner_id": "GL32",
                "inner_starts": 4,
                "inner_clearance": 0,
                "skirt_height": 21.8,
                "plate_thickness": 2.2,
                "cap_wall": 2.925,
                "with_neck": false,
                "opening_diameter": 12.75
            }),
        )
        .unwrap();

    assert_eq!(reply["outer"], Value::Null);
    assert_eq!(reply["dimensions"]["has_neck"], json!(false));
    assert_eq!(reply["dimensions"]["lid_height"], json!(24.0));
    assert_eq!(reply["dimensions"]["opening_diameter"], json!(12.75));
    assert_eq!(reply["dimensions"]["cap_outer_diameter"], json!(38.2));
    assert_eq!(reply["dimensions"]["inner_lead"], json!(16.0));
    assert!(!design
        .param_names()
        .iter()
        .any(|name| name.starts_with("outer_")));

    let plate = design
        .args("solid.cylinder")
        .into_iter()
        .find(|args| args["name"] == "gl32-cap-plate")
        .expect("the cap plate is joined after cutting the skirt");
    assert_eq!(plate["operation"], json!("join"));
    assert_eq!(plate["targets"].as_array().unwrap().len(), 1);

    let opening = design
        .args("solid.hole")
        .into_iter()
        .find(|args| args["name"] == "gl32-cap-opening")
        .expect("the cap has its specified central opening");
    assert_eq!(opening["diameter"], json!("2 * through_bore_r"));
    assert_eq!(opening["depth"], json!("plate_thickness + 1 mm"));
    assert_eq!(design.args("solid.sweep").len(), 4);
}

#[test]
fn a_design_saved_before_instances_counts_as_one() {
    let mut design = Design::new();
    design.stored["document"] =
        json!({"plugin": "din168", "format": 1, "selection": {"inner_id": "GL36"}});
    let reply = design.run("build-ring", ring_params()).unwrap();
    assert_eq!(reply["instance"], json!(2));
    assert!(design.param_names().iter().all(|n| n.ends_with("_2")));
    // The legacy record is kept and the new one appended.
    let instances = design.instances();
    assert_eq!(instances.len(), 2);
    assert!(instances[0]["selection"].is_object());
}

#[test]
fn missing_or_unreadable_storage_starts_at_one() {
    let mut design = Design::new();
    design.stored = json!("not a document at all");
    let reply = design.run("build-ring", ring_params()).unwrap();
    assert_eq!(reply["instance"], json!(1));
}

#[test]
fn mutating_commands_target_their_own_body() {
    // Two parts in one design sit at the same origin: a cut or join
    // without `targets` acts on the coincident body of the first part —
    // the boolean fuses them (or runs for an hour on the coincident
    // surfaces). Every mutating command must name its own body.
    let mut design = Design::new();
    design.run("build-ring", ring_params()).unwrap();
    let shell = design
        .args("solid.cylinder")
        .into_iter()
        .find(|a| a["operation"] == "new")
        .expect("shell cylinder");
    let body = shell["body_name"].clone();
    assert!(body
        .as_str()
        .unwrap()
        .starts_with("DIN168-GL36-in-GL45-out-H"));
    for command in ["solid.cylinder", "solid.hole", "solid.sweep"] {
        for args in design.args(command) {
            // The shell cylinder's `new` creates the body; holes are
            // always cuts. Everything else must name its own target.
            if args["operation"] == "new" {
                continue;
            }
            assert_eq!(
                args["targets"],
                json!([body.clone()]),
                "{command} without its own target"
            );
        }
    }
}

#[test]
fn a_refused_selection_runs_no_commands() {
    let mut design = Design::new();
    let fail = design
        .run(
            "build-ring",
            json!({"inner_id": "GL32", "outer_id": "GL32"}),
        )
        .unwrap_err();
    match fail {
        Fail::Invalid { field, reason } => {
            assert_eq!(field, "selection");
            assert!(reason.contains("wall thickness"));
        }
        Fail::Host => panic!("expected an invalid-input failure"),
    }
    // The only thing that reached the design was the storage read that
    // counting prior instances does before solving: nothing was built or
    // written.
    assert!(design
        .calls
        .iter()
        .all(|(command, _)| command == "storage.get"));
}

#[test]
fn unknown_entry_and_bad_params_are_invalid_input() {
    let mut design = Design::new();
    let fail = design.run("build-nothing", json!({})).unwrap_err();
    assert!(matches!(fail, Fail::Invalid { field: "entry", .. }));

    let fail = design
        .run("build-ring", json!({"inner_id": "GL99"}))
        .unwrap_err();
    match fail {
        Fail::Invalid { field, reason } => {
            assert_eq!(field, "inner_id");
            assert!(reason.contains("catalogue id"));
        }
        Fail::Host => panic!("expected an invalid-input failure"),
    }
}

#[test]
fn direct_calls_enforce_the_start_limit_and_eight_starts_fit_the_budget() {
    let mut design = Design::new();
    let fail = design
        .run("validate", json!({"topology": "ring", "inner_starts": 9}))
        .unwrap_err();
    match fail {
        Fail::Invalid { field, reason } => {
            assert_eq!(field, "inner_starts");
            assert!(reason.contains("between 1 and 8"));
        }
        Fail::Host => panic!("expected an invalid-input failure"),
    }
    assert!(design.calls.is_empty());

    let reply = design
        .run(
            "build-ring",
            json!({"inner_id": "GL36", "outer_id": "GL45", "inner_starts": 8, "outer_starts": 8}),
        )
        .unwrap();
    assert_eq!(reply["dimensions"]["inner_starts"], json!(8));
    assert!(reply["commands"].as_u64().unwrap() < 256);
}

#[test]
fn validate_and_catalogue_run_no_commands() {
    let mut design = Design::new();
    let reply = design.run("validate", ring_params()).unwrap();
    assert_eq!(reply["ok"], json!(true));
    let reply = design.run("catalogue", json!({})).unwrap();
    assert_eq!(reply["sizes"], json!(24));
    assert!(design.calls.is_empty());
}
