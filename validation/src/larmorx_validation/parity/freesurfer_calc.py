# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_calc`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mris_calc.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes, curvature files and labels made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`); the peak memory a line prints and the time
stamps are masked. No run is stored in the oracle-output cache: the key does not hold the folder's
files.
"""

from __future__ import annotations

import re
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    compare,
    folder,
    times,
)
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-calc"
PROGRAM = "mris_calc"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = ("FS-167", "FS-504", "FS-1124", "FS-1125")

TWO = ("mul", "div", "mod", "add", "pow", "sub", "sub0", "sratio", "pctdiff", "pctdiff0", "sqd", "set", "atan2", "bcor", "mag", "eq", "lt", "lte", "gt", "gte", "masked", "and", "or", "andbw", "orbw", "upperlimit", "lowerlimit")  # fmt: skip
ONE = ("sqr", "sqrt", "not", "sig2p", "log10", "abs", "inv", "sign", "log", "norm")
SAY = ("stats", "size", "min", "max", "mean", "std", "sum", "prod")


def mask(text: str) -> str:
    """The peak memory and the time stamp of ``--all-info`` hidden."""
    text = re.sub(r"(VmPeak  )-?\d+", r"\1*", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def curvature(v: np.ndarray, *, count: int | None = None, faces: int = 7, per_vertex: int = 1, magic: bytes = b"\xff\xff\xff") -> bytes:  # fmt: skip
    """A curvature file of the new format; the values' bits as they are."""
    return magic + struct.pack(">3i", len(v) if count is None else count, faces, per_vertex) + v.astype("<u4").byteswap().tobytes()  # fmt: skip


def bits(v: np.ndarray) -> np.ndarray:
    return np.asarray(v, np.float32).view(np.uint32)


#: Bits of numbers that are none, infinite, tiny and huge.
ODD = (0x7FC00000, 0xFFC00001, 0x7F800001, 0xFFA00000, 0x7F800000, 0xFF800000, 0, 0x80000000, 1, 0x80000001, 0x00800000, 0x80800000, 0x01000000, 0x7F7FFFFF, 0xFF7FFFFF, 0x3F800000, 0xBF800000, 0x4F000000, 0xCF000000)  # fmt: skip


def odd_values(rng: np.random.Generator, n: int) -> np.ndarray:
    """The bits of ordinary numbers with odd ones among them."""
    v = bits(rng.normal(size=n) * rng.choice([1e-3, 1, 30, 1e6], n))
    return np.where(rng.random(n) < 0.4, rng.choice(np.array(ODD, np.uint32), n), v)


def label(points: list[int]) -> str:
    lines = "".join(f"{k} 0 0 0 0\n" for k in points)
    return f"#!ascii label  , from subject x vox2ras=TkReg\n{len(points)}\n{lines}"


def gifti(path: Path, v: np.ndarray) -> None:
    """A GIFTI file of a number a vertex."""
    import nibabel as nib

    one = nib.gifti.GiftiDataArray(v.astype(np.float32), intent="NIFTI_INTENT_SHAPE", datatype="NIFTI_TYPE_FLOAT32")  # fmt: skip
    nib.save(nib.gifti.GiftiImage(darrays=[one]), str(path))


