# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_surf2volseg`` (the clean room of crate larmorx-fs-measures, written from
``specs/mri_surf2volseg.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with a small head made for it: two hemispheres whose corners lie on quarters of a millimetre (voxels as near to one
corner as to another, voxels beside a corner along an axis), regions with vertices that have none, a segmentation of every kind of label.
recon-all's own calls are run again on the recorded heads by the replay tool. ``--debug`` and ``--crs-test`` are never given to the official
program (with a setting of debugging it can print the licence file): larmorx's lines are written from the specification.
"""

from __future__ import annotations

import re
import shlex
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_mri_info import mgh
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-surf2volseg"
PROGRAM = "mri_surf2volseg"

DIMS = (36, 24, 22)
#: Every kind of label: cortex, white matter, hypointensities with and without a side, cerebellar cortex, others.
KINDS = [0, 2, 3, 41, 42, 8, 47, 77, 78, 79, 4, 10, 17, 24, 53, 1005, 100, 109, 118]


def mask(text: str, several: bool = False) -> str:
    """The machine's processors and the peak memory hidden; the columns' numbers in one order when ``several`` threads tell them."""
    text = re.sub(r"(?m)^\d+ avail\.processors", "* avail.processors", text)
    if (m := re.search(r"(?s)Done loading\n(.*)\nnrelabeled", text)) and (
        several or "using 1\n" not in text
    ):
        # (several threads say in any order which column each begins)
        text = text.replace(m[1], " ".join(sorted(m[1].split())))
    return re.sub(r"(VmPeak +)\d+", r"\1*", text)


def on_any_threads(text: str) -> str:
    """:func:`mask` for a call that was recorded on another number of threads."""
    return re.sub(r"(processors, using )\d+", r"\1*", mask(text, True))


def counted(text: str) -> str:
    """How many voxels were relabelled hidden: FreeSurfer always says 0, larmorx by default their number."""
    return re.sub(r"(nrelabeled = )\d+", r"\1*", text)


def colours(rng: np.random.Generator, count: int) -> list[tuple]:
    return [(k, f"r{k}", *(int(v) for v in rng.integers(1, 250, 3)), 0) for k in range(count)]


def annotation(region: np.ndarray, table: list[tuple], *, stored: bool = True) -> bytes:
    """An annotation file; a region of -1: the number 0, of -2: a colour that the table does not have."""
    code = np.array([*(c[2] + (c[3] << 8) + (c[4] << 16) for c in table), 255 + (255 << 8), 0])
    n = len(region)
    rows = np.stack([np.arange(n), code[region]], 1).astype(">i4").tobytes()
    return struct.pack(">i", n) + rows + (mgh.colour_table(table) if stored else b"")


def label(vertices: np.ndarray, at: np.ndarray) -> str:
    rows = "".join(f"{v}  {at[v, 0]:.3f}  {at[v, 1]:.3f}  {at[v, 2]:.3f} 0.0000000000\n" for v in vertices)  # fmt: skip
    return f"#!ascii label  , from subject s vox2ras=TkReg\n{len(vertices)}\n{rows}"


def head(where: Path, rng: np.random.Generator, *, steps: int = 3, quarters: float = 4, noise: float = 0.15, name: str = "") -> None:  # fmt: skip
    """A head's surfaces, labels, regions and volumes, their names after ``name``."""
    u, f = sphere(steps)
    n = len(u)
    for hemi, side in (("lh", -7.5), ("rh", 7.5)):
        r = 5.5 + rng.normal(size=n) * noise * 2
        middle = np.array([side, 0.75, -0.5])
        white = u * r[:, None] + middle + rng.normal(size=u.shape) * noise
        pial = white + u * (1.6 + rng.normal(size=n)[:, None] * noise)
        for which, at in (("white", white), ("pial", pial)):
            if quarters:
                at = np.round(at * quarters) / quarters
            (where / f"{hemi}.{name}{which}").write_bytes(surface(at, f, 1.0))
        inner = np.flatnonzero(u[:, 0] * -np.sign(side) < rng.uniform(0.4, 0.8))
        (where / f"{hemi}.{name}cortex.label").write_text(label(inner, white))
        table = colours(rng, 7)
        region = np.zeros(n, int)
        for _ in range(12):
            region[u @ u[rng.integers(n)] > rng.uniform(0.6, 0.95)] = rng.integers(0, 7)
        region[rng.random(n) < 0.06] = -1
        region[u @ u[rng.integers(n)] > 0.85] = -1
        region[u @ u[rng.integers(n)] > 0.95] = -2
        (where / f"{hemi}.{name}p.annot").write_bytes(annotation(region, table))
        (where / f"{hemi}.{name}plain.annot").write_bytes(annotation(region, table, stored=False))
    x, y, z = np.meshgrid(*[np.arange(d) for d in DIMS], indexing="ij")
    ras = np.stack([DIMS[0] / 2 - x, z - DIMS[2] / 2, DIMS[1] / 2 - y], -1).astype(float)
    made = []
    for shift in (0.0, 0.4):
        seg = np.zeros(DIMS, np.int32)
        for side, wm, gm in ((-7.5, 2, 3), (7.5, 41, 42)):
            far = np.linalg.norm(ras - [side, 0.75, -0.5 + shift], axis=-1) + rng.normal(size=DIMS) * 0.35  # fmt: skip
            seg = np.where(far < 7.2, gm, seg)
            seg = np.where(far < 5.4, wm, seg)
        some = rng.random(DIMS) < 0.12
        made.append(np.where(some, rng.choice(KINDS, size=DIMS), seg))
    ribbon = np.where(np.isin(made[1], [0, 2, 3, 41, 42]), made[1], 0)
    mgh.write(where / f"{name}seg.mgz", mgh.mgh(made[0], kind=mgh.INT))
    mgh.write(where / f"{name}ribbon.mgz", mgh.mgh(ribbon.astype(np.uint8), kind=mgh.UCHAR))


