#!/usr/bin/env python3
"""Check the Duran regression's opening from the saved kernel design."""

import json
import subprocess
import sys
from pathlib import Path


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: check_duran_geometry.py SOLIDCRAFT_CLI DESIGN.sc")

    cli, design = sys.argv[1], Path(sys.argv[2])
    if not design.is_file():
        raise SystemExit(f"Duran test design not found: {design}")

    script = {
        "commands": [
            {
                "command": "inspect.holes",
                "params": {"body": "DIN168-GL32-cap"},
            }
        ]
    }
    result = subprocess.run(
        [cli, "run", "--in", str(design), "-", "--results"],
        input=json.dumps(script),
        text=True,
        capture_output=True,
        check=False,
    )
    if result.returncode:
        raise SystemExit(result.stderr or "inspect.holes failed")

    try:
        report = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise SystemExit(f"inspect.holes returned invalid JSON: {error}") from error
    if isinstance(report, list) and len(report) == 1:
        report = report[0]
    if not isinstance(report, dict):
        raise SystemExit(f"inspect.holes returned an unexpected result: {report}")

    holes = report.get("holes", [])
    if report.get("unchecked") or len(holes) != 1:
        raise SystemExit(f"expected one inspected Duran cap hole, got: {report}")

    hole = holes[0]
    expected = {
        "body": "DIN168-GL32-cap",
        "diameter": 12.75,
        "depth": 2.2,
        "through": True,
    }
    for key, value in expected.items():
        measured = hole.get(key)
        if isinstance(value, float):
            matches = isinstance(measured, (int, float)) and abs(measured - value) <= 0.01
        else:
            matches = measured == value
        if not matches:
            raise SystemExit(f"Duran hole {key}: expected {value}, measured {measured}")

    center = hole.get("center", [])
    axis = hole.get("axis", [])
    if len(center) != 3 or abs(center[2] - 24.0) > 0.01:
        raise SystemExit(f"Duran hole entry should be on z=24.0 mm: {center}")
    if len(axis) != 3 or any(
        abs(actual - want) > 0.001 for actual, want in zip(axis, [0, 0, -1])
    ):
        raise SystemExit(f"Duran hole should drill down the cap axis: {axis}")

    print("Duran opening: 12.75 mm through the 2.20 mm plate at z=24.00 mm (pass)")


if __name__ == "__main__":
    main()
