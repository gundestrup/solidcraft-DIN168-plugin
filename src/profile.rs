//! DIN 168-1 tangent-arc round-thread profile construction.
//!
//! The rounded profile is three tangent circular arcs: a small R2 transition
//! arc at each side of the opening and a large R1 arc across the rounded
//! internal root. The external male profile swaps that assignment: R2 spans
//! the bead crest and R1 forms the transitions at the core. Construction:
//! `b = P·k`, `c = b/2`, `R1 = 0.366·b`, `R2` tabulated per pitch family.
//! The internal R1/R2 assignment matches the Duran GL32 drawing
//! (R0.99/R0.6, pitch 4).
//!
//! Coordinates are `(radial, axial)`. SolidCraft's along-path sketch planes
//! point local +X inward toward the axis, so the protruding side of the
//! contour is negative X; the closing stem side is at positive `embed`.

use crate::catalogue;
use serde_json::{json, Value};

/// The solved tangent-arc chain for one profile.
#[derive(Debug, Clone, Copy)]
pub struct ArcGeometry {
    /// Large radius R1 = 0.366·b (internal root, external transition).
    pub r1: f64,
    /// Tabulated R2 (internal transition, external crest).
    pub r2: f64,
    /// Half the axial width between the two surface roots.
    pub span: f64,
    /// Axial offset of the tangent point from profile centre.
    pub tx: f64,
    /// Radial height of the tangent point.
    pub ty: f64,
}

/// Solve the tangent-arc chain for `width` (b), `depth` (c) and `pitch`.
pub fn arc_geometry(
    width: f64,
    depth: f64,
    pitch: f64,
    side: ProfileSide,
) -> Result<ArcGeometry, String> {
    let r1 = 0.366 * width;
    let r2 = catalogue::r2_for_pitch(pitch);
    let (center_radius, transition_radius) = match side {
        ProfileSide::Internal => (r1, r2),
        ProfileSide::External => (r2, r1),
    };
    let radial_gap = depth - center_radius - transition_radius;
    let center_distance = center_radius + transition_radius;
    let span_sq = center_distance * center_distance - radial_gap * radial_gap;
    if span_sq <= 0.0 {
        return Err(format!(
            "DIN tangent-arc profile impossible for width {width:.4}, \
             depth {depth:.4}, pitch {pitch:.4}"
        ));
    }
    let span = span_sq.sqrt();
    Ok(ArcGeometry {
        r1,
        r2,
        span,
        // Tangency between the side's central and transition arcs.
        tx: span * center_radius / center_distance,
        ty: transition_radius + transition_radius * radial_gap / center_distance,
    })
}

/// One profile vertex as sketch coordinates. Radial positions are fractions
/// of the thread `depth` parameter (negative X protrudes outward); axial
/// positions are fractions of the `span` parameter.
fn expression_point(
    radial: f64,
    axial: f64,
    depth: f64,
    span: f64,
    depth_param: &str,
    span_param: &str,
) -> [Value; 2] {
    let radial_fraction = radial / depth;
    let axial_fraction = axial / span;
    let x: Value = if radial_fraction.abs() < 1e-10 {
        json!(0)
    } else {
        json!(format!("-{depth_param} * {radial_fraction:.8}"))
    };
    let y: Value = if axial_fraction.abs() < 1e-10 {
        json!(0)
    } else {
        json!(format!("{span_param} * {axial_fraction:.8}"))
    };
    [x, y]
}

/// The profile's three tangent arcs (each a start/through/end triple of
/// [u, v] points for `sketch.arc.three_point`) plus its arc geometry.
pub type ProfileArcs = (Vec<[[Value; 2]; 3]>, ArcGeometry);

/// The two DIN 168 profiles use the same radii in different positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSide {
    Internal,
    External,
}

