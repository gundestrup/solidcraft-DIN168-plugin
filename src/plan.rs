//! Builds the SolidCraft command plan for a DIN 168 part.
//!
//! Reimplemented from the construction recipe validated in the DIN168-3d
//! research prototype (see AGENTS.md): parameters first, then solids, then
//! one helical tangent-arc sweep per thread start. All dimensions stay as
//! live SolidCraft parameters after generation.
//!
//! Proven kernel constraints honoured here:
//! * lids enforce `skirt_height >= 2 * pitch` (two groove turns; shorter
//!   skirts build on the kernel but hold less than a useful engagement);
//! * a joined bead must stay inside the part ends, a cut groove must exit
//!   them — the z expressions below do exactly that;
//! * the groove helix starts 0.5 mm below the entry face: ending the swept
//!   tube exactly on the face leaves a near-coincident vertex that fails
//!   the kernel's boolean;
//! * non-circular profiles sweep with `orientation: [0,0,1]`, else the
//!   default path frame twists the bead.

use crate::catalogue::{self, Size};
use crate::profile::{self, ArcGeometry};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
    /// Coaxial ring: internal thread around the bore, male bead outside.
    Ring,
    /// Deep-skirt cap, optionally with a raised male neck.
    Lid,
}

#[derive(Debug, Clone)]
pub struct Selection {
    /// Catalogue id for the internal (cap-side) thread.
    pub inner_id: String,
    /// Catalogue id for the external (glass-neck) thread.
    pub outer_id: String,
    pub inner_starts: u32,
    pub outer_starts: u32,
    /// Extra radius on the internal bore (print fit).
    pub inner_clearance: f64,
    /// Radial reduction of the male bead height (print fit).
    pub outer_clearance: f64,
    /// Ring: overall adapter height in mm; 0 derives it from the bead turns.
    pub height: f64,
    /// Ring: outer bead turns; 0 = automatic (glassware-like, per size).
    pub outer_turns: f64,
    /// Lid: skirt depth holding the internal thread.
    pub skirt_height: f64,
    /// Lid: top-plate thickness.
    pub plate_thickness: f64,
    /// Lid: whether to add the male-threaded outlet neck.
    pub with_neck: bool,
    /// Lid: through-opening diameter when there is no outlet neck.
    pub opening_diameter: f64,
    /// Lid: male neck height above the plate in mm; 0 derives it from the bead turns.
    pub riser_height: f64,
    /// Lid: riser bead turns; 0 = automatic (glassware-like, per size).
    pub riser_turns: f64,
    /// Lid: skirt wall outside the groove root.
    pub cap_wall: f64,
    /// Lid: riser wall around the through bore.
    pub riser_wall: f64,
    /// Optional body name override.
    pub name: Option<String>,
}

/// Minimum remaining radial wall at the ring or cap skirt.
pub const MIN_RADIAL_WALL: f64 = 1.5;
pub const MAX_THREAD_STARTS: u32 = 8;
/// Kernel-proven minimum internal-groove engagement, in pitch lengths.
const MIN_GROOVE_PITCHES: f64 = 2.0;
/// Small inward overlap at the male bead roots to avoid tangent booleans.
const BEAD_ROOT_OVERLAP: &str = "0.05 mm";
/// Internal groove cutter: its profile endpoints start this far inside the
/// bore, so the cutter crosses the bore cylinder instead of running edge-on
/// along it (solidcraft#29376: coincident edges break the boolean, and the
/// helix error grows with radius).
const GROOVE_ROOT_OVERLAP: &str = "0.05 mm";

impl Selection {
    pub fn defaults(topology: Topology) -> Self {
        let (inner_id, outer_id) = match topology {
            Topology::Ring => ("GL36", "GL45"),
            Topology::Lid => ("GL45", "GL32"),
        };
        Selection {
            inner_id: inner_id.into(),
            outer_id: outer_id.into(),
            inner_starts: 1,
            outer_starts: 1,
            inner_clearance: 0.15,
            outer_clearance: 0.15,
            height: 0.0,
            outer_turns: 0.0,
            skirt_height: 18.0,
            plate_thickness: 3.0,
            with_neck: true,
            opening_diameter: 12.75,
            riser_height: 0.0,
            riser_turns: 0.0,
            cap_wall: 2.5,
            riser_wall: 1.5,
            name: None,
        }
    }

    pub fn part_name(&self, topology: Topology, height: f64) -> String {
        if let Some(n) = &self.name {
            return n.clone();
        }
        match topology {
            Topology::Ring => format!(
                "DIN168-{}-in-{}-out-H{:.2}",
                self.inner_id, self.outer_id, height
            ),
            Topology::Lid if self.with_neck => {
                format!("DIN168-{}-cap-{}-neck", self.inner_id, self.outer_id)
            }
            Topology::Lid => format!("DIN168-{}-cap", self.inner_id),
        }
    }
}

/// Solved dimensions for a selection, plus any data-quality warnings.
struct Solved<'a> {
    inner: &'a Size,
    outer: &'a Size,
    inner_bore_r: f64,
    inner_depth: f64,
    inner_width: f64,
    inner_root_r: f64,
    outer_core_r: f64,
    outer_depth: f64,
    outer_width: f64,
    outer_d2: f64,
    inner_geometry: ArcGeometry,
    outer_geometry: ArcGeometry,
    wall: f64,
    /// Ring: resolved adapter height (bead turns + margins, or snapped mm).
    height: f64,
    /// Lid: resolved riser height.
    riser_height: f64,
    /// Resolved outer bead turns (the height driver in both topologies).
    bead_turns: f64,
    warnings: Vec<String>,
}

/// Bead-turns default after real glassware: short threads on sizes up to
/// GL45, more engagement above. Keyed on the nominal size number.
fn auto_turns(size: &Size) -> f64 {
    let nominal: f64 = size.id.trim_start_matches("GL").parse().unwrap_or(0.0);
    if nominal <= 45.0 {
        1.5
    } else {
        2.0
    }
}

