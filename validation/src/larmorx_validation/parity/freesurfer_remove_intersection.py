# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_remove_intersection``'s clean room (crate larmorx-fs-topology, written from ``specs/mris_remove_intersection.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small surfaces made here; recon-all's own calls are replayed on what its recordings kept. The vertex whose way
the program tells (``-V``) is an option of debugging: FreeSurfer's program is never asked for it.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_first_surface import (
    REPLAY,
    ascii_surface,
    boundary,
    label,
    solid,
    volume,
)
from larmorx_validation.parity.freesurfer_fix_topology import write_surface
from larmorx_validation.parity.freesurfer_lines import Lines, folder, recon_all_log
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-remove-intersection"
PROGRAM = "mris_remove_intersection"


def cube(n: int = 6) -> tuple[np.ndarray, list[list[int]]]:
    return boundary(np.ones((n, n, n), bool))


def bag(folds: float, seed: int, n: int = 12) -> tuple[np.ndarray, list[list[int]]]:
    """A flat box of n by n by 2 voxels bent into waves of ``folds`` mm and shaken: its two sides cut each other."""
    at, faces = boundary(np.ones((n, n, 2), bool))
    rng = np.random.default_rng(seed)
    bent = at + rng.uniform(-0.2, 0.2, at.shape)
    bent[:, 0] += folds * np.sin(at[:, 0] * 1.3)
    bent[:, 2] = 0.6 * at[:, 2] + folds * np.cos(at[:, 0] * 0.9 + at[:, 1] * 0.4)
    return bent, faces


