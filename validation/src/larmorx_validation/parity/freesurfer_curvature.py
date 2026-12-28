# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_curvature`` (the clean room of crate larmorx-fs-surfaces, written from
``specs/freesurfer-mris-curvature.md`` and ``specs/mris_curvature.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs on small made surfaces (a ball with folds, noise and corners on top of each other) with a sphere and another surface
beside them; recon-all's own calls run on copies of the recorded heads' files and are compared with the maps and the lines it kept.
Never ``-v``: FreeSurfer's programs may print their licence file with their diagnostic options.
"""

from __future__ import annotations

import os
import re
import shutil
import struct
from pathlib import Path

import nibabel as nib
import nibabel.freesurfer as nf
import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_place import spelled
from larmorx_validation.parity.freesurfer_place_heads import ball, radius
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-curvature"
PROGRAM = "mris_curvature"
#: What FreeSurfer takes from memory never written, or from beside its image: the hemisphere in a
#: message, the first point of a patch, a frame of a map, what stands before a vertex's faces, the normal
#: of a vertex whose faces have no direction (two of their corners at one place, in an old patch's 0.01 mm).
MEMORY = ("FS-1605", "FS-1010", "FS-1614", "FS-372", "FS-121")
#: What FreeSurfer crashes on, reading and writing outside a list, and larmorx refuses in both modes.
CRASHES = ("FS-976",)

#: The made surfaces: how fine the ball is, its radius in mm, its folds, its noise, whether some corners lie on others.
SURFACES: dict[str, dict] = {
    "a": {"steps": 3},
    "fine": {"steps": 4, "size": 20.0, "folds": 0.2},
    "large": {"steps": 3, "size": 60.0, "noise": 1.0},
    "crushed": {"steps": 3, "crush": True, "noise": 0.4},
    "few": {"steps": 1},
    "smooth": {"steps": 3, "folds": 0.0, "noise": 0.0},
}
#: Surfaces without any size or any fold: a sheet with an edge, and a ball pressed to a disk, to a line and to a point.
FLAT = ("sheet", "disk", "line", "point")


def write(home: Path, x: np.ndarray, f: np.ndarray, sphere: np.ndarray, other: np.ndarray, keep: np.ndarray) -> None:  # fmt: skip
    """``lh.in`` in ``home`` with ``lh.orig``, ``lh.sphere`` and ``lh.smoothwm`` of the same faces beside it, and a patch of the
    vertices ``keep`` in every kind of file."""
    home.mkdir(parents=True)
    for name, at in (("in", x), ("orig", x), ("sphere", sphere), ("smoothwm", other)):
        nf.write_geometry(
            home / f"lh.{name}", at, f, create_stamp="made by freesurfer_curvature.py"
        )
    write_patches(home, x, f, keep)


def write_patches(home: Path, x: np.ndarray, f: np.ndarray, keep: np.ndarray) -> None:
    cut = np.zeros(len(x), bool)
    inside = keep[f]
    cut[f[inside.any(1) & ~inside.all(1)].ravel()] = True
    points = [(-(v + 1) if cut[v] else v + 1, x[v]) for v in np.flatnonzero(keep)]
    (home / "lh.patch").write_bytes(struct.pack(">2i", -1, len(points)) + b"".join(struct.pack(">i3f", i, *at) for i, at in points))  # fmt: skip
    (home / "lh.old").write_bytes(struct.pack(">i", len(points)) + b"".join(struct.pack(">i3h", i, *np.rint(at * 100).astype(int)) for i, at in points))  # fmt: skip
    text = "".join(f"{i}\n{at[0]:.4f} {at[1]:.4f} {at[2]:.4f}\n" for i, at in points)
    (home / "lh.text.asc").write_text(f"#!ascii version of patch\n{len(points)} 0\n{text}")
    text = "".join(f"{v} {x[v][0]:.3f} {x[v][1]:.3f} {x[v][2]:.3f} 0.0\n" for v in np.flatnonzero(keep))  # fmt: skip
    (home / "lh.some.label").write_text(f"#!ascii label , from subject\n{int(keep.sum())}\n{text}")
    nib.save(nib.MGHImage(keep.astype(np.float32)[:, None, None], np.eye(4)), home / "lh.some.mgz")


def make(home: Path, seed: int, steps: int = 3, size: float = 12.0, folds: float = 0.12, noise: float = 0.15, crush: bool = False) -> None:  # fmt: skip
    """A ball with folds and noise in ``home``."""
    r = np.random.default_rng(seed)
    v, f = ball(steps)
    far = radius(v, size, folds)[:, None]
    at = v * far + noise * (r.random(v.shape) - 0.5)
    if crush:
        some = r.integers(6, len(v), max(len(v) // 40, 2))
        at[some] = at[some - 1] + 1e-3 * (r.random((len(some), 3)) - 0.5)
        at[r.integers(6, len(v), max(len(v) // 40, 2))] += 1.5 * (r.random(3) - 0.5)
    # (a patch: one side of a plane, some vertices of the other side, some of its own not)
    keep = (v @ (r.random(3) - 0.5) > r.uniform(-0.6, 0.3)) ^ (r.random(len(v)) < r.choice([0, 0.03]))  # fmt: skip
    write(home, at, f, v * 100.0, 0.97 * v * far, keep)


def make_flat(home: Path, kind: str) -> None:
    """One of the surfaces of :data:`FLAT` in ``home``."""
    v, f = ball(2)
    if kind == "sheet":
        n = 8
        x, y = np.meshgrid(np.arange(n), np.arange(n))
        at = np.stack([x.ravel(), y.ravel(), 0 * x.ravel()], 1).astype(float)
        a = (n * np.arange(n - 1)[:, None] + np.arange(n - 1)).ravel()
        f = np.stack([a, a + 1, a + n, a + 1, a + n + 1, a + n], 1).reshape(-1, 3)
        write(home, at, f, at, at, at[:, 0] < 5)
        return
    at = v * {"disk": [12, 12, 0], "line": [9, 0, 0], "point": [0, 0, 0]}[kind] + 3
    write(home, at, f, v * 100, at, v[:, 0] > 0)


def tiff(pages: np.ndarray, orientation: int = 4) -> bytes:
    """Pages of floats as a TIFF, a strip each, its first row the lowest one as FreeSurfer's atlases have it."""
    n, h, w = pages.shape
    out, at = [b"II*\0" + struct.pack("<I", 8)], 8
    for k in range(n):
        tags = [(256, 3, w), (257, 3, h), (258, 3, 32), (259, 3, 1), (262, 3, 1), (273, 4, at + 2 + 12 * 11 + 4), (274, 3, orientation), (277, 3, 1), (278, 3, h), (279, 4, 4 * w * h), (339, 3, 3)]  # fmt: skip
        end = at + 2 + 12 * len(tags) + 4 + 4 * w * h
        out.append(struct.pack("<H", len(tags)) + b"".join(struct.pack("<HHII", t, kind, 1, v) for t, kind, v in tags))  # fmt: skip
        out.append(struct.pack("<I", end if k + 1 < n else 0) + pages[k].astype("<f4").tobytes())
        at = end
    return b"".join(out)