/// Resolve one bead-carrying wall's height from the turns/mm inputs.
///
/// `min_wall` is a hard lower bound from other constraints (the internal
/// groove's kernel sweep minimum), 0 when none applies. Explicit mm heights
/// snap UP to the next half-turn boundary so the bead never ends mid-face;
/// turns inputs are exact; zero/zero means glassware-like automatic. Returns
/// `(height, turns)`; infeasible explicit requests become problems and
/// automatic growth becomes a warning.
#[allow(clippy::too_many_arguments)]
fn resolve_bead_wall(
    mm_request: f64,
    turns_request: f64,
    lead: f64,
    span: f64,
    auto: f64,
    min_wall: f64,
    label: &str,
    problems: &mut Vec<String>,
    warnings: &mut Vec<String>,
) -> (f64, f64) {
    let margins = 2.0 * span;
    // Heights round UP to microns: a hair of extra tail margin beats a hair
    // of shortfall — the parametric floor in the bead's end expression still
    // lands on the intended turn count.
    let ceil_um = |v: f64| (v * 1000.0).ceil() / 1000.0;
    if turns_request > 0.0 {
        let height = ceil_um(margins + turns_request * lead);
        if turns_request < 1.0 {
            problems.push(format!(
                "{label}: bead turns {turns_request} must be at least 1"
            ));
        } else if height < min_wall {
            problems.push(format!(
 "{label}: {turns_request} bead turns give {height:.2} mm but the internal groove needs >= {min_wall:.1} mm of wall (kernel sweep limit); raise the turns, set a custom height or drop the internal thread"
 ));
        }
        return (height, turns_request.max(1.0));
    }
    if mm_request > 0.0 {
        let raw = (mm_request - margins) / lead;
        if raw < 1.0 {
            problems.push(format!(
 "{label} {mm_request} mm fits only {raw:.2} bead turns; one turn needs at least {:.2} mm",
 margins + lead
 ));
            return (margins + lead, 1.0);
        }
        let snapped = (raw * 2.0).ceil() / 2.0;
        let height = ceil_um(margins + snapped * lead);
        if (height - mm_request).abs() > 1e-9 {
            warnings.push(format!(
 "{label} adjusted {mm_request} -> {height:.2} mm so the bead ends on a half-turn boundary ({snapped} turns)"
 ));
        }
        if height < min_wall {
            problems.push(format!(
 "{label} {height:.2} mm is below the {min_wall:.1} mm wall the internal groove needs (kernel sweep limit)"
 ));
        }
        return (height, snapped);
    }
    let auto_height = margins + auto * lead;
    if auto_height >= min_wall {
        return (ceil_um(auto_height), auto);
    }
    let turns = ((min_wall - margins) / lead * 2.0).ceil() / 2.0;
    warnings.push(format!(
 "{label}: {auto} bead turns would give {auto_height:.2} mm but the internal groove needs >= {min_wall:.1} mm of wall; grew to {turns} turns ({:.2} mm)",
 margins + turns * lead
 ));
    (ceil_um(margins + turns * lead), turns)
}

pub struct Plan {
    /// `[{"command": id, "params": {...}}]` in execution order.
    pub commands: Vec<Value>,
    /// Dimensions and identifiers for the entry reply.
    pub meta: Value,
    pub warnings: Vec<String>,
}

fn fmt(v: f64) -> String {
    format!("{v}")
}

fn add_param(
    commands: &mut Vec<Value>,
    tag: &str,
    name: &str,
    expression: impl Into<String>,
    favorite: bool,
    comment: Option<&str>,
    dimensionless: bool,
) {
    let mut params = json!({
        "name": format!("{name}{tag}"),
        "expression": expression.into(),
    });
    if dimensionless {
        params["unit"] = json!("");
    }
    if favorite {
        params["favorite"] = json!(true);
    }
    if let Some(c) = comment {
        params["comment"] = json!(c);
    }
    commands.push(json!({"command": "parameters.add", "params": params}));
}

