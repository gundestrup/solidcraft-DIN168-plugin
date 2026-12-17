# solidcraft-DIN168-plugin

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![SolidCraft plugin](https://img.shields.io/badge/SolidCraft-plugin-blue)](https://github.com/tangency-labs/solidcraft)
[![Tested on SolidCraft](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fgundestrup%2Fsolidcraft-DIN168-plugin%2Fmain%2Fbadges%2Ftested-host.json)](scripts/test.sh)
[![GitHub release](https://img.shields.io/github/v/release/gundestrup/solidcraft-DIN168-plugin)](https://github.com/gundestrup/solidcraft-DIN168-plugin/releases)

A [SolidCraft](https://github.com/tangency-labs/solidcraft) command plugin
that builds parametric **DIN 168 GL round-thread** parts for laboratory
glassware — the coarse knuckle thread found on GL45 bottle necks, caps and
adapters. All 24 catalogue sizes GL8–GL125 are supported.

Two part topologies:

- **Ring adapter** — a coaxial sleeve with an internal (cap-side) thread
  on the bore and a male (glass-neck) bead on the outside. Used to reduce
  a large neck to a smaller cap size.
- **Cap / lid** — a deep skirt carrying the internal thread, closed by a
  top plate, with an optional male-thread neck, a standalone opening, or no
  opening at all (a closed cap).

Every generated part is an ordinary SolidCraft model: all dimensions stay
live parameters and nothing depends on the plugin after generation.

| Ring adapter (GL36 cap × GL45 neck) | Cap/lid (GL45 × GL32) |
| --- | --- |
| ![Ring adapter](images/ring.png) | ![Cap/lid](images/lid.png) |
| ![Ring, sectioned on the axis](images/ring-section.png) | ![Lid, sectioned on the axis](images/lid-section.png) |

The sectioned views show the two DIN tangent-arc profiles as built: the
female 30° internal thread uses R1 at the groove root with R2 transitions
(verified against the Duran drawing); the male 60° bead uses R2 at the
crest with R1 transitions (unverified — see Verification status).

## More models

Caps (internal thread, no neck) across the pitch families, an adapter
(cap with a raised male neck, large thread to small) and rings:

| Cap GL10 (P 2) | Cap GL16 (P 2.5) | Cap GL22 (P 3) |
| --- | --- | --- |
| ![Cap GL10](images/cap-GL10.png) | ![Cap GL16](images/cap-GL16.png) | ![Cap GL22](images/cap-GL22.png) |
| ![Cap GL10 section](images/cap-GL10-section.png) | ![Cap GL16 section](images/cap-GL16-section.png) | ![Cap GL22 section](images/cap-GL22-section.png) |

| Cap GL25×3.5 | Cap GL45 (P 4) | Adapter GL45 → GL32 |
| --- | --- | --- |
| ![Cap GL25x3.5](images/cap-GL25x3.5.png) | ![Cap GL45](images/cap-GL45.png) | ![Adapter GL45 to GL32](images/adapter-GL45-GL32.png) |
| ![Cap GL25x3.5 section](images/cap-GL25x3.5-section.png) | ![Cap GL45 section](images/cap-GL45-section.png) | ![Adapter GL45 to GL32 section](images/adapter-GL45-GL32-section.png) |

| Adapter GL32 → GL18 | Ring GL36 × GL45 | Ring GL25×3.5 × GL32 |
| --- | --- | --- |
| ![Adapter GL32 to GL18](images/adapter-GL32-GL18.png) | ![Ring GL36 GL45](images/ring-GL36-GL45.png) | ![Ring GL25x3.5 GL32](images/ring-GL25x3.5-GL32.png) |
| ![Adapter GL32 to GL18 section](images/adapter-GL32-GL18-section.png) | ![Ring GL36 GL45 section](images/ring-GL36-GL45-section.png) | ![Ring GL25x3.5 GL32 section](images/ring-GL25x3.5-GL32-section.png) |

## Built geometry vs the specification

`scripts/measure_built_parts.py` builds parts on the real kernel, exports
them as STL and measures diameters, lead and hand from the mesh. Measured
on SolidCraft 0.65.0 (default clearances 0.15 mm):

| Part | Female bore Ø / major Ø | Male core Ø / crest Ø | Lead, hand |
| --- | --- | --- | --- |
| Cap GL10 | 9.10 / 10.50 | – | 2.0, right |
| Cap GL16 | 14.85 / 16.52 | – | 2.5, right |
| Cap GL22 | 20.53 / 22.55 | – | 3.0, right |
| Cap GL25×3.5 | 23.19 / 25.55 | – | 3.5, right |
| Cap GL45 | 42.95 / 45.65 | – | 4.0, right |
| Adapter GL45 → GL32 | 42.95 / 45.65 | 28.95 / 31.35 | 4.0 / 4.0, right |
| Adapter GL32 → GL18 | 29.95 / 32.65 | 15.73 / 17.45 | 4.0 / 3.0, right |
| Ring GL36 × GL45 | 33.95 / 36.65 | 41.95 / 44.35 | 4.0 / 4.0, right |
| Ring GL25×3.5 × GL32 | 23.19 / 25.55 | 28.95 / 31.35 | 3.5 / 4.0, right |

Every figure equals the plugin's solved dimension to within 0.002 mm, and
the pitch matches the DIN pitch of each size (a wrong lead raises the
profile spread several-fold). Against the DIN bands: male core and crest
lie inside the published bands; the female bore and major diameter sit
**0.1 mm above the band maximum** only because of the default
`inner_clearance` of 0.15 mm — with `inner_clearance: 0` they equal the
band mid-values (e.g. Duran GL32: Ø29.65 / Ø32.35).

### What the diameters and heights mean

![Annotated GL45 to GL32 adapter section](images/adapter-GL45-GL32-annotated.png)

Blue is the cap side (internal GL45 thread), orange the neck side (external
GL32 thread). Regenerate with `scripts/make_annotated.py` (needs Pillow).

## Example designs

`examples/` holds ready-made parametric designs you can open in SolidCraft
without the plugin: `cap-GL45`, `cap-GL45-closed` (solid top, no opening), `adapter-GL45-to-GL32`, `ring-GL36-GL45`,
`cap-GL125` (pitch 5) and `duran-cap-GL32` (the Duran drawing reference) and
`duran-cap-GL32-closed` (the same cap with a solid top, see below).
Every dimension is a named parameter (`skirt_height`, `cap_wall`,
`inner_core_r`, …): open one, edit it in the Parameters panel and the part
rebuilds. They are regenerated by `scripts/make_examples.py`.

| Cap GL125 (pitch 5) | Cap GL125, sectioned |
| --- | --- |
| ![Cap GL125](images/cap-GL125.png) | ![Cap GL125, sectioned](images/cap-GL125-section.png) |

| Closed cap GL45 (`opening_diameter` 0) | Closed cap, sectioned |
| --- | --- |
| ![Closed cap GL45](images/cap-GL45-closed.png) | ![Closed cap GL45, sectioned](images/cap-GL45-closed-section.png) |

### Duran GL32 closed cap

`examples/duran-cap-GL32-closed.sc` is the Duran GL32 reference cap with a
solid top plate. Its thread follows the Duran drawing: bore 29.65 mm and
groove root 32.35 mm (both mid-band, inside the drawing's 29.45–29.85 and
32.15–32.55 mm bands), four starts at a 4 mm pitch (16 mm lead), a 21.8 mm
skirt plus a 2.2 mm plate for 24 mm overall, and a 38.2 mm barrel. Clearance
is zero so the diameters are drawing targets, not print-fit offsets; the
cams, ribs, lip seal and 40.9 mm envelope are not modelled. The matching
entry parameters are in `examples/duran-cap-GL32-closed.json` (paste them
into `din168.build-lid`).

| Duran GL32 closed cap | Closed cap, sectioned |
| --- | --- |
| ![Duran GL32 closed cap](images/duran-cap-closed.png) | ![Duran GL32 closed cap, sectioned](images/duran-cap-closed-section.png) |

## Entries

| Entry | Effect | Purpose |
| --- | --- | --- |
| `din168.catalogue` | read | Lists the GL sizes, bands and profile dims. |
| `din168.validate` | read | Checks a size pair / dims without building. |
| `din168.build-ring` | edit | Builds a ring adapter (`inner_id`/`outer_id`). |
| `din168.build-lid` | edit | Builds a cap, optionally with an `outer_id` neck. |

Key parameters: `inner_id` / `outer_id` (catalogue ids), `inner_starts` /
`outer_starts` (1–8), `inner_clearance` / `outer_clearance` (print-fit
radial adjustments, mm), plus per-topology sizes (`skirt_height`,
`plate_thickness`, `cap_wall`). Set `with_neck` to false for a standalone
cap and use `opening_diameter` for its top-plate opening; set it to `0` for a
closed cap with a solid top plate (a storage lid).

### Heights follow the threads

The bead-carrying walls — the ring body and, when enabled, the lid's neck
riser — are dimensioned **by thread turns**, the way real glassware is
proportioned:

- defaults are automatic: **1.5 bead turns** on sizes up to GL45,
  **2 turns** above, so a GL10 ring comes out short and a GL125 one tall;
- `outer_turns` / `riser_turns` set an exact turn count and derive the
  height from it (`2 x tangent half-width + turns x lead`);
- or set `height` / `riser_height` in mm for a custom wall — the value
  snaps UP to the next half-turn boundary so the bead always ends cleanly
  (the adjustment is reported in the reply's warnings).

The bead's helix also floors itself to half-turn boundaries parametrically,
so editing the height in the built design afterwards can never reintroduce
a mid-face termination. The lid skirt is the exception: it stays a plain
mm height with a minimum of two pitches so the groove has two full turns
of engagement.

### Duran GL32 cap reference

`DURAN 292391907.pdf` (not in this repo; it lives in the research repo
`tools/DIN168-3d`) is the dimensional reference for the cap side. Its
GL32 drawing specifies four starts at 4 mm pitch, 21.8 mm of female thread
engagement, a 24 mm overall cap shell, a 38.2 ± 0.3 mm barrel dimension,
a 40.9 ± 0.2 mm maximum envelope and a 12.75 mm opening. The shell height
is represented by a 21.8 mm skirt plus a 2.2 mm top plate.

`tests/build-duran-lid.json` exercises these dimensions through the real
kernel as a standalone cap (`with_neck: false`). It models the 38.2 mm
barrel, 24 mm height, and 12.75 mm opening. From the GL32 groove-root
midpoint diameter of 32.35 mm, `cap_wall` is 2.925 mm to reach the
38.2 mm barrel. The separate 40.9 mm maximum envelope comes from local
features, not a uniformly enlarged barrel; it is recorded as a drawing
reference but is not asserted as this model's bounding box.

The GL32 internal core and groove-root diameters use catalogue mid-band
values (29.65 and 32.35 mm), both inside the drawing's 29.45–29.85 and
32.15–32.55 mm bands. The regression sets `inner_clearance` to zero so
these are drawing targets, not print-fit offsets. The eight holding cams,
40 exterior ribs, lip seal, and other local details are not modelled.

| Duran cap exterior | Duran cap section |
| --- | --- |
| ![Duran GL32 cap](images/duran-cap.png) | ![Duran GL32 cap, sectioned](images/duran-cap-section.png) |

## Using the plugin

Each entry surfaces as an MCP tool (`din168.<entry>`) and, for the build
entries, a button in the Model ribbon's Plugins group. The dialog's
fields carry tooltips, fold into sections and link here for help.

Typical flow — check before you build:

1. `din168.catalogue` — no parameters; returns the 24 sizes with their
   bands, derived profile dims and the construction rules.
2. `din168.validate` — solves a selection and reports every dimension
   without touching the design:

   ```json
   {"topology": "lid", "inner_id": "GL45", "outer_id": "GL32"}
   ```

   Replies `{ok: true, dimensions: {inner_bore_r, outer_crest_r, …}}` or
   `{ok: false}` with a named reason (e.g. a skirt shorter than two
   thread pitches).
3. `din168.build-ring` / `din168.build-lid` — same parameters; runs in
   the open design as one undo step. A GL45 cap for a GL32 neck is
   simply `{"inner_id": "GL45", "outer_id": "GL32"}` — everything else
   has a working default.

Parts are built standing on the XY plane at the origin, Z up, in
millimetres. Every modelled length becomes a named SolidCraft parameter
(`adapter_height`, `skirt_height`, `cap_wall`, …), so the part stays
fully editable after the plugin exits — change a parameter and the
timeline rebuilds it.

### Fit and clearances

Dimensions are solved from the mid-band diameters. The two clearance
parameters shift the fit without changing the thread form:

- `inner_clearance` (default 0.15 mm) opens the internal bore beyond the
  GL core mid-band — the cap side's running clearance.
- `outer_clearance` (default 0.15 mm) reduces the male bead depth below
  mid-band — the glass side's running clearance.

Set both to 0 for the mid-band drawing dimensions, or raise them to
compensate for a specific printer or a loose fit. A fit offset is not a
DIN/Duran drawing dimension. The internal clearance moves the bore and full
groove outward, so the reported groove root and remaining ring ligament
include that clearance. Ring ligaments and lid skirt walls must remain at
least 1.5 mm.

### Working alongside `solid.thread`

The built-in `solid.thread` command puts a standard-series **Thread
feature** on a cylindrical face — cosmetic or modelled — reported by
`model.threads` and drawn with the proper callout. Use it for any of its
31 catalogue series (ISO M, Rd knuckle, Tr, NPT, …); a GL thread it
cannot express, which is what this plugin is for.

A plugin-built GL thread is a swept solid, not a Thread feature: it is
real kernel geometry (measurable, exportable, printable) but does not
appear in `model.threads` and gets no drawing callout. The two
mechanisms mix freely in one design — build the DIN 168 part with the
plugin, then apply native threads to the design's other cylindrical
faces (a metric mounting boss, say) as usual.

## DIN 168 definitions

A GL size is designated by the maximum external (male) diameter in mm —
`GL 45` fits a 45 mm bottle neck. Threads are single-start, right-hand,
with the round (knuckle) tangent-arc profile:

- profile width **b = P·k** — k = 0.7 (P ≤ 2), 0.675 (P < 5), 0.6 (P ≥ 5)
- profile depth **t = b/2**
- root/bead radius **R1 = 0.366·b**, transition radius **R2** per pitch
  family (0.3 / 0.4 / 0.5 / 0.6 / 0.8 for P ≤ 2 / ≤ 2.5 / ≤ 3.5 / ≤ 4 / > 4)
- flank angles: 60° male, 30° internal

Diameter bands `[max, min]` per DIN 168-1 (via the secondary tables cited
in `NOTICE`); `din168.catalogue` returns them plus each size's profile
dimensions.

| Size | Pitch | Male outer | Male core | Internal outer | Internal core |
| --- | --- | --- | --- | --- | --- |
| GL8 | 2.0 | 8.0–7.65 | 6.6–6.25 | 8.3–8.1 | 6.9–6.7 |
| GL10 | 2.0 | 10.0–9.65 | 8.6–8.25 | 10.3–10.1 | 8.9–8.7 |
| GL12 | 2.0 | 12.0–11.65 | 10.6–10.25 | 12.3–12.1 | 10.9–10.7 |
| GL14 | 2.5 | 14.0–13.6 | 12.32–11.92 | 14.35–14.1 | 12.67–12.42 |
| GL16 | 2.5 | 16.0–15.6 | 14.32–13.92 | 16.35–16.1 | 14.67–14.42 |
| GL18 | 3.0 | 18.0–17.5 | 15.98–15.48 | 18.4–18.1 | 16.38–16.08 |
| GL20 | 3.0 | 20.0–19.5 | 17.98–17.48 | 20.4–20.1 | 18.38–18.08 |
| GL22 | 3.0 | 22.0–21.5 | 19.98–19.48 | 22.4–22.1 | 20.38–20.08 |
| GL25x3.0 | 3.0 | 25.0–24.5 | 22.98–22.48 | 25.4–25.1 | 23.38–23.08 |
| GL25x3.5 | 3.5 | 25.0–24.5 | 22.64–22.14 | 25.4–25.1 | 23.04–22.74 |
| GL28 | 3.0 | 28.0–27.5 | 25.98–25.48 | 28.4–28.1 | 26.38–26.08 |
| GL32 | 4.0 | 32.0–31.3 | 29.3–28.6 | 32.55–32.15 | 29.85–29.45 |
| GL36 | 4.0 | 36.0–35.3 | 33.3–32.6 | 36.55–36.15 | 33.85–33.45 |
| GL40 | 4.0 | 40.0–39.3 | 37.3–36.6 | 40.55–40.15 | 37.85–37.45 |
| GL45 | 4.0 | 45.0–44.3 | 42.3–41.6 | 45.55–45.15 | 42.85–42.45 |
| GL50 | 4.0 | 50.0–49.2 | 47.3–46.5 | 50.8–50.3 | 48.1–47.6 |
| GL56 | 4.0 | 56.0–55.2 | 53.3–52.5‡ | 56.8–56.3 | 54.1–53.6 |
| GL63 | 5.0 | 63.0–62.0 | 60.0–59.0 | 64.0–63.4 | 61.0–60.4 |
| GL70 | 5.0 | 70.0–69.0 | 67.0–66.0 | 71.0–70.4 | 68.0–67.4 |
| GL80 | 5.0 | 80.0–79.0 | 77.0–76.0 | 81.0–80.4 | 78.0–77.4 |
| GL90 | 5.0 | 90.0–89.0 | 87.0–86.0 | 91.0–90.4 | 88.0–87.4 |
| GL100 | 5.0 | 100.0–98.8* | 97.0–95.8 | 101.0–100.4 | 98.0–97.4 |
| GL112 | 5.0 | 112.0–110.8 | 109.0–107.8† | 113.0–112.4 | 110.0–109.4 |
| GL125 | 5.0 | 125.0–123.8 | 122.0–120.8 | 126.0–125.4 | 123.0–122.4 |

\* Both source tables print GL100's male outer band as 100.0–89.8, which is
impossible (negative thread depth). Modelled as 100.0–98.8.
† Sources print GL112's male core as 109.0–108.8; modelled as 109.0–107.8 so
the thread depth is the DIN c = b/2 = 1.5 mm.

‡ Sources print GL56's male core as 53.3–52.6; the DIN table's tolerance
column (0/−0.8, as GL50) gives 53.3–52.5.

All three corrections are confirmed by the tolerance columns of a third
source that reproduces the DIN 168 table (ModelsCAD), not by DIN 168-1
itself; the printed values stay under `published` in the catalogue and
builds warn.

### Verification status

- **Build coverage:** `validate` accepts all 24 sizes as a cap, all 275
  large→small adapter pairs and 248 of 275 ring pairs (the other 27 are
  neighbouring sizes whose wall would be under 1.5 mm). Real-kernel builds
  were measured for pitches 2, 2.5, 3, 3.5 and 4 (caps, adapters, rings).
  Pitch-5 caps and adapters (GL63–GL125) build too; they failed until the
  groove cutter's profile was moved off the bore surface (see CHANGELOG).
- **Diameters and pitches:** match the BAER and micro-components tables and
  the tolerance columns of the DIN 168 table as reproduced by ModelsCAD;
  GL28/32/40/45 also match SCAT's measured values. None of these is DIN
  168-1 itself.
- **Cross-check with a third-party generator:** the
  [GL threads generator on Printables](https://www.printables.com/model/533893-gl-threads-generator) (StenM, GPL v3, tuned for FDM
  printing) defines GL14, GL18, GL25, GL32, GL45 and GL80 in its SCAD source.
  Its pitches equal the catalogue's for GL14–GL32; its crest diameters are
  within 0.1–0.3 mm of the bands; its core diameters differ from the
  bands by up to ~0.2 mm in both directions and its internal bores are
  0.3–0.65 mm wide for print clearance. Two pitches are print-tuned (GL45
  4.3 instead of 4, GL80K 5.4 instead of 5), and it models Duran GL80 with
  3 starts at 5 mm pitch (lead 15, set `inner_starts: 3`) against the
  catalogue's single start. Nothing in it contradicts the catalogue; it is a
  plausibility check, not a dimensional authority, and no code or geometry
  was taken from it.
- **Male (bead) profile: unverified.** The plugin puts the small radius R2
  on the bead crest and R1 on the transitions at the core. The ModelsCAD
  figure and the original Python generator suggest the opposite (R1 at the
  crest), and no available drawing covers the male side. Diameters and
  depth are unaffected; only the bead's crest/foot shape is in question.
  Treat the male bead as a close approximation until it is checked against
  a measured part or DIN 168-1.
- **Male depth default:** 1.2 mm for GL32 (mid-band diameters minus
  `outer_clearance`, 0.15 mm), against the DIN 1.35 mm. Set
  `outer_clearance` to 0 for the DIN depth.

## Why not SolidCraft's native `solid.thread`

The kernel's thread catalogue covers the knuckle series Rd (DIN 405) and
a Custom series (V / trapezoidal / Acme / buttress / square profiles) —
neither can express DIN 168's tangent-arc GL profile or its size table, so
the plugin sweeps the profile itself. See `AGENTS.md` for the kernel
constraints that construction relies on.

## Install

**From a release** (once published): in **Preferences › Plugins** choose
**Install from URL…**, paste `gundestrup/solidcraft-DIN168-plugin` (or
`https://github.com/gundestrup/solidcraft-DIN168-plugin`, optionally
`/releases/tag/v0.3.1`), and review the package. New releases are then
offered in-app automatically (the manifest's `updates.github`).

**From source**: build the release package, then install
`dist/din168.zip` (or the `dist/din168/` folder) via the plugin install
flow.

```sh
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"   # brew rustup is keg-only
scripts/build.sh
```

Requires the stable Rust toolchain with `wasm32-unknown-unknown` and
`wasm-tools` (`brew install rustup wasm-tools`).

Requires SolidCraft 0.66.0 or newer (`min_host_version`), the host the 0.3.0
test suite ran on (see the badge above and `CHANGELOG.md`).

## Develop

```sh
scripts/lint.sh     # rustfmt, clippy -D warnings, shellcheck, markdownlint
scripts/build.sh    # wasm component -> dist/din168/ + dist/din168.zip
scripts/check.sh    # solidcraft-cli plugin check dist/din168
scripts/test.sh     # plugin suite + Duran hole/plate geometry check
scripts/release.sh v0.3.1   # verify + publish a GitHub release
cargo test          # host-side unit tests (profile/plan math)
cargo run --release --bin dump_plan -- lid GL45 GL32 \
  | solidcraft-cli eval /dev/stdin --quiet          # fast geometry probe
```

The plugin test suite covers every catalogue size: `tests/dims-*.json`
asserts all 24 sizes' solved dimensions in both roles (internal thread
and male neck), generated by `scripts/gen_dimension_cases.py` which
recomputes expected values from the published table. Hand-written pitch
build cases add fixed, hand-calculated dimension checks and real-kernel
closed-body bounds for pitches 2, 2.5, 3, 3.5, and 5 mm, alongside the
existing 4 mm cases. These additional values check the implementation
against the table formulas; they are not independent manufacturer drawings.
The test script also checks the Duran cap opening's measured diameter,
depth, and position with `inspect.holes`.

## References

- [DIN 168-1:1998-04](https://www.dinmedia.de/en/standard/din-168-1/3361471)
  — the standard itself (Knuckle threads, Part 1: for glass containers;
  thread sizes). DOI [10.31030/7432144](https://doi.org/10.31030/7432144).
- [Round Thread DIN 168](https://www.gewindebohrer.de/en/service/thread-standards/round-thread-din-168)
  — BAER Tools' published dimension table (secondary source).
- [Knuckle Thread DIN 168](https://micro-components.com/resources/threads/knuckle-thread-din-168/)
  — micro-components' table, agrees row-for-row with BAER's.
- [GL threads generator](https://www.printables.com/model/533893-gl-threads-generator)
  — StenM's printable GL thread models (GPL v3), used only to cross-check
  dimensions and pitches.
- [ModelsCAD DIN 168](https://modelscad.com/thread/thread-page26-eng)
  — the table as basic size + tolerance; used for the GL56/GL100/GL112
  corrections.
- [SolidCraft plugins](https://github.com/tangency-labs/solidcraft/blob/main/docs/plugins.md)
  and the [plugin writing guide](https://github.com/tangency-labs/solidcraft/blob/main/docs/book/src/dev/plugins.md)
  — the plugin contract this is built against.

## Licence

Licensed under the [MIT licence](LICENSE) — see `NOTICE` for provenance.
Dimension data derives from published DIN 168 tables, not from the DIN
standard document itself.