def fill(where: Path) -> None:
    for name, how in SURFACES.items():
        make(where / name, seed=sum(name.encode()), **how)
    for name in FLAT:
        make_flat(where / name, name)
    (where / "bad").mkdir()
    (where / "bad" / "lh.text").write_text("hello\n")
    shutil.copyfile(where / "a/lh.in", where / "a/nodot")
    shutil.copyfile(where / "a/lh.in", where / "a/rh.in.more")
    shutil.copyfile(where / "a/lh.in", where / "bad/lh.alone")
    # a surface as text, some of its vertices and faces taken out
    x, f = nf.read_geometry(where / "a/lh.in")
    out = x[:, 2] > 8
    rows = [f"{p[0]:.4f}  {p[1]:.4f}  {p[2]:.4f}  {int(o)}" for p, o in zip(x, out, strict=True)]
    rows += [f"{a} {b} {c} {int(out[[a, b, c]].any())}" for a, b, c in f]
    (where / "a/lh.cut.asc").write_text(f"#!ascii version of lh.in\n{len(x)} {len(f)}\n" + "\n".join(rows) + "\n")  # fmt: skip
    # faces that are no fan around a vertex: some of the ball's left out
    keep = np.arange(len(f)) % 37 > 1
    nf.write_geometry(where / "a/lh.torn", x, f[keep], create_stamp="made")
    few = np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1.0]])
    nf.write_geometry(where / "a/lh.four", few, np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]), create_stamp="made")  # fmt: skip
    lines = (where / "a/lh.text.asc").read_text().splitlines()
    for name, text in {
        "empty": "# nothing\n\n", "short": "\n".join(lines[:6]), "wild": f"{lines[1]}\n{10**6}\n0 0 0", "zero": f"{lines[1]}\n0\n0 0 0", "words": "\n".join([*lines[:4], "x", *lines[5:]]),
        "half": "\n".join([*lines[:5], "1.5 2", *lines[6:]]), "nocount": "\n".join(["points", *lines[2:]]), "first": "\n".join([lines[1], "point", *lines[3:]]),
    }.items():  # fmt: skip
        (where / f"bad/lh.{name}.asc").write_text(text + "\n")
    shutil.copyfile(where / "a/lh.orig", where / "bad/lh.orig")
    b = (where / "a/lh.patch").read_bytes()
    (where / "bad/lh.patch").write_bytes(b[:8] + struct.pack(">i", 9999) + b[12:])
    (where / "bad/lh.none.label").write_text("#!ascii label\n1\n5000 0 0 0 0\n")
    nib.save(nib.MGHImage(np.ones((7, 1, 1), np.float32), np.eye(4)), where / "bad/lh.few.mgz")
    shutil.copyfile(where / "a/lh.patch", where / "bad/lh.torn.patch")
    # maps on the sphere
    (where / "maps").mkdir()
    r = np.random.default_rng(8)
    pages = r.random((4, 16, 8)).astype(np.float32) - 0.25
    pages[3] = np.abs(pages[3])
    pages[1, 3:6] = 0
    for name, o in (("four.tif", 4), ("top.tif", 1)):
        (where / "maps" / name).write_bytes(tiff(pages, o))
    nib.save(nib.MGHImage(pages.transpose(2, 1, 0), np.eye(4)), where / "maps/four.mgz")


