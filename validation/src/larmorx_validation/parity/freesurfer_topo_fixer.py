# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_topo_fixer``'s clean room (crate larmorx-fs-topology, written from ``specs/mris_topo_fixer.md``) with FreeSurfer 8.2.0's
program, which is run, never opened.

Each line runs in a folder of small made subjects (:func:`made`); recon-all's call is made on
the recorded heads. The vertex to be told of (``-V``) and ``-verbose`` are options of debugging: FreeSurfer's program is never asked for them.
"""

from __future__ import annotations

import gzip
import re
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_fix_topology import (
    ball,
    make,
    write_surface,
    write_volume,
)
from larmorx_validation.parity.freesurfer_lines import Lines

SUITE = "freesurfer-topo-fixer"
PROGRAM = "mris_topo_fixer"


def handled(side: int, tubes: int, folds: int, rng: np.random.Generator, wide: float) -> tuple[np.ndarray, list[list[int]]]:  # fmt: skip
    """A ball with ``tubes`` handles, each a tube between two faces that lie near each other but for a ring of others, every edge in two
    faces; ``folds`` pairs of neighbours in each other's place."""
    sphere, faces = ball(side)
    near: list[set[int]] = [set() for _ in sphere]
    for t in faces:
        for v in t:
            near[v] |= set(t)
    used: set[int] = set()
    drop: set[int] = set()
    more: list[list[int]] = []
    order = [int(f) for f in rng.permutation(len(faces))]
    for _ in range(tubes):
        one = next(f for f in order if f not in drop and not used & set(faces[f]))
        around = set().union(*(near[v] for v in faces[one]))
        middle = sphere[faces[one]].mean(0)
        far = [np.inf if f in drop or (used | around) & set(faces[f]) else abs(np.linalg.norm(sphere[faces[f]].mean(0) - middle) - wide) for f in range(len(faces))]  # fmt: skip
        other = int(np.argmin(far))
        a, b = faces[one], faces[other]
        used |= around | set().union(*(near[v] for v in b))
        drop |= {one, other}
        # the turn by which the tube's edges are shortest
        turns = [[b[(k - i) % 3] for i in range(3)] for k in range(3)]
        b = min(turns, key=lambda q: float(sum(((sphere[a[i]] - sphere[q[i]]) ** 2).sum() for i in range(3))))  # fmt: skip
        for k in range(3):
            j = (k + 1) % 3
            more += [[a[k], a[j], b[k]], [a[j], b[j], b[k]]]
    faces = [t for f, t in enumerate(faces) if f not in drop] + more
    for _ in range(folds):
        t = faces[int(rng.integers(len(faces) - len(more)))]
        sphere[[t[0], t[1]]] = sphere[[t[1], t[0]]]
    return sphere, faces


def made(folder: Path, side: int = 10, tubes: int = 1, folds: int = 0, radius: float = 10.0, dent: float = 0.1, seed: int = 1, wide: float = 40.0, deep: float = -0.3) -> None:  # fmt: skip
    """A subject's folder: a ball with handles (:func:`handled`) that rise ``deep`` mm out of it (below 0: into it), its surface dented, the brain bright inside it."""
    rng = np.random.default_rng(seed)
    sphere, faces = handled(side, tubes, folds, rng, wide)
    size = 1 + dent / radius * (rng.integers(-5, 6, len(sphere)) / 5)
    size[sorted({v for t in faces[len(faces) - 6 * tubes :] for v in t})] += deep / radius
    for d in ("surf", "mri"):
        (folder / d).mkdir(parents=True)
    write_surface(folder / "surf/lh.qsphere", sphere, faces)
    write_surface(folder / "surf/lh.orig.nofix", sphere * (radius / 100) * size[:, None], faces)
    z, y, x = np.meshgrid(*[np.arange(32.0)] * 3, indexing="ij")
    r = np.sqrt((16 - x) ** 2 + (z - 16) ** 2 + (16 - y) ** 2)
    brain = np.where(r < radius, 110, np.maximum(110 - 14 * (r - radius), 0))
    write_volume(folder / "mri/brain.mgz", (brain + rng.integers(0, 9, brain.shape)).astype("u1"))
    write_volume(folder / "mri/wm.mgz", np.where(r < radius, 110, 0).astype("u1"))
    for v in ("brain", "wm"):
        p = folder / f"mri/{v}.mgz"
        p.write_bytes(gzip.compress(p.read_bytes(), 1, mtime=0))


