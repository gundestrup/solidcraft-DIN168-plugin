#!/usr/bin/env python3
"""Regenerates tests/dims-*.json: one `validate` case per catalogue size per
role (inner / outer).

The expected `dimensions` are recomputed here from the published diameter
bands and the DIN 168 profile construction, independent of src/plan.rs — so
a case fails when the plugin's solve() drifts from the spec, not when the
JSON is regenerated.

Every case uses the `lid` topology: it is the only one that accepts every
size as inner (a ring's wall rule bars the big sizes) and every solvable
size as outer (GL8/GL10 can't be a ring's male side either). GL100's printed
male outer band (100.0-89.8) was impossible and is corrected in the
catalogue (see its `note`); a size whose male depth is still non-positive
would get an ok:false case.

Partners: inner cases always pair with GL14 (the smallest neck that keeps
the GL8 cap's rim rule). Outer cases pair with the smallest inner whose cap
satisfies the rim rule. Sizes with pitch 5 need skirt_height >= 4.25*P,
so those cases override it to 22.
"""
import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CAT = json.loads((ROOT / "data/din168-catalogue.json").read_text())
SIZES = CAT["sizes"]

CLR = 0.15          # inner/outer clearance defaults
CAP_WALL = 2.5
RISER_WALL = 1.5
PLATE = 3.0
SKIRT = 18.0
SKIRT_BIG = 22.0    # >= 4.25 * pitch 5


def k(p):
    return 0.7 if p <= 2.0 else (0.675 if p < 5.0 else 0.6)


def r2(p):
    for lim, v in [(2.0, 0.3), (2.5, 0.4), (3.5, 0.5), (4.0, 0.6)]:
        if p <= lim:
            return v
    return 0.8


def mid(band):
    return (band[0] + band[1]) / 2


def r4(x):
    return round(x, 4)


def arcs(width, depth, p):
    """Tangent-arc chain, mirroring profile::arc_geometry."""
    r1 = 0.366 * width
    rr2 = r2(p)
    rgap = depth - r1 - rr2
    cd = r1 + rr2
    sq = cd * cd - rgap * rgap
    return r1, rr2, math.sqrt(sq) if sq > 0 else None


def nominal(size_id):
    """Numeric part of a GL id (GL25x3.0 -> 25)."""
    return float(size_id[2:].split("x")[0])


def auto_turns(s):
    """Glassware-like default: 1.5 turns up to GL45, 2 above."""
    return 1.5 if nominal(s["id"]) <= 45 else 2.0


def riser_for(s):
    """Auto-mode riser resolution: height = ceil_um(2*span + turns*lead)."""
    p = s["pitch"]
    span = outer_dims(s)["outer_span"]
    turns = auto_turns(s)
    height = math.ceil((2 * span + turns * p) * 1000) / 1000
    return height, turns


def inner_dims(s):
    p = s["pitch"]
    bore = mid(s["internal"]["core"]) / 2 + CLR
    depth = (mid(s["internal"]["outer"]) - mid(s["internal"]["core"])) / 2
    width = k(p) * p
    r1, rr2, span = arcs(width, depth, p)
    return {
        "inner_bore_r": r4(bore),
        "inner_groove_root_r": r4(bore + depth),
        "inner_pitch": p,
        "inner_lead": p,
        "inner_width": r4(width),
        "inner_depth": r4(depth),
        "inner_r1": r4(r1),
        "inner_r2": rr2,
        "inner_span": r4(span),
        "inner_starts": 1,
    }


def outer_dims(s):
    p = s["pitch"]
    core_r = mid(s["male"]["core"]) / 2
    depth = (mid(s["male"]["outer"]) - mid(s["male"]["core"])) / 2 - CLR
    width = k(p) * p
    r1, rr2, span = arcs(width, depth, p)
    d2 = s["male"]["outer"][0] - p * (math.sqrt(3) / 2 + k(p) * (1 - math.sqrt(3)))
    return {
        "outer_core_r": r4(core_r),
        "outer_crest_r": r4(core_r + depth),
        "outer_pitch": p,
        "outer_lead": p,
        "outer_width": r4(width),
        "outer_depth": r4(depth),
        "outer_d2": r4(d2),
        "outer_r1": r4(r1),
        "outer_r2": rr2,
        "outer_span": r4(span) if span is not None else None,
        "outer_starts": 1,
    }


