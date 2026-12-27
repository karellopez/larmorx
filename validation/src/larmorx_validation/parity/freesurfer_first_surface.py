# SPDX-License-Identifier: Apache-2.0
"""Parity of the small programs around a cortex's first surface (the clean rooms of crate larmorx-fs-topology, each written from its text in
``specs/``) with FreeSurfer 8.2.0's programs, which are run, never opened: ``mri_tessellate``, ``mris_extract_main_component``,
``mris_euler_number`` and ``mris_defects_pointset``.

Each line runs in a folder of small volumes and surfaces made here with whole numbers; recon-all's own calls are replayed on what its recordings
kept. No option of debugging, no diagnostic variable: FreeSurfer's programs may print their licence file with them.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import struct
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_fix_topology import write_surface
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-first-surface"
PROGRAMS = ("mri_tessellate", "mris_extract_main_component", "mris_euler_number", "mris_defects_pointset")  # fmt: skip


def volume(
    path: Path, voxels: np.ndarray, size: tuple[float, ...] = (1, 1, 1), good: int = 1
) -> None:
    """An MGH file of a volume given as (slice, row, column), with voxels of ``size`` mm and a header that says where it lies."""
    deep, high, wide = voxels.shape
    kind = {"u1": 0, ">i4": 1, ">f4": 3, ">i2": 4}[voxels.dtype.str.replace("|", "")]
    head = struct.pack(">7ih", 1, wide, high, deep, 1, kind, 0, good)
    head += struct.pack(">15f", *size, -1, 0, 0, 0, 0, -1, 0, 1, 0, 5, -3, 7)
    path.write_bytes(head.ljust(284, b"\0") + voxels.tobytes())


def boundary(solid: np.ndarray) -> tuple[np.ndarray, list[list[int]]]:
    """The surface of a set of unit voxels as triangles, two to a square, its vertices in quarters of a millimetre."""
    number: dict[tuple[int, ...], int] = {}
    faces = []
    filled = {tuple(int(c) for c in v) for v in np.argwhere(solid)}
    for v in sorted(filled):
        for axis in range(3):
            for way in (0, 1):
                other = list(v)
                other[axis] += 2 * way - 1
                if tuple(other) in filled:
                    continue
                a, b = (axis + 1) % 3, (axis + 2) % 3
                corners = []
                for i, j in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    c = list(v)
                    c[axis] += way
                    c[a] += i
                    c[b] += j
                    corners.append(number.setdefault(tuple(c), len(number)))
                if not way:
                    corners.reverse()
                p, q, r, s = corners
                faces += [[p, q, r], [p, r, s]]
    return np.array(list(number), float).reshape(-1, 3) - 3, faces


def ascii_surface(path: Path, at: np.ndarray, faces: list[list[int]], rip: dict | None = None) -> None:  # fmt: skip
    """A surface as text, ``rip`` the numbers of vertices ("v") and faces ("f") that are taken out."""
    rip = rip or {}
    out = ["#!ascii version of x", f"{len(at)} {len(faces)}"]
    out += [f"{x:.6f}  {y:.6f}  {z:.6f}  {rip.get('v', {}).get(i, 0)}" for i, (x, y, z) in enumerate(at)]  # fmt: skip
    out += [f"{a} {b} {c} {rip.get('f', {}).get(i, 0)}" for i, (a, b, c) in enumerate(faces)]
    path.write_text("\n".join(out) + "\n")


def squares(path: Path, at: np.ndarray, four: list[list[int]]) -> None:
    """A quadrangle file with single-precision places."""
    b = b"\xff\xff\xfd" + len(at).to_bytes(3, "big") + len(four).to_bytes(3, "big")
    b += at.astype(">f4").tobytes() + b"".join(v.to_bytes(3, "big") for q in four for v in q)
    path.write_bytes(b)


def curvature(path: Path, value: np.ndarray, faces: int) -> None:
    path.write_bytes(b"\xff\xff\xff" + struct.pack(">3i", len(value), faces, 1) + value.astype(">f4").tobytes())  # fmt: skip


def join(*parts: tuple[np.ndarray, list[list[int]]]) -> tuple[np.ndarray, list[list[int]]]:
    at, faces = [], []
    n = 0
    for k, (a, f) in enumerate(parts):
        at.append(a + 20 * k)
        faces += [[v + n for v in t] for t in f]
        n += len(a)
    return np.concatenate(at), faces


def label(path: Path, vertices: list[int]) -> None:
    lines = ["#!ascii label  , from subject  vox2ras=TkReg", str(len(vertices))]
    path.write_text("\n".join(lines + [f"{v}  0.0  0.0  0.0 0.0" for v in vertices]) + "\n")


def fill(where: Path) -> None:
    """The volumes, surfaces, numbers and labels every line may use."""
    rng = np.random.default_rng(7)
    z, y, x = np.meshgrid(np.arange(12), np.arange(11), np.arange(10), indexing="ij")
    ball = (x - 4) ** 2 + (y - 5) ** 2 + (z - 6) ** 2
    volume(where / "ball.mgh", np.where(ball < 14, 255, np.where(ball < 20, 127, 0)).astype("u1"), (1, 1.5, 0.5))  # fmt: skip
    volume(where / "parts.mgh", rng.choice([0, 17, 53, 7], (6, 5, 40)).astype("u1"))
    volume(where / "real.mgh", np.where(ball < 14, 254.7, 3.2).astype(">f4"))
    volume(where / "short.mgh", np.where(ball < 14, 300, -5).astype(">i2"))
    volume(where / "bare.mgh", np.where(ball < 9, 255, 0).astype("u1"), good=0)
    volume(where / "one.mgh", np.full((1, 1, 1), 255, "u1"))
    volume(where / "edge.mgh", np.where(x + y < 9, 255, 0).astype("u1"))
    solid = {k: np.zeros((9, 9, 9), bool) for k in ("cube", "slab", "two")}
    solid["cube"][:6, :6, :6] = True
    solid["slab"][:6, :6, :2] = True
    solid["slab"][2:4, 2:4, :2] = False
    solid["two"][:7, :4, :2] = True
    solid["two"][1:3, 1:3, :2] = solid["two"][4:6, 1:3, :2] = False
    shapes = {k: boundary(v) for k, v in solid.items()}
    for k, (at, faces) in shapes.items():
        write_surface(where / f"lh.{k}", at, faces)
    at, faces = shapes["cube"]
    write_surface(where / "lh.open", at, faces[2:])
    high = at.copy()
    top = np.flatnonzero((at == [0, 0, 3]).all(1))
    high[top, 2] += 2.25
    write_surface(where / "lh.peak", high, faces)
    write_surface(where / "lh.none", np.zeros((0, 3)), [])
    small = boundary(np.ones((1, 1, 1), bool))
    write_surface(where / "lh.pieces", *join(small, shapes["slab"], small, shapes["cube"]))
    write_surface(where / "lh.tie", *join(shapes["cube"], (np.zeros((1, 3)), []), shapes["cube"]))
    ascii_surface(where / "lh.pieces.asc", *join(small, shapes["slab"]))
    ascii_surface(where / "lh.torn.asc", at, faces, {"f": {0: 1, 5: 2, 6: 2, 7: 3}})
    ascii_surface(where / "lh.cut.asc", at, faces, {"v": {0: 1, 9: 1}})
    write_surface(where / "lh.nan", np.where(np.arange(len(at))[:, None] == 3, np.nan, at), faces)
    n = np.arange(36)
    grid = np.stack([n % 6, n // 6, 0 * n], 1).astype(float)
    four = [[6 * j + i, 6 * j + i + 1, 6 * j + i + 7, 6 * j + i + 6] for j in range(5) for i in range(5) if i != 2]  # fmt: skip
    squares(where / "lh.squares", grid, four)
    count = len(at)
    for name, v in {
        "numbers": np.repeat([0, 1, 2, 0, 4], [count - 60, 20, 20, 5, 15]),
        "parts": np.repeat([0, 0.5, 2.5, -3, 1.75], [count - 60, 20, 20, 5, 15]),
        "small": np.repeat([0, 0.5], [count - 9, 9]),
        "zero": np.zeros(count),
        "big": np.repeat([0, 1, 2147483648.0 * 2, -5e9, 16777220], [count - 9, 3, 2, 3, 1]),
    }.items():
        curvature(where / f"lh.{name}.defects", v, len(faces))
        volume(where / f"{name}.mgh", v.astype(">f4").reshape(1, 1, -1))
    curvature(where / "lh.few.defects", np.ones(7), 3)
    whole = np.repeat([0, 3, 1], [count - 9, 4, 5]).astype(">i4")
    volume(where / "whole.mgh", whole.reshape(1, 1, -1))
    label(where / "some.label", list(range(count - 40, count - 5)))
    label(where / "beyond.label", [1, 2, count])
    label(where / "empty.label", [])
    (where / "sub").mkdir()
    (where / "lh.cube.edit.d").mkdir()


HELPS = ["", "--help", "--usage", "-help", "-usage", "-?", "-u", "-H", "--version", "--all-info"]
LINES: dict[str, dict[str, tuple[str, list[str]]]] = {
    "mri_tessellate": {
        "usage": ("the help, versions, options that lack a value or are unknown, labels and names", [
            *HELPS, "--VERSION", "ball.mgh", "--version ball.mgh 255 x", "-zzz ball.mgh 255 x", "- ball.mgh 255 x", "ball.mgh 255 x more", "-seed", "-maxv", "-max_vertices", "-seed 4x ball.mgh 255 x", "-SEED abc ball.mgh 127 x",
            "ball.mgh lh.x", "ball.mgh sub/rh.x", "ball.mgh xlh.y", "ball.mgh h.x", "ball.mgh ch.x", "ball.mgh lx", "ball.mgh abc x", "ball.mgh ' 255z' x", "ball.mgh +127 x", "ball.mgh -1 x", "ball.mgh 511 x", "ball.mgh 4294967423 x", "ball.mgh '' x",
            "none.mgh 255 x", "lh.cube 255 x", "ball.mgh 255 nowhere/x", "ball.mgh 255 sub"]),
        "surfaces": ("labels, every option, every kind of volume, the limits, the library's surface and its formats", [
            "ball.mgh 255 x", "ball.mgh 127 x", "ball.mgh 0 x", "ball.mgh 9 x", "-a ball.mgh 255 x", "-n ball.mgh 255 x", "-A -N ball.mgh 255 x", "-h parts.mgh 1 x", "-hippo parts.mgh 1 x", "-a parts.mgh 1 x", "parts.mgh 17 x", "real.mgh 255 x", "short.mgh 255 x",
            "bare.mgh 255 x", "-n bare.mgh 255 x", "one.mgh 255 x", "edge.mgh 255 x", "-maxv 40 ball.mgh 255 x", "-maxv 116 parts.mgh 17 x", "-max_vertices 700 parts.mgh 17 x", "-maxv 701 parts.mgh 17 x", "-maxv -1 ball.mgh 255 x", "-maxv 0 ball.mgh 255 x", "-maxv 1 ball.mgh 9 x",
            "-new ball.mgh 255 x", "-new -a parts.mgh 255 x", "-new -n ball.mgh 255 x", "-new -h parts.mgh 1 x", "-new ball.mgh 9 x", "-new -no-new ball.mgh 255 x", "-new ball.mgh 255 x.gii", "-new ball.mgh 255 x.asc", "-new ball.mgh 255 x.stl", "-new ball.mgh 255 nowhere/x", "-new real.mgh lh.x",
            "FS_GII=.gii ball.mgh 255 x", "FS_GII=.gii -no-new ball.mgh 255 x", "FS_GII=gii ball.mgh 255 x"]),
    },
    "mris_extract_main_component": {
        "surfaces": ("one piece, several, a tie, every kind of file, outputs that cannot be written, what is missing", [
            "", "lh.cube", "--help", "--version", "lh.cube x", "lh.pieces x", "lh.tie x", "lh.slab lh.slab", "lh.pieces.asc x.asc", "lh.pieces.asc x", "lh.torn.asc x", "lh.cut.asc x", "lh.squares x", "lh.squares x.asc", "lh.pieces x.gii", "lh.pieces x.stl", "lh.pieces x.vtk", "lh.pieces x.tri", "lh.nan x",
            "lh.none x", "lh.cube x more", "none x", "ball.mgh x", "lh.cube nowhere/x", "lh.pieces nowhere/x.stl", "lh.cube nowhere/x.gii", "lh.cube x.mgz", "FS_GII=.gii lh.pieces x", "lh.pieces sub/lh.y", "lh.open x", "lh.pieces rh.x.asc"]),
    },
    "mris_euler_number": {
        "surfaces": ("the counts, the holes' file, the steep edges taken out, options without a value, what is missing", [
            *HELPS, "-version", "-version lh.cube", "--version lh.cube", "-", "-zz lh.cube", "lh.cube", "lh.slab", "lh.two", "lh.open", "lh.peak", "lh.pieces", "lh.none", "lh.torn.asc", "lh.cut.asc", "lh.squares", "lh.nan", "none", "ball.mgh", "lh.cube more", "-o", "-o h lh.slab", "-o h -O k lh.two",
            "-o -t lh.cube", "-t", "-T", "-t 1", "-o nowhere/h lh.cube", "-p lh.peak", "-p -t 0.25 lh.peak", "-p -T 100 lh.peak", "-p -t abc lh.peak", "-patch -t 0.25 -o h lh.cube", "-P -o nowhere/h lh.peak", "-p lh.slab", "-p -t 0.1 lh.pieces", "-p lh.torn.asc", "-p -t 0 lh.torn.asc",
            "-p -t 0 lh.squares", "-p lh.none", "-p none", "-p -t 0.5 lh.open", "-p -t 0 lh.nan"]),
    },
    "mris_defects_pointset": {
        "surfaces": ("numbers of every kind, labels, both formats, what is missing or does not fit", [
            "", "-h", "--help", "--version", "--all-info", "-s lh.cube", "-s lh.cube -d lh.numbers.defects", "-s lh.cube -o x", "-z", "-s", "-s lh.cube -d lh.numbers.defects -o x", "--surf lh.cube --defects lh.numbers.defects --out x --control", "-s lh.cube -d lh.numbers.defects -o x -c -l some.label",
            "-s lh.cube -d lh.numbers.defects -o x -l some.label", "-s lh.cube -d numbers.mgh -o x", "-s lh.cube -d whole.mgh -o x", "-s lh.cube -d lh.parts.defects -o x", "-s lh.cube -d lh.small.defects -o x", "-s lh.cube -d lh.zero.defects -o x", "-s lh.cube -d lh.big.defects -o x",
            "-s lh.cube -d lh.few.defects -o x", "-s lh.cube -d none -o x", "-s none -d lh.numbers.defects -o x", "-s lh.cube -d lh.numbers.defects -o nowhere/x", "-s lh.cube -d lh.numbers.defects -o x -l none.label", "-s lh.cube -d lh.numbers.defects -o x -l nowhere/none", "-s lh.cube -d lh.numbers.defects -o x -l sub", "-s lh.cube -d lh.numbers.defects -o x -l lh.cube", "-s lh.none -d lh.numbers.defects -o x", "-s lh.cube -d lh.numbers.defects -o x -l beyond.label",
            "-s lh.cube -d lh.numbers.defects -o x -l empty.label", "-s lh.cube -d lh.numbers.defects -o x more", "-s lh.peak -d lh.numbers.defects -o x.json -c", "-s lh.nan -d lh.numbers.defects -o x", "-s lh.pieces.asc -d lh.numbers.defects -o x"]),
    },
}  # fmt: skip


def mask(text: str) -> str:
    text = re.sub(r"(#VMPC# mris_defects_pointset +)\d+", r"\1*", text)
    # (all a program says about itself: the time, the user, the machine)
    text = re.sub(r"TimeStamp: \S+", "TimeStamp: *", text)
    return re.sub(r"ProcessorClock\S*: \S+", "", text)


def solid(rng: np.random.Generator) -> np.ndarray:
    """A few voxels at random, some joined by faces, some by an edge or a corner alone."""
    size = rng.integers(1, 7, 3)
    return rng.random(tuple(size)) < rng.uniform(0.2, 0.9)


def draw_tessellate(rng: np.random.Generator, where: Path) -> str:
    size = tuple(int(n) for n in rng.integers(1, 15, 3))
    values = rng.choice([0, 17, 53, 127, 255], size, p=rng.dirichlet(np.ones(5)))
    kind = str(rng.choice(["u1", "u1", ">f4", ">i2"]))
    volume(where / "r.mgh", values.astype(kind), tuple(rng.choice([0.5, 1, 1.25, 2], 3)), int(rng.random() < 0.9))  # fmt: skip
    more = [o for o, chance in (("-a", 0.2), ("-n", 0.3), ("-h", 0.15), ("-new", 0.3)) if rng.random() < chance]  # fmt: skip
    if rng.random() < 0.1:
        more.append(f"-maxv {rng.integers(1, 900)}")
    return " ".join([*more, "r.mgh", str(rng.choice([0, 17, 127, 255])), "x"])


def some_surface(rng: np.random.Generator, where: Path) -> str:
    """A surface made of random voxels, sometimes with holes, sometimes as text with parts taken out."""
    at, faces = boundary(solid(rng))
    at = at + rng.integers(-1, 2, at.shape) * rng.choice([0, 0.25, 0.75])
    left = [f for f in faces if rng.random() > 0.05] if rng.random() < 0.5 else faces
    if rng.random() < 0.3:
        rip = {k: {int(i): int(rng.integers(1, 4)) for i in rng.integers(0, max(n, 1), 3)} for k, n in (("v", len(at)), ("f", len(left)))}  # fmt: skip
        ascii_surface(where / "r.asc", at, left, rip if rng.random() < 0.5 else {})
        return "r.asc"
    write_surface(where / "r.surf", at, left)
    return "r.surf"


def draw_main(rng: np.random.Generator, where: Path) -> str:
    return f"{some_surface(rng, where)} {rng.choice(['x', 'x.asc', 'x.gii', 'x.stl', 'x.vtk'])}"


def draw_euler(rng: np.random.Generator, where: Path) -> str:
    name = some_surface(rng, where)
    more = "-p -t " + str(rng.choice([0, 0.1, 0.3, 1, 2])) if rng.random() < 0.7 else ""
    return f"{more} {'-o h' if rng.random() < 0.3 else ''} {name}"


def draw_pointset(rng: np.random.Generator, where: Path) -> str:
    at, faces = boundary(solid(rng))
    write_surface(where / "r.surf", at, faces)
    value = rng.choice([0, 1, 2, 3, 5, 0.5, -1], len(at)) if rng.random() < 0.8 else rng.uniform(-2, 6, len(at))  # fmt: skip
    curvature(where / "r.curv", value.astype(float), len(faces))
    label(where / "r.label", sorted({int(v) for v in rng.integers(0, max(len(at), 1), 9)} if len(at) else []))  # fmt: skip
    more = [o for o in ("-c", "-l r.label") if rng.random() < 0.3]
    return " ".join(["-s r.surf -d r.curv -o x", *more])


DRAWN: dict[str, Callable[[np.random.Generator, Path], str]] = {
    "mri_tessellate": draw_tessellate,
    "mris_extract_main_component": draw_main,
    "mris_euler_number": draw_euler,
    "mris_defects_pointset": draw_pointset,
}
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (12, 1), "standard": (150, 2)}
LINES_OF = {p: Lines(p, fill, LINES[p], RANDOM, DRAWN[p], {"mask": mask}) for p in PROGRAMS}
#: The programs whose recorded steps are replayed; the others' answers are in the subject's folder and its log.
REPLAYED = ("mri_tessellate", "mris_extract_main_component")
REPLAY = [sys.executable, "-P", "-m", "larmorx_validation", "freesurfer-replay"]


def replay(run: str, checks: CheckList) -> None:
    """recon-all's own calls of a recording done again on what it kept before each: every file the recorded one."""
    listed = subprocess.run([*REPLAY, "steps", run], capture_output=True, text=True, check=True)
    steps = [w[0] for w in map(str.split, listed.stdout.splitlines()) if len(w) > 1 and w[1] in REPLAYED]  # fmt: skip
    checks("the recorded steps", len(steps) > 0, metric="steps", value=len(steps))
    if not steps:
        return
    with folder(lambda where: None) as at:
        import larmorx

        # (the replay starts it with an environment of its own)
        home = Path(larmorx.__file__).resolve().parents[1]
        ours = f"env PYTHONPATH={home} {sys.executable} -m larmorx --implementation clean-room --upstream-defects reproduce freesurfer"
        out = at.where / "report.json"
        call = [*REPLAY, "run", "--threads", "1", "--work", str(at.where / "work"), "--command", ours, "--json", str(out), run, *steps]  # fmt: skip
        done = subprocess.run(call, capture_output=True, text=True, check=False)
        reports = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else []
        checks("every step done", len(reports) == len(steps), detail=done.stderr[-300:])
        for r in reports:
            files = "; ".join(f"{x['path']}: {x['detail']}" for x in r["files"])
            checks(r["step"], r["verdict"] == "reproduced", detail=files[:600])


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's calls on a recorded head: both programs that make surfaces again, the counts its log holds, the defects' points."""
    replay(head.parent.parent.name, checks)
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    with folder(lambda where: None) as at:
        for side in ("lh", "rh"):
            for name in (f"surf/{side}.orig.premesh", f"surf/{side}.orig.nofix", f"surf/{side}.defect_labels", f"label/{side}.nofix.cortex.label"):  # fmt: skip
                if (head / name).is_file():
                    (at.where / name).parent.mkdir(exist_ok=True)
                    shutil.copyfile(head / name, at.where / name)
            kept = re.search(rf"\n mris_euler_number \S*{side}\.orig\.premesh ?\n\n?(.*?total defect index = \d+)", log, re.S)  # fmt: skip
            points = head / "surf" / f"{side}.defects.pointset"
            for mode in ("reproduce", "fix"):
                if kept:
                    (code, out, err), _ = larmorx("mris_euler_number", [f"surf/{side}.orig.premesh"], at.where, {}, mode)  # fmt: skip
                    same = code == 0 and out.strip() == kept[1].strip()
                    checks(f"{side}, {mode}: mris_euler_number", same, detail=f"{out[-300:]} {err[-200:]}")  # fmt: skip
                if not points.is_file():
                    continue
                words = f"-s surf/{side}.orig.nofix -d surf/{side}.defect_labels -o out --label label/{side}.nofix.cortex.label"
                (code, _, err), _ = larmorx("mris_defects_pointset", words.split(), at.where, {}, mode)  # fmt: skip
                made = at.where / "out"
                same = code == 0 and made.is_file() and made.read_bytes() == points.read_bytes()
                checks(f"{side}, {mode}: mris_defects_pointset", same, detail=err[-300:])
                made.unlink(missing_ok=True)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF[case.payload[0]].run(case.payload[1], checks)


#: The run the smoke tier looks at.
QUICK = "ds005454-sub-16-classic"


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = []
    for program in PROGRAMS:
        for c in LINES_OF[program].cases(tier):
            out.append(Case(f"{program}-{c.id}", c.category, f"{program}: {c.description}", (program, c)))  # fmt: skip
    heads = [h for h in recorded() if (h / "surf" / "lh.orig.premesh").is_file()]
    if tier == "smoke":
        heads = [h for h in heads if h.parent.parent.name == QUICK]
    what = "recon-all's calls of the four programs on a recorded head"
    return out + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h)))
        for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's small programs around the cortex's first surface: the clean rooms",
        tool="larmorx freesurfer mri_tessellate, mris_extract_main_component, mris_euler_number and mris_defects_pointset (the clean rooms, crates/larmorx-fs-topology)",
        reference="FreeSurfer 8.2.0's programs of these names, run beside larmorx in a folder made for the case; recon-all's own files and log",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`"),
            ("the default", "identical, or the specification's answer with the defect named"),
            ("recon-all's calls", "every byte of the files but their dates and users, every line of the counts"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/mri_tessellate.md`, `specs/mris_extract_main_component.md`, `specs/mris_euler_number.md` and `specs/mris_defects_pointset.md`, the library's texts and runs of FreeSurfer's programs. "
        "A surface without a face, or one whose text file says that vertices are taken out, ends FreeSurfer's programs with a failed assertion while they read it: larmorx says so and ends with status 1 (FS-03). "
        "More than 32,767 pieces of a surface (FS-1397) were compared once by hand, on three surfaces of up to 65,919 pieces (`validation/investigations/freesurfer-cleanroom-topology/many_pieces.py`): FreeSurfer needs a minute for one.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for p in LINES.values() for _, v in p.values())} chosen lines and seeded ones of the four programs on small made volumes and surfaces, and recon-all's calls on the recorded heads.",
        ],
    )  # fmt: skip
