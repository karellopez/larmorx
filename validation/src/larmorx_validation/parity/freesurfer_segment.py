# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_segment`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_segment.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`):
heads as ``mri_normalize`` leaves them, white matter near 110 with thin strands, sheets and bright vessels,
of every type and several voxel sizes and slice directions, with segmentations and masks. The minutes of
``white matter segmentation took`` and the time stamps are masked. No run is stored in the oracle-output
cache: the key does not hold the folder's files.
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
    times_on_threads,
)
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-segment"
PROGRAM = "mri_segment"
#: The defects by which FreeSurfer answers from memory that is not the file's (or crashes on it).
MEMORY = ("FS-52", "FS-53", "FS-485", "FS-498", "FS-1216", "FS-1217", "FS-1218", "FS-1222", "FS-1223",
          "FS-1228", "FS-1231")  # fmt: skip


def mask(text: str) -> str:
    """The time taken and the time stamp of ``--all-info`` hidden, and the words of the C library's error
    number that an ``expf`` too small for a number leaves behind (FreeSurfer's next message shows them)."""
    text = text.replace("error: Numerical result out of range\n", "")
    text = re.sub(r"(segmentation took )\d+\.\d", r"\1*", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def head(rng: np.random.Generator, shape: tuple[int, ...]) -> tuple[np.ndarray, np.ndarray]:
    """A normalised brain and its labels: white matter with folds, strands of one to three voxels through
    the grey matter, ventricles, vessels brighter than white matter, noise."""
    at = [np.linspace(-1, 1, n) if n > 1 else np.zeros(1) for n in shape]
    x, y, z = np.meshgrid(*at, indexing="ij")
    folds = sum(
        rng.uniform(0.03, 0.12) * np.sin(rng.uniform(4, 16) * a + rng.uniform(0, 6))
        for a in (x, y, z)
    )
    r = np.sqrt(x * x + y * y + z * z) + folds
    white, grey = rng.uniform(0.4, 0.62), rng.uniform(0.68, 0.85)
    labels = np.where(r < white, 2, np.where(r < grey, 3, 0))
    n = lambda low, high: int(rng.integers(low, max(high, low + 1)))  # noqa: E731
    for _ in range(n(1, 7)):  # (strands and sheets)
        axis, wide = n(0, 3), n(1, 4)
        box = [slice(None)] * 3
        for a in range(3):
            if a != axis:
                start = n(0, shape[a])
                box[a] = slice(start, start + (wide if rng.random() < 0.7 else n(1, shape[a])))
        part = labels[tuple(box)]
        part[part == 3] = 2
    for _ in range(n(0, 3)):  # (ventricles)
        start = [n(s // 3, s // 2 + 1) for s in shape]
        box = tuple(slice(a, a + n(1, 9)) for a in start)
        labels[box] = np.where(labels[box] == 2, 4, labels[box])
    labels = np.where((x < 0) & (labels > 0), np.select([labels == 2, labels == 3], [41, 42], 43), labels)  # fmt: skip
    v = np.select(
        [np.isin(labels, (2, 41)), np.isin(labels, (3, 42)), labels > 0], [108, 72, 22], 0.0
    )
    v = v + rng.normal(size=shape) * np.where(labels > 0, rng.choice([2, 5, 8]), rng.choice([0, 3]))
    spots = rng.random(shape) < rng.choice([0, 0.004, 0.02])
    v = np.where(spots, rng.uniform(118, 180, shape), v)
    return np.clip(np.round(v), 0, 255), labels


BYTE, SHORT, WHOLE = {"kind": mgh.UCHAR}, {"kind": mgh.SHORT}, {"kind": mgh.INT}
SHAPE = (36, 40, 34)
AXIAL = ((-1.0, 0.0, 0.0), (0.0, -1.0, 0.0), (0.0, 0.0, 1.0))


def fill(where: Path) -> None:
    rng = np.random.default_rng(3)
    (where / "dir").mkdir()
    v, labels = head(rng, SHAPE)
    big, _ = head(np.random.default_rng(6), (70, 64, 60))
    small = v[::2, ::2, ::2]
    files = {
        "in.mgz": mgh.mgh(v, **BYTE), "f32.mgz": mgh.mgh(v * 1.01 - 0.3), "s16.mgz": mgh.mgh(v * 3, **SHORT), "i32.mgz": mgh.mgh(v, **WHOLE), "big.mgz": mgh.mgh(big, **BYTE), "axial.mgz": mgh.mgh(v, axes=AXIAL, **BYTE), "half.mgz": mgh.mgh(big, voxel=(0.7, 0.7, 0.7), **BYTE),
        "odd.mgz": mgh.mgh(v, voxel=(1.1, 0.9, 1.3), **BYTE), "zero.mgz": mgh.mgh(v * 0, **BYTE), "const.mgz": mgh.mgh(v * 0 + 110, **BYTE), "dark.mgz": mgh.mgh(v * 0.5, **BYTE), "frames.mgz": mgh.mgh(np.stack([v, 255 - v], -1), **BYTE), "flat.mgz": mgh.mgh(v[:, :, 16:17], **BYTE),
        "aseg.presurf.mgz": mgh.mgh(labels, **WHOLE), "other.mgz": mgh.mgh(np.where(labels == 3, 2, labels), **BYTE), "segsmall.mgz": mgh.mgh(labels[::2, ::2, ::2], **WHOLE), "mask.mgz": mgh.mgh(labels > 0, **BYTE), "maskf.mgz": mgh.mgh((labels > 0) * 0.7), "masksmall.mgz": mgh.mgh(small > 0, **BYTE),
        "edits.mgz": mgh.mgh(np.where(rng.random(SHAPE) < 0.05, rng.choice([1, 255, 254], SHAPE), v), **BYTE), "cut.mgz": mgh.mgh(v)[:900], "text.mgz": b"hello\n", "tags.mgz": mgh.mgh(v, tags=[mgh.tag(3, b"mri_x y\0")], **BYTE),
    }  # fmt: skip
    for name, content in files.items():
        mgh.write(where / name, content)


V = "in.mgz out.mgz"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options and missing names", [
        "", "in.mgz", "in.mgz out.mgz more", "--help", "-help", "--HELP", "-Usage", "-h", "-u", "-?", "-Hello", "-", "--", "--x", "-1", "-zzz", f"-foo {V}", "--version", "-version", "--VERSION", "--all-info", f"--version {V}", "-log -keep -auto -auto -noauto -auto", "-slope 3 -pslope 1.5 -nslope x",
        "-debug_voxel 1 2 3", "-ghi 1 -gray_hi 2 -glo 3 -gray_low 4 -wlo 5 -wm_low 6 -whi 7 -wm_hi 8.25", "-wm_low_factor .5", "-nseg 3 -thicken 0 -thicken 1 -thicken 2 -thickenonly", "-fillbg -fill_bg -fillbg -fillv -fill_ventricles", "-dat f", "-seg f 1 2 3 4", "-seg f a b c d", "-b 3 -blur 2", "-n 2 -nx 3 -t 5 -v -verbose -p 0.6",
        "-x 3 -x 4a", "-x q", "-w 9 -wsizemm 3 -polvlen 2 -polvwsize 3", "-no1d_remove -NO1D_REMOVE", "-washu_mprage -mprage -MGH_MPRAGE", "-Polvlen 3", "-WSIZEMM 3", "-Diag_no 3"]),
    "values": ("options without all their values", [
        *(f"-{o}" for o in ("slope", "pslope", "debug_voxel", "debug_voxel 1 2", "ghi", "glo", "wlo", "whi", "wm_low_factor", "nseg", "thicken", "dat", "seg", "seg f", "seg f 1 2 3", "polvwsize", "min-wm-mask", "polvlen", "wsizemm", "b", "n", "t", "p", "x", "w"))]),
    "volumes": ("every kind of volume", [
        *(f"{o} {v}.mgz out.mgz" for v in ("in", "f32", "s16", "i32", "big", "axial", "half", "odd", "zero", "const", "dark", "frames", "flat", "tags") for o in ("", "-wsizemm 13 -mprage", "-noauto"))]),
    "thresholds": ("the thresholds and the statistics", [
        *(f"{o} {V}" for o in ("-ghi 95", "-wlo 85", "-wlo 85 -ghi 95", "-glo 50", "-whi 115", "-whi 140 -mprage", "-washu_mprage", "-mprage -wlo 70", "-wlo 70 -mprage", "-mprage -ghi 120", "-wm_low_factor .3", "-wm_low_factor 1.5", "-wm_low_factor .3 -mprage", "-noauto -wm_low 80", "-noauto -washu_mprage",
          "-ghi nan", "-whi 1e12", "-wlo -50", "-wlo 200", "-ghi 10", "-glo 100", "-glo 110", "-dat other.dat", "-dat no/other.dat", "-dat dir", "-w 5", "-w 7", "-w 21", "-w 0", "-w -3", "-w 80", "-wsizemm 6.4", "-wsizemm 0", "-wsizemm -2", "-wsizemm 1e12", "-min-wm-mask mask.mgz", "-min-wm-mask maskf.mgz",
          "-min-wm-mask maskf.mgz -noauto", "-min-wm-mask masksmall.mgz", "-min-wm-mask missing.mgz"))]),
    "steps": ("each step of the segmentation", [
        *(f"{o} {v}" for v in (V, "big.mgz out.mgz") for o in ("-n 0", "-n 2", "-n 5", "-n -1", "-polvwsize 1", "-polvwsize 3", "-polvwsize 9", "-polvlen 1", "-polvlen 7.3", "-thicken 0", "-thicken 0 -no1d_remove", "-no1d_remove", "-thicken 2", "-thickenonly -no1d_remove", "-t 2", "-t 7", "-nseg 1", "-nseg 100",
          "-nseg 0", "-b 0.4", "-b 1", "-blur 2.5", "-fillbg", "-fillv", "-fillbg -fillv", "-debug_voxel 5 6 7 -n 0")), *(f"{o} {V}" for o in ("-polvwsize 4", "-polvwsize -3", "-polvwsize 0", "-polvwsize 17", "-polvwsize 15", "-polvlen 30", "-polvlen 24", "-polvlen 0")), "-fillbg axial.mgz out.mgz", "-fillv axial.mgz out.mgz"]),
    "segmentations": ("the labels of a segmentation", [
        *(f"-seg {s} {o} {V}" for s in ("aseg.presurf.mgz", "other.mgz") for o in ("3 3 2 2", "1 5 0 0", "2 2.5 1 3", "a b c d", "3 3 2 2 -wlo 80", "3 3 2 2 -ghi 90 -wm_low_factor .4", "3 3 2 2 -mprage -wsizemm 13", "3 3 2 2 -noauto")), f"-seg missing.mgz 3 3 2 2 {V}", "-seg aseg.presurf.mgz 3 3 2 2 big.mgz out.mgz",
        "-seg aseg.presurf.mgz 3 3 2 2 zero.mgz out.mgz"]),
    "files": ("what cannot be read or written, in place, and the edits kept", [
        *(f"-n 0 {v} out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "in.nosuch", "''")), *(f"-n 0 in.mgz {o}" for o in ("in.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "''")), *(f"-n 0 -keep in.mgz {o}" for o in ("edits.mgz", "missing.mgz", "text.mgz", "frames.mgz", "f32.mgz")),
        "-thicken 2 in.mgz no/out.mgz", "-thicken 2 s16.mgz out.mgz"]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (24, 1), "standard": (600, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A brain with its segmentation in the folder, and a line with them."""
    shape = tuple(int(n) for n in rng.integers(9, [100 if rng.random() < 0.3 else 50, 56, 50]))
    v, labels = head(rng, shape)
    kind = int(rng.choice([mgh.UCHAR, mgh.FLOAT, mgh.SHORT], p=[0.8, 0.12, 0.08]))
    v = v if kind != mgh.FLOAT else v + rng.normal(size=shape) * 0.4
    size = {"voxel": (1.0, 1.0, 1.0) if rng.random() < 0.8 else tuple(float(s) for s in np.round(rng.uniform(0.6, 1.6, 3), 2))}  # fmt: skip
    mgh.write(where / "r.mgz", mgh.mgh(v, kind=kind, **size))
    mgh.write(where / "aseg.presurf.mgz", mgh.mgh(labels, kind=mgh.INT, **size))
    options = {
        "-mprage": 0.5, "-wsizemm 13": 0.4, f"-wsizemm {rng.uniform(4, 16):.1f}": 0.2, "-noauto": 0.1, "-n 0": 0.1, "-n 2": 0.1, f"-wlo {rng.uniform(70, 100):.1f}": 0.1, f"-ghi {rng.uniform(80, 105):.1f}": 0.1, f"-whi {rng.uniform(112, 140):.1f}": 0.1,
        "-thicken 0": 0.08, "-no1d_remove": 0.1, f"-t {rng.integers(1, 8)}": 0.1, f"-nseg {rng.integers(1, 30)}": 0.1, "-fillbg": 0.1, "-fillv": 0.05, "-seg aseg.presurf.mgz 3 3 2 2": 0.12, f"-polvwsize {rng.choice([1, 3, 7])}": 0.1, f"-polvlen {rng.uniform(1, 8):.1f}": 0.1, "-wm_low_factor .4": 0.05,
    }  # fmt: skip
    env = f"OMP_NUM_THREADS={rng.choice([1, 1, 2, 4])}"
    return " ".join([env, *(o for o, q in options.items() if rng.random() < q), "r.mgz rout.mgz"])


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own call on a head (both programs from the files it kept)."""
    for words in logged_calls(head, PROGRAM):
        with folder(lambda where: None) as at:
            line = " ".join([*words[:-1], "out.mgz"])
            problem, how = compare(PROGRAM, line, at, mask=mask, memory=MEMORY)
            name = " ".join(w.replace(f"{head}/mri/", "") for w in words)
            checks(name, not problem, detail=f"{problem or how}"[:900])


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
    what = "recon-all's call on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_segment: the clean room",
        tool="larmorx freesurfer mri_segment (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_segment, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_segment.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of volume, threshold, segmentation and mask, and the failures), seeded brains with seeded options, "
            "and recon-all's call on 12 recordings: exit status, both streams and every file written.",
            *times_on_threads("mri_segment", "white-time.json"),
        ],
    )
