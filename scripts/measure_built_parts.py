#!/usr/bin/env python3
"""Builds parts through the real plugin entry, exports them as STL and
measures the *built geometry* against the plugin's solved dimensions:
internal bore/major diameters, external core/crest diameters, lead and
hand (by helical unwrapping, the profile spread at the right lead is a
fraction of the spread at wrong leads). Also writes gallery screenshots.

    python3 scripts/measure_built_parts.py [case ...]   # default: all cases
    python3 scripts/measure_built_parts.py --list

Slow by design: every case is a real kernel build (minutes each).
"""
import collections
import importlib.util
import json
import math
import os
import random
import shutil
import struct
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, ".."))
IMG = os.path.join(ROOT, "images")
_spec = importlib.util.spec_from_file_location("mi", os.path.join(HERE, "make_images.py"))
mi = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(mi)

CASES={
 "cap-GL10":("build-lid",{"inner_id":"GL10","with_neck":False,"opening_diameter":4,"skirt_height":12}),
 "cap-GL16":("build-lid",{"inner_id":"GL16","with_neck":False,"opening_diameter":6,"skirt_height":14}),
 "cap-GL22":("build-lid",{"inner_id":"GL22","with_neck":False,"opening_diameter":8,"skirt_height":16}),
 "cap-GL25x3.5":("build-lid",{"inner_id":"GL25x3.5","with_neck":False,"opening_diameter":8,"skirt_height":16}),
 "cap-GL45":("build-lid",{"inner_id":"GL45","with_neck":False,"opening_diameter":14,"skirt_height":18}),
 "cap-GL63":("build-lid",{"inner_id":"GL63","with_neck":False,"opening_diameter":20,"skirt_height":22}),
 "adapter-GL45-GL32":("build-lid",{"inner_id":"GL45","outer_id":"GL32"}),
 "adapter-GL63-GL45":("build-lid",{"inner_id":"GL63","outer_id":"GL45","skirt_height":22}),
 "adapter-GL32-GL18":("build-lid",{"inner_id":"GL32","outer_id":"GL18"}),
 "ring-GL36-GL45":("build-ring",{"inner_id":"GL36","outer_id":"GL45"}),
 "ring-GL25x3.5-GL32":("build-ring",{"inner_id":"GL25x3.5","outer_id":"GL32"}),
}

def load(p):
    d=open(p,'rb').read(); n=struct.unpack('<I',d[80:84])[0]
    rec=struct.Struct('<12x9f2x'); pts=set()
    for t in rec.iter_unpack(d[84:84+n*50]):
        for k in range(3): pts.add(tuple(round(c,4) for c in t[3*k:3*k+3]))
    return [(z,math.hypot(x,y),math.degrees(math.atan2(y,x))) for x,y,z in pts]
def spread(pts,sign,L):
    bins=collections.defaultdict(list)
    for z,r,a in pts: bins[int(((z-sign*L*a/360)%L)/(L/40))].append(r)
    return sum(max(v)-min(v) for v in bins.values())/len(bins)
def lead_fit(pts,exp):
    random.seed(1); pts=random.sample(pts,min(len(pts),2500))
    best=None
    for sign in (1,-1):
        for k in range(-30,31):
            L=exp*(1+k/400.0)
            sp=spread(pts,sign,L)
            if best is None or sp<best[0]: best=(sp,sign,L)
    alt={f"x{m}":round(spread(pts,best[1],exp*m),3) for m in (0.5,0.75,1.5,2)}
    return best,alt
def analyze(n, dm, stl):
    pts=load(stl); out={'case':n}
    zmax=max(p[0] for p in pts)
    if 'inner_bore_r' in dm:
        b,rt=dm['inner_bore_r'],dm['inner_groove_root_r']
        band=[p for p in pts if b-0.4<p[1]<rt+0.4 and 3<p[0]<dm.get('skirt_height',zmax)-1.5]
        r=[p[1] for p in band]
        out['int']={'bore_D_meas':round(2*min(r),3),'bore_D_exp':round(2*b,3),'major_D_meas':round(2*max(r),3),'major_D_exp':round(2*rt,3)}
        flank=[p for p in band if b+0.15<p[1]<rt-0.15 and p[0]>3]
        if flank:
            (sp,sg,L),alt=lead_fit(flank,dm.get('inner_lead') or dm['inner_pitch']); out['int']['alt_spread']=alt; out['int']['lead_meas']=round(L,3); out['int']['lead_exp']=dm.get('inner_lead'); out['int']['hand']='right' if sg>0 else 'left?'; out['int']['spread']=round(sp,3)
    if 'outer_core_r' in dm:
        c,cr=dm['outer_core_r'],dm['outer_crest_r']
        z0=(dm.get('skirt_height',0)+dm.get('plate_thickness',0)+0.4) if 'skirt_height' in dm else 1.0
        band=[p for p in pts if c-0.3<p[1]<cr+0.3 and z0<p[0]<zmax-0.4]
        # exclude internal-thread vertices: external bead only
        r=[p[1] for p in band]
        out['ext']={'core_D_meas':round(2*min(r),3),'core_D_exp':round(2*c,3),'crest_D_meas':round(2*max(r),3),'crest_D_exp':round(2*cr,3)}
        flank=[p for p in band if c+0.15<p[1]<cr-0.15]
        if flank:
            (sp,sg,L),alt=lead_fit(flank,dm.get('outer_lead') or dm['outer_pitch']); out['ext']['alt_spread']=alt; out['ext']['lead_meas']=round(L,3); out['ext']['lead_exp']=dm.get('outer_lead'); out['ext']['hand']='right' if sg>0 else 'left?'; out['ext']['spread']=round(sp,3)
    return out


def build_and_measure(names):
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        s = mi.Session(tmp)
        for n in names:
            entry, params = CASES[n]
            start = time.time()
            s.run("file.new")
            topology = "ring" if entry == "build-ring" else "lid"
            dims = s.entry("validate", {"topology": topology, **params})["dimensions"]
            s.entry(entry, params)
            s.run("browser.visibility", visible=False, folder="sketches")
            s.run("browser.visibility", visible=False, folder="construction")
            stl = os.path.join(tmp, n + ".stl")
            s.run("file.export_stl", path=stl, quality="fine")
            s.screenshot(os.path.join(IMG, n + ".png"), axes=False, grid=False, view="iso")
            s.run("inspect.section", plane="XZ", flip=True)
            s.screenshot(os.path.join(IMG, n + "-section.png"), axes=False, grid=False, view="front")
            res = analyze(n, dims, stl)
            res["seconds"] = round(time.time() - start)
            print(json.dumps(res), flush=True)
            results.append(res)
        s.close()
    return results


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--list"]:
        print("\n".join(CASES))
    else:
        build_and_measure(args or list(CASES))
