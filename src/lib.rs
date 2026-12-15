//! DIN 168 GL round-thread parts builder for SolidCraft.
//!
//! Entries (see plugin.json):
//! * `din168.catalogue` — lists the DIN 168 GL sizes and their bands;
//! * `din168.validate` — checks a size pair/topology, changes nothing;
//! * `din168.build-ring` — generates a coaxial adapter;
//! * `din168.build-lid` — generates a cap with a male-thread neck.
//!
//! The generated part is an ordinary SolidCraft model: every dimension stays
//! a live parameter and nothing in the design depends on this plugin
//! afterwards. The selection is also stored via `storage.set` for future
//! `inspect`/`rebuild` entries.

pub mod catalogue;
pub mod entry;
pub mod plan;
pub mod profile;

#[cfg(target_arch = "wasm32")]
mod plugin;