/// Resolve a selection into catalogue dimensions, checking geometry limits.
/// Returns the solved dimensions or the list of problems found.
fn solve(sel: &Selection, topology: Topology) -> Result<Solved<'static>, Vec<String>> {
    let mut problems = Vec::new();
    let inner = match catalogue::find(&sel.inner_id) {
        Some(s) => s,
        None => {
            problems.push(format!("unknown internal catalogue id `{}`", sel.inner_id));
            return Err(problems);
        }
    };
    let outer = match catalogue::find(&sel.outer_id) {
        Some(s) => s,
        None => {
            problems.push(format!("unknown external catalogue id `{}`", sel.outer_id));
            return Err(problems);
        }
    };
    let i = match &inner.internal {
        Some(d) => d,
        None => {
            problems.push(format!("{} has no internal-thread dimensions", inner.id));
            return Err(problems);
        }
    };
    let o = match &outer.male {
        Some(d) => d,
        None => {
            problems.push(format!("{} has no male-thread dimensions", outer.id));
            return Err(problems);
        }
    };
    if !(1..=MAX_THREAD_STARTS).contains(&sel.inner_starts)
        || !(1..=MAX_THREAD_STARTS).contains(&sel.outer_starts)
    {
        problems.push(format!(
            "thread starts must be integers between 1 and {MAX_THREAD_STARTS}"
        ));
    }

    let inner_core_d = catalogue::mid(&i.core);
    let inner_outer_d = catalogue::mid(&i.outer);
    let outer_core_d = catalogue::mid(&o.core);
    let outer_outer_d = catalogue::mid(&o.outer);

    let inner_bore_r = inner_core_d / 2.0 + sel.inner_clearance;
    let outer_core_r = outer_core_d / 2.0;

    let inner_width = catalogue::k_for_pitch(inner.pitch) * inner.pitch;
    let outer_width = catalogue::k_for_pitch(outer.pitch) * outer.pitch;
    let inner_depth = (inner_outer_d - inner_core_d) / 2.0;
    let inner_root_r = inner_bore_r + inner_depth;
    let wall = outer_core_r - inner_root_r;
    let outer_depth = (outer_outer_d - outer_core_d) / 2.0 - sel.outer_clearance;
    let sqrt3 = 3.0_f64.sqrt();
    let outer_d2 = o.outer[0]
        - outer.pitch * (sqrt3 / 2.0 + catalogue::k_for_pitch(outer.pitch) * (1.0 - sqrt3));

    let inner_geometry = match profile::arc_geometry(
        inner_width,
        inner_depth,
        inner.pitch,
        profile::ProfileSide::Internal,
    ) {
        Ok(g) => g,
        Err(e) => {
            problems.push(e);
            ArcGeometry {
                r1: 0.0,
                r2: 0.0,
                span: 0.0,
                tx: 0.0,
                ty: 0.0,
            }
        }
    };
    let outer_geometry = match profile::arc_geometry(
        outer_width,
        outer_depth,
        outer.pitch,
        profile::ProfileSide::External,
    ) {
        Ok(g) => g,
        Err(e) => {
            problems.push(e);
            ArcGeometry {
                r1: 0.0,
                r2: 0.0,
                span: 0.0,
                tx: 0.0,
                ty: 0.0,
            }
        }
    };

    let mut warnings = Vec::new();
    let outer_lead = outer.pitch * sel.outer_starts as f64;
    let auto = auto_turns(outer);
    let (height, riser_height, bead_turns) = match topology {
        Topology::Ring => {
            // Open rings need no groove-driven minimum wall: a 9 mm GL36xGL45
            // ring (~3 groove turns) built as a valid closed solid in the
            // kernel (2026-12-14 experiment). Lids keep a two-pitch minimum skirt
            // so the cap holds a useful engagement.
            let min_wall = 0.0;
            let (h, t) = resolve_bead_wall(
                sel.height,
                sel.outer_turns,
                outer_lead,
                outer_geometry.span,
                auto,
                min_wall,
                "height",
                &mut problems,
                &mut warnings,
            );
            (h, sel.riser_height, t)
        }
        Topology::Lid => {
            let (h, t) = if sel.with_neck {
                resolve_bead_wall(
                    sel.riser_height,
                    sel.riser_turns,
                    outer_lead,
                    outer_geometry.span,
                    auto,
                    0.0,
                    "riser height",
                    &mut problems,
                    &mut warnings,
                )
            } else {
                (0.0, 0.0)
            };
            (sel.height, h, t)
        }
    };

    match topology {
        Topology::Ring => {
            if wall < MIN_RADIAL_WALL {
                problems.push(format!(
                    "selected pair leaves remaining wall thickness {wall:.3} mm \
                     (outer core r {outer_core_r:.3}, internal groove root r {inner_root_r:.3}); \
                     minimum is {MIN_RADIAL_WALL} mm"
                ));
            }
        }
        Topology::Lid => {
            let through_bore_r = if sel.with_neck {
                outer_core_r - sel.riser_wall
            } else {
                sel.opening_diameter / 2.0
            };
            let cap_outer_r = inner_root_r + sel.cap_wall;
            if closed_top(sel) {
                // A solid top plate: no opening to validate.
            } else if through_bore_r < 0.5 {
                let description = if sel.with_neck {
                    format!(
                        "riser through-bore radius {through_bore_r:.3} mm (outer core r \
                         {outer_core_r:.3} - riser wall {})",
                        sel.riser_wall
                    )
                } else {
                    format!("cap opening radius {through_bore_r:.3} mm")
                };
                problems.push(format!("{description} must stay >= 0.5 mm"));
            }
            if sel.cap_wall < MIN_RADIAL_WALL {
                problems.push(format!(
                    "cap skirt leaves radial wall thickness {:.3} mm outside the actual \
                     groove root; minimum is {MIN_RADIAL_WALL} mm",
                    sel.cap_wall
                ));
            }
            if !closed_top(sel) && through_bore_r > cap_outer_r - 1.0 {
                problems.push(format!(
                    "through-opening radius {through_bore_r:.3} mm leaves less than 1 mm \
                     of plate rim (cap radius {cap_outer_r:.3} mm)"
                ));
            }
            if sel.skirt_height < MIN_GROOVE_PITCHES * inner.pitch {
                problems.push(format!(
                    "skirt height {} mm must reach {MIN_GROOVE_PITCHES} thread pitches: \
                     {MIN_GROOVE_PITCHES} x pitch {} = {:.1} mm (two groove turns of engagement)",
                    sel.skirt_height,
                    inner.pitch,
                    MIN_GROOVE_PITCHES * inner.pitch
                ));
            }
        }
    }

    let mut selected_sizes = vec![("internal", inner)];
    if topology == Topology::Ring || sel.with_neck {
        selected_sizes.push(("external", outer));
    }
    for (side, size) in selected_sizes {
        if let Some(note) = &size.note {
            warnings.push(format!("{} {}: {note}", side, size.id));
        }
    }
    if sel.inner_starts > 1
        || ((topology == Topology::Ring || sel.with_neck) && sel.outer_starts > 1)
    {
        warnings.push(
            "DIN 168 threads are single-start; multi-start is a manufacturer \
             variant — verify against the real part"
                .into(),
        );
    }

    if problems.is_empty() {
        Ok(Solved {
            inner,
            outer,
            inner_bore_r,
            inner_depth,
            inner_width,
            inner_root_r,
            outer_core_r,
            outer_depth,
            outer_width,
            outer_d2,
            inner_geometry,
            outer_geometry,
            wall,
            height,
            riser_height,
            bead_turns,
            warnings,
        })
    } else {
        Err(problems)
    }
}

/// The `validate` entry: checks a selection without changing the design.
pub fn validate(sel: &Selection, topology: Topology) -> Value {
    let topo = match topology {
        Topology::Ring => "ring",
        Topology::Lid => "lid",
    };
    let outer = if topology == Topology::Lid && !sel.with_neck {
        Value::Null
    } else {
        json!(sel.outer_id)
    };
    match solve(sel, topology) {
        Ok(s) => json!({
            "ok": true,
            "topology": topo,
            "inner": sel.inner_id,
            "outer": outer,
            "problems": [],
            "warnings": s.warnings,
            "dimensions": dimensions(sel, topology, &s),
        }),
        Err(problems) => json!({
            "ok": false,
            "topology": topo,
            "inner": sel.inner_id,
            "outer": outer,
            "problems": problems,
            "warnings": [],
        }),
    }
}

fn dimensions(sel: &Selection, topology: Topology, s: &Solved) -> Value {
    let mut d = json!({
        "inner_bore_r": s.inner_bore_r,
        "inner_groove_root_r": s.inner_root_r,
        "inner_pitch": s.inner.pitch,
        "inner_lead": s.inner.pitch * sel.inner_starts as f64,
        "inner_width": s.inner_width,
        "inner_depth": s.inner_depth,
        "inner_r1": s.inner_geometry.r1,
        "inner_r2": s.inner_geometry.r2,
        "inner_span": s.inner_geometry.span,
        "inner_starts": sel.inner_starts,
    });
    if topology == Topology::Ring || sel.with_neck {
        d["outer_core_r"] = json!(s.outer_core_r);
        d["outer_crest_r"] = json!(s.outer_core_r + s.outer_depth);
        d["outer_pitch"] = json!(s.outer.pitch);
        d["outer_lead"] = json!(s.outer.pitch * sel.outer_starts as f64);
        d["outer_width"] = json!(s.outer_width);
        d["outer_depth"] = json!(s.outer_depth);
        d["outer_d2"] = json!(s.outer_d2);
        d["outer_r1"] = json!(s.outer_geometry.r1);
        d["outer_r2"] = json!(s.outer_geometry.r2);
        d["outer_span"] = json!(s.outer_geometry.span);
        d["outer_starts"] = json!(sel.outer_starts);
        d["outer_bead_turns"] = json!(s.bead_turns);
    }
    match topology {
        Topology::Ring => {
            d["wall_thickness"] = json!(s.wall);
            d["height"] = json!(s.height);
        }
        Topology::Lid => {
            let cap_outer_r = s.inner_root_r + sel.cap_wall;
            let through_bore_r = if sel.with_neck {
                s.outer_core_r - sel.riser_wall
            } else {
                sel.opening_diameter / 2.0
            };
            let cap_shell_height = sel.skirt_height + sel.plate_thickness;
            d["has_neck"] = json!(sel.with_neck);
            d["closed_top"] = json!(closed_top(sel));
            d["through_bore_r"] = json!(through_bore_r);
            d["cap_skirt_wall"] = json!(sel.cap_wall);
            d["cap_outer_r"] = json!(cap_outer_r);
            d["cap_outer_diameter"] = json!(cap_outer_r * 2.0);
            d["cap_shell_height"] = json!(cap_shell_height);
            d["skirt_height"] = json!(sel.skirt_height);
            d["plate_thickness"] = json!(sel.plate_thickness);
            d["riser_height"] = json!(s.riser_height);
            d["lid_height"] = json!(if sel.with_neck {
                cap_shell_height + s.riser_height - 0.5
            } else {
                cap_shell_height
            });
            if !sel.with_neck {
                d["opening_diameter"] = json!(sel.opening_diameter);
            }
        }
    }
    d
}