#: The made subjects by name.
SUBJECTS: dict[str, dict] = {
    "nine": {"side": 9, "seed": 1},
    "two": {"side": 12, "tubes": 2, "seed": 2},
    "fine": {"side": 16, "tubes": 3, "folds": 1, "radius": 9, "seed": 3, "wide": 30},
    "flat": {"side": 12, "tubes": 1, "dent": 0, "deep": 0, "seed": 4},
    "fold": {"side": 12, "tubes": 1, "folds": 3, "seed": 6},
    "whole": {"side": 8, "tubes": 0, "seed": 8},
}


def fill(where: Path) -> None:
    for name, how in SUBJECTS.items():
        made(where / name, **how)
    shutil.copytree(where / "nine", where / "nothing")
    (where / "nothing/mri/wm.mgz").unlink()
    shutil.copytree(where / "nine", where / "less")
    (where / "less/surf/lh.qsphere").unlink()
    make(where / "holes", 10, holes=1)
    (where / "holes/surf/lh.qsphere.nofix").rename(where / "holes/surf/lh.qsphere")
    # two pieces, the larger one the last or the first, the smaller one a ball of its own or a pyramid
    for name, first in {"parts": True, "last": False}.items():
        shutil.copytree(where / "two", where / name)
        small, small_faces = (np.eye(4)[:, :3], [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]]) if first else ball(3)  # fmt: skip
        for f, scale, far in (("orig.nofix", 0.02, 20.0), ("qsphere", 1.0, 0.0)):
            p = where / name / f"surf/lh.{f}"
            at, faces = read_surface(p)
            two = [(at, faces), (small * (100 * scale) / np.linalg.norm(small, axis=1).max() + far, small_faces)]  # fmt: skip
            if not first:
                two.reverse()
            n = len(two[0][0])
            write_surface(p, np.concatenate([two[0][0], two[1][0]]), [*two[0][1], *[[v + n for v in t] for t in two[1][1]]])  # fmt: skip


def read_surface(p: Path) -> tuple[np.ndarray, list[list[int]]]:
    b = p.read_bytes()
    start = b.index(b"\n\n") + 2
    n, f = (int(k) for k in np.frombuffer(b, ">i4", 2, start))
    at = np.frombuffer(b, ">f4", 3 * n, start + 8).reshape(-1, 3)
    return at, np.frombuffer(b, ">i4", 3 * f, start + 8 + 12 * n).reshape(-1, 3).tolist()


def on(name: str, more: str = "", env: str = "") -> str:
    return f"SUBJECTS_DIR=. {env} -orig_name orig.nofix -out_name new {more} {name} lh"


SEED = "-seed 1234"
LINES: dict[str, tuple[str, list[str]]] = {
    "usage": ("no words, versions, what is not there, options that lack a value, that are unknown or end the program", [
        "", "--help", "-?", "-u", "-usage", "--version", "--all-info", "-h nine lh", "-help nine lh", "-zz nine lh", "nine lh", "SUBJECTS_DIR=. nine lh", "SUBJECTS_DIR=. nine", "SUBJECTS_DIR=.", "SUBJECTS_DIR=. none lh", on("nothing", SEED), on("less", SEED), on("whole", SEED), on("nine", "-seed"),
        *(f"SUBJECTS_DIR=. nine lh {o}" for o in ("-seed",)), *(f"SUBJECTS_DIR=. {o}" for o in ("-seed", "-mri", "-curv", "-qcurv", "-unmri", "-pct", "-nmin", "-loop_pct", "-smooth", "-match", "-orig_name", "-out_name")),
        "SUBJECTS_DIR=. -mgz -fast -warnings -errors -mri 1 -curv 2.5 -qcurv .5 -unmri 3 -pct .3 -nmin 4 -loop_pct .2 -smooth 2 -match 0 -seed 5x -inverted_contrast -detect_contrast -usual_contrast -asc -int -no_intersection -minimal -write -orig_name a -out_name b nine lh",
        "SUBJECTS_DIR=. -MGZ -Fast -nmin 0 -nmin -3 -match 7 nine lh"]),
    "checks": ("surfaces that cannot be corrected: holes, pieces, faces that cut each other; those that are whole", [
        on("holes", SEED), on("holes", f"-int {SEED}"), *(on(s, f"{o} {SEED}") for s in ("parts", "last") for o in ("", "-int", "-int -match 0")), *(on(s, SEED) for s in ("nine", "two", "fine", "flat", "fold"))]),
}  # fmt: skip


def mask(text: str) -> str:
    return re.sub(r"(topology fixing took )\S+", r"\1*", text)


def draw(rng: np.random.Generator, where: Path) -> str:
    raise NotImplementedError


#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (8, 1), "standard": (120, 2)}
OF_LINES = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": ("FS-1541", "FS-1542")})
