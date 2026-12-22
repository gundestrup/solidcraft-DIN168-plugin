# Upstreaming DIN 168 round threads into SolidCraft

Status: preparation. No round-thread issue or PR is open upstream yet; the
related helix work is listed under [Related upstream work](#related-upstream-work).
Process facts below come from upstream's `CONTRIBUTING.md` and
`docs/threads.md` (read 2026-12-15, `docs/threads.md` rechecked 2026-12-22
at upstream `f22d36a470`: a modelled knuckle thread is still refused and a
groove is still a polygon); recheck them before acting.

## Where DIN 168 would live upstream

- Threads are one service: the kernel's thread catalogue
  (`solidcore/crates/solidcore-threads`), read by `crates/doc`
  (`thread_forms.rs`, `eval_thread.rs`). There is no second table of sizes.
- `docs/threads.md` states that a knuckle thread's round form "is no
  polygon: it can only be cosmetic, and a modelled one is refused". The
  catalogue's knuckle series (Rd, DIN 405) is cosmetic only and refuses a
  tip. Groove cutting works from a polygon section.
- So DIN 168 is not "add a table". It needs arc-bearing modelled thread
  profiles first. DIN 405 Rd would benefit from the same work.
- Upstream's split: kernel operations go in `solidcore/`; feature and
  product maths (including "gear and thread tables") go in a
  `crates/feature-<name>` crate that reaches the kernel only through
  `kernel-api`. A new `kernel-api` entry needs a maintainer told first.

## Process (upstream rules)

1. Open a GitHub issue first (bigger than a bug fix). Title it as the
   capability, not the standard: *arc-bearing (round) modelled thread
   profiles, with DIN 168 GL as the first user*. Draft below.
2. Claim it with a draft PR titled `<summary> (#N)` (an empty
   `claim: #N` commit is fine); the lowest-numbered open PR wins. Push at
   least every 72 hours or the claim can be taken over.
3. Talk to a maintainer on the issue or Discord before touching
   `kernel-api`.
4. One topic per PR. A pure-move commit, then the glue. Run
   `cargo xtask ci` (plus `cargo xtask perf --area <area>` for geometry
   changes) before pushing.
5. Maintainers add `approved-for-ci` and `ready to merge`; contributors do
   not merge. CodeRabbit threads must be resolved.
6. Tests expected: catalogue, hostile-input (no panic or hang for any
   public function), geometry, and kernel cases under
   `solidcore/crates/solidcore/tests/kernel_cases/<area>/`.
7. Every dependency and asset must be original or openly licensed, with
   its row in the attribution files. Contributions are `MIT OR Apache-2.0`;
   no GPL/LGPL/AGPL material.

## What this plugin already gives upstream

- A reviewed catalogue of 24 GL sizes with provenance and `published`
  vs. corrected values (`data/din168-catalogue.json`).
- A tangent-arc profile construction (`src/profile.rs`) with unit tests,
  verified on the internal side against the Duran GL32 drawing.
- A real-kernel proof that the helical sweep of that profile builds closed
  solids (68 `plugin test` cases, GL8–GL125, plus a parametric rebuild
  check) — i.e. the geometry is achievable with existing sweeps.
- Golden vectors (below) for an upstream test.

## Related upstream work

Upstream issue #29376 (the plugin author's report: a helical bead joined to a
cylinder fails after a parameter change) is the plugin's thread path failing
in the kernel. It has two parts, kept apart:

- **Equation-curve refit, PR #35827** (open, in review). A 3D equation curve
  a parameter change takes out of its tolerance is fitted again, as a new
  curve is, unless a constraint or a feature names one of its fit points.
  This fixes the plugin's rebuild after a size edit (core radius 40 mm). It
  does not touch `solid.thread`: catalogue threads are cut with the exact
  screw sweep, not an equation curve.
- **Exact screw sweep along a helix**, local branch `sweep-exact-helix`
  (`544885dff6`, not pushed, a separate PR still to come). A sweep along a
  helix with the profile's turn fixed by its axis sweeps the helix's exact
  screw motion, whatever the profile. That is the kernel motion an
  arc-bearing modelled groove would use, so it is the evidence for question
  1 of the draft issue. Its result against this plugin's suite is recorded
  below.

### Plugin suite on the exact screw sweep