def fill(where: Path) -> None:
    rng = np.random.default_rng(41)
    (where / "dir").mkdir()
    shape = (6, 7, 5)
    n = 200
    whole = rng.integers(-300, 300, shape)
    real = np.round(rng.normal(size=shape) * 40, 3)
    files = {
        "a.mgz": mgh.mgh(real), "b.mgz": mgh.mgh(np.where(rng.random(shape) < 0.2, 0, real[::-1] + 1)), "u.mgz": mgh.mgh(whole % 256, kind=mgh.UCHAR), "s.mgz": mgh.mgh(whole, kind=mgh.SHORT), "i.mgz": mgh.mgh(whole * 100000, kind=mgh.INT),
        "pos.mgz": mgh.mgh(np.abs(real) + 0.01), "frames.mgz": mgh.mgh(np.stack([real, -real, whole], -1)), "turned.mgz": mgh.mgh(real.reshape(7, 6, 5)), "small.mgz": mgh.mgh(real[:3]), "zeros.mgz": mgh.mgh(real * 0),
        "odd.mgz": mgh.mgh(odd_values(rng, 210).view(np.float32).reshape(shape)), "flat.mgz": mgh.mgh(real * 0 + 3), "one.mgz": mgh.mgh(np.full((1, 1, 1), 2.5)), "overlay.mgz": mgh.mgh(rng.normal(size=(200, 1, 1))),
        "tags.mgz": mgh.mgh(real, tags=[mgh.tag(31, b"id.xfm\0"), mgh.tag(3, b"mri_x y\0")]), "cut.mgz": mgh.mgh(real)[:500], "text.mgz": b"hello\n", "none.txt": b"hello\n", "2": b"hello\n",
        "c.crv": curvature(odd_values(rng, n)), "d.crv": curvature(odd_values(rng, n), faces=9, per_vertex=2), "p.crv": curvature(bits(np.abs(rng.normal(size=n)) + 0.01)), "w.crv": curvature(bits(rng.integers(-9, 9, n))),
        "five.crv": curvature(bits(np.arange(5))), "onev.crv": curvature(bits([4.5])), "nan.crv": curvature(np.array([0x7FC00000, 0x3F800000, 0xFF800000], np.uint32)), "empty.crv": curvature(bits([])), "short.crv": curvature(bits(np.arange(8)), count=12), "less.crv": curvature(bits([1]), count=-3),
        "old.crv": curvature(bits(np.arange(9)), magic=b"\x00\x00\x09"), "c.curv": curvature(bits(np.arange(9) * 0.5)), "lh.area": curvature(bits(rng.random(n))),
        "in.label": label([3, 1, 7, 7, 100]).encode(), "out.label": label([3, 250, -1]).encode(), "none.label": label([]).encode(), "bad.label": b"hello\n", "every.label": label(list(range(200))).encode(),
    }  # fmt: skip
    for name, count in (("g.gii", 200), ("few.gii", 7)):
        gifti(where / name, rng.normal(size=count))
    for name, b in files.items():
        (where / name).write_bytes(b) if not name.endswith(".mgz") else mgh.write(where / name, b)


