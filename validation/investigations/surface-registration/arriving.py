# SPDX-License-Identifier: Apache-2.0
"""``python -P arriving.py turned|wrong [--jobs N] [--turns N] [--heads ...]``: spheres that arrive in any position, and what a
registration looks like when it went wrong.

- ``turned``: each hemisphere's sphere is turned by random rotations (all rotations equally likely, a fixed
  seed) before the call. Of each: the folds' agreement at the end, and how far its vertices lie from
  where they come to without the turn (mm on the sphere of 100 mm, over the cortex). Without
  ``--heads``: both hemispheres of the six people MSM ran (the first by number of six groups) and, on
  their own, those of the heads whose surface lacks a part or holds a tumour, where several places are
  nearly as good (``HARD``).
- ``wrong``: the folds' agreement at the end, and how little the place found stands out (the ambiguity), when
  the end is wrong, for all forty new people at both distortions:
  from the two best rotations the search tried that lie elsewhere (more than 40 degrees from the right one;
  with the starts around them), from the other half of the brain on this half's standard, from the
  map with its sign turned, and from a map that is smooth noise.

``results/arriving-<what>.json``. The program is the crate's example, as for ``ours.py``."""

from __future__ import annotations

import argparse
import re
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from common import (
    HEMIS,
    MSM_TABLE,
    NEW,
    RADIUS,
    WORK,
    folder,
    load_head,
    named,
    on_sphere,
    read_surface,
    ref_sphere,
    ref_sulc,
    save_json,
    write_map,
)
from ours import PROGRAM

HARD = ("ds001226-PAT02", "ds001226-PAT03", "ds005454")
PRICES = {"larmorx": [], "larmorx, gentle": ["--shape", "0.45", "--area", "0.8", "--steep", "50"]}
SEED = 20261224


def run(program: Path, sphere: Path, sulc: Path, hemi: str, options: list, keep=None) -> dict:
    """One registration: its agreement, energy and seconds, the rotations it tried; ``keep``: what to do
    with the moved sphere's points."""
    with tempfile.TemporaryDirectory(dir="/dev/shm") as d:
        out = Path(d) / "out.surf.gii"
        command = [program, sphere, sulc, ref_sphere(hemi), ref_sulc(hemi), out, "--threads", 1]
        command = [str(c) for c in [*command, *options]]
        done = subprocess.run(command, capture_output=True, text=True, check=False)
        if done.returncode:
            raise RuntimeError(f"{' '.join(command)}\n{done.stdout}\n{done.stderr}")
        text = done.stdout
        row: dict = {} if keep is None else keep(read_surface(out)[0])
    last = re.findall(r"-> (\S+) maps \S+ -> (\S+) price \S+ -> (\S+) steps", text)[-1]
    row |= {"agreement": float(last[0]), "energy": float(last[1]) + float(last[2])}
    row["s"] = float(re.search(r"^seconds (\S+)", text, re.M)[1])
    row["search_s"] = float(re.search(r"^search seconds (\S+)", text, re.M)[1])
    row["ambiguity"] = float(re.search(r"^ambiguity (\S+)", text, re.M)[1])
    row["said"] = "warning: " in text
    if tried := re.search(r"^tried (.+)$", text, re.M):
        row["tried"] = [[float(v) for v in t.split()] for t in tried[1].split(", ")]
    return row


def rotations(count: int) -> np.ndarray:
    """Quaternions, every rotation equally likely."""
    q = np.random.default_rng(SEED).normal(size=(count, 4))
    q /= np.linalg.norm(q, axis=1, keepdims=True)
    return np.where(q[:, :1] < 0, -q, q)


def turned(program: Path, head: str, hemi: str, count: int, pool) -> dict:
    d = folder(head, hemi)
    cortex = load_head(head, hemi).maps["cortex"]
    base: list = []
    run(
        program,
        d / "sphere.surf.gii",
        d / "sulc.shape.gii",
        hemi,
        [],
        lambda p: base.append(p) or {},
    )

    def away(points: np.ndarray) -> dict:
        a, b = (on_sphere(p, 1.0)[cortex] for p in (base[0], points))
        half = np.clip(np.linalg.norm(a - b, axis=1) / 2, 0, 1)
        return {"away": float(np.mean(2 * RADIUS * np.arcsin(half)))}

    def one(q: np.ndarray) -> dict:
        options = ["--turn", ",".join(repr(float(v)) for v in q)]
        row = run(program, d / "sphere.surf.gii", d / "sulc.shape.gii", hemi, options, away)
        row.pop("tried")
        return row

    first = run(program, d / "sphere.surf.gii", d / "sulc.shape.gii", hemi, [])
    first.pop("tried")
    return {"as it is": first, "turned": list(pool.map(one, rotations(count)))}


