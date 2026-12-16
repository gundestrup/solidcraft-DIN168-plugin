# Changelog

All notable changes to this plugin are documented here. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html);
the GitHub release notes for each tag mirror its section.

## [0.2.0] — 2026-12-15

First tagged release (0.1.0 below was never tagged or published; it is
the internal baseline). Verified with SolidCraft 0.65.0; the tested host
version is also published as a README badge, restamped by `scripts/test.sh`.

### Changed

- `min_host_version` raised from 0.61.0 to 0.65.0, the only host the 0.2.0
  suite was run on.

### Changed — licence

- 0.2.0 was published as `MIT OR Apache-2.0`; the Workshop accepts only a
  single SPDX id that matches GitHub's detected licence file, so the project
  is now plain `MIT` (`LICENSE`; `LICENSE-APACHE` removed). Copies already
  obtained under 0.2.0 keep their dual terms.

### Known limitations

- The male (bead) thread profile is unverified: R2 on the crest and R1 on
  the core transitions, whereas the ModelsCAD figure and the original
  Python generator suggest R1 at the crest. The cap (internal) side is
  verified against the Duran GL32 drawing. See README "Verification
  status".

### Fixed — pitch-5 caps and large caps

- The internal groove cutter's two surface endpoints lay exactly on the bore
  cylinder its helix runs on, so the swept cut's boolean met the bore along
  coincident edges and the kernel refused it ("intersection loop is left
  open", "proto edges overlap"), worse with radius. The endpoints now start
  0.05 mm inside the bore, as the external bead already did. GL63, GL80,
  GL100 and GL125 caps and a 22 mm pitch-5 ring build as closed solids
  (regression cases added). Same mechanism as tangency-labs/solidcraft#29376.

### Fixed — catalogue data

- GL100 male outer band: both source tables print `100.0–89.8`, an
  impossible band (negative thread depth, so GL100 could not be a male
  thread). Modelled as `100.0–98.8` (DIN depth c = b/2 = 1.5 mm).
- GL112 male core band: printed `109.0–108.8` gave a 1.25 mm depth;
  modelled as `109.0–107.8` (1.5 mm).
- GL56 male core band: printed `53.3–52.6`; the DIN table's tolerance
  (0/−0.8, as GL50) gives `53.3–52.5`.
- All three follow the tolerance columns of the DIN 168 table as
  reproduced by ModelsCAD, are flagged `CORRECTED` in the entry's `note`
  (so builds warn), and keep the printed values under `published`.

### Added

- Cross-check against StenM's GL threads generator on Printables
  (GPL v3; dimensions and pitches only, nothing copied) recorded in the
  README, NOTICE and catalogue `sources`; no catalogue value changed.
- `build-lid` can omit the male neck with `with_neck: false`; the standalone
  cap uses `opening_diameter`. The existing neck-on default is unchanged.
- The real-kernel Duran GL32 regression now distinguishes the 38.2 mm barrel
  from the 40.9 mm maximum envelope; holding cams, exterior ribs, and the lip
  seal remain out of scope.
- Fixed-value real-kernel regressions cover non-4 mm pitches from 2 to
  5 mm, checking kernel geometry and calculated dimensions.

## [0.1.0] — 2026-12-13 (internal baseline, untagged)

First release. Installs from `gundestrup/solidcraft-DIN168-plugin`
(Install from URL) and offers in-app updates from GitHub releases.
Verified with SolidCraft 0.61.0 (`min_host_version`).

### Added

- `din168.build-ring` / `din168.build-lid` — build ring adapters and
  cap/lid adapters as real kernel geometry; every dimension stays a live
  SolidCraft parameter after the plugin exits.
- `din168.validate` — solve a size pair + fit parameters and report all
  derived dimensions without building.
- `din168.catalogue` — the 24 DIN 168 GL sizes (GL8–GL125) with their
  diameter bands, derived profile dimensions and construction rules.
- DIN 168 tangent-arc profile from the published dimension tables:
  width b = P·k, R1 = 0.366·b, pitch-familied R2; mid-band diameters with
  user clearances; single or multi-start.
- Entry dialogs with field tooltips, collapsible sections, help links
  and descriptive Run labels.
- Repeat builds in one design are namespaced (`_2`, `_3`, …): every
  parameter name, expression reference and feature/body name is tagged
  from a per-design instance counter kept in plugin storage, so a second
  DIN 168 part never collides with the first one's live params. Every
  cut/join/hole also names its own body in `targets` — two parts sit at
  the same origin, and untargeted booleans fused the second into the
  first after ~an hour of coincident-surface kernel work. Tested
  end-to-end by `tests/build-second-instance.json` (the `design` case
  field loads `tests/one-ring.sc`, a saved one-part design) and by the
  host-side `tests/entries.rs`.
- Cancelling a build now stops it: the wasm host checks
  `control::cancelled()` before every host command.
- Entry logic moved out of the wasm glue into `src/entry.rs` behind a
  `Host` trait (`src/plugin.rs` only forwards `commands::run` /
  `control::progress`), so the full run — parameter parsing, the
  storage instance count, the command loop — builds and tests natively
  and rust-analyzer sees it. `tests/entries.rs` exercises it against a
  recording mock that also refuses any command `plugin.json` does not
  whitelist.
- 55-case plugin test suite: per-size spec-dimension coverage for all
  catalogue entries in both thread roles (generated by
  `scripts/gen_dimension_cases.py`), kernel-measured build assertions,
  and expected-failure cases for known spec anomalies (GL100 as a male
  thread).
