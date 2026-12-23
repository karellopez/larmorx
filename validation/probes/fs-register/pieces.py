# SPDX-License-Identifier: Apache-2.0
"""The pieces of mris_register, FreeSurfer 8.2.0's library against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica and names FreeSurfer's functions).

FreeSurfer's side is ``fsregister`` (build.sh), the port's the example ``fs_register_pieces`` of
larmorx-freesurfer-deform (``cargo build --release -p larmorx-freesurfer-deform --example
fs_register_pieces``). Both write the same named arrays; each is compared byte for byte.

``--synthetic N``: N random spheres (an icosahedron of 162 to 2,562 vertices with its vertices moved
along the surface, some ripped, one in four about another centre), random curvatures, the
lh atlas; random frames and search angles. ``--heads``: the recorded heads' spheres with their sulcal
depth, the atlas's frame 3, the program's own angles.

    boxed.sh 8 python -P validation/probes/fs-register/pieces.py --synthetic 40 --heads 2
"""

from __future__ import annotations

import argparse
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel.freesurfer as nfs
import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PORT = REPO / "crates-freesurfer/target/release/examples/fs_register_pieces"


def dump(path: Path) -> dict[str, bytes]:
    b, at, out = path.read_bytes(), 0, {}
    while at < len(b):
        name = b[at : at + 32].rstrip(b"\0").decode()
        (n,) = struct.unpack_from("<q", b, at + 32)
        out[name] = b[at + 40 : at + 40 + n]
        at += 40 + n
    return out


def compare(
    args: list[str], d: Path, env: dict[str, str], official: Path, threads: str
) -> list[str]:
    a, b = d / "a.bin", d / "b.bin"
    runs = []
    for exe, out, more in ((official, a, []), (PORT, b, [threads])):
        r = subprocess.run([str(exe), str(out), *args, *more], env=env, capture_output=True,
                           text=True, errors="replace", timeout=1200, check=False)  # fmt: skip
        runs.append(r.returncode)
    if runs != [0, 0]:
        return [f"status {runs}: {r.stderr[-300:]}"]
    x, y = dump(a), dump(b)
    bad = []
    if list(x) != list(y):
        bad.append(f"arrays {list(x)} {list(y)}")
    for k in x:
        if x[k] != y.get(k):
            t = "<f8" if k in ("squares", "magnitudes", "rotation") else "<f4"
            u, v = np.frombuffer(x[k], t), np.frombuffer(y[k], t)
            n = int((u != v).sum())
            bad.append(f"{k}: {n} of {u.size} differ, at most {np.abs(u - v).max():.3g}")
    return bad


def synthetic(rng: np.random.Generator, d: Path) -> list[str]:
    order = int(rng.integers(2, 5))
    xyz, faces = icosahedron(order)
    xyz = xyz + rng.normal(0, 0.25 / 2**order, xyz.shape)
    xyz *= 100 / np.linalg.norm(xyz, axis=1, keepdims=True)
    if rng.random() < 0.25:
        xyz = xyz + rng.normal(0, 0.5, 3)
    nfs.write_geometry(str(d / "lh.sphere"), xyz.astype("<f4"), faces)
    curv = rng.normal(0, 1, len(xyz)) + 2 * np.sin(xyz[:, 0] / 20)
    nfs.write_morph_data(str(d / "lh.sulc"), curv.astype("<f4"))
    (d / "lh.sphere.rip").unlink(missing_ok=True)
    if rng.random() < 0.5:
        n = int(rng.integers(1, len(xyz) // 5))
        rip = rng.choice(len(xyz), n, replace=False)
        (d / "lh.sphere.rip").write_text("\n".join(map(str, rip)))
    lo = float(rng.choice([0.5, 1, 2]))
    hi = float(rng.choice([16, 40, 64])) * (2 if lo == 2 else 1)
    return [str(int(rng.choice([0, 3, 6]))), str(lo), str(hi), str(int(rng.choice([4, 5, 6, 8])))]


def middle(v: list[np.ndarray], mid: dict[tuple[int, int], int], a: int, b: int) -> int:
    """The vertex in the middle of the edge ``a``-``b``, made once."""
    k = (min(a, b), max(a, b))
    if k not in mid:
        c = v[a] + v[b]
        v.append(c / np.linalg.norm(c))
        mid[k] = len(v) - 1
    return mid[k]


def icosahedron(order: int) -> tuple[np.ndarray, np.ndarray]:
    p = (1 + 5**0.5) / 2
    v = [(-1, p, 0), (1, p, 0), (-1, -p, 0), (1, -p, 0), (0, -1, p), (0, 1, p), (0, -1, -p),
         (0, 1, -p), (p, 0, -1), (p, 0, 1), (-p, 0, -1), (-p, 0, 1)]  # fmt: skip
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4),
         (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9),
         (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]  # fmt: skip
    v = [np.array(x) / np.linalg.norm(x) for x in v]
    for _ in range(order):
        mid: dict[tuple[int, int], int] = {}
        f = [t for a, b, c in f for ab, bc, ca in [tuple(middle(v, mid, *e) for e in ((a, b), (b, c), (c, a)))]
             for t in ((a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca))]  # fmt: skip
    return np.array(v), np.array(f)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--synthetic", type=int, default=0)
    ap.add_argument("--heads", type=int, default=0)
    ap.add_argument("--seed", type=int, default=78)
    ap.add_argument("--threads", default="4")
    a = ap.parse_args()
    ws = workspace()
    official = ws / "oracles/freesurfer-8.2.0-probes/fs-register/fsregister"
    env = freesurfer_env() | {"OMP_NUM_THREADS": "1", "HOME": os.environ["HOME"]}
    atlas = FS_HOME if Path(FS_HOME).is_absolute() else ws / FS_HOME
    atlas = Path(atlas) / "average" / "{h}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
    bad = n = 0
    with tempfile.TemporaryDirectory() as t:
        d = Path(t)
        cases = []
        rng = np.random.default_rng(a.seed)
        for k in range(a.synthetic):
            cases.append((f"synthetic {k}", None))
        runs = ws / "oracles/freesurfer-8.2.0/runs"
        heads = [s for r in sorted(runs.glob("*-classic")) for s in sorted(r.glob("subjects/*/surf"))
                 if (s / "lh.sphere").exists() and "fsaverage" not in str(s)]  # fmt: skip
        for s in heads[: a.heads]:
            for h in ("lh", "rh"):
                cases.append((f"{s.parents[2].name} {h}", (s, h)))
        for name, head in cases:
            if head is None:
                tail = synthetic(rng, d)
                files = [str(d / "lh.sphere"), str(d / "lh.sulc"), str(atlas).format(h="lh")]
            else:
                s, h = head
                files = [str(s / f"{h}.sphere"), str(s / f"{h}.sulc"), str(atlas).format(h=h)]
                tail = ["3", "0.5", "64", "8"]
            r = compare(files + tail, d, env, official, a.threads)
            n += 1
            bad += bool(r)
            if r:
                print(name, tail, *r, sep="\n  ", flush=True)
    print(f"PIECES {n - bad} of {n} SAME")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
