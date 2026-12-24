# SPDX-License-Identifier: Apache-2.0
"""euler.py --candidate C --scratch DIR: larmorx's counts of surfaces (vertices, faces, edges, the Euler number) beside numpy's distinct pairs of the
same faces: the random surfaces of the surface probe's groups stri and squa (seeds 7, 13, 101), and the recorded heads' orig.nofix and orig."""

import argparse
import importlib.util
import os
import re
import subprocess
from pathlib import Path

import nibabel.freesurfer as fs
import numpy as np

HERE = Path(__file__).resolve().parent
sp = importlib.util.spec_from_file_location(
    "surfio_loop", HERE.parent / "freesurfer-surfio-probe" / "compare.py"
)
loop = importlib.util.module_from_spec(sp)
sp.loader.exec_module(loop)
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--candidate", type=Path, required=True)
ap.add_argument("--scratch", type=Path, required=True)
args = ap.parse_args()
args.scratch.mkdir(parents=True, exist_ok=True)


def run(lines):
    (args.scratch / "b").write_text("\n".join(lines) + "\n")
    r = subprocess.run(
        [args.candidate, "batch", "b"],
        cwd=args.scratch,
        capture_output=True,
        env={"PATH": os.environ["PATH"]},
        check=True,
    )
    return r.stdout.decode().splitlines()


def edges(f):
    e = np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), 1)
    e = e[e[:, 0] != e[:, 1]]
    return len(np.unique(e, axis=0))


bad = n = 0
for seed in (7, 13, 101):
    g = loop.Gen(seed)
    for k in ("stri", "squa"):
        lines = [x for x in getattr(g, k)()[0].lines if not x.endswith(" 0")]
        count = [re.sub(r" (srd|srf) (.*) (x[0-9a-f]*)( 1)?$", r" count \2 \3", x) for x in lines]
        for a, b in zip(run(lines), run(count), strict=True):
            a, b = a.split(" | ")[0].split(), b.split(" | ")[0].split()
            if a[0] == "EXIT" or a[1] == "null":
                bad += b[0] not in ("EXIT", "null")
                continue
            f = np.frombuffer(bytes.fromhex(a[-1][1:]), "<i4").reshape(-1, 3)
            v, e = int(a[2]), edges(f)
            n += 1
            bad += b != [str(x) for x in (v, len(f), e, v - e + len(f))]
print(f"random surfaces: {n}, wrong {bad}")
top = next(p for p in HERE.parents if (p / "oracles" / "freesurfer-8.2.0").is_dir())
for h in loop.Gen.HEADS:
    runs = top / "oracles" / "freesurfer-8.2.0" / "runs" / f"{h}-classic-1thread" / "subjects"
    s = next(p for p in sorted(runs.iterdir()) if (p / "surf").is_dir() and p.name != "fsaverage")
    for name in ("lh.orig.nofix", "lh.orig", "rh.orig.nofix", "rh.orig"):
        p = s / "surf" / name
        v, f = fs.read_geometry(p)
        e = edges(f)
        got = run([f"count 1 {loop.xs(name)} @{p} {loop.xs(name)}"])[0].split(" | ")[0]
        want = " ".join(str(x) for x in (len(v), len(f), e, len(v) - e + len(f)))
        print(h, name, got, "ok" if got == want else f"WRONG: {want}")