def noise(path: Path, head: str, hemi: str) -> None:
    """A smooth random map: each vertex the mean of its neighbours, sixty times over."""
    h = load_head(head, hemi)
    values = np.random.default_rng(SEED).normal(size=len(h.sphere))
    a, b = h.faces[:, [0, 1, 2]].ravel(), h.faces[:, [1, 2, 0]].ravel()
    count = np.bincount(np.r_[a, b], minlength=len(values)) + 1
    for _ in range(60):
        near = np.bincount(np.r_[a, b], np.r_[values[b], values[a]], len(values))
        values = (values + near) / count
    write_map(path, values, hemi, "noise")


def wrong(program: Path, head: str, hemi: str) -> dict:
    d, other = folder(head, hemi), folder(head, {"L": "R", "R": "L"}[hemi])
    own = (d / "sphere.surf.gii", d / "sulc.shape.gii")
    out = {}
    with tempfile.TemporaryDirectory(dir="/dev/shm") as t:
        smooth = Path(t) / "noise.shape.gii"
        noise(smooth, head, hemi)
        for name, price in PRICES.items():
            row = {"right": run(program, *own, hemi, price)}
            tried = [(v[1], np.reshape(v[2:], (3, 3))) for v in row["right"].pop("tried")]
            right = tried[0][1]
            far = [
                (e, m) for e, m in tried if np.trace(m @ right.T) < 1 + 2 * np.cos(np.radians(40))
            ]
            for k, (_, m) in enumerate(far[:2]):
                options = [*price, "--rotation", "7,0,2,10,20"]
                options += ["--turn", ",".join(repr(float(v)) for v in m.ravel())]
                row[f"elsewhere {k + 1}"] = run(program, *own, hemi, options)
            row["the other half"] = run(
                program, other / "sphere.surf.gii", other / "sulc.shape.gii", hemi, price
            )
            row["the sign turned"] = run(program, *own, hemi, [*price, "--sign", "-1"])
            row["smooth noise"] = run(program, own[0], smooth, hemi, price)
            for v in row.values():
                v.pop("tried", None)
            out[name] = row
    return out


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("what", choices=("turned", "wrong"))
    p.add_argument("--program", type=Path, default=PROGRAM)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--turns", type=int, default=50)
    p.add_argument("--heads", nargs="*")
    a = p.parse_args()
    default = [*MSM_TABLE, *HARD] if a.what == "turned" else list(NEW)
    jobs = [(h, x) for h in (named(a.heads) if a.heads else default) for x in HEMIS]
    out = {}
    with ThreadPoolExecutor(a.jobs) as pool:
        if a.what == "turned":
            for h, x in jobs:
                out[f"{h} {x}"] = r = turned(a.program, h, x, a.turns, pool)
                v = np.array([t["agreement"] for t in r["turned"]])
                far = np.array([t["away"] for t in r["turned"]])
                print(
                    f"{h} {x}: agreement {r['as it is']['agreement']:.4f}, turned {v.min():.4f} to "
                    f"{v.max():.4f}; away {np.median(far):.3f} mm, at most {far.max():.3f}",
                    flush=True,
                )
        else:
            rows = pool.map(lambda j: wrong(a.program, *j), jobs)
            for (h, x), r in zip(jobs, rows, strict=True):
                out[f"{h} {x}"] = r
            for name in PRICES:
                for kind in next(iter(out.values()))[name]:
                    rows = [r[name][kind] for r in out.values() if kind in r[name]]
                    for what in ("agreement", "ambiguity"):
                        q = np.percentile([r[what] for r in rows], [0, 5, 50, 95, 100])
                        print(name, kind, what, " ".join(f"{x:.3f}" for x in q))
                    print("   warned of:", sum(r["said"] for r in rows), "of", len(rows))
    save_json(WORK / "results" / f"arriving-{a.what}.json", out)
    print("ARRIVINGDONE")


if __name__ == "__main__":
    main()
