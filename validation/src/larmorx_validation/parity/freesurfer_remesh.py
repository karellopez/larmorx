# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_remesh`` (the clean room of crate larmorx-fs-surfaces, written from ``specs/mris_remesh.md``) with FreeSurfer 8.2.0's
program, which is run, never opened.

The program makes a surface's triangles even, and what comes out hangs on the order of everything it does: edges are numbered as the
triangles name them, equal lengths go by those numbers. So the surfaces made here are cubes in quarter steps, whose many equal edges put
that order to the test, dented, overlapping, open, with a vertex no triangle has, and rough ones; every status, line and file is compared.
Then recon-all's call on the recorded heads: every coordinate and face of the surfaces it kept.
"""

from __future__ import annotations

import os
import shutil
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_inflate import surface
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-remesh"
PROGRAM = "mris_remesh"


def cube(n: int, away: float = 0.0) -> tuple[np.ndarray, np.ndarray]:
    """The skin of a cube of ``n`` by ``n`` by ``n``, its corner ``away`` from the origin: two triangles a unit square."""
    number: dict[tuple[int, ...], int] = {}
    faces = []
    for axis in range(3):
        for side in (0, n):
            for i in range(n):
                for j in range(n):
                    square = []
                    for a, b in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)):
                        p = [0, 0, 0]
                        p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3] = side, a, b
                        square.append(number.setdefault(tuple(p), len(number)))
                    a, b, c, d = square if side else square[::-1]
                    faces += [(a, b, c), (a, c, d)]
    return np.array(list(number), float) + away, np.array(faces)


def fill(where: Path) -> None:
    at, faces = cube(6, -3.0)
    put = lambda name, p, f: (where / name).write_bytes(surface(np.asarray(p, np.float32), f))  # noqa: E731
    put("lh.cube", at, faces)
    dent = at.copy()
    dent[np.abs(at - [0, 0, 3]).sum(1).argmin()] = [0, 0, -3.75]
    put("lh.dent", dent, faces)
    other, theirs = cube(6, -1.25)
    put("lh.two", np.concatenate([at, other]), np.concatenate([faces, theirs + len(at)]))
    put("lh.open", at, faces[2:])
    put("lh.free", np.insert(at, 9, 9, 0), np.where(faces >= 9, faces + 1, faces))
    put("rh.cube", at / 2, faces)
    put("lh.rough", at + np.round(np.random.default_rng(3).normal(size=at.shape) * 1.2) / 4, faces)
    # (its flat sides hold two faces that lie apart and are taken to cut each other: found by random testing, 1 case of 1,450)
    rough(where / "lh.flat", 1527442892, 13, 0, 0.6, 0)
    # (an edge with three triangles)
    put("lh.fin", np.concatenate([at, [[0, 0, 9]]]), np.concatenate([faces, [[*faces[0][:2], len(at)]]]))  # fmt: skip


def on(name: str, *calls: str) -> list[str]:
    return [f"{c} -i {name} -o {name[:2]}.o" for c in calls]


LINES: dict[str, tuple[str, list[str]]] = {
    "even": ("--remesh: every edge a little shorter than they are", [
        *on("lh.cube", "--remesh --iters 3", "--remesh", "--remesh --iters 0", "--remesh --iters 1"), *on("lh.dent", "--remesh --iters 3"), *on("lh.two", "--remesh --iters 3"),
        *on("lh.open", "--remesh --iters 2"), *on("lh.free", "--remesh --iters 2"), *on("rh.cube", "--remesh --iters 2"), *on("lh.rough", "--remesh --iters 4"), *on("lh.fin", "--remesh --iters 2")]),
    "count": ("--nvert and --desired-face-area: a count of vertices", [
        *on("lh.cube", "--nvert 150 --iters 2", "--nvert 300", "--nvert -5", "--nvert 100 --iters 0", "--nvert 12 --iters 2", "--nvert 0 --iters 1", "--desired-face-area 0.8 --iters 2", "--desired-face-area -1", "--desired-face-area 0", "--desired-face-area nan"),
        *on("lh.dent", "--nvert 200 --iters 1"), *on("lh.rough", "--nvert 120 --iters 3", "--desired-face-area 0.4", "--nvert 385 --iters 1"), *on("lh.flat", "--desired-face-area 0.15 --iters 7")]),
    "length": ("--edge-len", [
        *on("lh.cube", "--edge-len 0.6 --iters 2", "--edge-len 1.7", "--edge-len nan", "--edge-len 30"), *on("lh.dent", "--edge-len -1 --iters 1"), *on("lh.rough", "--edge-len 0.9")]),
    "messages": ("the command line, and files that are not there or cannot be written", [
        "", "-h", "--help", "--version", "--all-info", "--remesh -i lh.cube", "--remesh -o lh.o", *on("lh.cube", "--remesh --nvert 5", "", "--remesh --iters two", "--remesh -zz", "--edge-len", "--nvert 1.5"), "--remesh -i lh.none -o lh.o",
        "--remesh --iters 1 -i lh.cube -o lh.o.asc", *(f"{x} -i lh.rough -o lh.o.{e}" for x in ("--remesh --iters 1", "--nvert 119 --iters 2") for e in ("gii", "geo")), "--remesh --iters 1 -i lh.cube -o no/lh.o", "--remesh --iters 1 --input lh.cube --output lh.o more"]),
}  # fmt: skip
#: Seeded surfaces of each tier, each with one call: their count and seed.
RANDOM = {"smoke": (12, 1), "standard": (300, 2)}


def rough(path: Path, seed: int, side: int, step: float, noise: float, missing: int) -> None:
    """A cube of ``side`` squares a side, longer one way than another, its vertices ``noise`` from their places in steps of ``step`` (0: not
    at all), ``missing`` triangles left out."""
    rng = np.random.default_rng(seed)
    at, faces = cube(side)
    at = (at - at.mean(0)) * rng.choice([0.5, 1, 1.25], 3)
    if step:
        at += np.round(rng.normal(size=at.shape) * noise / step) * step
    faces = np.delete(faces, rng.choice(len(faces), missing, replace=False), 0)
    path.write_bytes(surface(at.astype(np.float32), faces))


def draw(rng: np.random.Generator, where: Path) -> str:
    """A rough cube in the folder, some of it cut out or drawn long, and a call that remeshes it."""
    side = int(rng.integers(2, 9))
    # (in quarter steps equal lengths stay; in small ones every length is its own)
    step, noise = float(rng.choice([0, 0.25, 0.001])), float(rng.uniform(0, 0.5))
    missing = int(rng.integers(1, 4)) if rng.random() < 0.15 else 0
    rough(where / "lh.drawn", int(rng.integers(1 << 30)), side, step, noise, missing)
    words = {
        0: "--remesh", 1: "--remesh", 2: f"--edge-len {rng.uniform(0.4, 2.5):.3f}", 3: f"--nvert {rng.integers(8, 12 * side * side + 4)}", 4: f"--desired-face-area {rng.uniform(0.2, 2):.3f}",
    }[int(rng.integers(0, 5))]  # fmt: skip
    return f"{words} --iters {rng.integers(1, 5)} -i lh.drawn -o lh.o"


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {})


def run_head(head: Path, side: str, threads: int, checks: CheckList) -> None:
    """recon-all's call in both modes: every coordinate and face of the surface it kept (a later step wrote that file's tags anew)."""
    theirs = nf.read_geometry(head / "surf" / f"{side}.orig")
    for mode in ("reproduce", "fix"):
        with folder(lambda where: None) as at:
            name = f"{side}.orig.premesh"
            shutil.copyfile(head / "surf" / name, at.where / name)
            words = ["--remesh", "--iters", "3", "--input", name, "--output", f"{side}.orig"]
            env = {"OMP_NUM_THREADS": str(threads)}
            (code, _, err), _ = larmorx(PROGRAM, words, at.where, env, mode)
            wrong = f"status {code}: {err[-300:]}" if code else ""
            if not wrong:
                mine = nf.read_geometry(at.where / f"{side}.orig")
                same = all(np.array_equal(a, b) for a, b in zip(mine, theirs, strict=True))
                wrong = "" if same else f"{len(mine[0])} vertices, FreeSurfer {len(theirs[0])}: not the same"  # fmt: skip
        checks(f"{side}, {mode}: every coordinate and face", not wrong, detail=wrong)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "head":
        _, head, side, threads = case.payload
        run_head(Path(head), side, threads, checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "surf" / "rh.orig.premesh").is_file()]
    heads.sort(key=lambda h: (h / "surf" / "rh.orig.premesh").stat().st_size)
    out = LINES_OF.cases(tier)
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        for side in ("rh",) if tier == "smoke" else ("lh", "rh"):
            what = "recon-all's call on a recorded head"
            out.append(Case(f"head-{h.parent.parent.name}-{side}-{h.name}", "recorded", what, ("head", os.fspath(h), side, 1 + 3 * (k % 2))))  # fmt: skip
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_remesh: the clean room",
        tool="larmorx freesurfer mris_remesh (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_remesh, run beside larmorx in a folder made for the case; recon-all's own surfaces",
        thresholds=[
            (
                "every option, target and failure: exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
            (
                "recon-all's call on the recorded heads, both modes, on one thread and on four",
                "every coordinate and face of the surface it kept",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_remesh.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen calls (every target, option and failure, on cubes whose many equal edges test the order of the steps), "
            "seeded surfaces with seeded targets, and recon-all's call on the recorded heads.",
        ],
    )