def fill(where: Path) -> None:
    rng = np.random.default_rng(41)
    head(where, rng)
    head(where, rng, steps=4, quarters=0, noise=0.05, name="fine.")
    seg, *_ = _data(where / "seg.mgz")
    for name, kind, stored in (("short", np.int16, mgh.SHORT), ("float", np.float32, mgh.FLOAT)):
        mgh.write(where / f"{name}.mgz", mgh.mgh(seg.astype(kind) + (0.4 if name == "float" else 0), kind=stored))  # fmt: skip
    mgh.write(where / "byte.mgz", mgh.mgh((seg % 256).astype(np.uint8), kind=mgh.UCHAR))
    mgh.write(where / "src.mgz", mgh.mgh(rng.integers(0, 3000, DIMS).astype(np.int32), kind=mgh.INT, tags=[mgh.colour_table([(1, "one", 1, 2, 3, 0)])]))  # fmt: skip
    mgh.write(where / "srcs.mgz", mgh.mgh(rng.integers(0, 90, DIMS).astype(np.int16), kind=mgh.SHORT))  # fmt: skip
    mgh.write(where / "small.mgz", mgh.mgh(seg[:20, :20, :20], kind=mgh.INT))
    axes = ((0.0, 1.0, 0.0), (0.0, 0.0, -1.0), (-1.0, 0.0, 0.0))
    mgh.write(where / "turned.mgz", mgh.mgh(seg, kind=mgh.INT, axes=axes, centre=(3.0, -2.0, 5.0), voxel=(0.8, 1.1, 1.3)))  # fmt: skip
    (where / "t.ctab").write_text("0 Unknown 0 0 0 0\n1 one 10 20 30 0\n1003 lh 40 50 60 0\n")
    (where / "bad.ctab").write_text("x y z\n")
    at = np.frombuffer((where / "lh.white").read_bytes()[-99:], np.uint8)
    (where / "broken").write_bytes(at.tobytes())
    (where / "beyond.label").write_text("#!ascii label  , from subject s vox2ras=TkReg\n2\n5 0 0 0 0\n99999 0 0 0 0\n")  # fmt: skip


def _data(path: Path) -> tuple[np.ndarray]:
    import nibabel as nb

    return (np.asarray(nb.load(path).dataobj),)


def sides(name: str = "", which: str = "lh rh", annot: str = "p.annot") -> str:
    out = []
    for h, offset in (("lh", 1000), ("rh", 2000)):
        if h in which:
            out.append(f"--{h}-white {h}.{name}white --{h}-pial {h}.{name}pial --{h}-cortex-mask {h}.{name}cortex.label")  # fmt: skip
            if annot:
                out.append(f"--{h}-annot {h}.{name}{annot} {offset}")
    return " ".join(out)