/// The three tangent arcs of the visible DIN thread contour as
/// (start, through, end) triples for `sketch.arc.three_point`.
pub fn profile_arcs(
    width: f64,
    depth: f64,
    pitch: f64,
    side: ProfileSide,
    depth_param: &str,
    span_param: &str,
) -> Result<ProfileArcs, String> {
    let g = arc_geometry(width, depth, pitch, side)?;
    let transition_radius = match side {
        ProfileSide::Internal => g.r2,
        ProfileSide::External => g.r1,
    };
    let cd = g.r1 + g.r2;

    // Centres of the two transition arcs, (u, v) = (axial, radial).
    let left_center = (-g.span, transition_radius);
    let right_center = (g.span, transition_radius);

    // A point halfway along each transition arc so the three-point arcs
    // follow the short tangent chain rather than the complementary arc.
    let end_angle = (g.ty - transition_radius).atan2(g.span * transition_radius / cd);
    let mid_angle = (-std::f64::consts::FRAC_PI_2 + end_angle) / 2.0;
    let left_transition = (
        left_center.0 + transition_radius * mid_angle.cos(),
        left_center.1 + transition_radius * mid_angle.sin(),
    );
    let right_transition = (
        right_center.0 - transition_radius * mid_angle.cos(),
        right_center.1 + transition_radius * mid_angle.sin(),
    );

    // Ordered (v, u) = (radial, axial).
    let raw: [[(f64, f64); 3]; 3] = [
        [
            (0.0, -g.span),
            (left_transition.1, left_transition.0),
            (g.ty, -g.tx),
        ],
        [(g.ty, -g.tx), (depth, 0.0), (g.ty, g.tx)],
        [
            (g.ty, g.tx),
            (right_transition.1, right_transition.0),
            (0.0, g.span),
        ],
    ];
    let arcs: Vec<[[Value; 2]; 3]> = raw
        .iter()
        .map(|arc| {
            arc.map(|(radial, axial)| {
                expression_point(radial, axial, depth, g.span, depth_param, span_param)
            })
        })
        .collect();
    Ok((arcs, g))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gl45_pitch4_geometry() {
        // GL45: b = 0.675 * 4 = 2.7, depth 1.35 -> R1 = 0.9882, R2 = 0.6
        let g = arc_geometry(2.7, 1.35, 4.0, ProfileSide::Internal).unwrap();
        assert!((g.r1 - 0.9882).abs() < 1e-9);
        assert_eq!(g.r2, 0.6);
        // span = sqrt((r1+r2)^2 - (depth-r1-r2)^2)
        let want = ((0.9882 + 0.6_f64).powi(2) - (1.35 - 0.9882 - 0.6_f64).powi(2)).sqrt();
        assert!((g.span - want).abs() < 1e-9);
    }

    #[test]
    fn arcs_are_expression_based() {
        let (arcs, _g) = profile_arcs(
            2.7,
            1.35,
            4.0,
            ProfileSide::Internal,
            "inner_depth",
            "inner_span",
        )
        .unwrap();
        assert_eq!(arcs.len(), 3);
        // Arc 2 reaches the internal groove root at x = -depth, y = 0.
        assert_eq!(arcs[1][1][0], json!("-inner_depth * 1.00000000"));
        assert_eq!(arcs[1][1][1], json!(0));
        // Arc 1 starts on the surface at u = -span.
        assert_eq!(arcs[0][0][0], json!(0));
        assert_eq!(arcs[0][0][1], json!("inner_span * -1.00000000"));
    }

    #[test]
    fn external_bead_uses_its_own_r1_r2_assignment() {
        let (female, female_geometry) =
            profile_arcs(2.7, 1.35, 4.0, ProfileSide::Internal, "depth", "span").unwrap();
        let (male, male_geometry) =
            profile_arcs(2.7, 1.35, 4.0, ProfileSide::External, "depth", "span").unwrap();

        assert_eq!(female.len(), 3);
        assert_eq!(male.len(), 3);
        assert!((female_geometry.span - male_geometry.span).abs() < 1e-12);
        assert_ne!(female[0][1], male[0][1]);

        for (side, geometry) in [
            (ProfileSide::Internal, female_geometry),
            (ProfileSide::External, male_geometry),
        ] {
            let (center_radius, transition_radius) = match side {
                ProfileSide::Internal => (geometry.r1, geometry.r2),
                ProfileSide::External => (geometry.r2, geometry.r1),
            };
            let central_center_r = 1.35 - center_radius;
            let transition_center = (-geometry.span, transition_radius);
            let tangent = (-geometry.tx, geometry.ty);
            let center_distance = |u: f64, v: f64| (u * u + v * v).sqrt();
            assert!(
                (center_distance(tangent.0, tangent.1 - central_center_r) - center_radius).abs()
                    < 1e-12
            );
            assert!(
                (center_distance(
                    tangent.0 - transition_center.0,
                    tangent.1 - transition_center.1
                ) - transition_radius)
                    .abs()
                    < 1e-12
            );
        }
    }
}
