#!/usr/bin/env python3
"""Parametric-rebuild regression: build a GL45 cap, change one parameter with
`parameters.change`, and check the rebuilt body is a closed solid with the
dimension that parameter should give.

`plugin test` cases cannot edit parameters after a build, so this runs the
`dump_plan` plan through `solidcraft-cli run` directly.
Usage: scripts/check_parametric_rebuild.py <solidcraft-cli>
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CAP = '{"with_neck":false,"opening_diameter":20}'
# (parameter, new value, expected bbox max [x, y, z]); defaults: skirt 18,
# plate 3, wall 2.5, clearance 0.15, core r 21.325, groove depth 1.35.
CASES = [
    ("skirt_height", "22 mm", [25.325, 25.325, 25.0]),
    ("plate_thickness", "5 mm", [25.325, 25.325, 23.0]),
    ("cap_wall", "4 mm", [26.825, 26.825, 21.0]),
    ("inner_clearance", "0.3 mm", [25.475, 25.475, 21.0]),
    ("inner_core_r", "30 mm", [34.0, 34.0, 21.0]),
    ("inner_core_r", "12 mm", [16.0, 16.0, 21.0]),
]


def bodies(reply):
    found = []

    def walk(o):
        if isinstance(o, dict):
            if isinstance(o.get("bodies"), list):
                found.append(o["bodies"])
            for v in o.values():
                walk(v)
        elif isinstance(o, list):
            for v in o:
                walk(v)

    walk(reply)
    return found[-1] if found else []


def main(cli):
    subprocess.run(["cargo", "build", "--bin", "dump_plan"], cwd=ROOT, check=True,
                   capture_output=True)
    plan = json.loads(subprocess.run(
        [str(ROOT / "target/debug/dump_plan"), "lid", "GL45", "GL45", CAP],
        capture_output=True, text=True, check=True).stdout)["commands"]
    failed = 0
    with tempfile.TemporaryDirectory() as tmp:
        for name, value, expected in CASES:
            script = Path(tmp) / "case.json"
            out = Path(tmp) / "case.out"
            script.write_text(json.dumps({"commands": plan + [
                {"command": "parameters.change",
                 "params": {"name": name, "expression": value}},
                {"command": "inspect.measure", "params": {}}]}))
            subprocess.run([cli, "run", str(script), "--quiet", "--allow-errors",
                            "--results", "--json-out", str(out)],
                           capture_output=True, text=True)
            reply = json.loads(out.read_text())
            label = f"{name} -> {value}"
            if isinstance(reply, dict) and reply.get("error"):
                print(f"FAIL {label}: {str(reply['error'])[:160]}")
                failed += 1
                continue
            found = bodies(reply)
            top = [round(v, 3) for v in found[0]["bbox"]["max"]] if found else None
            if (len(found) == 1 and found[0]["closed"] and top
                    and all(abs(a - b) < 0.02 for a, b in zip(top, expected))):
                print(f"pass {label}: closed, bbox max {top}")
            else:
                print(f"FAIL {label}: bodies={len(found)} bbox max {top}, expected {expected}")
                failed += 1
    print(f"parametric rebuild: {len(CASES) - failed} passed, {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