CTX = "--i seg.mgz --o out.mgz --label-cortex"
WM = "--i seg.mgz --o out.mgz --label-wm"
RIB = "--i seg.mgz --o out.mgz --fix-presurf-with-ribbon ribbon.mgz"
ALL = sides()
BARE = sides(annot="")
VALUED = ("i", "o", "fix-presurf-with-ribbon", "lh-white", "lh-pial", "rh-white", "rh-pial", "lh-cortex-mask", "rh-cortex-mask", "lh-annot", "rh-annot", "label-wm-unknown", "wmparc-dmax", "nhops", "hashres", "src", "ctab", "sd", "threads", "nthreads")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing values, what is asked for and what is lacking", [
        "", "--help", "--HELP", "-h", "--usage", "-u", "--version", "--Version --i a", "--all-info", "--zz", "-zz", "-", "x", *(f"--{o}" for o in VALUED), "--lh-annot a", "--rh-annot a", "--label-wm-unknown 3",
        "--i seg.mgz", "--o out.mgz", "--i seg.mgz --o out.mgz", f"--i seg.mgz --o out.mgz {ALL}", "--i seg.mgz --o out.mgz --lh-white a", f"--i seg.mgz --o out.mgz {sides(which='lh')}", f"--i seg.mgz --o out.mgz {sides(which='rh')}", f"--i seg.mgz --o out.mgz {BARE.replace('--lh-cortex-mask lh.cortex.label', '')}",
        f"--i seg.mgz --o out.mgz {BARE.replace('--rh-cortex-mask rh.cortex.label', '')}", f"{CTX} --label-wm {ALL}", f"{CTX} --fix-presurf-with-ribbon ribbon.mgz {BARE}", f"{RIB} {ALL}", f"{RIB} --rip-unknown {BARE}", f"{CTX} {BARE}", f"{WM} {BARE}", f"{CTX} {BARE} --lh-annot lh.p.annot 1000",
    ]),
    "ribbon": ("the segmentation made to agree with the ribbon", [
        f"{RIB} {BARE}", f"{RIB} --hypo-as-wm {BARE}", f"{RIB} --HYPO-as-wm --no-Hypo-as-wm {BARE}", f"{RIB} {sides('fine.', annot='')}", f"{RIB} {BARE} --lh", f"{RIB} {BARE} --rh", f"{RIB} --hashres 2 {BARE}", f"{RIB} --hashres 0.5 {BARE}", f"{RIB} --lh {sides(which='lh', annot='')}", f"{RIB} --rh {sides(which='rh', annot='')}",
        f"{RIB.replace('--i seg', '--i short')} {BARE}", f"{RIB.replace('--i seg', '--i float')} {BARE}", f"{RIB.replace('--i seg', '--i byte')} {BARE}", f"{RIB} {BARE} --src src.mgz", f"{RIB} {BARE} --src srcs.mgz", f"{RIB} {BARE} --src src.mgz --ctab t.ctab", f"{RIB} {BARE} --ctab t.ctab", f"{RIB} {BARE} --threads 4", f"--rip-unknown {RIB} {BARE}",
        f"{RIB.replace('--i seg', '--i turned')} {BARE}", f"{RIB.replace('out.mgz', 'out.nii.gz')} {BARE}", f"{RIB} {BARE} --lh --rh",
    ]),
    "cortex": ("the cortex's regions", [
        f"{CTX} {ALL}", f"{CTX} {sides('fine.')}", f"{CTX} {ALL} --lh", f"{CTX} {ALL} --rh", f"{CTX} --lh {sides(which='lh')}", f"{CTX} --rh {sides(which='rh')}", *(f"{CTX} {ALL} --nhops {k}" for k in (1, 2, 3, 20, 0, -1, "x")), *(f"{CTX} {ALL} --hashres {k}" for k in (0.5, 1, 3, 100, "x")), f"{CTX} {sides(annot='plain.annot')}",
        f"{CTX} --rip-unknown {ALL}", f"{CTX.replace('--i seg', '--i turned')} {ALL}", f"{CTX.replace('--i seg', '--i float')} {ALL}", f"{CTX} {ALL} --src src.mgz", f"{CTX} {ALL} --src srcs.mgz", f"{CTX} {ALL} --ctab t.ctab --nthreads 3", f"{CTX} {ALL} --hypo-as-wm", f"{CTX} {ALL} --lh-annot lh.fine.p.annot 5",
        f"{CTX} {ALL.replace(' 1000', ' 11100').replace(' 2000', ' x')}", f"{CTX} {sides('fine.')} --hashres 1.5",
    ]),
    "white": ("the white matter's regions", [
        f"{WM} {ALL}", f"{WM} {sides('fine.')}", f"{WM} {ALL} --lh", f"{WM} {ALL} --rh", *(f"{WM} {ALL} --wmparc-dmax {k}" for k in (1, 0, 2.5, 100, "x")), f"{WM} {ALL} --label-wm-unknown 7 8", f"{WM} {ALL} --label-wm-unknown x 8", f"{WM} {ALL} --hashres 1.5", f"{WM} {ALL} --no-hypo-as-wm", f"{WM} --rip-unknown {ALL}",
        f"{WM} {sides(annot='plain.annot')}", f"{WM} {ALL} --nhops 2", f"{WM.replace('--i seg', '--i turned')} {sides('fine.')}", f"{WM} {ALL} --src src.mgz", f"{WM.replace('--i seg', '--i byte')} {ALL}",
    ]),
    "files": ("files that are missing, broken, of another size", [
        f"{CTX.replace('--i seg', '--i nosuch')} {ALL}", f"{CTX.replace('--i seg', '--i nosuch')} {ALL} --src src.mgz", f"{CTX.replace('out.mgz', 'no/out.mgz')} {ALL}", f"{CTX} {ALL} --src nosuch.mgz", f"{CTX} {ALL} --ctab nosuch", f"{CTX} {ALL} --ctab bad.ctab", f"{RIB.replace('ribbon.mgz', 'nosuch.mgz')} {BARE}",
        *(f"{CTX} {ALL} --{o} nosuch" for o in ("lh-white", "lh-pial", "rh-white", "rh-pial", "lh-cortex-mask", "rh-cortex-mask")), f"{CTX} {ALL} --lh-annot nosuch 3", f"{CTX} {ALL} --rh-annot nosuch 3", f"{CTX} {ALL} --lh-white broken", f"{RIB.replace('ribbon.mgz', 'small.mgz')} {BARE}", f"{CTX} {ALL} --src small.mgz", f"{CTX} {ALL} --lh-pial lh.fine.pial",
        f"{CTX} {ALL} --lh-annot lh.fine.p.annot 1000", f"{CTX} {ALL} --lh-cortex-mask beyond.label", f"FREESURFER_HOME=nosuch {CTX} {ALL}", f"FREESURFER_HOME=nosuch {CTX} {ALL} --ctab t.ctab", f"{CTX} {ALL} --sd nosuch", f"FREESURFER_HOME=nosuch {CTX} {sides(annot='plain.annot')}", f"FREESURFER_HOME=nosuch {CTX} {ALL} --src src.mgz", f"FREESURFER_HOME=nosuch {CTX} {sides(annot='plain.annot')} --src src.mgz", f"FREESURFER_HOME=nosuch {WM} {sides(annot='plain.annot')} --src src.mgz --nhops 3", f"{RIB} {BARE} --lh-pial lh.fine.pial", "--ctab nosuch", "--src nosuch.mgz", "--ctab t.ctab --zz",
    ]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (12, 1), "standard": (150, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A head of its own and a call on it."""
    fine = rng.random() < 0.3
    head(where, rng, steps=int(rng.integers(3, 5)) if not fine else 4, quarters=float(rng.choice([0, 1, 2, 4, 8])), noise=float(rng.uniform(0, 0.4)), name="r.")  # fmt: skip
    kind = rng.integers(0, 3)
    task = (RIB.replace("ribbon.mgz", "r.ribbon.mgz"), CTX, WM)[kind].replace(
        "--i seg", "--i r.seg"
    )
    annot = str(rng.choice(["p.annot", "p.annot", "plain.annot"])) if kind else ""
    words = [task, sides("r.", annot=annot)]
    for w, p in (("--nhops {}", 0.3), ("--hashres {}", 0.3), ("--wmparc-dmax {}", 0.3), ("--threads {}", 0.3)):  # fmt: skip
        if rng.random() < p and not (w.startswith("--threads") and "plain" in annot):
            # (several threads of FreeSurfer's read its own table at once, and mostly crash)
            words.append(w.format(rng.integers(1, 7)))
    for w, p in (("--hypo-as-wm", 0.2), ("--no-hypo-as-wm", 0.1), ("--src src.mgz", 0.1), ("--lh", 0.07), ("--rh", 0.07), ("--rip-unknown", 0.2 if kind else 0)):  # fmt: skip
        if rng.random() < p:
            words.append(w)
    return " ".join(words)


def _here(line: str) -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    given = "" if line.startswith("FREESURFER_HOME=") else f"FREESURFER_HOME={home} "
    return f"SUBJECTS_DIR=. {given}{line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
CALLED["messages"][1].append(f"{CTX} {ALL}")
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"mask": mask, "memory": ("FS-1949",), "aborts": True})  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        freesurfer_recorded_calls.run(PROGRAM, case, checks, on_any_threads, corrected=counted)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return LINES_OF.cases(tier) + freesurfer_recorded_calls.cases(tier)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_surf2volseg: the clean room",
        tool="larmorx freesurfer mri_surf2volseg (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mri_surf2volseg, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the volume written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
            ("recon-all's calls", "every file it left, in both modes"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_surf2volseg.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, kind of label and failure) and seeded heads with seeded calls: exit status, both streams and the volume written.",
        ],
    )  # fmt: skip