KINDS = "-diff -ratio -contrast -neg -max -min -stretch"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing values, names", [
        "", "-?", "-u", "--help", "-help", "--usage", "-Usage", "--version", "--all-info", "---version", "--version a/lh.in", "-x a/lh.in", "- a/lh.in", "-w", "-suffix", "-w -n -a 2", "-a", "-nbrs", "-thresh", "-distances 3", "-distances", "-distance", "-seed", "-nparam",
        "-w a/lh.none", "-w bad/lh.text", "-w a/nodot", "a/rh.in.more -w", "a/lh.in more -w", "-a 3 a/lh.in -a", "-nparam a/lh.in#3 -w", "-nparam -w a/lh.in", "-nparam -n#4 -w a/lh.in", "-Normal -White a/lh.in", "-seed 12x a/lh.in", "-seed x a/lh.in", "-seed -5 a/lh.in"]),
    "maps": ("the maps on every kind of surface", [f"{m} {h}/lh.in" for h in SURFACES for m in ("-w", f"{KINDS} -suffix .s", f"-a 2 -n {KINDS} -w", "-n -median -a 1 -mgz -w -max")]),
    "sizes": ("neighbourhoods of other sizes", [f"-nbrs {n} -w {h}/lh.in" for h in ("a", "crushed") for n in ("1", "2", "3", "x", "-1", "0", "4")]),
    "share": ("the extremes cut", [f"-thresh {t} -w {h}/lh.in" for h in ("a", "crushed", "few", "smooth") for t in ("0", ".5", ".9", ".999", "1", "2", "-0.5", "x")]),
    "sampled": ("neighbours drawn from far rings", [
        "-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 fine/lh.in", *(f"-seed {s} -distances {d} -w {h}/lh.in" for h, s, d in (("a", 1, "4 3"), ("a", 2, "12 1"), ("fine", 3, "7 6"), ("large", 4, "10 25"), ("crushed", 5, "6 10"), ("few", 6, "5 2"), ("a", 7, "0 5"), ("a", 8, "3 0"), ("a", 9, "1 5"), ("smooth", 10, "9 8"))),
        "-seed 1 -VNum 3 4 -thresh .9 -w a/lh.in", "-seed 1 -distances 100 3 -w a/lh.in", "-seed 1 -distances 200 3 -w a/lh.in", "-seed 1 -distances 5 -3 -w a/lh.in", "-distances 3 3 -seed 5 -w a/lh.in"]),
    "sphere": ("neighbours by their distance on the sphere", [*(f"-distance {d} -w {h}/lh.in" for h, d in (("a", 3), ("a", 0.5), ("a", 0), ("a", "x"), ("fine", 4.5), ("large", 20), ("crushed", 5))), "-distance 5 -w bad/lh.alone", "-stretch bad/lh.alone", "-seed 2 -distances 4 3 -distance 4 -w a/lh.in"]),
    "stretch": ("the stretch over other neighbours", [*(f"-seed 3 {m} -stretch {h}/lh.in" for h in ("a", "crushed", "few") for m in ("-distances 5 4", "-nbrs 3", "-nbrs 1 -n", "-distance 4", "-distances 4 2 -distance 3 -a 2"))]),
    "flat": ("surfaces without a fold or a size", [f"{m} {h}/lh.in" for h in FLAT for m in ("-w", KINDS, "-n -w", f"-n -median -w {KINDS}", "-a 2 -n -contrast", "-thresh .9 -w", "-nbrs 1 -contrast -w", "-seed 4 -distances 4 3 -w", "-seed 4 -distances 5 2 -stretch -max", "-distance 3 -w", "-p -w -neg")]
        + [f"-{k} {h}/lh.in 2 out" for h in FLAT for k in ("curvs",)]),
    "patches": ("patches in every kind of file", [
        *(f"-p {m} {h}/lh.{f}" for h in ("a", "fine", "crushed", "few") for f in ("patch", "old", "text.asc", "some.label", "some.mgz") for m in ("-w -neg", f"-a 2 -n {KINDS}")), *(f"-p -seed 9 {m} a/lh.patch" for m in ("-distances 4 3 -w", "-distance 5 -w", "-nbrs 3 -w", "-nbrs 1 -w", "-thresh .9 -w", "-mgz -w", "-param maps/four.tif", "-distances 4 3 -thresh .8 -stretch")),
        *(f"-p -w bad/lh.{f}" for f in ("empty.asc", "short.asc", "wild.asc", "zero.asc", "words.asc", "half.asc", "nocount.asc", "first.asc", "patch", "none", "none.label", "few.mgz", "nofile.mgz", "nofile.label", "nofile.asc")), "-p -w a/lh.in.gii", "-p -w a/.orig", "-p -w none/lh.patch", "-w a/lh.cut.asc", f"{KINDS} a/lh.cut.asc", "-p -w sheet/lh.patch", "-pa -w a/lh.patch"]),
    "polyhedron": ("the curvatures of the surface as a polyhedron", [
        *(f"-{k} a/lh.in 2 out" for k in ("curvs", "H", "K", "k1", "k2", "k1k2", "Curvs", "h", "k", "K1K2")), *(f"-curvs {h}/lh.in 2 a/{h}" for h in ("fine", "large", "crushed", "few", "smooth")), *(f"-curvs a/lh.in {n} out" for n in ("1", "3", "0", "5", "2x", "x")), "-curvs a/lh.none 2 out", "-H a/lh.in 2 none/out", "-curvs a/lh.in 2", "-curvs a/lh.in", "-curvs", "-w -n -curvs a/lh.in 2 out more",
        "-curvs a/lh.torn 2 out", "-H a/lh.cut.asc 2 out", "-curvs a/lh.four 2 out", "-H sheet/lh.in 2 out", "BEVIN_TESTING_dumpFacesAroundVertex=1 -K a/lh.in 2 out"]),
    "maps on the sphere": ("a map's numbers in the curvatures' place", [
        *(f"{m} {h}/lh.sphere" for h in ("a", "few") for m in ("-param maps/four.tif", "-param maps/top.tif", "-param maps/four.mgz", "-n -param maps/four.tif", "-n -median -param maps/four.mgz -a 2", "-nparam -n#2 -param maps/four.tif", "-nparam -n#0 -param maps/four.mgz", "-nparam -w -param maps/four.tif", "-param maps/four.tif#2", "-param maps/four.tif#1 -nparam -w#1", "-param maps/four.tif -suffix .x -w -max")),
        "-param maps/four.tif a/lh.in", "-param maps/four.tif point/lh.in", "-param maps/none.tif a/lh.sphere", "-param maps/none.mgz a/lh.sphere", "-param bad/lh.text a/lh.sphere", "-param bad/lh.text#1 a/lh.sphere", "-param bad/lh.text#1.tif a/lh.sphere", "-param", "-nparam -w#3 -param maps/four.tif a/lh.sphere", "-nparam -w#7 -param maps/four.tif a/lh.sphere", "-nparam -w#-1 -param maps/four.tif a/lh.sphere", "-param maps/four.tif#9 a/lh.sphere", "-param maps/four.mgz#2 a/lh.sphere", "-suffix /none/x -param maps/four.tif a/lh.sphere"]),
    "names": ("other places and names", ["-mgh -w -suffix .more.x a/lh.in", "--MGZ -w a/lh.in", "-suffix /none/x -w a/lh.in", "-suffix /none/x -diff a/lh.in", "-w ./a/../a/lh.in"]),
}  # fmt: skip