def fill(where: Path) -> None:
    """The surfaces and labels every line may use."""
    at, faces = cube()
    write_surface(where / "lh.cube", at, faces)
    pushed = at.copy()
    pushed[(at == [0, 0, 3]).all(1), 2] = -5.25
    write_surface(where / "lh.pushed", pushed, faces)
    ascii_surface(where / "lh.pushed.asc", pushed, faces)
    ascii_surface(where / "lh.torn.asc", pushed, faces, {"f": {0: 1, 5: 2, 90: 1}})
    ascii_surface(where / "lh.cut.asc", pushed, faces, {"v": {0: 1}})
    small, few = cube(4)
    both = np.concatenate([at, small + np.array([2.3, 1.1, 0.7])])
    write_surface(where / "lh.overlap", both, faces + [[v + len(at) for v in t] for t in few])
    write_surface(where / "lh.ring", *ring())
    for k, folds in enumerate((0.4, 0.9, 1.6)):
        write_surface(where / f"lh.bag{k}", *bag(folds, k))
    write_surface(where / "lh.bag.pial", bag(0.9, 1)[0] * 1.05, bag(0.9, 1)[1])
    write_surface(where / "lh.open", pushed, faces[2:])
    flap = [*faces, [faces[7][0], faces[7][1], 5]]
    write_surface(where / "lh.flap", pushed, flap)
    # faces beyond FreeSurfer's lists: a metre from the origin, and in more voxels than one list holds
    write_surface(where / "lh.far", pushed + np.array([997.5, 0, 0]), faces)
    box, sides = cube(1)
    wide = np.concatenate([(box + 3) * 41.3 - 1020, (box + 3) * 40 + np.array([-1022.3, -1001, -1003])])  # fmt: skip
    write_surface(where / "lh.away", wide, sides + [[v + 8 for v in t] for t in sides])
    write_surface(where / "lh.large", (box + 3) * 140 - 70, sides)
    write_surface(where / "lh.none", np.zeros((0, 3)), [])
    flat = at.copy()
    flat[:, 0] *= 0.001
    write_surface(where / "lh.flat", flat, faces)
    n = len(bag(0.9, 1)[0])
    label(where / "all.label", list(range(n)))
    label(where / "half.label", list(range(0, n, 2)) + list(range(n // 2)))
    label(where / "beyond.label", [1, 2, 100000])
    label(where / "empty.label", [])
    volume(where / "v.mgh", np.ones((2, 2, 2), "u1"))
    (where / "sub").mkdir()


def ring() -> tuple[np.ndarray, list[list[int]]]:
    """A box whose top is pushed through its bottom but for its middle: a ring of crossing faces around a hole."""
    at, faces = boundary(np.ones((14, 14, 3), bool))
    far = np.hypot(at[:, 0] - 4, at[:, 1] - 4)
    top = (at[:, 2] == 0) & (far > 2.2) & (far < 4.5)
    out = at.copy()
    out[top, 2] -= 5.3
    return out, faces


HELPS = [
    "",
    "--help",
    "--usage",
    "-h",
    "-u",
    "-?",
    "-usage",
    "-help",
    "--version",
    "-version",
    "--all-info",
]
LINES: dict[str, tuple[str, list[str]]] = {
    "usage": ("the help, versions, options that lack a value or are unknown, names", [
        *HELPS, "lh.cube", "-version lh.cube x", "--version lh.cube", "--version lh.cube x", "-", "- lh.cube x", "-zz lh.cube x", "-V", "-fill-holes", "-map", "-map lh.pushed", "-map none", "-notches", "-notches lh.bag1", "-notches lh.bag1 1 0 all.label", "-notches lh.bag1 1 0 all.label 3 -1 .1",
        "-notches none", "-remove-hah", "-remove-hah lh.bag1", "-remove-hah lh.bag1 90 1 2", "-remove-hah lh.bag1 90 1 2 x", "-remove-hah none 1", "none x", "v.mgh x", "lh.none x", "lh.cube nowhere/x", "lh.cube sub", "lh.pushed nowhere/x.gii", "lh.pushed nowhere/x.stl", "lh.cube x more"]),
    "surfaces": ("crossing faces of every kind, holes filled, every kind of file, in place", [
        *(f"{o}lh.{s} x" for o in ("", "-fill-holes ") for s in ("cube", "pushed", "overlap", "ring", "bag0", "bag1", "bag2", "open", "flap", "flat", "far")), "lh.pushed lh.pushed", "-FILL-HOLES -no-fill-holes lh.ring x", "-no-fill-holes -Fill-Holes lh.ring x",
        "lh.pushed.asc x", "lh.pushed.asc x.asc", "lh.torn.asc x.asc", "lh.cut.asc x.asc", "lh.pushed x.stl", "lh.cube x.stl", "lh.pushed x.gii", "lh.pushed x.vtk", "lh.pushed x.tri", "lh.pushed x.mgz", "FS_GII=.gii lh.pushed x", "OMP_NUM_THREADS=3 lh.bag2 x", "lh.away x"]),
    "map": ("maps of the crossing faces, moved along the normals, holes filled, every kind of volume", [
        "-map lh.pushed x.mgh", "-map lh.pushed x.mgz", "-map lh.pushed x.nii", "-map lh.cube x.mgh", "-map lh.cube x.mgh -4", "-map lh.cube x.mgh -2.75", "-map lh.cube x.mgh abc", "-map lh.cube x.mgh 0x1p2 more", "-fill-holes -map lh.ring x.mgh", "-map lh.ring x.mgh", "-map lh.bag0 x.mgh 0.7", "-map lh.bag0 x.mgh -.7",
        "-fill-holes -map lh.bag0 x.mgh -.7", "-map lh.cube nowhere/x.mgh", "-map lh.cube x", "-map lh.cube x.w", "-map lh.cube x.gii", "-map lh.torn.asc x.mgh", "-map lh.cube x.mgh nan", "-map lh.away x.mgh", "-map lh.large x.mgh", "-map lh.none x.mgh", "-map lh.open x.mgh", "-no-fill-holes -map lh.bag2 x.mgh"]),
    "notches": ("notches by every value, labels, a pial surface, outputs that cannot be written", [
        "FREESURFER_SEED=5 -notches lh.bag1 1 0 all.label 1 -1 0 p", "FREESURFER_SEED=5 -notches lh.bag1 1 0 all.label 1 -1 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 0 all.label 1 -1 0 p o.mgz lh.bag.pial", "FREESURFER_SEED=5 -notches lh.bag1 1 .05 all.label 3 -1 .2 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag2 .5 -9 half.label 2 5 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag2 .5 -9 half.label 2 0 0.3 p o.mgh",
        "FREESURFER_SEED=5 -notches lh.bag0 1 -100 all.label 1 -1 0 p o.mgh", "-notches lh.bag0 -.5 -100 all.label 1 x -1 p o.nii", "FREESURFER_SEED=5 -notches lh.cube 1 0 all.label 1 -1 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 0 beyond.label 1 -1 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 0 none.label 1 -1 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 0 empty.label 1 -1 0 p o.mgh",
        "FREESURFER_SEED=5 -notches lh.bag1 x 0 all.label 1 -1 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 x all.label 1 -1 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 0 all.label x -1 0 p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 0 all.label 1 -1 x p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 -9 all.label 1 -1 0 nowhere/p o.mgh", "FREESURFER_SEED=5 -notches lh.bag1 1 -9 all.label 1 -1 0 p nowhere/o.mgh",
        "FREESURFER_SEED=5 -notches lh.bag1 1 -9 all.label 1 -1 0 p o.mgh lh.cube", "FREESURFER_SEED=5 -notches lh.bag1 1 -9 all.label 1 -1 0 p o.mgh none", "FREESURFER_SEED=5 -notches lh.bag1 1 -9 all.label 1 -1 0 p o", "FREESURFER_SEED=5 -notches lh.open 1 -9 all.label 1 -1 0 p o.mgh", "FREESURFER_SEED=7 -notches lh.bag1 1 -9 all.label 1 -1 0 p o.mgz", "FREESURFER_SEED=5 -notches lh.ring 0 -9 all.label 1 -1 0 p o.mgh"]),
    "folds": ("sharp folds smoothed by every value, maps and surfaces of every kind", [
        "-remove-hah lh.bag1 90 1 5 x m.mgh", "-remove-hah lh.bag1 60 0 3 x m.mgh", "-remove-hah lh.bag2 100 3 75 x m.mgz", "-remove-hah lh.pushed 91 0 1 x m.mgh", "-remove-hah lh.cube 90 0 1 x m.mgh", "-remove-hah lh.cube 89.99 1 2 x m.mgh", "-remove-hah lh.cube 90.01 1 2 x m.mgh", "-remove-hah lh.cube -1 0 1 x m.mgh", "-remove-hah lh.cube 180 0 1 x m.mgh",
        "-remove-hah lh.bag1 0 2 1 x m.mgh", "-remove-hah lh.bag1 100 -1 0 x m.mgh", "-remove-hah lh.bag1 40 0 1 x m.mgh", "-remove-hah lh.bag1 x 1 5 x m.mgh", "-remove-hah lh.bag1 90 x 5 x m.mgh", "-remove-hah lh.bag1 90 1 x x m.mgh", "-remove-hah lh.bag1 90 1 5 x.stl m.mgh", "-remove-hah lh.bag1 90 1 5 x.asc m.mgh", "-remove-hah lh.bag1 90 1 5 nowhere/x m.mgh",
        "-remove-hah lh.bag1 90 1 5 x nowhere/m.mgh", "-remove-hah lh.bag1 90 1 5 x.gii m.nii", "-remove-hah lh.open 80 1 5 x m.mgh", "-remove-hah lh.flap 80 1 5 x m.mgh", "-remove-hah lh.flat 100 1 5 x m.mgh", "-remove-hah lh.ring 100 1 5 x m.mgh", "-remove-hah lh.none 90 1 5 x m.mgh"]),
}  # fmt: skip


def mask(text: str) -> str:
    # (the system's name of the process, which is Python's here)
    text = re.sub(r"(?m)^\S+( supposed to be reproducible)", r"*\1", text)
    return re.sub(r"(intersection removal took )\S+", r"\1*", text)


def some_surface(rng: np.random.Generator) -> tuple[np.ndarray, list[list[int]]]:
    """A surface of random voxels or a wavy box, its vertices moved so that faces cut each other."""
    if rng.random() < 0.4:
        return bag(float(rng.choice([0.3, 0.8, 1.3, 2])), int(rng.integers(1 << 30)), int(rng.integers(4, 13)))  # fmt: skip
    at, faces = boundary(solid(rng))
    if rng.random() < 0.7:
        at = at * rng.choice([0.5, 1, 1.5]) + rng.normal(0, float(rng.choice([0.1, 0.4, 0.9])), at.shape)  # fmt: skip
    else:
        at = at + rng.integers(-3, 4, at.shape) * 0.5
    return at, faces


def draw(rng: np.random.Generator, where: Path) -> str:
    at, faces = some_surface(rng)
    if rng.random() < 0.1:
        faces = [f for f in faces if rng.random() > 0.05]
    name = "r.asc" if rng.random() < 0.15 else "r.surf"
    (ascii_surface if name == "r.asc" else write_surface)(where / name, at, faces)
    what = rng.choice(["", "map", "notches", "remove-hah"], p=[0.5, 0.15, 0.2, 0.15])
    fill = str(rng.choice(["", "-fill-holes ", "-no-fill-holes "], p=[0.5, 0.45, 0.05]))
    if what == "map":
        far = rng.choice(["", "-0.5", "0.75", "1.5", "-2"])
        return f"{fill}-map {name} x.mgh {far}"
    if what == "notches":
        n = len(at)
        held = np.flatnonzero(rng.random(n) < 0.8) if n else []
        label(where / "r.label", [int(v) for v in held])
        pial = ""
        if rng.random() < 0.4:
            write_surface(where / "r.pial", at * 1.1, faces)
            pial = "r.pial"
        numbers = f"{rng.choice([0, 0.5, 1, -0.7])} {rng.choice([-9, 0, 0.05, 0.5])}"
        limits = f"{rng.integers(0, 5)} {rng.choice([-1, 0, 6, 30])} {rng.choice([0, 0.1, 0.3])}"
        return f"FREESURFER_SEED={rng.integers(1, 9)} -notches {name} {numbers} r.label {limits} p.json o.mgh {pial}"
    if what == "remove-hah":
        numbers = (
            f"{rng.choice([45, 70, 90, 100, 130])} {rng.integers(0, 4)} {rng.choice([1, 3, 10])}"
        )
        return f"-remove-hah {name} {numbers} x m.mgh"
    return f"{fill}{name} {rng.choice(['x', 'x', 'x.asc', 'x.gii', 'x.stl', name])}"


#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = ("FS-1510", "FS-1511", "FS-1514", "FS-372")
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (20, 1), "standard": (300, 2)}
OF_LINES = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def replay(run: str, checks: CheckList) -> None:
    """recon-all's own calls of a recording done again on what it kept before each: every file the recorded one, on 1 and on 4 threads."""
    listed = subprocess.run([*REPLAY, "steps", run], capture_output=True, text=True, check=True)
    steps = [w[0] for w in map(str.split, listed.stdout.splitlines()) if len(w) > 1 and w[1] == PROGRAM]  # fmt: skip
    checks("the recorded steps", len(steps) > 0, metric="steps", value=len(steps))
    import larmorx

    # (the replay starts it with an environment of its own)
    home = Path(larmorx.__file__).resolve().parents[1]
    for threads, mode in (("1", "reproduce"), ("4", "fix")):
        if not steps:
            return
        with folder(lambda where: None) as at:
            ours = f"env PYTHONPATH={home} {sys.executable} -m larmorx --implementation clean-room --upstream-defects {mode} freesurfer"
            out = at.where / "report.json"
            call = [*REPLAY, "run", "--threads", threads, "--work", str(at.where / "work"), "--command", ours, "--json", str(out), run, *steps]  # fmt: skip
            done = subprocess.run(call, capture_output=True, text=True, check=False)
            reports = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else []
            what = f"{mode}, {threads} threads"
            checks(f"{what}: every step done", len(reports) == len(steps), detail=done.stderr[-300:])  # fmt: skip
            for r in reports:
                files = "; ".join(f"{x['path']}: {x['detail']}" for x in r["files"])
                checks(f"{what}: {r['step']}", r["verdict"] == "reproduced", detail=files[:600])


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        replay(case.payload[1], checks)
    else:
        OF_LINES.run(case.payload[1], checks)


#: The run the smoke tier looks at.
QUICK = "ds005454-sub-16-classic"


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(f"lines-{c.id}", c.category, c.description, ("lines", c)) for c in OF_LINES.cases(tier)]  # fmt: skip
    # (the longitudinal stream begins with the template's surfaces and never asks for it)
    runs = [h.parent.parent.name for h in recorded() if PROGRAM in recon_all_log(h)]
    if tier == "smoke":
        runs = [r for r in runs if r == QUICK]
    what = "recon-all's calls on a recorded head, both hemispheres"
    return out + [Case(f"calls-{r}", "recorded", what, ("recorded", r)) for r in runs]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's mris_remove_intersection: the clean room",
        tool="larmorx freesurfer mris_remove_intersection (the clean room, crates/larmorx-fs-topology)",
        reference="FreeSurfer 8.2.0's mris_remove_intersection, run beside larmorx in a folder made for the case; recon-all's own surfaces",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`"),
            ("the default", "identical, or the specification's answer with the defect named"),
            ("recon-all's calls", "every byte of the surface but its date and user"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_remove_intersection.md`, the library's texts and runs of FreeSurfer's program. "
        "The hours in the line `intersection removal took` are hidden. `-V`, which tells one vertex's way, is an option of debugging, by which FreeSurfer's programs may print their licence file: larmorx's is written from the specification and compared with nothing.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines and seeded ones of every option on small made surfaces, and recon-all's calls on the recorded heads, on one and on four threads.",
        ],
    )  # fmt: skip