Run 2026-12-22 with plugin 0.3.1 (`dist/din168/din168.wasm`) on a
`solidcraft-cli` 0.69.0 built from `sweep-exact-helix` at `544885dff6`
(based on upstream `29e50f5f1c`; it does not contain PR #35827):

| Check | Result |
| --- | --- |
| `plugin check` | no problems |
| `plugin test --require-cases` (68 cases: 48 dimension, 4 validate/error, 16 real-kernel builds incl. GL80, GL125, pitches 2–5, two-turn ring, second instance) | 68 passed, 0 failed |
| `scripts/check_duran_geometry.py` | Ø12.75 mm opening through the 2.20 mm plate at z = 24.00 mm: pass |
| `scripts/check_parametric_rebuild.py` (skirt, plate, wall, clearance, core radius 30 and 12 mm) | 6 passed, 0 failed |

The plugin's sweeps keep the profile's turn to `[0,0,1]` with no twist,
scale or rails, so on this branch each equation-curve helix is taken as the
kernel's exact helix and swept by its screw motion: the suite exercises the
new path, not the spline one. `badges/tested-host.json` was not changed: the
badge records released hosts only.

## Golden test vectors (Duran GL32, 0668012-GZA-0GL32-A)

The drawing is the authority for the internal thread and cap. The plugin's
`tests/build-duran-lid.json` encodes these.

| Item | Value |
| --- | --- |
| Thread | DIN 168 GL32 × 4, 4 starts, right hand |
| Internal core Ø | 29.45 +0.4 (band 29.45–29.85) |
| Internal major Ø | 32.15 +0.4 (band 32.15–32.55) |
| Root / transition radii | R0.99 (R1 = 0.366·b, b = 2.7) / R0.6 |
| Flank angle (internal) | 30° |
| Pitch / lead | 4 mm / 16 mm |
| Engagement + plate | 21.8 + 2.2 = 24 mm |
| Opening | Ø12.75 ±0.1 |
| Barrel | Ø38.2 ±0.3 |

Out of scope in the drawing: Ø40.9 envelope, 8 holding cams, 40 ribs,
lip seal, Ø21 step.

## Readiness checklist

| Item | State |
| --- | --- |
| Plugin builds, passes `plugin check` and 68 real-kernel cases | Done |
| Internal profile and diameters vs. Duran drawing | Done |
| Diameters/pitches vs. BAER, micro-components, ModelsCAD, SCAT, StenM's Printables generator (plausibility only, GPL v3, nothing copied) | Done (secondary sources; GL56/GL100/GL112 corrected from the tolerance columns) |
| Built geometry measured against the specification (diameters, lead, hand) | Done — `scripts/measure_built_parts.py`, see README |
| Verify catalogue against DIN 168-1 itself | Not possible here (paid standard). Stated plainly in README/NOTICE/catalogue; ask a maintainer or the reviewer with access to confirm |
| Male (bead) crest/foot radii: R2/R1 or R1/R2 | **Open, documented** — README "Verification status"; resolve with a measured part or DIN 168-1. Practical evidence (2026-12): a printed GL36 cap and a printed GL36→GL45 adaptor fit a real GL36 bottle; a printed GL45 cap on the printed adaptor is being tried. Fit is not a measurement, so the item stays open |
| Source licensing of catalogue numbers | Handled: only dimensions/rules are used, with provenance in `NOTICE` and the catalogue `sources`; the DIN text is not copied. Say so in the PR |
| Licence | `MIT` (single SPDX id, as the Workshop requires). Upstream contributions are `MIT OR Apache-2.0`: contributing code upstream means offering it under those terms, which the MIT-licensed plugin allows |
| Code authorship/AI-assistance statement for the PR | Drafted below |
| Upstream issue opened | Not started (waiting on the open items above) |
| Kernel path for a round groove | #29376: refit in PR #35827 (review); exact screw sweep on `sweep-exact-helix` (local), plugin suite result above |
| `GLS80` (3 starts, lead 15) and `GL25` pitch variants decided | `GL25x3.0`/`GL25x3.5` are separate ids; `GLS80` is out of the 24-size scope |
| Plastic S/B threads | Out of scope (separate proposal) |

Suggested authorship statement for the issue/PR: "Developed with AI
assistance (Claude Code). I reviewed the code and ran the plugin test
suite and real-kernel measurements myself. Contributed under
the upstream project's terms (`MIT OR Apache-2.0`); dimensions come from published tables (see
`NOTICE`), no standard text is copied."

## Draft issue text

> **Arc-bearing modelled thread profiles (round/knuckle), with DIN 168 GL
> as the first user**
>
> `docs/threads.md` says a knuckle thread's round form can only be
> cosmetic, because groove cutting works from a polygon section. DIN 168
> (GL glass-container threads, GL8–GL125) and DIN 405 Rd are both round
> profiles. DIN 168's profile is three tangent circular arcs (b = P·k,
> c = b/2, R1 = 0.366·b, R2 tabled per pitch; 30° internal, 60° external).
>
> I have a working command plugin
> (`gundestrup/solidcraft-DIN168-plugin`, MIT) that builds these threads
> with the existing helical `solid.sweep`, with 24 sizes and real-kernel
> tests, and a Duran GL32 cap as a golden reference. I'd like to ask:
>
> 1. Is generalising the groove section from a polygon to an arc-bearing
>    loop (`Loop2`/`Region2`) the right direction?
> 2. Should external round threads be a cut groove or a joined bead (the
>    plugin joins a bead, since a cut leaves a wrong shape)?
> 3. Where should the catalogue entries and profile maths live
>    (`crates/feature-*` vs. the thread catalogue)?
>
> The plugin's thread path is the subject of #29376: the equation-curve
> rebuild is fixed in #35827, and I have a kernel change, not yet proposed,
> that sweeps a profile along a helix by the helix's exact screw motion,
> arcs included. The plugin's 68 cases (GL8–GL125, pitches 2–5) and its
> parametric rebuild check pass on it.
>
> Data caveats: sizes come from secondary tables (BAER,
> micro-components, ModelsCAD, SCAT), not DIN 168-1; three printed values
> were corrected from the table's tolerance columns.

## Sequence

1. Resolve the open items (DIN 168-1 check, male profile, licence).
2. Post the issue; wait for maintainer direction on 1–3 above.
3. Claim with a draft PR once the design is agreed.
4. Keep the plugin as the generator/part-builder; once `solid.thread`
   supports DIN 168, switch the plugin's thread creation to it.
