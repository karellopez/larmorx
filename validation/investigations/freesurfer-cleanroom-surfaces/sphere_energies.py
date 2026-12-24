# SPDX-License-Identifier: Apache-2.0
"""Two things FreeSurfer's ``mris_sphere`` does that decide how close a clean room's spheres come to it, seen from outside: its program (a black
box) prints its energies, and the distances of vertex 0, when ``FREESURFER_logSSE`` is set (no diagnostic level is involved).

    PYTHONPATH=validation/src python -P sphere_energies.py scale          # which area the distances' energy is scaled by
    PYTHONPATH=validation/src python -P sphere_energies.py draws [200]    # how often each neighbour of a ring is drawn

Both run on the package's own ``fsaverage4`` (2,562 vertices, left), in temporary folders. ``scale``: one surface with folds, no neighbour drawn
(``-vnum 3 0``), no average: the energy at the start computed here with each area. ``draws``: runs of other seeds, each stopped when vertex 0's
distances are printed; the neighbours drawn are recognised by them.
"""

from __future__ import annotations

import math
import re
import shutil
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np
from scipy import sparse

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "freesurfer-mris-sphere-compare"))

from sphere import fs_home, official_env  # noqa: E402


def first_energies(folder: Path, words: list[str]) -> tuple[list[float], dict[str, float]]:
    """Vertex 0's original distances and the energies of the first time they are printed; the run is stopped then."""
    env = official_env(1, folder) | {"FREESURFER_logSSE": "1", "SUBJECTS_DIR": str(folder)}
    line = ["stdbuf", "-oL", str(fs_home() / "bin" / "mris_sphere"), *words]
    run = subprocess.Popen(line, cwd=folder, env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")  # fmt: skip
    far, told = [], ""
    for text in run.stdout:
        if "logSSE:2 " in text:
            break
        if m := re.search(r"dist_orig_n:(\S+)", text):
            far.append(float(m[1]))
        told += text
    run.kill()
    run.wait()
    found = re.findall(r"new (sse_\w+)\s*[:=]\s*(\S+)|(neg_area):(\S+)", told)
    return far, {a or c: float(b or d) for a, b, c, d in found}


def given(folder: Path) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    (folder / "surf").mkdir()
    for name in ("lh.inflated", "lh.smoothwm"):
        shutil.copyfile(fs_home() / "subjects" / "fsaverage4" / "surf" / name, folder / "surf" / name)  # fmt: skip
    white, faces = nf.read_geometry(folder / "surf" / "lh.smoothwm")
    return white.astype(np.float32), nf.read_geometry(folder / "surf" / "lh.inflated")[0], faces


def scale() -> None:
    with tempfile.TemporaryDirectory() as made:
        folder = Path(made)
        white, start, faces = given(folder)
        # folds: every seventh vertex pushed two edges away
        rng = np.random.default_rng(3)
        start[::7] += rng.normal(0, 6, start[::7].shape)
        nf.write_geometry(folder / "surf" / "lh.start", start, faces)
        start = nf.read_geometry(folder / "surf" / "lh.start")[0]
        words = [
            "-vnum",
            "3",
            "0",
            "-a",
            "0",
            "-remove_negative",
            "0",
            "-seed",
            "1",
            "surf/lh.start",
            "surf/lh.out",
        ]
        _, theirs = first_energies(folder, words)
    n = len(white)
    a, b, c = (start[faces[:, k]].astype(float) for k in range(3))
    size = start.max(0) - start.min(0)
    by = min(1.0, 75 / size.max())
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2 * by**2
    ball = start * by
    ball = ball - (ball.max(0) + ball.min(0)) / 2
    ball *= 100 / np.linalg.norm(ball, axis=1, keepdims=True)
    a, b, c = (ball[faces[:, k]] for k in range(3))
    turned = np.cross(b - a, c - a)
    folded = np.linalg.norm(turned, axis=1)[(turned * (a + b + c)).sum(1) < 0].sum() / 2
    ij = faces[:, [0, 1, 1, 2, 2, 0]].ravel(), faces[:, [1, 0, 2, 1, 0, 2]].ravel()
    one = sparse.csr_matrix((np.ones(len(ij[0])), ij), shape=(n, n)) + sparse.identity(n)
    near = (one @ one @ one).tocoo()
    i, j = near.row[near.row != near.col], near.col[near.row != near.col]
    apart = np.linalg.norm((white[i] - white[j]).astype(float), axis=1)
    chord = np.linalg.norm(ball[i] - ball[j], axis=1)
    # (the chord itself up to a cosine of 0.99)
    now = np.where(
        np.arccos(np.clip(1 - chord**2 / 2e4, -1, 1)) < math.acos(0.99),
        chord,
        200 * np.arcsin(chord / 200),
    )
    print(f"FreeSurfer: the distances' energy {1e6 * theirs['sse_dist']:.6g} of {len(i)} pairs; {folded:.1f} mm2 of the sphere's {4 * math.pi * 1e4:.0f} are folded")  # fmt: skip
    for area_, what in ((area, "as scaled to 75 mm"), (area / by**2, "as read")):
        for less, whole in ((0.0, "the whole sphere"), (folded, "the sphere less its folded area")):
            s = math.sqrt(area_ / (4 * math.pi * 1e4 - less))
            print(f"  {((s * now - apart) ** 2).sum():.6g}: the surface's area {what} over {whole}")


def draws(runs: int) -> None:
    with tempfile.TemporaryDirectory() as made:
        folder = Path(made)
        x, _, faces = given(folder)
        rings = [[0]]
        around = defaultdict(list)
        for a, b, c in faces:
            for v, p, q in ((a, c, b), (b, a, c), (c, b, a)):
                around[v] += [w for w in (p, q) if w not in around[v]]
        ring, far = {0: 0}, {0: 0.0}
        length = lambda a, b: float(np.linalg.norm(x[a] - x[b]))  # noqa: E731
        for r in range(1, 8):
            new = []
            for u in rings[-1]:
                for w in around[u]:
                    if w not in ring:
                        ring[w] = r
                        new.append(w)
            # straight to the second ring, then along the edges, each a little shorter
            for w in new:
                far[w] = length(0, w) if r <= 2 else min(length(w, u) / 1.09 + far[u] for u in around[w] if ring.get(u) == r - 1)  # fmt: skip
            for w in new:
                far[w] = min([far[w], *(length(w, u) / 1.09 + far[u] for u in around[w] if ring.get(u) == r)])  # fmt: skip
            rings.append(new)
        whole = sum(len(r) for r in rings[1:4])
        seen = {r: np.zeros(len(rings[r])) for r in range(4, 8)}
        for seed in range(1, runs + 1):
            d = first_energies(folder, ["-seed", str(seed), "surf/lh.inflated", "surf/lh.out"])[0][whole:]  # fmt: skip
            for r in seen:
                each = np.array([far[w] for w in rings[r]])
                for z in d[8 * (r - 3) : 8 * (r - 3) + 8]:
                    k = np.flatnonzero(np.abs(each - z) < 2e-5 * z)
                    if len(k) == 1:
                        seen[r][k[0]] += 1
    for r, count in seen.items():
        print(f"ring {r}, {len(count)} vertices: the first drawn {count[0]:.0f} times, the last {count[-1]:.0f}, the others {count[1:-1].mean():.1f} on average")  # fmt: skip


if __name__ == "__main__":
    if sys.argv[1] == "scale":
        scale()
    else:
        draws(int(sys.argv[2]) if len(sys.argv) > 2 else 200)