NUMBERS = ("2", "-1.5", "' 5'", "nan", "-inf", "1e50", "1e-50", "1e-45", "0x1p3", "'nan(0x123)'", "5x", "''", "1e400", "0.1", "-0", "+3", "' '")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options and missing names", [
        "", "--help", "-help", "--usage", "-u", "-H", "-?", "-", "--", "--foo", "-x", "-n", "-t", "-tx", "--threads", "-threads", "-threads x", "-nthreads 3", "-threads 2 a.mgz size", "-v", "-V", "-verbosity", "--version", "--all-info", "a.mgz", "a.mgz sqr b.mgz more",
        "--version a.mgz size", "a.mgz size --version", "-o", "--output", "-l", "--label", "--verbosity", "-o x", "-e a.mgz", "a.mgz foo", "a.mgz mini", "a.mgz MUL b.mgz", "a.mgz foo b.mgz", "--verbosity 1 a.mgz foo", "-t -- --foo a.mgz size", "--threads a.mgz size",
        "-o x.mgz -O y.mgz a.mgz sqr", "-OUTPUT y.mgz a.mgz sqr", "-Extra -o y.mgz a.mgz sqr", "-LABEL in.label a.mgz size", "--StrictExtensions -o y.nii a.mgz sqr", "-THREADS 4 a.mgz size"]),
    "two": ("every action of two values, on volumes, curvature files and numbers", [
        *(f"{i} {a} {j}" for a in TWO for i, j in (("a.mgz", "b.mgz"), ("c.crv", "d.crv"), ("p.crv", "w.crv"), ("a.mgz", "2"), ("w.crv", "-1.5"), ("FS_LEAVE_NANS=1 odd.mgz", "a.mgz")) if not i.startswith("FS_")),
        *(f"FS_LEAVE_NANS=1 OMP_NUM_THREADS=1 odd.mgz {a} b.mgz" for a in TWO), *(f"{i} {a}" for a in ("mul", "set", "lowerlimit") for i in ("a.mgz", "c.crv"))]),
    "one": ("every action of one value", [
        *(f"{i} {a}" for a in ONE for i in ("a.mgz", "c.crv", "p.crv", "i.mgz", "zeros.mgz", "flat.mgz", "frames.mgz", "u.mgz")), *(f"FS_LEAVE_NANS=1 OMP_NUM_THREADS=1 odd.mgz {a}" for a in ONE), "a.mgz sqr b.mgz", "a.mgz sqr small.mgz"]),
    "statistics": ("the statistics and the values as text", [
        *(f"{o} {i} {a}" for a in (*SAY, "ascii") for o, i in (("", "a.mgz"), ("", "c.crv"), ("-o s.txt", "frames.mgz"), ("-o no/s.txt", "p.crv"), ("-l in.label", "w.crv"), ("-l none.label", "w.crv"), ("--verbosity 1", "w.crv"), ("", "one.mgz"))),
        *(f"{i} stats" for i in ("u.mgz", "s.mgz", "i.mgz", "zeros.mgz", "flat.mgz", "onev.crv", "nan.crv", "overlay.mgz", "FS_LEAVE_NANS=1 OMP_NUM_THREADS=1 odd.mgz") if not i.startswith("FS_")), "FS_LEAVE_NANS=1 OMP_NUM_THREADS=1 odd.mgz stats", "a.mgz stats b.mgz", "a.mgz stats small.mgz"]),
    "numbers": ("numbers and names that look like them", [
        *(f"a.mgz {a} {v}" for v in NUMBERS for a in ("mul", "upperlimit")), *(f"{v} mul 3" for v in ("2", "7", "nan", "5x", "''")), "p.crv mul nan", "p.crv pow 0.5", "a.mgz foo 1e50", "a.mgz foo 1e400", "7 foo 1e50"]),
    "label": ("inside a label", [
        *(f"-l {n}.label {i} {a}" for n in ("in", "none", "every", "out", "bad", "missing") for i, a in (("w.crv", "norm"), ("c.crv", "mul d.crv"), ("a.mgz", "add 3"), ("overlay.mgz", "abs"), ("w.crv", "sum"), ("w.crv", "foo"))), "--verbosity 1 -l in.label w.crv sqr", "--verbosity 1 -l missing.label w.crv sum", "-l in w.crv sum", "-l none w.crv sum", "-l missing w.crv sum", "-l in.label w.crv set d.crv", "-l in.label frames.mgz sqr", "-l in.label -o x.txt w.crv ascii"]),
    "output": ("the output's name and type", [
        *(f"{e} -o {o} {i} sqr" for e in ("", "-e") for i in ("a.mgz", "w.crv") for o in ("x", "x.mgz", "x.crv", "x.nii", "x.nii.gz", "x.txt", "3.5", "b.mgz", "c.crv", "none.txt", "x.mgh", "x.img", "dir", "no/x.mgz", "no/x.crv", "x.b/y", "2", "''", "c.curv", "x.curv", "a.b.crv")),
        "-o a.mgz a.mgz mul 2", "-o x.mgz a.mgz set b.mgz", "w.crv set p.crv", "a.mgz set 4", "--verbosity 2 -o x.crv w.crv mul p.crv", "--verbosity 2 a.mgz mul 3", "--verbosity 2 a.mgz mul b.mgz", "--verbosity 2 a.mgz abs", "--verbosity 1 five.crv sqr", "--verbosity 0 five.crv sqr", "--verbosity 1 onev.crv ascii"]),
    "inputs": ("every kind of input, sizes and types that do not go together", [
        *(f"{i} {a} {j}" for a in ("add",) for i in ("a.mgz", "u.mgz", "s.mgz", "i.mgz", "frames.mgz", "turned.mgz", "small.mgz", "tags.mgz", "overlay.mgz", "w.crv", "five.crv") for j in ("a.mgz", "u.mgz", "turned.mgz", "small.mgz", "tags.mgz", "frames.mgz", "w.crv", "c.curv", "overlay.mgz")),
        *(f"{i} add 1" for i in ("empty.crv", "short.crv", "less.crv", "old.crv", "c.curv", "lh.area", "missing.mgz", "missing.crv", "cut.mgz", "text.mgz", "none.txt", "dir", "2", "missing", "./2")), *(f"w.crv add {i}" for i in ("empty.crv", "short.crv", "less.crv", "old.crv", "missing.crv", "none.txt", "dir", "missing", "lh.area", "2")),
        *(f"a.mgz add {i}" for i in ("missing.mgz", "cut.mgz", "text.mgz", "none.txt", "2", "empty.crv")), "u.mgz mul 1.5", "tags.mgz sqr", "tags.mgz mul a.mgz", "a.mgz mul tags.mgz", "s.mgz andbw i.mgz", "i.mgz orbw 1e12", "i.mgz andbw nan"]),
    "gifti": ("GIFTI's files, read and written", [
        *(f"{e} -o {o} {i} {a}" for e in ("", "-e") for o in ("x.gii", "x.shape.gii") for i, a in (("overlay.mgz", "abs"), ("w.crv", "sqr"), ("g.gii", "mul 2"), ("a.mgz", "sqr"))),
        *(f"-o x.gii {x}" for x in ("overlay.mgz add g.gii", "g.gii mul g.gii", "g.gii mul w.crv", "g.gii add few.gii", "frames.mgz abs", "one.mgz sqr", "u.mgz abs", "-l in.label w.crv norm", "-l in.label g.gii set overlay.mgz")),
        "-o x.mgz g.gii sqr", "-o x.crv g.gii sqr", "g.gii sqr", "g.gii stats", "-o s.txt g.gii ascii", "-o g.gii g.gii mul 3", "-o no/x.gii g.gii abs", "-o dir.gii/x.gii g.gii abs", "-o x.gii missing.gii abs"]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (80, 1), "standard": (2500, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """Two inputs of one kind in the folder, and a line with them."""
    n = int(rng.integers(1, 5000 if rng.random() < 0.1 else 60))
    if rng.random() < 0.5:
        names = ["r.crv", "q.crv"]
        for name in names:
            v = odd_values(rng, n) if rng.random() < 0.7 else bits(rng.integers(-5, 5, n))
            (where / name).write_bytes(curvature(v))
        out = rng.choice(["", "-o x.crv"])
    else:
        shape = tuple(int(k) for k in rng.integers(1, [70 if rng.random() < 0.2 else 20, 9, 8]))
        shape = (*shape, int(rng.integers(1, 4))) if rng.random() < 0.2 else shape
        names, n = ["r.mgz", "q.mgz"], int(np.prod(shape))
        for name in names:
            kind = int(rng.choice([mgh.FLOAT, mgh.UCHAR, mgh.SHORT, mgh.INT]))
            v = rng.normal(size=shape) * 50 if kind == mgh.FLOAT else rng.integers(0, 200, shape)
            mgh.write(where / name, mgh.mgh(v, kind=kind))
        out = rng.choice(["", "-o x.mgz", "-o x.nii", "-o r.mgz"])
    (where / "r.label").write_text(label([int(k) for k in rng.integers(0, n, rng.integers(1, 9))]))
    first, second = names
    how = rng.random()
    if how < 0.6:
        number = rng.choice(["2", "-0.5", "0", "1e-3", "7.25", "1e30"])
        line = f"{first} {rng.choice(TWO)} {second if rng.random() < 0.7 else number}"
    else:
        line = f"{first} {rng.choice(ONE if how < 0.85 else (*SAY, 'ascii'))}"
    marked = "-l r.label" if rng.random() < 0.2 else ""
    return " ".join(w for w in (str(out), marked, line) if w)


def run_head(head: Path, checks: CheckList) -> None:
    """The scripts' own calls on a head, from the files it kept."""
    mri = f"{head}/mri"
    # (mri_nu_correct.mni's rescale first)
    lines = [f"-o out.mgz {mri}/orig.mgz mul 1.09", f"-o out.mgz {mri}/nu.mgz sub {mri}/orig.mgz",
             f"-o out.mgz {mri}/aseg.mgz eq 17", f"{mri}/norm.mgz stats"]  # fmt: skip
    for hemi in ("lh", "rh"):
        surf = f"{head}/surf/{hemi}"
        # (recon-all's two for the middle surface's area, then a volume's)
        lines += [f"-o out.crv {surf}.area add {surf}.area.pial", f"-o out.crv {surf}.area.mid div 2",
                  f"-o out.crv {surf}.thickness mul {surf}.area", f"{surf}.thickness stats"]  # fmt: skip
    for line in lines:
        with folder(lambda where: None) as at:
            problem, how = compare(PROGRAM, line, at, mask=mask, memory=MEMORY)
            checks(line.replace(f"{head}/", ""), not problem and how == "the same",
                   detail=f"{problem or how}"[:900])  # fmt: skip


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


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
    heads = [h for h in recorded() if "1thread" not in str(h)]
    heads = heads[:1] if tier == "smoke" else heads
    what = "the scripts' calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_calc: the clean room",
        tool="larmorx freesurfer mris_calc (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mris_calc, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_calc.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every action on volumes, curvature files and numbers, with values that are no numbers, infinite and tiny; the statistics, labels, output names and failures), "
            "seeded inputs with seeded actions, and the scripts' calls on 12 recordings: exit status, both streams and every file written.",
            *times(PROGRAM),
        ],
    )