def cap_outer_r(s):
    """Skirt outside radius for a size used as the lid's inner thread."""
    return inner_dims(s)["inner_groove_root_r"] + CAP_WALL


def outer_span(s):
    return outer_dims(s)["outer_span"]


def lid_ok(inner, outer):
    """The rules solve() checks for a lid pair."""
    bore = outer_dims(outer)
    through = bore["outer_core_r"] - RISER_WALL
    if bore["outer_span"] is None:
        return False
    if through < 0.5:
        return False
    if through > cap_outer_r(inner) - 1.0:
        return False
    return True


def skirt_for(inner):
    return SKIRT_BIG if inner["pitch"] >= 5.0 else SKIRT


def case(name, desc, params, expect):
    return {
        "entry": "validate",
        "description": desc,
        "params": params,
        "expect": expect,
    }


def main():
    out = ROOT / "tests"
    by_id = {s["id"]: s for s in SIZES}
    partner_in = by_id["GL14"]
    written = []

    for s in SIZES:
        # --- size as the lid's internal (cap-side) thread ---
        skirt = skirt_for(s)
        dims = inner_dims(s)
        riser_h, turns = riser_for(partner_in)
        dims["through_bore_r"] = r4(mid(partner_in["male"]["core"]) / 2 - RISER_WALL)
        dims["riser_height"] = r4(riser_h)
        dims["outer_bead_turns"] = turns
        dims["lid_height"] = r4(skirt + PLATE + riser_h - 0.5)
        params = {"topology": "lid", "inner_id": s["id"], "outer_id": "GL14"}
        if s["pitch"] >= 5.0:
            params["skirt_height"] = SKIRT_BIG
        path = out / f"dims-inner-{s['id']}.json"
        path.write_text(json.dumps(case(
            path.stem,
            f"{s['id']} as the lid's internal thread: DIN 168 bands solve to the expected dims.",
            params,
            {"reply": {"result": {"ok": True, "topology": "lid",
                                  "inner": s["id"], "outer": "GL14",
                                  "dimensions": dims}},
             "tolerance": 0.002},
        ), indent=2) + "\n")
        written.append(path.name)

        # --- size as the riser's male thread ---
        outer = outer_dims(s)
        if outer["outer_span"] is None:
            expect = {"reply": {"result": {"ok": False, "topology": "lid"}},
                      "tolerance": 0.002}
            desc = (f"{s['id']} as the male neck is impossible: its published outer "
                    "band gives a non-positive thread depth.")
        else:
            inner = next(i for i in SIZES if lid_ok(i, s))
            riser_h, turns = riser_for(s)
            expect = {"reply": {"result": {"ok": True, "topology": "lid",
                                          "inner": inner["id"], "outer": s["id"],
                                          "dimensions": {**outer,
                                                         "through_bore_r": r4(outer["outer_core_r"] - RISER_WALL),
                                                         "riser_height": r4(riser_h),
                                                         "outer_bead_turns": turns,
                                                         "lid_height": r4(skirt_for(inner) + PLATE + riser_h - 0.5)}}},
                      "tolerance": 0.002}
            desc = f"{s['id']} as the lid's male neck on a {inner['id']} cap: DIN 168 bands solve to the expected dims."
        params = {"topology": "lid", "inner_id": next((i for i in SIZES if lid_ok(i, s)), by_id["GL45"])["id"],
                  "outer_id": s["id"], "skirt_height": skirt_for(next((i for i in SIZES if lid_ok(i, s)), by_id["GL45"]))}
        path = out / f"dims-outer-{s['id']}.json"
        path.write_text(json.dumps(case(path.stem, desc, params, expect), indent=2) + "\n")
        written.append(path.name)

    print(f"wrote {len(written)} cases")


if __name__ == "__main__":
    main()