#: Seeded surfaces of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (12, 1), "standard": (250, 2)}
#: What may stand in a line, each with its chance.
CHOICES: tuple[tuple[str, float], ...] = (
    ("-w", 0.8), ("-n", 0.35), ("-median", 0.2), ("-a {0:6}", 0.35), ("-nbrs {1:3}", 0.35), ("-thresh {0.3:1.0}", 0.3), ("-thresh -1", 0.05), ("-mgz", 0.1), ("-suffix .s", 0.1),
    ("-distances {1:11} {1:12}", 0.35), ("-distance {0.5:9.0}", 0.2), *((k, 0.12) for k in KINDS.split()),
)  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A surface in the folder, and a line that measures it."""
    shutil.rmtree(where / "r", ignore_errors=True)
    how = {"steps": int(rng.choice([1, 2, 3, 4])), "size": float(rng.choice([6.0, 12.0, 25.0, 70.0])), "folds": float(rng.uniform(0, 0.25)), "noise": float(rng.choice([0.0, 0.1, 0.8])), "crush": bool(rng.random() < 0.25)}  # fmt: skip
    make(where / "r", seed=int(rng.integers(1 << 30)), **how)

    def number(low: float, high: float, whole: bool) -> float:
        return rng.integers(low, high + 1) if whole else rng.uniform(low, high)

    kind = rng.random()
    if kind < 0.1:
        return f"-{rng.choice(['curvs', 'H', 'K', 'k1k2'])} r/lh.in {rng.integers(1, 4)} r/out"
    more = [spelled(c, number) for c, chance in CHOICES if rng.random() < chance]
    if kind < 0.4:
        of = rng.choice(["patch", "old", "text.asc", "some.label", "some.mgz"])
        return " ".join([f"-seed {rng.integers(1, 1 << 20)} -p", *more, f"r/lh.{of}"])
    return " ".join([f"-seed {rng.integers(1, 1 << 20)}", *more, "r/lh.in"])


def mask(text: str) -> str:
    """The second of the run hidden (`--all-info`)."""
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY, "crashes": CRASHES})  # fmt: skip
#: recon-all's two calls a hemisphere.
CALLS = (
    ("-w -seed 1234", "white.preaparc"),
    ("-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10", "inflated"),
)


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own calls on a head: the maps it kept, the lines of its log."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    for side in ("lh", "rh"):
        for words, name in CALLS:
            given = f"{side}.{name}"
            call = f"{PROGRAM} {words} {given}"
            said = re.search(rf"\n {re.escape(call)} \n(.*?done\.\n)@#@FSTIME", log, re.S)
            for mode in ("reproduce", "fix"):
                with folder(lambda where: None) as at:
                    shutil.copyfile(head / "surf" / given, at.where / given)
                    argv = [*words.split(), given]
                    (code, out, err), _ = larmorx(PROGRAM, argv, at.where, {}, mode)
                    wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
                    for letter in "KH":
                        mine, kept = at.where / f"{given}.{letter}", head / "surf" / f"{given}.{letter}"  # fmt: skip
                        if not mine.is_file() or mine.read_bytes() != kept.read_bytes():
                            wrong.append(f"{mine.name} differs")
                if not said:
                    wrong.append("the log holds no such call")
                elif sorted(filter(None, said.group(1).splitlines())) != sorted(filter(None, (out + err).splitlines())):  # fmt: skip
                    wrong.append("other lines")
                checks(f"{given}, {mode}", not wrong, detail="; ".join(wrong)[:900])


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "surf" / "lh.inflated.K").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h)))
        for h in (heads[:1] if tier == "smoke" else heads)
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_curvature: the clean room",
        tool="larmorx freesurfer mris_curvature (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_curvature, run beside larmorx in a folder made for the case; recon-all's own files and log",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`"),
            ("the default", "identical, or the spec's answer with the defect named"),
            ("recon-all's calls", "every byte of the maps and every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/freesurfer-mris-curvature.md`, `specs/mris_curvature.md` and runs of FreeSurfer's program. "
        "FreeSurfer 8.2.0's program is run, never opened.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on {len(SURFACES) + len(FLAT)} made surfaces, seeded surfaces with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
