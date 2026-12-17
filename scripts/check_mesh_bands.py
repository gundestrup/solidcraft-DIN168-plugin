#!/usr/bin/env python3
"""Builds a cap (every size, inner role) and a ring (every size, outer role)
on the real kernel with zero clearance, exports binary STL and checks the
*mesh* diameters against the published bands in data/din168-catalogue.json.

    python3 scripts/check_mesh_bands.py [SIZE ...]

Cap: bore (min r) must sit in the internal core band, groove root (max r of
the thread zone) in the internal outer band. Ring: core in the male core band,
crest in the male outer band. Slow by design (real builds).
"""
import importlib.util, json, math, os, struct, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, ".."))
spec = importlib.util.spec_from_file_location("mi", os.path.join(HERE, "make_images.py"))
mi = importlib.util.module_from_spec(spec); spec.loader.exec_module(mi)
SIZES = json.load(open(os.path.join(ROOT, "data/din168-catalogue.json")))["sizes"]
IDS = [s["id"] for s in SIZES]
BY = {s["id"]: s for s in SIZES}
TOL = 0.011


def radii(stl, z0, z1):
    d = open(stl, "rb").read(); n = struct.unpack("<I", d[80:84])[0]
    pts = set()
    for t in struct.Struct("<12x9f2x").iter_unpack(d[84:84 + n * 50]):
        for k in range(3):
            x, y, z = t[3 * k:3 * k + 3]
            if z0 < z < z1:
                pts.add((round(x, 3), round(y, 3), round(z, 3)))
    return sorted({round(math.hypot(x, y), 3) for x, y, z in pts})


def clusters(rs, gap=0.3):
    cl = [[rs[0]]]
    for r in rs[1:]:
        (cl[-1].append(r) if r - cl[-1][-1] < gap else cl.append([r]))
    return [(c[0], c[-1]) for c in cl]


def inband(d, band):
    return min(band) - TOL <= d <= max(band) + TOL


def main(names):
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        s = mi.Session(tmp)
        for sid in names:
            sz = BY[sid]
            # cap
            s.run("file.new")
            try:
                params = {"inner_id": sid, "with_neck": False, "opening_diameter": 0, "inner_clearance": 0}
                dm = s.entry("build-lid", params)["dimensions"]
                stl = os.path.join(tmp, sid + "-cap.stl")
                s.run("browser.visibility", visible=False, folder="sketches")
                s.run("file.export_stl", path=stl, quality="fine")
                z1 = dm["skirt_height"] - 1.5
                cl = clusters(radii(stl, 1.0, z1))[0]
                bore, root = 2 * cl[0], 2 * cl[1]
                ok = inband(bore, sz["internal"]["core"]) and inband(root, sz["internal"]["outer"])
                print(f"{'ok ' if ok else 'BAD'} cap  {sid:9} bore {bore:7.3f} {sz['internal']['core']}  root {root:7.3f} {sz['internal']['outer']}", flush=True)
                bad += not ok
            except Exception as e:
                print(f"ERR cap  {sid}: {str(e)[:120]}", flush=True); bad += 1
            # ring, outer role: try a few smaller inner partners
            i = IDS.index(sid); done = False
            for j in range(i - 1, max(i - 5, -1), -1):
                s.run("file.new")
                try:
                    params = {"inner_id": IDS[j], "outer_id": sid, "inner_clearance": 0, "outer_clearance": 0}
                    dm = s.entry("build-ring", params)["dimensions"]
                except Exception:
                    continue
                stl = os.path.join(tmp, sid + "-ring.stl")
                s.run("browser.visibility", visible=False, folder="sketches")
                s.run("file.export_stl", path=stl, quality="fine")
                cl = clusters(radii(stl, 1.0, dm["height"] - 1.0))[-1]
                core, crest = 2 * cl[0], 2 * cl[1]
                ok = inband(core, sz["male"]["core"]) and inband(crest, sz["male"]["outer"])
                print(f"{'ok ' if ok else 'BAD'} ring {sid:9} (inner {IDS[j]}) core {core:7.3f} {sz['male']['core']}  crest {crest:7.3f} {sz['male']['outer']}", flush=True)
                bad += not ok; done = True; break
            if not done:
                print(f"--  ring {sid:9} no ring partner builds (wall rule)", flush=True)
        s.close()
    print("bad:", bad)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:] or IDS))