/// A neck-less cap with `opening_diameter` 0 keeps its top plate solid.
pub fn closed_top(sel: &Selection) -> bool {
    !sel.with_neck && sel.opening_diameter == 0.0
}

/// Emit one helical tangent-arc thread (per start) into the command list.
#[allow(clippy::too_many_arguments)]
fn add_thread(
    commands: &mut Vec<Value>,
    prefix: &str,
    operation: &str,
    radius_param: &str,
    pitch_param: &str,
    span_param: &str,
    width: f64,
    depth: f64,
    pitch: f64,
    depth_param: &str,
    embed_param: &str,
    starts: u32,
    internal: bool,
    z_base: &str,
    length_expr: &str,
    radius_mm: f64,
    length_mm: f64,
    target: &str,
) -> Result<(), String> {
    let side = if internal {
        profile::ProfileSide::Internal
    } else {
        profile::ProfileSide::External
    };
    let (mut arcs, geometry) =
        profile::profile_arcs(width, depth, pitch, side, depth_param, span_param)?;
    if !internal {
        // The male profile meets the core cylinder tangentially at x=0.
        // Sink both root endpoints slightly into the core; leave the crest
        // point unchanged so the nominal thread diameter is preserved.
        arcs[0][0][0] = json!(BEAD_ROOT_OVERLAP);
        arcs[2][2][0] = json!(BEAD_ROOT_OVERLAP);
    } else {
        // Mirror image for the cutter: the closing stem is at +embed (toward
        // the axis), so sinking the surface endpoints toward the axis puts
        // them in the bore's air, not on its cylinder.
        arcs[0][0][0] = json!(GROOVE_ROOT_OVERLAP);
        arcs[2][2][0] = json!(GROOVE_ROOT_OVERLAP);
    }
    for start_index in 0..starts {
        let suffix = if starts == 1 {
            String::new()
        } else {
            format!("-{}", start_index + 1)
        };
        let helix = format!("{prefix}-helix{suffix}");
        let plane = format!("{prefix}-plane{suffix}");
        let profile_name = format!("{prefix}-profile{suffix}");
        let phase = 360.0 * start_index as f64 / starts as f64;
        let lead_expr = if starts == 1 {
            pitch_param.to_string()
        } else {
            format!("{pitch_param} * {starts}")
        };
        // A cut groove exits both ends of the material; a joined bead stays
        // inside the part ends. The groove helix also starts a margin below
        // the base so the swept tube's end disc clears the entry face: ending
        // exactly on it leaves a near-coincident vertex that fails the
        // kernel's boolean.
        // Bead turn counts floor to half-turn boundaries parametrically, so
        // the bead can never end mid-face at an arbitrary phase — even when
        // someone edits the height parameter in the built design afterwards.
        // The epsilon keeps an exact boundary from flooring down on float noise.
        // A cut groove exits both end faces of the wall. The tube's end disc
        // must clear each face with real margin: zero slack (the disc exactly
        // span past the face) is borderline by construction and the boolean
        // fails at the noise level — scattered pass/fail across heights. The
        // entry margin is 0.5 mm below; the exit gets the same 0.5 mm here,
        // which is cheap: cutter overshoot costs nothing in a subtraction.
        let (z_expr, end_expr, turns_est) = if internal {
            (
                format!("{z_base} - {span_param} - 0.5 mm + {lead_expr} * t"),
                format!("({length_expr} + 2 * {span_param} + 1 mm) / ({lead_expr})"),
                (length_mm + 2.0 * geometry.span + 1.0) / (pitch * starts as f64),
            )
        } else {
            (
                format!("{z_base} + {span_param} + {lead_expr} * t"),
                format!(
                    "floor((({length_expr} - 2 * {span_param}) / ({lead_expr})) * 2 + 0.0001) / 2"
                ),
                ((length_mm - 2.0 * geometry.span) / (pitch * starts as f64) * 2.0).floor() / 2.0,
            )
        };
        let tolerance = (radius_mm * turns_est * 1.5e-4).max(0.01);
        let tolerance = (tolerance * 1e4).round() / 1e4;

        commands.push(json!({"command": "sketch.create3d", "params": {"name": helix}}));
        commands.push(json!({
            "command": "sketch.equation_curve",
            "params": {
                "sketch": helix,
                "x": format!("{radius_param} * cos(t * 360 + {phase})"),
                "y": format!("{radius_param} * sin(t * 360 + {phase})"),
                "z": z_expr,
                "start": 0,
                "end": end_expr,
                "tolerance": tolerance,
            }
        }));
        commands.push(json!({
            "command": "construct.plane.along_path",
            "params": {
                "name": plane,
                "path": {"curve": "w1", "sketch": helix},
                "t": 0,
            }
        }));
        commands.push(json!({
            "command": "sketch.create",
            "params": {"plane": plane, "name": profile_name}
        }));
        for arc in &arcs {
            commands.push(json!({
                "command": "sketch.arc.three_point",
                "params": {"start": arc[0], "through": arc[1], "end": arc[2], "connect": true}
            }));
        }
        commands.push(json!({
            "command": "sketch.line",
            "params": {
                "points": [
                    arcs[2][2],
                    [json!(embed_param), json!(span_param)],
                    [json!(embed_param), json!(format!("-{span_param}"))],
                    arcs[0][0],
                ],
                "closed": false,
                "connect": true,
            }
        }));
        commands.push(json!({"command": "sketch.finish", "params": {}}));
        commands.push(json!({
            "command": "solid.sweep",
            "params": {
                "sketch": profile_name,
                "path_sketch": helix,
                "path": [{"curve": "w1", "sketch": helix}],
                "operation": operation,
                "targets": [target],
                "orientation": [0, 0, 1],
                "name": format!("{prefix}-din-arc-profile{suffix}"),
            }
        }));
    }
    Ok(())
}

