# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_pretess`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_pretess.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`);
the time stamps of ``--all-info`` and of the command line kept in the output are masked. No run is
stored in the oracle-output cache: the key does not hold the folder's files.
"""

from __future__ import annotations

import re
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    compare,
    folder,
    logged_calls,
    times,
)
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-pretess"
PROGRAM = "mri_pretess"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = ("FS-52", "FS-53", "FS-167", "FS-504")


def mask(text: str) -> str:
    """The time stamp of ``--all-info`` hidden."""
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def tissue(rng: np.random.Generator, shape, density: float, smooth: bool = True) -> np.ndarray:
    """Voxels of a set full of edges and corners: noise, or noise smoothed and cut."""
    v = rng.random(shape)
    if smooth:
        for a in range(3):
            v = v + np.roll(v, 1, a)
    return v <= np.quantile(v, density)


def fill(where: Path) -> None:
    rng = np.random.default_rng(31)
    (where / "dir").mkdir()
    shape = (12, 13, 11)
    on = tissue(rng, shape, 0.4)
    wm = np.where(on, rng.choice([5, 110, 180, 250, 255], shape), rng.choice([0, 1, 3, 4], shape))
    norm = np.round(110 * on + rng.normal(size=shape) * 25 + 40).clip(0, 255)
    odd = norm + 0.25
    odd[rng.random(shape) < 0.1], odd[rng.random(shape) < 0.05] = np.nan, np.inf
    filled = np.where(tissue(rng, shape, 0.25), 255, np.where(tissue(rng, shape, 0.3), 127, 0))
    long = tissue(rng, (131, 6, 7), 0.45)
    edits = np.where(rng.random(shape) < 0.1, 255, np.where(rng.random(shape) < 0.1, 1, 110))
    alone = np.zeros(shape)
    alone[3:5, 4, 5] = 110
    byte = {"kind": mgh.UCHAR}
    files = {
        "wm.mgz": mgh.mgh(wm, **byte), "norm.mgz": mgh.mgh(norm, **byte), "filled.mgz": mgh.mgh(filled, **byte), "fnorm.mgz": mgh.mgh(norm + rng.random(shape)), "odd.mgz": mgh.mgh(odd),
        "inorm.mgz": mgh.mgh(norm * 1000, kind=mgh.INT), "flat.mgz": mgh.mgh(norm * 0 + 7, **byte), "neg.mgz": mgh.mgh(-norm), "long.mgz": mgh.mgh(long * 110, **byte), "longnorm.mgz": mgh.mgh(rng.random(long.shape)),
        "fwm.mgz": mgh.mgh(np.where(on, 110.4, 4.4)), "bigwm.mgz": mgh.mgh(np.where(on, 300, -0.25)), "iwm.mgz": mgh.mgh(filled, kind=mgh.INT), "nwm.mgz": mgh.mgh(np.where(on, 110, np.nan)),
        "frames.mgz": mgh.mgh(np.stack([filled, wm], -1), **byte), "normframes.mgz": mgh.mgh(np.stack([norm, 255 - norm], -1)), "edits.mgz": mgh.mgh(edits, **byte), "fedits.mgz": mgh.mgh(edits * 1.0),
        "small.mgz": mgh.mgh(edits[:5], **byte), "none.mgz": mgh.mgh(wm * 0, **byte), "all.mgz": mgh.mgh(wm * 0 + 110, **byte), "alone.mgz": mgh.mgh(alone, **byte), "falone.mgz": mgh.mgh(alone * 1.5),
        "slice.mgz": mgh.mgh(wm[:, :, :1], **byte), "slicenorm.mgz": mgh.mgh(norm[:, :, :1], **byte), "one.mgz": mgh.mgh(np.full((1, 1, 1), 110), **byte), "cut.mgz": mgh.mgh(wm)[:700], "text.mgz": b"hello\n",
        "tags.mgz": mgh.mgh(wm, tags=[mgh.tag(31, b"id.xfm\0"), mgh.tag(3, b"mri_x y\0")], **byte), "noise.mgz": mgh.mgh(tissue(rng, shape, 0.5, smooth=False) * 200, **byte),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)


#: (which NaN FreeSurfer names first depends on its threads, FS-841)
ONE = "OMP_NUM_THREADS=1"
W = "wm.mgz wm norm.mgz out.mgz"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options and missing names", [
        "", "--help", "-help", "--usage", "-usage", "-h", "-u", "-?", "-H 1", "-", "--", "-zzz", "--x", "-1", "wm.mgz", "wm.mgz wm", "wm.mgz wm norm.mgz", f"{W} more", f"{W} -nocorners", "--version", "-version", "--all-info",
        f"--version {W}", f"{W} --version", "wm.mgz wm norm.mgz --version", "--version --version", "--version wm.mgz", "-keep --version", "--version -keep", f"--all-info {W}", "-debug_voxel", "-debug_voxel 1 2", f"-debug_voxel 1 x 3 {W}",
        f"-DEBUG_Voxel 1 2 3 {W}", f"-NoCorners {W}", f"-nocorners -nocorners {W}", f"-nocornersx {W}", f"-test {W}", f"-testx {W}", f"-keep {W}", "-debug_voxel -keep -test -nocorners"]),
    "labels": ("labels as words and numbers", [f"{v}.mgz {n} norm.mgz out.mgz" for v in ("wm", "filled", "iwm") for n in ("wm", "WM", "Wm", "255", "127", "0", "abc", "''", "12abc", "' 110'", "+255", "5", "256", "-1", "-2", "1000", "383", "99999999999", "wmx")]),
    "volumes": ("every kind of segmentation and of intensities", [
        *(f"{ONE if s == 'nwm' else ''} {o} {s}.mgz {n} norm.mgz out.mgz" for s in ("wm", "filled", "fwm", "bigwm", "iwm", "nwm", "frames", "none", "all", "alone", "tags", "noise") for n in ("wm", "255") for o in ("", "-nocorners")),
        *(f"{ONE if i == 'odd' else ''} {s}.mgz {n} {i}.mgz out.mgz" for s, n in (("wm", "wm"), ("filled", "127"), ("noise", "200")) for i in ("fnorm", "odd", "inorm", "flat", "neg", "normframes", "small", "one")),
        *(f"FS_LEAVE_NANS=1 OMP_NUM_THREADS=1 {s}.mgz {n} odd.mgz out.mgz" for s, n in (("wm", "wm"), ("filled", "127"), ("noise", "200"))),
        "long.mgz wm longnorm.mgz out.mgz", "long.mgz 110 longnorm.mgz out.mgz", "-nocorners long.mgz 0 longnorm.mgz out.mgz", "slice.mgz wm slicenorm.mgz out.mgz", "one.mgz wm one.mgz out.mgz", "one.mgz 3 one.mgz out.mgz"]),
    "edits": ("the edits kept, the test edge", [
        *(f"-keep {s}.mgz {n} norm.mgz {o}.mgz" for s, n in (("wm", "wm"), ("filled", "255")) for o in ("edits", "fedits", "small", "missing", "text", "frames")), *(f"-test {s}.mgz {n} norm.mgz {o}" for s in ("wm", "none", "all", "alone", "falone", "long")
          for n in ("wm", "255") for o in ("out.mgz", "no/out.mgz")), "-test -keep alone.mgz wm norm.mgz edits.mgz", "-keep wm.mgz wm norm.mgz wm.mgz"]),
    "files": ("what cannot be read or written, and in place", [
        *(f"{v} wm norm.mgz out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "wm.nosuch", "''")), *(f"wm.mgz wm {v} out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "''")), "missing.mgz 300 missing.mgz out.mgz",
        "wm.mgz 300 missing.mgz out.mgz", *(f"wm.mgz wm norm.mgz {o}" for o in ("wm.mgz", "norm.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "out", "''"))]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (60, 1), "standard": (1500, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A segmentation and intensities in the folder, and a line with them."""
    shape = tuple(int(n) for n in rng.integers(1, [80 if rng.random() < 0.3 else 16, 14, 12]))
    on = tissue(rng, shape, float(rng.uniform(0.1, 0.9)), smooth=rng.random() < 0.7)
    label = int(rng.choice([1, 5, 127, 200, 255]))
    seg = np.where(on, label, rng.choice([0, 3, 250], p=[0.8, 0.15, 0.05], size=shape))
    kind = mgh.UCHAR if rng.random() < 0.8 else int(rng.choice([mgh.INT, mgh.FLOAT, mgh.SHORT]))
    mgh.write(where / "r.mgz", mgh.mgh(seg, kind=kind))
    norm = rng.integers(0, int(rng.choice([3, 20, 255])), shape)
    mgh.write(where / "rnorm.mgz", mgh.mgh(norm, kind=int(rng.choice([mgh.UCHAR, mgh.FLOAT]))))
    edits = rng.choice([0, 1, 110, 255], shape)
    mgh.write(where / "rout.mgz", mgh.mgh(edits, kind=mgh.UCHAR))
    options = rng.choice(["-nocorners", "-keep", "-test"], p=[0.5, 0.3, 0.2], size=rng.integers(0, 3))  # fmt: skip
    what = "wm" if rng.random() < 0.5 else str(label)
    return " ".join([*(str(o) for o in options), f"r.mgz {what} rnorm.mgz rout.mgz"])


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own calls on a head (both programs from the files it kept)."""
    for words in logged_calls(head, PROGRAM):
        with folder(lambda where: None) as at:
            line = " ".join([*words[:-1], "out.mgz"])
            problem, how = compare(PROGRAM, line, at, mask=mask, memory=MEMORY)
            name = " ".join(w.replace(f"{head}/mri/", "") for w in words)
            checks(name, not problem and how == "the same", detail=f"{problem or how}"[:900])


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
    heads = heads[:2] if tier == "smoke" else heads
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_pretess: the clean room",
        tool="larmorx freesurfer mri_pretess (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_pretess, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_pretess.md` and runs of FreeSurfer's program. "
        "Not the same, and left out: a segmentation of floats that keeps (`FS_LEAVE_NANS=1`) a NaN as its first voxel, before which FreeSurfer prints two lines of warning.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of label, segmentation and intensities, and the failures), seeded volumes with seeded options, "
            "and recon-all's three calls on 12 recordings: exit status, both streams (every pass's counts) and every file written.",
            *times(PROGRAM),
        ],
    )
