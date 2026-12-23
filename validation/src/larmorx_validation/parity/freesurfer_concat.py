# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_concat`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_concat.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes, matrices and lists made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`); the resource usage that ``--debug`` prints is
masked.
"""

from __future__ import annotations

import re
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_calc import odd_values
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines, compare, folder, times
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-concat"
PROGRAM = "mri_concat"
#: The defects by which FreeSurfer answers from memory that is not the file's, or crashes where larmorx
#: ends with an error in both modes.
MEMORY = ("FS-13", "FS-52", "FS-53", "FS-167", "FS-564", "FS-1196", "FS-1241", "FS-1243", "FS-1247", "FS-1248")  # fmt: skip


def mask(text: str) -> str:
    """The time stamp of ``--all-info`` and the resource usage hidden."""
    text = re.sub(r"((?:ru_\w+|[us]timesec) +)-?[\d.]+", r"\1*", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def fill(where: Path) -> None:
    rng = np.random.default_rng(12)
    (where / "dir").mkdir()
    shape = (4, 5, 3)

    def real(frames: int) -> np.ndarray:
        return np.round(rng.normal(size=(*shape, frames)) * 30, 3)

    four = real(4)
    holes = np.where(rng.random((*shape, 4)) < 0.4, 0, real(4))
    holes[0] = 0
    labels = rng.integers(0, 4, (*shape, 4))
    table = mgh.colour_table([(0, "none", 0, 0, 0, 0), (1, "one", 9, 9, 9, 0), (3, "three", 5, 6, 7, 0)])  # fmt: skip
    files = {
        "a.mgz": mgh.mgh(real(1)), "b.mgz": mgh.mgh(real(1)), "c.mgz": mgh.mgh(np.abs(real(1))), "two.mgz": mgh.mgh(real(2)), "three.mgz": mgh.mgh(real(3)), "four.mgz": mgh.mgh(four), "six.mgz": mgh.mgh(real(6)), "holes.mgz": mgh.mgh(holes), "same.mgz": mgh.mgh(np.repeat(real(1), 4, -1)),
        "u.mgz": mgh.mgh(rng.integers(0, 256, shape), kind=mgh.UCHAR), "u2.mgz": mgh.mgh(rng.integers(0, 256, (*shape, 2)), kind=mgh.UCHAR), "s2.mgz": mgh.mgh(rng.integers(-900, 900, (*shape, 2)), kind=mgh.SHORT), "i.mgz": mgh.mgh(rng.integers(-9, 9, shape) * 100000, kind=mgh.INT),
        "seg.mgz": mgh.mgh(labels[..., 0], kind=mgh.INT), "segt.mgz": mgh.mgh(labels[..., 1], kind=mgh.INT, tags=[table]), "seg4.mgz": mgh.mgh(labels, kind=mgh.UCHAR), "zero4.mgz": mgh.mgh(np.sort(np.where(labels > 1, 0, -labels), -1)), "odd.mgz": mgh.mgh(odd_values(rng, 240).view(np.float32).reshape(*shape, 4)), "other.mgz": mgh.mgh(rng.normal(size=(5, 5, 3))),
        "mask.mgz": mgh.mgh((rng.random(shape) < 0.6).astype(int), kind=mgh.UCHAR), "maskf.mgz": mgh.mgh(rng.random(shape)), "maskother.mgz": mgh.mgh(np.ones((3, 5, 3), int), kind=mgh.UCHAR), "moved.mgz": mgh.mgh(real(1), centre=(1, 2, 3)), "cut.mgh": mgh.mgh(four)[:400], "cutm.mgz": mgh.mgh(four)[:400], "text.mgz": b"hello\n",
        "l.mgh": mgh.mgh(np.abs(rng.normal(60, 9, (30, 1, 1)))), "r.mgh": mgh.mgh(np.where(rng.random((30, 1, 1)) < 0.2, 0, np.abs(rng.normal(80, 9, (30, 1, 1))))), "top.mgz": mgh.mgh(rng.normal(size=(4, 5, 4))), "wide.mgz": mgh.mgh(rng.normal(size=(5, 4, 4))),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    texts = {
        "m24.txt": "1 0 -1 0\n0.5 0.5 0.5 0.5\n", "m23.txt": "1 2 3\n4 5 6\n", "m33.txt": "1 0 0\n0 1 0\n0 0 2\n", "m14.txt": "0.25 0.25 0.25 0.25\n", "m44.txt": "1 0 0 0\n0 -1 0 0\n0 0 2 0\n1e30 0 0 1e-30\n", "m0.txt": "", "mbad.txt": "1 2\nx y\n",
        "w2.txt": "1\n2\n", "w4.txt": "0.5\n-1\n2\n0.1\n", "w0.txt": "1\n-1\n1\n-1\n", "wn.txt": "1\nnan\n1\ninf\n", "w42.txt": "1 9\n2 9\n3 9\n4 9\n",
        "list.txt": "a.mgz b.mgz\n\tc.mgz\n\n", "list1.txt": "four.mgz", "list0.txt": "", "listm.txt": "a.mgz missing.mgz\n", "a list.txt": "b.mgz\n", "a": "c.mgz\n", "lut.txt": "0 A 0 0 0 0\n1 B 9 8 7 0\n3 C 1 2 3 0\n", "bad.txt": "hello\n",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)


#: The options that make something of the frames.
WORK = ("--combine", "--prune", "--norm-mean", "--norm1", "--asl", "--paired-avg", "--paired-sum", "--paired-diff", "--paired-diff-norm", "--paired-diff-norm1", "--paired-diff-norm2", "--mean", "--median", "--mean-div-n", "--mean2", "--sum", "--fnorm", "--std", "--var", "--max", "--max-index", "--max-index-prune", "--max-bonfcor", "--conjunct", "--min", "--sort", "--vote", "--vote-ex0", "--first-non-zero", "--cumsum", "--scm", "--pca", "--rms")  # fmt: skip
NUMBERS = ("2", "-1.5", "x", "-", "+3", "''", ".5", "+nan", "-inf", "1e400", "0", "-0", "9e9", "2147483647", "2x")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, options short of their values, refused combinations", [
        "", "--help", "--HELP", "--version", "--VERSION", "--all-info", "--version a.mgz --o x.mgz", "a.mgz", "--o x.mgz", "a.mgz --o x.mgz", "--foo --o x.mgz", "-debug --o x.mgz", "--I a.mgz --o x.mgz", "a.mgz --O x.mgz",
        *(f"a.mgz --{o}" for o in (["i", "o", "mtx", "w", "wn", "gmean", "in-frame", "rep", "rusage", "mask", "mul", "div", "add", "zconcat", "pca-mask", "max-index-add", "ctab", "tar1", "f", "F"])), "--zconcat a.mgz b.mgz 1", "--debug a.mgz b.mgz --o x.mgz", "--DEBUG --Mean a.mgz b.mgz --o x.mgz", "--chunk --NO-CHUNK --check a.mgz --o x.mgz --o y.mgz", "a.mgz --o x.mgz --debug --in-frame 0 --abs", "a.mgz --o x.mgz --rusage no/u.txt",
        *(f"four.mgz --o x.mgz {c}" for c in ("--paired-diff --paired-avg", "--paired-diff-norm --paired-diff-norm1", "--paired-diff-norm1 --paired-diff-norm2", "--paired-diff-norm --paired-diff-norm2", "--mean --std", "--std --var", "--abs --pos", "--pos --neg", "--paired-sum --paired-diff", "--paired-sum --paired-avg"))]),
    "work": ("every option on volumes of several frames and of one", [
        *(f"{i} {w} --o x.mgz" for w in WORK for i in ("four.mgz", "holes.mgz", "a.mgz b.mgz c.mgz", "a.mgz", "seg4.mgz", "zero4.mgz", "same.mgz")), *(f"seg4.mgz {w} --keep-datatype --o x.mgz" for w in WORK), *(f"FS_LEAVE_NANS=1 odd.mgz {w} --o x.mgz" for w in WORK if w != "--median"), *(f"{i} --keep-datatype {w} --o x.mgz" for i in ("s2.mgz", "i.mgz", "u2.mgz u.mgz s2.mgz") for w in ("", "--mean", "--sum", "--max", "--sort", "--cumsum", "--mul 3.7", "--rms"))]),
    "values": ("the options that take a number, a matrix or weights", [
        *(f"four.mgz --o x.mgz --{o} {v}" for o in ("mul", "div", "add", "rep", "tar1", "in-frame", "gmean") for v in NUMBERS if (o, v) not in (("rep", "2147483647"), ("gmean", "2147483647"))), *(f"four.mgz --o x.mgz --max-index --max-index-add {v}" for v in NUMBERS), "four.mgz --o x.mgz --max-index-add 5", *(f"four.mgz --o x.mgz --gmean {g}" for g in (-4, -1, 0, 1, 2, 3, 4, 5)), *(f"four.mgz --o x.mgz --tar1 {d} {m}" for d in (-1, 0, 1, 2, 3, 4) for m in ("", "--mean")), "holes.mgz --o x.mgz --tar1 1", "same.mgz --o x.mgz --tar1 -1",
        *(f"four.mgz --o x.mgz --mtx {m}.txt" for m in ("m24", "m23", "m33", "m14", "m44", "m0", "mbad", "missing")), "three.mgz --o x.mgz --mtx m33.txt", "seg4.mgz --keep-datatype --o x.mgz --mtx m24.txt", "four.mgz --mtx m24.txt --asl --o x.mgz", "four.mgz --mtx m24.txt --gmean 2 --o x.mgz --debug", *(f"four.mgz --o x.mgz --{w} {f}.txt" for w in ("w", "wn") for f in ("w4", "w0", "wn", "w2", "w42", "m0")), "a.mgz b.mgz --w w2.txt --sum --o x.mgz", "s2.mgz --keep-datatype --w w2.txt --o x.mgz", "a.mgz --rep 3 --cumsum --o x.mgz", "two.mgz --rep 2 --keep-datatype --o x.nii.gz", "four.mgz --in-frame 2 --mean --o x.mgz", "a.mgz four.mgz --in-frame 0 --o x.mgz", "four.mgz two.mgz --in-frame 2 --o x.mgz"]),
    "inputs": ("the inputs: their number, sizes, types, signs, tables; lists of them", [
        "a.mgz b.mgz --o x.mgz", "a.mgz --i b.mgz --o x.mgz c.mgz", "u.mgz s2.mgz i.mgz four.mgz --o x.mgz", "a.mgz other.mgz --o x.mgz", "a.mgz missing.mgz --o x.mgz", "missing.mgz a.mgz --o x.mgz", "a.mgz cut.mgh --o x.mgz", "a.mgz cutm.mgz --o x.mgz", "a.mgz text.mgz --o x.mgz", "a.mgz dir --o x.mgz", "moved.mgz a.mgz --mean --o x.mgz", "a.mgz moved.mgz --prune --o x.mgz", "cut.mgh --rms --o x.mgz", "a.mgz b.mgz --rms --o x.mgz",
        *(f"{i} --{s} --o x.mgz" for i in ("four.mgz", "s2.mgz --keep-datatype", "odd.mgz") for s in ("abs", "pos", "neg")), *(f"{i} --no-check --o x.mgz" for i in ("a.mgz b.mgz", "a.mgz four.mgz", "a.mgz other.mgz", "missing.mgz", "four.mgz", "u.mgz s2.mgz --keep-datatype")), "segt.mgz a.mgz --o x.mgz", "a.mgz segt.mgz --o x.mgz", "segt.mgz --ctab lut.txt --o x.mgz", "seg.mgz --ctab lut.txt --o x.mgz", "seg.mgz --ctab bad.txt --o x.mgz", "seg.mgz --ctab missing.txt --o x.mgz", "seg.mgz --CTAB lut.txt --o x.mgz",
        *(f"--f {f} --o x.mgz" for f in ("list.txt", "list1.txt", "list0.txt", "listm.txt", "missing.txt", "dir", "'a list.txt'", "' list.txt'", "'list.txt '", "''", "'  '", "list.txt --f list1.txt", "list.txt a.mgz --debug")), "a.mgz --F list.txt --o x.mgz"]),
    "masks": ("the mask", [
        *(f"{i} --mask {m}.mgz {w} --o x.mgz" for w in ("--sort", "--vote", "--vote-ex0", "--first-non-zero", "--cumsum", "--mean", "") for m in ("mask", "maskf", "maskother") for i in ("holes.mgz", "seg4.mgz")), "four.mgz --mask missing.mgz --o x.mgz", *(f"{i} --pca --pca-mask {m}.mgz --o x.mgz" for i in ("four.mgz", "holes.mgz") for m in ("mask", "maskf", "missing"))]),
    "output": ("the output's name", [
        *(f"four.mgz --o {o}" for o in ("x.mgh", "x.nii", "x.nii.gz", "x.img", "no/x.mgz", "dir", "x", "x.txt", "dir/x.mgz")), *(f"four.mgz --pca --o {o}" for o in ("x.nii.gz", "x", "no/x.mgz", "x.txt", "dir/x.mgh")), "l.mgh r.mgh --paired-diff-norm --mul 100 --o x.mgh", "r.mgh l.mgh --paired-diff-norm --mul 100 --o x.mgh", "seg.mgz segt.mgz --sum --ctab lut.txt --o x.mgz"]),
    "zconcat": ("two slabs one after the other", [
        *(f"--zconcat {a}.mgz {b}.mgz {n} {o}" for a, b, n, o in (("a", "b", 0, "x.mgz"), ("a", "top", 1, "x.mgz"), ("a", "top", 3, "x.nii"), ("a", "top", 4, "x.mgz"), ("a", "top", -1, "x.mgz"), ("a", "top", "x", "x.mgz"), ("a", "top", "2x", "x.mgz"), ("a", "wide", 0, "x.mgz"), ("a", "missing", 0, "x.mgz"), ("missing", "a", 0, "x.mgz"), ("a", "b", 0, "no/x.mgz"), ("four", "four", 1, "x.mgz"), ("four", "a", 0, "x.mgz"), ("wide", "wide", 1, "x.mgz"))), "--debug a.mgz --zconcat a.mgz b.mgz 0 x.mgz --foo"]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (80, 1), "standard": (2500, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """One to three inputs in the folder, and a line with them."""
    big = rng.random() < 0.08
    shape = tuple(int(k) for k in rng.integers(1, [90, 9, 9] if big else [9, 7, 6]))
    names = []
    for k in range(int(rng.choice([1, 1, 2, 3]))):
        frames = int(rng.choice([1, 1, 2, 3, 4, 5, 8]))
        kind = int(rng.choice([mgh.FLOAT, mgh.FLOAT, mgh.UCHAR, mgh.SHORT, mgh.INT]))
        v = rng.normal(size=(*shape, frames)) * 50
        if kind != mgh.FLOAT or rng.random() < 0.4:
            v = rng.integers(0, int(rng.choice([2, 4, 200])), v.shape)
        v = np.where(rng.random(v.shape) < 0.15, 0, v)
        names.append(f"{k}.mgz")
        mgh.write(where / names[-1], mgh.mgh(v, kind=kind))
    mgh.write(where / "mask.mgz", mgh.mgh((rng.random(shape) < 0.7).astype(int), kind=mgh.UCHAR))
    count = int(rng.choice([0, 1, 1, 1, 2, 2, 3]))
    small = int(np.prod(shape)) <= 60
    options = [w for w in rng.choice(WORK, count) if w not in ("--scm", "--rms") or small]
    if "--scm" in options:
        # (FreeSurfer's components of as many frames as there are voxels take minutes)
        options = [w for w in options if w != "--pca"]
    more = [(0.15, "--keep-datatype"), (0.1, "--mask mask.mgz"), (0.1, "--mul 0.37"), (0.1, "--add -2.5"), (0.05, "--rep 2"), (0.05, "--abs"), (0.05, "--in-frame 0"), (0.05, "--tar1 1"), (0.04, "--gmean 2"), (0.05, "--debug"), (0.2, "OMP_NUM_THREADS=3")]  # fmt: skip
    extra = [w for p, w in more if rng.random() < p]
    threads = [w for w in extra if "=" in w]
    options += [w for w in extra if "=" not in w]
    return " ".join([*threads, *names, *options, "--o", str(rng.choice(["x.mgz", "x.mgh", "x.nii"]))])  # fmt: skip


def run_head(head: Path, checks: CheckList) -> None:
    """Calls like the scripts' on a head, from the files it kept."""
    mri = f"{head}/mri"
    lines = [
        f"{head}/surf/lh.w-g.pct.mgh {head}/surf/lh.w-g.pct.mgh --paired-diff-norm --mul 100 --o x.mgh",
        f"{mri}/norm.mgz {mri}/nu.mgz {mri}/brain.mgz --mean --o x.mgz",
        f"{mri}/aseg.mgz {mri}/wm.mgz --sum --o x.mgz",
        f"{mri}/norm.mgz {mri}/orig.mgz --std --o x.mgh",
    ]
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
    heads = [h for h in recorded() if h.parent.parent.name.endswith("-classic")]
    heads = heads[:1] if tier == "smoke" else heads[:3]
    what = "volumes of a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_concat: the clean room",
        tool="larmorx freesurfer mri_concat (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_concat, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_concat.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option on volumes of several types and frames, with values that are no numbers; matrices, weights, masks, lists, names and failures), "
            "seeded volumes with seeded options, and calls on the volumes of recorded heads: exit status, both streams and every file written.",
            *times(PROGRAM),
        ],
    )
