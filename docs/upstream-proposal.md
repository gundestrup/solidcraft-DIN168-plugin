# Upstreaming DIN 168 round threads into SolidCraft

Status: the round-thread issue is open upstream as
[tangency-labs/solidcraft#33348](https://github.com/tangency-labs/solidcraft/issues/33348)
(posted 2026-12-15; no maintainer reply as of 2026-12-23). There is no
round-thread PR. The related helix work is listed under
[Related upstream work](#related-upstream-work).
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
   profiles, with DIN 168 GL as the first user*. Done: #33348. New results
   go there as comments.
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
- **Exact screw sweep along a helix, draft PR #36997** (branch
  `sweep-exact-helix`). A sweep along an equation curve that traces a helix,
  with the profile's turn fixed by the helix's axis, is swept by the helix's
  exact screw motion, whatever the profile. That is the kernel motion an
  arc-bearing modelled groove would use, so it is the evidence for question
  1 of the issue.

### What the screw sweep showed

- **Why the join failed.** The drawn curve is a spline that strays up to
  0.01 mm from the helix. The bead's walls followed it, wove in and out of
  the cylinder, and the join failed or took minutes.
- **Why the volume was off at first.** The spline runs straight at its ends,
  so it starts 1.5 to 2 degrees off the helix. A plane from
  `construct.plane.along_path` at the start leans as far, and the screw
  motion carried that lean along the whole thread: the bead was 0.035 % too
  small at 30 mm. The kernel's sweep tolerance was not the cause. The profile
  is now turned square to the helix for this sweep.
- **Accuracy now.** The bead alone, at 15, 30 and 40 mm core radius, is
  within 4 parts in 100 billion of the calculated volume. The issue's ten
  cases (five radii, each changed to and made new) all build, in 0.5 to
  1.9 s, with the calculated volumes. On main at `ea7f62563e`, the changes to
  26.475, 30 and 40 mm fail.

### Plugin suite on the exact screw sweep

Run 2026-12-23 with plugin 0.3.1 (`dist/din168/din168.wasm`) on a
`solidcraft-cli` 0.70.0 built from `sweep-exact-helix` with upstream main
`eac23bc95d` merged in. The code is that of `da2a302d0c` except for the line
breaks of one comment. It does not contain PR #35827:

| Check | Result |
| --- | --- |
| `plugin check` | no problems |
| `plugin test --require-cases` (68 cases: 48 dimension, 15 real-kernel builds incl. GL80, GL125, pitches 2–5, two-turn ring, second instance; 2 validate, 1 catalogue, 2 refusals) | 68 passed, 0 failed |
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
| Plugin builds, passes `plugin check` and all 68 `plugin test` cases | Done |
| Internal profile and diameters vs. Duran drawing | Done |
| Diameters/pitches vs. BAER, micro-components, ModelsCAD, SCAT, StenM's Printables generator (plausibility only, GPL v3, nothing copied) | Done (secondary sources; GL56/GL100/GL112 corrected from the tolerance columns) |
| Built geometry measured against the specification (diameters, lead, hand) | Done — `scripts/measure_built_parts.py`, see README |
| Verify catalogue against DIN 168-1 itself | Not possible here (paid standard). Stated plainly in README/NOTICE/catalogue; ask a maintainer or the reviewer with access to confirm |
| Male (bead) crest/foot radii: R2/R1 or R1/R2 | **Open, documented** — README "Verification status"; resolve with a measured part or DIN 168-1. Practical evidence (2026-12): a printed GL36 cap and a printed GL36→GL45 adaptor fit a real GL36 bottle; a printed GL45 cap on the printed adaptor is being tried. Fit is not a measurement, so the item stays open |
| Source licensing of catalogue numbers | Handled: only dimensions/rules are used, with provenance in `NOTICE` and the catalogue `sources`; the DIN text is not copied. Say so in the PR |
| Licence | `MIT` (single SPDX id, as the Workshop requires). Upstream contributions are `MIT OR Apache-2.0`: contributing code upstream means offering it under those terms, which the MIT-licensed plugin allows |
| Code authorship/AI-assistance statement for the PR | Posted with #33348 |
| Upstream issue opened | Done: #33348 (2026-12-15), waiting for a maintainer |
| Kernel path for a round groove | #29376: refit in PR #35827 (review); exact screw sweep in draft PR #36997, plugin suite result above |
| `GLS80` (3 starts, lead 15) and `GL25` pitch variants decided | `GL25x3.0`/`GL25x3.5` are separate ids; `GLS80` is out of the 24-size scope |
| Plastic S/B threads | Out of scope (separate proposal) |

Authorship statement for a PR: "Developed with AI
assistance (Claude Code). I reviewed the code and ran the plugin test
suite and real-kernel measurements myself. Contributed under
the upstream project's terms (`MIT OR Apache-2.0`); dimensions come from published tables (see
`NOTICE`), no standard text is copied."

## The upstream issue

Issue #33348 holds the posted text and is the place to read it. It asks three
questions, all still unanswered:

1. Is generalising the groove section from a polygon to an arc-bearing
   loop (`Loop2`/`Region2`) the right direction?
2. Should external round threads be a cut groove or a joined bead?
3. Where should the catalogue entries and profile maths live
   (`crates/feature-*` vs. the thread catalogue)?

Two comments followed: the licence correction (2026-12-16) and the band
check of all 24 sizes (2026-12-18). The screw-sweep results above have not
been posted there yet.

## Sequence

1. Resolve the open items (DIN 168-1 check, male profile).
2. Wait for maintainer direction on questions 1–3 in #33348.
3. Claim with a draft PR once the design is agreed.
4. Keep the plugin as the generator/part-builder; once `solid.thread`
   supports DIN 168, switch the plugin's thread creation to it.