/// Emit the shared parameter block (both topologies share these names).
fn add_thread_params(
    commands: &mut Vec<Value>,
    sel: &Selection,
    s: &Solved,
    embed: &str,
    tag: &str,
    include_outer: bool,
) {
    let p = |n: &str| format!("{n}{tag}");
    let inner = s.inner;
    let outer = s.outer;
    add_param(
        commands,
        tag,
        "inner_clearance",
        format!("{} mm", fmt(sel.inner_clearance)),
        true,
        Some("Extra radial clearance on the internal bore"),
        false,
    );
    if include_outer {
        add_param(
            commands,
            tag,
            "outer_clearance",
            format!("{} mm", fmt(sel.outer_clearance)),
            true,
            Some("Reduction in male bead radial height for print fit"),
            false,
        );
    }
    add_param(
        commands,
        tag,
        "inner_d",
        fmt(inner.nominal),
        true,
        Some("GL designation number selecting the internal thread"),
        true,
    );
    add_param(
        commands,
        tag,
        "inner_p",
        fmt(inner.pitch),
        true,
        Some("Internal pitch selector; distinguishes GL25x3.0/GL25x3.5"),
        true,
    );
    if include_outer {
        add_param(
            commands,
            tag,
            "outer_d",
            fmt(outer.nominal),
            true,
            Some("GL designation number selecting the male thread"),
            true,
        );
        add_param(
            commands,
            tag,
            "outer_p",
            fmt(outer.pitch),
            true,
            Some("Male pitch selector; distinguishes GL25x3.0/GL25x3.5"),
            true,
        );
    }
    add_param(
        commands,
        tag,
        "inner_starts",
        fmt(sel.inner_starts as f64),
        false,
        Some("Thread starts; geometry is fixed at generation, change only documents the lead"),
        true,
    );
    if include_outer {
        add_param(
            commands,
            tag,
            "outer_starts",
            fmt(sel.outer_starts as f64),
            false,
            Some("Thread starts; geometry is fixed at generation, change only documents the lead"),
            true,
        );
    }
    add_param(
        commands,
        tag,
        "inner_core_r",
        format!(
            "{:.8} mm",
            catalogue::mid(&s.inner.internal.as_ref().unwrap().core) / 2.0
        ),
        false,
        Some("Internal minor/core radius D1/2, catalogue mid-band"),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_pitch",
        format!("{:.8} mm", inner.pitch),
        false,
        None,
        false,
    );
    add_param(
        commands,
        tag,
        "inner_width",
        format!("{:.8} mm", s.inner_width),
        false,
        Some(&format!(
            "DIN profile width b = {} P",
            catalogue::k_for_pitch(inner.pitch)
        )),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_r2",
        format!("{:.8} mm", catalogue::r2_for_pitch(inner.pitch)),
        false,
        Some("DIN tabulated transition radius R2"),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_bore_r",
        format!("{} + {}", p("inner_core_r"), p("inner_clearance")),
        false,
        Some("Working bore radius"),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_depth",
        format!("{:.8} mm", s.inner_depth),
        false,
        Some("Radial thread depth c"),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_root_r",
        format!("{} + {}", p("inner_bore_r"), p("inner_depth")),
        false,
        Some("Actual groove root radius = cleared bore + radial thread depth"),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_r1",
        format!("0.366 * {}", p("inner_width")),
        false,
        Some("DIN large flank radius R1"),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_span",
        format!(
            "sqrt(({} + {})^2 - ({} - {} - {})^2)",
            p("inner_r1"),
            p("inner_r2"),
            p("inner_depth"),
            p("inner_r1"),
            p("inner_r2")
        ),
        false,
        Some("Half the axial width between tangent-arc roots"),
        false,
    );
    add_param(
        commands,
        tag,
        "inner_lead",
        format!("{} * {}", p("inner_pitch"), p("inner_starts")),
        false,
        Some("Lead = starts x pitch"),
        false,
    );
    add_param(commands, tag, "inner_embed", embed, false, None, false);
    if include_outer {
        add_param(
            commands,
            tag,
            "outer_core_r",
            format!("{:.8} mm", s.outer_core_r),
            false,
            Some("Male minor/core radius d1/2, catalogue mid-band"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_nominal_d",
            format!("{} * 1 mm", p("outer_d")),
            false,
            Some("GL designation diameter d = selector x 1 mm"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_pitch",
            format!("{:.8} mm", outer.pitch),
            false,
            None,
            false,
        );
        add_param(
            commands,
            tag,
            "outer_width",
            format!("{:.8} mm", s.outer_width),
            false,
            Some(&format!(
                "DIN profile width b = {} P",
                catalogue::k_for_pitch(outer.pitch)
            )),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_r2",
            format!("{:.8} mm", catalogue::r2_for_pitch(outer.pitch)),
            false,
            Some("DIN tabulated transition radius R2"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_depth",
            format!(
                "{:.8} mm - {}",
                s.outer_depth + sel.outer_clearance,
                p("outer_clearance")
            ),
            false,
            Some("Radial bead height c"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_crest_r",
            format!("{} + {}", p("outer_core_r"), p("outer_depth")),
            false,
            Some("Male bead crest radius d/2 = core + depth"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_r1",
            format!("0.366 * {}", p("outer_width")),
            false,
            Some("DIN large flank radius R1"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_span",
            format!(
                "sqrt(({} + {})^2 - ({} - {} - {})^2)",
                p("outer_r1"),
                p("outer_r2"),
                p("outer_depth"),
                p("outer_r1"),
                p("outer_r2")
            ),
            false,
            Some("Half the axial width between tangent-arc roots"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_d2",
            format!(
                "{} - {} * 0.8660254 + {} * 0.7320508",
                p("outer_nominal_d"),
                p("outer_pitch"),
                p("outer_width")
            ),
            false,
            Some("DIN pitch diameter d2 = d - P[sqrt3/2 + k(1-sqrt3)]"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_lead",
            format!("{} * {}", p("outer_pitch"), p("outer_starts")),
            false,
            Some("Lead = starts x pitch"),
            false,
        );
        add_param(
            commands,
            tag,
            "outer_helix_deg",
            format!("atan({} / (pi * {}))", p("outer_lead"), p("outer_d2")),
            false,
            Some("Helix angle atan(lead / (pi * d2)); atan returns deg"),
            false,
        );
        add_param(commands, tag, "outer_embed", embed, false, None, false);
    }
}

/// Assemble the full command plan for a validated selection.
/// `instance` namespaces every emitted parameter and feature name:
/// a repeat build in one design gets `_2`, `_3`, … so its live params
/// and named sketches never collide with an earlier part's. `prior` is
/// the design's stored `instances` array, written back with this run's
/// selection appended.
pub fn plan(
    sel: &Selection,
    topology: Topology,
    instance: u32,
    prior: &[Value],
) -> Result<Plan, Vec<String>> {
    let s = solve(sel, topology)?;
    let mut commands = Vec::new();
    let lid = topology == Topology::Lid;
    // The section's closing stem embeds into the core by this length. The
    // external arc endpoints have a separate 0.05 mm inset above: a deeper
    // stem alone does not remove their tangential contact with the core.
    let embed = if lid { "0.7 mm" } else { "1 mm" };
    let tag = if instance == 0 {
        String::new()
    } else {
        format!("_{}", instance + 1)
    };
    let p = |n: &str| format!("{n}{tag}");
    let body_name = format!(
        "{}{}",
        sel.part_name(topology, s.height),
        tag.replace('_', " ")
    );

    if lid {
        add_param(
            &mut commands,
            &tag,
            "skirt_height",
            format!("{} mm", fmt(sel.skirt_height)),
            true,
            Some("Cap skirt depth holding the internal thread"),
            false,
        );
        add_param(
            &mut commands,
            &tag,
            "plate_thickness",
            format!("{} mm", fmt(sel.plate_thickness)),
            true,
            Some("Lid top-plate thickness"),
            false,
        );
        if sel.with_neck {
            add_param(
                &mut commands,
                &tag,
                "riser_height",
                format!("{} mm", fmt(s.riser_height)),
                true,
                Some("Male neck height on top of the plate"),
                false,
            );
            add_param(
                &mut commands,
                &tag,
                "riser_wall",
                format!("{} mm", fmt(sel.riser_wall)),
                true,
                Some("Riser wall around the through bore"),
                false,
            );
        } else {
            add_param(
                &mut commands,
                &tag,
                "opening_diameter",
                format!("{} mm", fmt(sel.opening_diameter)),
                true,
                Some("Through-opening diameter in the cap plate"),
                false,
            );
        }
        add_param(
            &mut commands,
            &tag,
            "cap_wall",
            format!("{} mm", fmt(sel.cap_wall)),
            true,
            Some("Skirt wall thickness outside the groove root"),
            false,
        );
    } else {
        add_param(
            &mut commands,
            &tag,
            "adapter_height",
            format!("{} mm", fmt(s.height)),
            true,
            Some("Overall adapter height"),
            false,
        );
    }
    add_thread_params(&mut commands, sel, &s, embed, &tag, !lid || sel.with_neck);
    if lid {
        add_param(
            &mut commands,
            &tag,
            "cap_outer_r",
            format!("{} + {}", p("inner_root_r"), p("cap_wall")),
            false,
            Some("Skirt outside radius = groove root + wall"),
            false,
        );
        add_param(
            &mut commands,
            &tag,
            "plate_top",
            format!("{} + {}", p("skirt_height"), p("plate_thickness")),
            false,
            Some("Cap top face: plate web is uncut shell material"),
            false,
        );
        add_param(
            &mut commands,
            &tag,
            "through_bore_r",
            if sel.with_neck {
                format!("{} - {}", p("outer_core_r"), p("riser_wall"))
            } else {
                format!("{} / 2", p("opening_diameter"))
            },
            false,
            Some(if sel.with_neck {
                "Riser through-bore radius = male core - riser wall"
            } else {
                "Cap through-opening radius = opening diameter / 2"
            }),
            false,
        );
        add_param(
            &mut commands,
            &tag,
            "lid_height",
            if sel.with_neck {
                format!("{} + {} - 0.5 mm", p("plate_top"), p("riser_height"))
            } else {
                p("plate_top")
            },
            false,
            Some(if sel.with_neck {
                "Overall height: riser embeds 0.5 mm into plate"
            } else {
                "Overall cap height = skirt + plate"
            }),
            false,
        );
        commands.push(json!({
            "command": "solid.cylinder",
            "params": {
                "radius": p("cap_outer_r"),
                "height": p("skirt_height"),
                "operation": "new",
                "name": format!("{}{}-cap-shell", s.inner.id.to_lowercase(), tag),
                "body_name": body_name,
            }
        }));
        commands.push(json!({
            "command": "solid.cylinder",
            "params": {
                "radius": p("inner_bore_r"),
                "base": [0, 0, "-0.5 mm"],
                "height": format!("{} + 0.5 mm", p("skirt_height")),
                "operation": "cut",
                "targets": [body_name],
                "name": format!("{}{}-cap-bore", s.inner.id.to_lowercase(), tag),
            }
        }));
    } else {
        add_param(
            &mut commands,
            &tag,
            "wall_thickness",
            format!("{} - {}", p("outer_core_r"), p("inner_bore_r")),
            false,
            Some("Nominal wall between external core and internal bore"),
            false,
        );
        commands.push(json!({
            "command": "solid.cylinder",
            "params": {
                "radius": p("outer_core_r"),
                "height": p("adapter_height"),
                "operation": "new",
                "name": format!("{}{}-external-core", s.outer.id.to_lowercase(), tag),
                "body_name": body_name,
            }
        }));
        commands.push(json!({
            "command": "solid.hole",
            "params": {
                "position": [0, 0, json!(p("adapter_height"))],
                "diameter": format!("2 * {}", p("inner_bore_r")),
                "targets": [body_name],
                "name": format!("{}{}-internal-bore", s.inner.id.to_lowercase(), tag),
            }
        }));
    }

    let inner_prefix = format!("internal-{}{}", s.inner.id.to_lowercase(), tag);
    add_thread(
        &mut commands,
        &inner_prefix,
        "cut",
        &p("inner_bore_r"),
        &p("inner_pitch"),
        &p("inner_span"),
        s.inner_width,
        s.inner_depth,
        s.inner.pitch,
        &p("inner_depth"),
        &p("inner_embed"),
        sel.inner_starts,
        true,
        "0",
        &p(if lid {
            "skirt_height"
        } else {
            "adapter_height"
        }),
        s.inner_bore_r,
        if lid { sel.skirt_height } else { s.height },
        &body_name,
    )
    .map_err(|e| vec![e])?;

    if lid {
        // Join the plate at the skirt face so its nominal thickness and the
        // full thread engagement both remain unchanged.
        commands.push(json!({
            "command": "solid.cylinder",
            "params": {
                "radius": p("cap_outer_r"),
                "base": [0, 0, p("skirt_height")],
                "height": p("plate_thickness"),
                "operation": "join",
                "targets": [body_name],
                "name": format!("{}{}-cap-plate", s.inner.id.to_lowercase(), tag),
            }
        }));
    }

    if lid && sel.with_neck {
        commands.push(json!({
            "command": "solid.cylinder",
            "params": {
                "radius": p("outer_core_r"),
                "base": [0, 0, json!(format!("{} - 0.5 mm", p("plate_top")))],
                "height": p("riser_height"),
                "operation": "join",
                "targets": [body_name],
                "name": format!("{}{}-riser", s.outer.id.to_lowercase(), tag),
            }
        }));
    }
    if !lid || sel.with_neck {
        let outer_prefix = format!("external-{}{}", s.outer.id.to_lowercase(), tag);
        add_thread(
            &mut commands,
            &outer_prefix,
            "join",
            &p("outer_core_r"),
            &p("outer_pitch"),
            &p("outer_span"),
            s.outer_width,
            s.outer_depth,
            s.outer.pitch,
            &p("outer_depth"),
            &p("outer_embed"),
            sel.outer_starts,
            false,
            &if lid {
                format!("{} - 0.5 mm", p("plate_top"))
            } else {
                "0".to_string()
            },
            &p(if lid {
                "riser_height"
            } else {
                "adapter_height"
            }),
            s.outer_core_r,
            if lid { s.riser_height } else { s.height },
            &body_name,
        )
        .map_err(|e| vec![e])?;
    }

    if lid && !closed_top(sel) {
        let hole_depth = if sel.with_neck {
            format!("{} + {} + 1 mm", p("riser_height"), p("plate_thickness"))
        } else {
            format!("{} + 1 mm", p("plate_thickness"))
        };
        let hole_name = if sel.with_neck {
            format!("{}{}-through-bore", s.outer.id.to_lowercase(), tag)
        } else {
            format!("{}{}-cap-opening", s.inner.id.to_lowercase(), tag)
        };
        commands.push(json!({
            "command": "solid.hole",
            "params": {
                "position": [0, 0, json!(p("lid_height"))],
                "diameter": format!("2 * {}", p("through_bore_r")),
                "depth": hole_depth,
                "targets": [body_name],
                "name": hole_name,
            }
        }));
    }

    // Remember each instance's selection in the design so a later
    // `inspect`/`rebuild` entry can recover it (and its name tag); the
    // model itself never depends on the plugin.
    let mut instances = prior.to_vec();
    instances.push(json!({
        "tag": tag,
        "selection": {
            "topology": if lid { "lid" } else { "ring" },
            "inner_id": sel.inner_id,
            "outer_id": sel.outer_id,
            "inner_starts": sel.inner_starts,
            "outer_starts": sel.outer_starts,
            "inner_clearance": sel.inner_clearance,
            "outer_clearance": sel.outer_clearance,
            "with_neck": sel.with_neck,
            "opening_diameter": sel.opening_diameter,
        },
    }));
    commands.push(json!({
        "command": "storage.set",
        "params": {"document": {
            "plugin": "din168",
            "format": 1,
            "instances": instances,
        }}
    }));
    commands.push(json!({"command": "inspect.measure", "params": {}}));

    let outer_id = if lid && !sel.with_neck {
        Value::Null
    } else {
        json!(sel.outer_id)
    };
    let meta = json!({
        "name": body_name,
        "instance": instance + 1,
        "topology": if lid { "lid" } else { "ring" },
        "inner": sel.inner_id,
        "outer": outer_id,
        "dimensions": dimensions(sel, topology, &s),
        "warnings": s.warnings,
        "commands": commands.len(),
    });
    Ok(Plan {
        commands,
        meta,
        warnings: s.warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(inner: &str, outer: &str) -> Selection {
        Selection {
            inner_id: inner.into(),
            outer_id: outer.into(),
            ..Selection::defaults(Topology::Ring)
        }
    }

    #[test]
    fn ring_plan_shape() {
        let sel = ring("GL36", "GL45");
        let plan = plan(&sel, Topology::Ring, 0, &[]).unwrap();
        // 34 params + cylinder + hole + 10 per thread + storage + measure.
        assert_eq!(plan.commands.len(), 34 + 2 + 20 + 2);
        let last = plan.commands.last().unwrap();
        assert_eq!(last["command"], json!("inspect.measure"));
    }

    #[test]
    fn external_bead_roots_overlap_the_core() {
        let plan = plan(&ring("GL36", "GL45"), Topology::Ring, 0, &[]).unwrap();
        let profile = plan
            .commands
            .iter()
            .position(|c| {
                c["command"] == json!("sketch.create")
                    && c["params"]["name"] == json!("external-gl45-profile")
            })
            .unwrap();
        let arcs: Vec<_> = plan.commands[profile + 1..]
            .iter()
            .take_while(|c| c["command"] == json!("sketch.arc.three_point"))
            .collect();

        assert_eq!(arcs.len(), 3);
        assert_eq!(arcs[0]["params"]["start"][0], json!(BEAD_ROOT_OVERLAP));
        assert_eq!(arcs[2]["params"]["end"][0], json!(BEAD_ROOT_OVERLAP));
        assert_eq!(
            arcs[1]["params"]["through"][0],
            json!("-outer_depth * 1.00000000")
        );
        assert_eq!(
            plan.commands[profile + 4]["params"]["points"][0][0],
            json!(BEAD_ROOT_OVERLAP)
        );
        assert_eq!(
            plan.commands[profile + 4]["params"]["points"][3][0],
            json!(BEAD_ROOT_OVERLAP)
        );
    }

    #[test]
    fn impossible_pairs_are_refused() {
        // Same-size ring: groove root is bigger than the male core.
        assert!(plan(&ring("GL32", "GL32"), Topology::Ring, 0, &[]).is_err());
        // Unknown catalogue ids are refused.
        assert!(plan(&ring("GL99", "GL45"), Topology::Ring, 0, &[]).is_err());
        assert!(plan(&ring("GL36", "GL99"), Topology::Ring, 0, &[]).is_err());
    }

    #[test]
    fn ring_wall_is_measured_from_the_cleared_groove_root() {
        let reason = match solve(&ring("GL45", "GL50"), Topology::Ring) {
            Ok(_) => panic!("GL45-in/GL50-out must fail the remaining-wall check"),
            Err(problems) => problems.join("; "),
        };
        assert!(
            reason.contains("remaining wall thickness 0.625 mm"),
            "{reason}"
        );
    }

    #[test]
    fn lid_root_and_shell_radius_include_internal_clearance() {
        let sel = Selection::defaults(Topology::Lid);
        let solved = solve(&sel, Topology::Lid).unwrap();
        let dims = dimensions(&sel, Topology::Lid, &solved);
        assert!((solved.inner_root_r - 22.825).abs() < 1e-9);
        assert!((dims["cap_outer_r"].as_f64().unwrap() - 25.325).abs() < 1e-9);
    }

    #[test]
    fn starts_are_bounded_and_eight_each_stay_within_the_host_budget() {
        let mut sel = ring("GL36", "GL45");
        sel.inner_starts = MAX_THREAD_STARTS;
        sel.outer_starts = MAX_THREAD_STARTS;
        let plan = plan(&sel, Topology::Ring, 0, &[]).unwrap();
        assert_eq!(
            plan.commands
                .iter()
                .filter(|c| c["command"] == "solid.sweep")
                .count(),
            2 * MAX_THREAD_STARTS as usize
        );
        assert!(plan.commands.len() < 256);

        sel.inner_starts += 1;
        assert!(solve(&sel, Topology::Ring).is_err());
    }

    #[test]
    fn auto_mode_resolves_glassware_turns() {
        // GL45 (<= GL45 nominal): 1.5 turns of pitch 4 over 2x1.540 span.
        let solved = solve(&ring("GL36", "GL45"), Topology::Ring).unwrap();
        let span = solved.outer_geometry.span;
        let want = ((2.0 * span + 1.5 * 4.0) * 1000.0).ceil() / 1000.0;
        assert!(
            (solved.height - want).abs() < 1e-9,
            "{} vs {want}",
            solved.height
        );
        assert_eq!(solved.bead_turns, 1.5);
        // GL125 (> GL45): 2 turns.
        let mut sel = ring("GL36", "GL45");
        sel.outer_id = "GL125".into();
        sel.inner_id = "GL112".into();
        let solved = solve(&sel, Topology::Ring).unwrap();
        assert_eq!(solved.bead_turns, 2.0);
    }

    #[test]
    fn mm_heights_snap_up_to_half_turns() {
        // 20 mm fits 4.23 turns of the GL45 bead; the height snaps up to 4.5.
        let mut sel = ring("GL36", "GL45");
        sel.height = 20.0;
        let solved = solve(&sel, Topology::Ring).unwrap();
        assert_eq!(solved.bead_turns, 4.5);
        let span = solved.outer_geometry.span;
        let want = ((2.0 * span + 4.5 * 4.0) * 1000.0).ceil() / 1000.0;
        assert!((solved.height - want).abs() < 1e-9);
        assert!(solved.warnings.iter().any(|w| w.contains("adjusted 20 ->")));
    }

    #[test]
    fn explicit_turns_win_over_mm() {
        let mut sel = ring("GL36", "GL45");
        sel.height = 30.0; // ignored
        sel.outer_turns = 2.5;
        let solved = solve(&sel, Topology::Ring).unwrap();
        assert_eq!(solved.bead_turns, 2.5);
        // Too few turns or too short a wall are named refusals.
        sel.outer_turns = 0.5;
        assert!(solve(&sel, Topology::Ring).is_err());
        sel.outer_turns = 0.0;
        sel.height = 4.0; // fits less than one GL45 turn
        assert!(solve(&sel, Topology::Ring).is_err());
    }

    #[test]
    fn lid_skirt_limit() {
        let mut sel = Selection::defaults(Topology::Lid);
        sel.skirt_height = 6.0; // < 2 * 4 = 8 for GL45
        assert!(plan(&sel, Topology::Lid, 0, &[]).is_err());
        sel.skirt_height = 18.0;
        assert!(plan(&sel, Topology::Lid, 0, &[]).is_ok());
        sel.cap_wall = MIN_RADIAL_WALL - 0.01;
        assert!(plan(&sel, Topology::Lid, 0, &[]).is_err());
    }

    #[test]
    fn instances_namespace_names() {
        let sel = ring("GL36", "GL45");
        let first = plan(&sel, Topology::Ring, 0, &[]).unwrap();
        let second = plan(&sel, Topology::Ring, 1, &[]).unwrap();

        let names = |plan: &Plan| {
            plan.commands
                .iter()
                .filter(|c| c["command"] == "parameters.add")
                .map(|c| c["params"]["name"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let first_names = names(&first);
        let second_names = names(&second);
        // Note: `inner_r2`/`outer_r2` are real base names ending `_2`, so
        // only the disjointness of the two name sets is asserted for the
        // first plan.
        assert!(second_names.iter().all(|n| n.ends_with("_2")));
        let second_set: std::collections::HashSet<_> = second_names.iter().collect();
        assert!(first_names.iter().all(|n| !second_set.contains(n)));

        // No expression, ref or feature name in the second plan may point
        // at an untagged (first-instance) name. storage.set is excluded:
        // its document holds the raw selection fields as data, not refs.
        let ref_commands: Vec<&Value> = second
            .commands
            .iter()
            .filter(|c| c["command"] != "storage.set")
            .collect();
        let mut body = serde_json::to_string(&ref_commands).unwrap();
        for tagged in second_names {
            body = body.replace(&tagged, "");
        }
        for base in first_names {
            assert!(!body.contains(&base), "bare ref to {base} in second plan");
        }
        assert!(!body.contains("internal-gl36-helix\""));
        assert!(body.contains("internal-gl36_2-helix"));

        // The stored document accumulates instances.
        let prior: Vec<Value> = serde_json::from_str("[{\"tag\":\"\",\"selection\":{}}]").unwrap();
        let third = plan(&sel, Topology::Ring, 2, &prior).unwrap();
        let store = third
            .commands
            .iter()
            .find(|c| c["command"] == "storage.set")
            .unwrap();
        assert_eq!(
            store["params"]["document"]["instances"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            store["params"]["document"]["instances"][1]["tag"],
            json!("_3")
        );
    }

    #[test]
    fn internal_groove_cutter_starts_off_the_bore_surface() {
        // The cutter's surface endpoints must not lie on the bore cylinder
        // (solidcraft#29376: coincident edges break the boolean at large radii).
        let plan = plan(&ring("GL63", "GL80"), Topology::Ring, 0, &[]).unwrap();
        let profile = plan
            .commands
            .iter()
            .position(|c| {
                c["command"] == json!("sketch.create")
                    && c["params"]["name"] == json!("internal-gl63-profile")
            })
            .unwrap();
        let arcs: Vec<_> = plan.commands[profile + 1..]
            .iter()
            .take_while(|c| c["command"] == json!("sketch.arc.three_point"))
            .collect();
        assert_eq!(arcs[0]["params"]["start"][0], json!(GROOVE_ROOT_OVERLAP));
        assert_eq!(arcs[2]["params"]["end"][0], json!(GROOVE_ROOT_OVERLAP));
    }

    #[test]
    fn closed_cap_has_no_opening() {
        let mut sel = Selection::defaults(Topology::Lid);
        sel.with_neck = false;
        sel.opening_diameter = 0.0;
        let closed = plan(&sel, Topology::Lid, 0, &[]).unwrap();
        assert!(closed
            .commands
            .iter()
            .all(|c| c["command"] != json!("solid.hole")));
        assert_eq!(closed.meta["dimensions"]["closed_top"], json!(true));

        sel.opening_diameter = 12.75;
        let open = plan(&sel, Topology::Lid, 0, &[]).unwrap();
        assert!(open
            .commands
            .iter()
            .any(|c| c["command"] == json!("solid.hole")));
        assert_eq!(open.meta["dimensions"]["closed_top"], json!(false));

        // A sliver of an opening is still refused; only exactly 0 means closed.
        sel.opening_diameter = 0.5;
        assert!(plan(&sel, Topology::Lid, 0, &[]).is_err());
    }
}
