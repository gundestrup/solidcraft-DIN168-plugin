//! DIN 168-1 GL round-thread catalogue, embedded at build time.
//!
//! Bands are published `[max, min]` diameter pairs in mm. The catalogue keeps
//! published values verbatim; anomalies are flagged in `note`, never fixed.

use serde::Deserialize;
use std::sync::OnceLock;

const CATALOGUE_JSON: &str = include_str!("../data/din168-catalogue.json");

/// A published diameter band, `[max, min]` in mm.
pub type Band = [f64; 2];

#[derive(Debug, Clone, Deserialize)]
pub struct ThreadSide {
    /// Major / outer diameter band.
    pub outer: Band,
    /// Minor / core diameter band.
    pub core: Band,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Size {
    pub id: String,
    pub designation: String,
    /// GL designation number: the nominal external diameter in mm.
    pub nominal: f64,
    pub pitch: f64,
    #[serde(default = "one")]
    pub starts: u32,
    /// Glass-side (male/external) thread bands.
    pub male: Option<ThreadSide>,
    /// Cap-side (internal) thread bands.
    pub internal: Option<ThreadSide>,
    pub comment: Option<String>,
    /// Data-quality caveat carried over from the published source.
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Catalogue {
    /// The DIN 168 profile construction rules, carried through verbatim.
    profile: serde_json::Value,
    /// The standard record and the published tables the data derives from.
    sources: serde_json::Value,
    sizes: Vec<Size>,
}

fn one() -> u32 {
    1
}

fn catalogue() -> &'static Catalogue {
    static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        serde_json::from_str::<Catalogue>(CATALOGUE_JSON)
            .expect("embedded din168-catalogue.json must parse")
    })
}

/// The DIN 168 profile construction rules from the catalogue header.
pub fn profile_rules() -> &'static serde_json::Value {
    &catalogue().profile
}

/// The standard record and the published tables the data derives from.
pub fn sources() -> &'static serde_json::Value {
    &catalogue().sources
}

/// All DIN 168 catalogue entries, parsed once.
pub fn sizes() -> &'static [Size] {
    &catalogue().sizes
}

/// Look up an entry by its catalogue id (`GL25x3.0`, not `GL25`).
pub fn find(id: &str) -> Option<&'static Size> {
    sizes().iter().find(|s| s.id == id)
}

/// Mid-band value of a `[max, min]` band — the modelling target.
pub fn mid(band: &Band) -> f64 {
    (band[0] + band[1]) / 2.0
}

/// DIN profile-width factor k for a pitch: `b = P·k`.
pub fn k_for_pitch(pitch: f64) -> f64 {
    if pitch <= 2.0 {
        0.7
    } else if pitch < 5.0 {
        0.675
    } else {
        0.6
    }
}

/// DIN tabulated transition radius R2 for a pitch family.
pub fn r2_for_pitch(pitch: f64) -> f64 {
    if pitch <= 2.0 {
        0.3
    } else if pitch <= 2.5 {
        0.4
    } else if pitch <= 3.5 {
        0.5
    } else if pitch <= 4.0 {
        0.6
    } else {
        0.8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_is_complete() {
        let s = sizes();
        assert_eq!(s.len(), 24);
        for size in s {
            assert!(size.male.is_some(), "{} missing male bands", size.id);
            assert!(
                size.internal.is_some(),
                "{} missing internal bands",
                size.id
            );
            assert!(size.pitch > 0.0);
        }
        assert!(find("GL25x3.0").is_some());
        assert!(find("GL25x3.5").is_some());
        assert!(find("GL25").is_none());
        assert!(find("GLS80").is_none());
    }

    #[test]
    fn profile_tables() {
        assert_eq!(k_for_pitch(2.0), 0.7);
        assert_eq!(k_for_pitch(4.0), 0.675);
        assert_eq!(k_for_pitch(5.0), 0.6);
        assert_eq!(r2_for_pitch(4.0), 0.6);
        assert_eq!(r2_for_pitch(6.0), 0.8);
    }
}
