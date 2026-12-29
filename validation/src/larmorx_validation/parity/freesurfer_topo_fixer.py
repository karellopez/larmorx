# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_topo_fixer``'s clean room (crate larmorx-fs-topology, written from ``specs/mris_topo_fixer.md``) with FreeSurfer 8.2.0's
program, which is run, never opened.

Each line runs in a folder of small made subjects (:func:`made`); recon-all's call with ``-use-new-fixer`` is made on hemispheres of recorded
heads (:func:`run_head`). Options of debugging (``-V``, ``-verbose``, ``-verbose_low``) stand in no line: FreeSurfer's program is never asked
for them, so they are compared with nothing.
"""

from __future__ import annotations

import difflib
import gzip
import re
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, official
from larmorx_validation.parity.freesurfer_fix_topology import (
    ball,
    make,
    write_surface,
    write_volume,
)
from larmorx_validation.parity.freesurfer_lines import Lines, folder, larmorx, undated
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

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


def made(folder: Path, side: int = 10, tubes: int = 1, folds: int = 0, radius: float = 10.0, dent: float = 0.1, seed: int = 1, wide: float = 40.0, deep: float = -0.3, cap: float | None = None) -> None:  # fmt: skip
    """A subject's folder: a ball with handles (:func:`handled`) that rise ``deep`` mm out of it (below 0: into it), its surface dented, the brain bright inside it.
    The sphere beyond ``cap`` (of 100) folded back over the rest: one defect with every handle there, smaller ones in its holes."""
    rng = np.random.default_rng(seed)
    sphere, faces = handled(side, tubes, folds, rng, wide)
    size = 1 + dent / radius * (rng.integers(-5, 6, len(sphere)) / 5)
    size[sorted({v for t in faces[len(faces) - 6 * tubes :] for v in t})] += deep / radius
    for d in ("surf", "mri"):
        (folder / d).mkdir(parents=True)
    round_ = sphere.copy()
    if cap is not None:
        round_[:, 0] = np.where(round_[:, 0] > cap, 2 * cap - round_[:, 0], round_[:, 0])
    write_surface(folder / "surf/lh.qsphere", round_, faces)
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
    "knots": {"side": 14, "tubes": 9, "folds": 12, "seed": 903871, "wide": 20, "deep": 0, "dent": 0, "cap": 60},
    "holed": {"side": 18, "tubes": 8, "folds": 28, "seed": 604482, "wide": 60, "dent": 0.3, "cap": 60},
    "caps": {"side": 25, "tubes": 11, "folds": 19, "seed": 63626, "wide": 40, "deep": 0, "dent": 0, "cap": 60},
    "spread": {"side": 16, "tubes": 6, "folds": 4, "seed": 105256, "wide": 30, "dent": 0, "cap": 60},
    "vast": {"side": 12, "tubes": 11, "folds": 5, "seed": 474457, "wide": 60, "deep": 0.4, "dent": 0.3, "cap": 40},
}  # fmt: skip


def fill(where: Path) -> None:
    for name, how in SUBJECTS.items():
        made(where / name, **how)
    shutil.copytree(where / "nine", where / "nothing")
    (where / "nothing/mri/wm.mgz").unlink()
    shutil.copytree(where / "nine", where / "less")
    (where / "less/surf/lh.qsphere").unlink()
    make(where / "holes", 10, holes=1)
    (where / "holes/surf/lh.qsphere.nofix").rename(where / "holes/surf/lh.qsphere")
    # a brain darker inside than out, and one of one value
    for name, of in {"dark": lambda b: 130 - b, "even": lambda b: np.full_like(b, 90)}.items():
        shutil.copytree(where / "two", where / name)
        z, y, x = np.meshgrid(*[np.arange(32.0)] * 3, indexing="ij")
        r = np.sqrt((16 - x) ** 2 + (z - 16) ** 2 + (16 - y) ** 2)
        brain = of(np.where(r < 10, 110, np.maximum(110 - 14 * (r - 10), 0))) + np.random.default_rng(3).integers(0, 9, r.shape)  # fmt: skip
        write_volume(where / name / "mri/brain.mgh", brain.astype("u1"))
        (where / name / "mri/brain.mgz").write_bytes(gzip.compress((where / name / "mri/brain.mgh").read_bytes(), 1, mtime=0))  # fmt: skip
        (where / name / "mri/brain.mgh").unlink()
    # a sphere of two halves on each other; one whose vertices near one place are in each other's, some faces across it
    for name, how in {"half": {"side": 10, "seed": 12}, "wild": {"side": 9, "tubes": 2, "folds": 6, "seed": 59}, "across": {"side": 12, "tubes": 3, "seed": 95, "wide": 80, "deep": 0.4}}.items():  # fmt: skip
        made(where / name, **how)
        at, faces = read_surface(where / name / "surf/lh.qsphere")
        at = at.copy()
        if name == "half":
            at[:, 0] = np.abs(at[:, 0])
        elif name == "wild":
            some = np.flatnonzero(((at - at[7]) ** 2).sum(1) < 60**2)
            at[some] = at[np.random.default_rng(5).permutation(some)]
        write_surface(where / name / "surf/lh.qsphere", at, faces)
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
        on("holes", SEED), on("holes", f"-int {SEED}"), *(on(s, f"{o} {SEED}") for s in ("parts", "last") for o in ("", "-int", "-int -match 0")), *(on(s, SEED) for s in ("nine", "two", "fine", "flat", "fold", "half", "wild", "across"))]),
    "search": ("how loops are looked for and patches judged: the options one after the other", [
        on("two", f"{o} {SEED}") for o in (
            "-errors", "-warnings", "-minimal", "-minimal -errors", "-match 0 -errors", "-int -errors", "-pct .02 -errors", "-pct 0", "-pct 3 -warnings", "-nmin 1 -errors", "-nmin 40 -loop_pct 0 -errors", "-loop_pct 1 -errors",
            "-smooth 1 -errors", "-smooth 2 -match 0 -errors", "-smooth 3 -match 0 -errors", "-curv 0 -errors", "-unmri 0 -errors", "-curv 0 -unmri 0 -errors", "-curv -1 -unmri 0 -errors", "-curv 100 -errors", "-unmri 1e-9 -errors", "-unmri -2 -errors",
            "-mri 1 -qcurv 1 -errors", "-usual_contrast -errors", "-inverted_contrast -errors", "-detect_contrast", "-fast -errors")]),
    "one": ("one defect alone, by its number, or none", [
        on("fine", SEED) + f" {n}" for n in ("1", "2", "3", "4", "0", "-1", "x", "2x")]),
    "knots": ("one defect with many handles and holes, others in it; a face of the sphere in more than 10,000 voxels", [
        *(on(s, f"-minimal -int -match 0 -pct .0001 -loop_pct 0 -nmin 1 -write -seed {n}") for s in ("knots", "holed", "caps", "spread") for n in (1, 2, 3)), *(on(s, f"-minimal -int -errors {SEED}") for s in ("knots", "holed", "caps", "spread", "vast")),
        *(on(s, f"-pct .03 -nmin 2 -loop_pct .1 -int -errors {SEED}") for s in ("knots", "spread")), on("holed", f"-minimal -errors {SEED}")]),
    "written": ("what is written, under which name", [
        on("nine", f"-asc {SEED}"), on("nine", f"-write -errors {SEED}"), on("two", f"-write -minimal {SEED}"), on("nine", f"-out_name new.asc {SEED}"), on("nine", f"-out_name new.gii {SEED}"), on("nine", f"-out_name none/new {SEED}"), f"SUBJECTS_DIR=. -orig_name orig.nofix {SEED} nine lh",
        on("dark", f"-errors {SEED}"), on("dark", f"-usual_contrast -errors {SEED}"), on("dark", f"-inverted_contrast -errors {SEED}"), on("even", f"-errors {SEED}"), *(on("fine", f"-errors {SEED}", f"OMP_NUM_THREADS={n}") for n in (1, 3))]),
}  # fmt: skip


def mask(text: str) -> str:
    return re.sub(r"(topology fixing took )\S+", r"\1*", text)


def draw(rng: np.random.Generator, where: Path) -> str:
    """A subject drawn, and a call for it."""
    one = lambda *of: of[int(rng.integers(len(of)))]  # noqa: E731
    while True:
        shutil.rmtree(where / "drawn", ignore_errors=True)
        try:
            made(where / "drawn", side=int(rng.integers(8, 18)), tubes=int(rng.integers(1, 5)), folds=one(0, 0, 1, 3), radius=one(8.0, 10.0, 11.0), dent=one(0.0, 0.1, 0.3), seed=int(rng.integers(1 << 30)), wide=one(30.0, 40.0, 60.0, 90.0), deep=one(-0.3, 0.0, 0.4))  # fmt: skip
        except (StopIteration, ValueError):
            continue
        break
    words = [f"-seed {rng.integers(1, 10**6)}", one("-errors", "-errors", "-warnings", "")]
    some = lambda often, *of: words.append(one(*of)) if rng.random() < often else None  # noqa: E731
    some(0.3, "-int")
    some(0.2, "-minimal")
    some(0.4, "-match 0", "-match 0 -smooth 2", "-smooth 1")
    some(0.7, "-pct .02", "-pct .05", "-pct .3")
    some(0.5, "-nmin 1", "-nmin 3", "-nmin 20")
    some(0.4, "-loop_pct 0", "-loop_pct .1", "-loop_pct .8")
    some(0.3, "-curv 0", "-curv 1", "-curv 20", "-curv -1")
    some(0.3, "-unmri 0", "-unmri .2", "-unmri 5")
    some(0.2, "-usual_contrast", "-inverted_contrast")
    some(0.1, "-asc", "-write", "-fast", "-mgz")
    return on("drawn", " ".join(w for w in words if w), one("", "", "OMP_NUM_THREADS=3"))


#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (8, 1), "standard": (120, 2)}
OF_LINES = Lines(
    PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": ("FS-1541", "FS-1542")}
)


#: The hemispheres of recorded heads the whole call is made on, and the one defect of the first that the smoke tier looks at.
HEADS = (("ds005454-sub-16-classic", "lh"), ("ds005454-sub-16-classic", "rh"), ("ds000005-sub-01-classic", "lh"))  # fmt: skip
QUICK = "6"
#: Of every defect of a hemisphere one loop a hole, each from one seed: which loop is found, and nothing of how patches are judged. A head
#: takes FreeSurfer's program one or two minutes, where the search as recon-all asks for it takes hours (ds000256: a child who moved, with one
#: defect of 53 holes that others lie in).
ONE_LOOP = "-orig_name orig.nofix -out_name new -mgz -write -minimal -int -match 0 -pct .0001 -loop_pct 0 -nmin 1 -unmri 0 -curv 0 -seed {}"
LOOPS = (("ds000256-sub-CTS203-classic-t2pial", "lh", 1), ("ds000256-sub-CTS203-classic-t2pial", "rh", 7), ("ds005003-sub-RS001-classic", "lh", 8), ("ds004173-sub-603309-classic", "lh", 5), ("ds004173-sub-603309-classic", "rh", 6))  # fmt: skip
#: Heads made uneven (:func:`shake`), with other options: those a check of 2026-12-28 found other loops on.
SHAKEN = (("ds004173-sub-603309-classic", "lh", "-orig_name orig.nofix -out_name new -mgz -minimal -seed 35"), ("ds002422-sub-02-classic", "rh", "-orig_name orig.nofix -out_name new -mgz -pct .05 -nmin 5 -seed 33"))  # fmt: skip
#: How far a corrected vertex may lie from FreeSurfer's, mm: two last digits of a single-precision number.
APART = 1e-5
CALL = "-orig_name orig.nofix -out_name new -mgz -seed 1234"


def copy_head(head: Path, side: str, to: Path) -> None:
    for kind in ("surf", "mri"):
        (to / kind).mkdir(parents=True)
    shutil.copyfile(head / f"surf/{side}.orig.nofix", to / f"surf/{side}.orig.nofix")
    shutil.copyfile(head / f"surf/{side}.qsphere.nofix", to / f"surf/{side}.qsphere")
    for name in ("brain.mgz", "wm.mgz"):
        shutil.copyfile(head / "mri" / name, to / "mri" / name)


def shake(at: Path, side: str) -> None:
    """The first surface moved by 0.02 mm (one standard deviation) in every direction, the brain darker from one side to the other by a tenth,
    with noise."""
    rng = np.random.default_rng(20261229)
    p = at / f"surf/{side}.orig.nofix"
    where, faces = read_surface(p)
    write_surface(p, where + rng.normal(0, 0.02, where.shape), faces)
    p = at / "mri/brain.mgz"
    content = bytearray(gzip.decompress(p.read_bytes()))
    wide, high, deep = np.frombuffer(content, ">i4", 3, 4)
    voxels = np.frombuffer(content, "u1", wide * high * deep, 284).reshape(deep, high, wide).astype(float)  # fmt: skip
    voxels = voxels * np.linspace(0.95, 1.05, wide) + rng.normal(0, 1.5, voxels.shape) * (voxels > 0)  # fmt: skip
    content[284 : 284 + voxels.size] = np.clip(np.rint(voxels), 0, 255).astype("u1").tobytes()
    p.write_bytes(gzip.compress(bytes(content), 1, mtime=0))


#: The numbers of patches that cut themselves.
CROSSED = re.compile(r"\((\d+) self-intersecting\)")


def run_head(name: str, side: str, defect: str, checks: CheckList, call: str = CALL, uneven: bool = False) -> None:  # fmt: skip
    """recon-all's call with ``-use-new-fixer``, or another ``call``, on a hemisphere of a recorded head (one defect of it alone with
    ``defect``), as it is or made ``uneven``."""
    head = next((h for h in recorded() if h.parent.parent.name == name), None)
    if head is None:
        raise Outcome(SKIPPED, f"the recorded head {name} was not found")
    words = [*call.split(), "s", side, *([defect] if defect else [])]

    def fill(where: Path) -> None:
        copy_head(head, side, where / "s")
        if uneven:
            shake(where / "s", side)

    env = {"SUBJECTS_DIR": "."}
    with folder(fill) as at:
        code, out, err = official(PROGRAM, words, at.where, env, 3000)
        theirs = at.written()
        for threads, mode in (("1", "reproduce"), ("4", "fix")):
            (ours, our_out, our_err), _ = larmorx(PROGRAM, words, at.where, {**env, "OMP_NUM_THREADS": threads}, mode)  # fmt: skip
            files, what = at.written(), f"{mode}, {threads} thread{'s' * (threads != '1')}"
            checks(f"{what}: exit status, standard output", (ours, our_out) == (code, out), detail=f"{ours} / {code}")  # fmt: skip
            a, b = (mask(CROSSED.sub("(* self-intersecting)", e)) for e in (err, our_err))
            lines = [x for x in difflib.unified_diff(a.split("\n"), b.split("\n"), n=0, lineterm="") if x[:3] not in ("---", "+++", "@@ ")]  # fmt: skip
            checks(f"{what}: every line on standard error but the counts of patches that cut themselves", not lines, metric="lines", value=len(lines), threshold=0, detail="; ".join(lines[:6])[:600])  # fmt: skip
            counts = [[int(n) for n in CROSSED.findall(e)] for e in (err, our_err)]
            apart = sum(abs(x - y) for x, y in zip(*counts, strict=False))
            checks(f"{what}: those counts", len(counts[0]) == len(counts[1]) and apart <= 0.002 * sum(counts[0]) + 1, metric="patches", value=apart, threshold="2 in 1,000 patches", detail=f"{sum(counts[0])} patches cut themselves")  # fmt: skip
            new = f"s/surf/{side}.new"
            others = [k for k in {*theirs, *files} - {new} if theirs.get(k) != files.get(k)]
            checks(f"{what}: the other files", not others, detail=", ".join(others))
            if new not in theirs or new not in files:
                checks(f"{what}: the surface", False, detail="not written")
                continue
            same = undated(theirs[new]) == undated(files[new])
            far = 0.0 if same else apart_of(theirs[new], files[new], at.where)
            checks(f"{what}: the surface: its faces the same, its vertices within {APART} mm", far <= APART, metric="mm", value=far, threshold=APART, detail="the same file" if same else "")  # fmt: skip


def apart_of(a: bytes, b: bytes, where: Path) -> float:
    """How far the vertices of two surface files lie apart (endless where the surfaces differ otherwise)."""
    both = []
    for content in (a, b):
        (where / "one").write_bytes(content)
        both.append(read_surface(where / "one"))
    (where / "one").unlink()
    (at, faces), (at2, faces2) = both
    if faces != faces2 or at.shape != at2.shape:
        return float("inf")
    return float(np.abs(at.astype(float) - at2).max())


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "head":
        name, side, defect, *more = case.payload[1:]
        run_head(name, side, defect, checks, *more)
    else:
        OF_LINES.run(case.payload[1], checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(f"lines-{c.id}", c.category, c.description, ("lines", c)) for c in OF_LINES.cases(tier)]  # fmt: skip
    if tier == "smoke":
        name, side = HEADS[0]
        what = f"defect {QUICK} of a recorded head's {side} surface"
        return [*out, Case(f"defect-{name}-{side}-{QUICK}", "recorded", what, ("head", name, side, QUICK))]  # fmt: skip
    what = "recon-all's call with -use-new-fixer on a recorded head's {} surface"
    out += [Case(f"head-{n}-{s}", "recorded", what.format(s), ("head", n, s, "")) for n, s in HEADS]  # fmt: skip
    for n, s, seed in LOOPS:
        what = (
            f"one loop from one seed at every hole of every defect of a recorded head's {s} surface"
        )
        out.append(Case(f"loops-{n}-{s}", "recorded", what, ("head", n, s, "", ONE_LOOP.format(seed))))  # fmt: skip
    for n, s, call in SHAKEN:
        options = call.split("-mgz ")[1]
        what = f"a recorded head's {s} surface moved by 0.02 mm, its brain image uneven: {options}"
        out.append(Case(f"uneven-{n}-{s}", "recorded", what, ("head", n, s, "", call, True)))
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's mris_topo_fixer: the clean room",
        tool="larmorx freesurfer mris_topo_fixer (the clean room, crates/larmorx-fs-topology)",
        reference="FreeSurfer 8.2.0's mris_topo_fixer, run beside larmorx in a folder made for the case",
        thresholds=[
            ("made subjects: exit status, standard output, standard error, every file", "identical with `reproduce`; by default identical, or the specification's answer with the defect named"),
            ("recorded heads: every line and file but the corrected surface, whose faces too", "identical"),
            ("recorded heads: the corrected surface's vertices", f"within {APART} mm (two last digits)"),
            ("recorded heads: how many of the patches that were tried cut themselves", "2 in 1,000 patches"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_topo_fixer.md`, the library's texts and runs of FreeSurfer's program; what the specification left open was found from outside. "
        "The minutes in the line `topology fixing took` are hidden. `-V`, `-verbose` and `-verbose_low` are options of debugging, by which FreeSurfer's programs may print their licence file: they are compared with nothing.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines and seeded ones of every option on small made subjects; the whole call on three hemispheres of recorded heads, on one and on four threads.",
        ],
    )  # fmt: skip
