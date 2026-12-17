#!/usr/bin/env python3
"""Regenerate examples/*.sc: ready-made parametric DIN 168 designs.

Each one is the plugin's own command plan (via `dump_plan`) run on the real
kernel and saved as a SolidCraft design, with the cache stripped so the files
stay small; SolidCraft rebuilds the geometry on open. Every dimension is a
named parameter, so open one and edit it in the Parameters panel.
Usage: scripts/make_examples.py <solidcraft-cli> [example-name ...]
(with names, only those examples are regenerated)
"""
import json
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# file name, topology, inner id, outer id, parameters
EXAMPLES = [
    ("cap-GL45", "lid", "GL45", "GL45", {"with_neck": False, "opening_diameter": 20}),
    ("cap-GL45-closed", "lid", "GL45", "GL45", {"with_neck": False, "opening_diameter": 0}),
    ("adapter-GL45-to-GL32", "lid", "GL45", "GL32", {}),
    ("ring-GL36-GL45", "ring", "GL36", "GL45", {}),
    ("cap-GL125", "lid", "GL125", "GL125",
     {"with_neck": False, "opening_diameter": 40, "skirt_height": 22}),
    ("duran-cap-GL32", "lid", "GL32", "GL32", {
        "inner_starts": 4, "inner_clearance": 0, "skirt_height": 21.8,
        "plate_thickness": 2.2, "cap_wall": 2.925, "with_neck": False,
        "opening_diameter": 12.75}),
    ("duran-cap-GL32-closed", "lid", "GL32", "GL32", {
        "inner_starts": 4, "inner_clearance": 0, "skirt_height": 21.8,
        "plate_thickness": 2.2, "cap_wall": 2.925, "with_neck": False,
        "opening_diameter": 0}),
]


def main(cli, only):
    subprocess.run(["cargo", "build", "--bin", "dump_plan"], cwd=ROOT, check=True,
                   capture_output=True)
    out_dir = ROOT / "examples"
    out_dir.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for name, topology, inner, outer, params in EXAMPLES:
            if only and name not in only:
                continue
            plan = subprocess.run(
                [str(ROOT / "target/debug/dump_plan"), topology, inner, outer,
                 json.dumps(params)], capture_output=True, text=True, check=True).stdout
            script = Path(tmp) / (name + ".json")
            script.write_text(plan)
            raw = Path(tmp) / (name + ".sc")
            subprocess.run([cli, "run", str(script), "--quiet", "--save", str(raw)],
                           check=True, capture_output=True)
            final = out_dir / (name + ".sc")
            with zipfile.ZipFile(raw) as src, zipfile.ZipFile(final, "w", zipfile.ZIP_DEFLATED) as dst:
                for item in src.infolist():
                    if not item.filename.startswith("cache/"):
                        dst.writestr(item, src.read(item.filename))
            print(f"{final.relative_to(ROOT)}: {final.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
