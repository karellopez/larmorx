# SPDX-License-Identifier: Apache-2.0
"""Parity of ``AntsDenoiseImageFs`` (the clean room of crate larmorx-fs-volumes, written from
``specs/AntsDenoiseImageFs.md`` around larmorx's own non-local means filter) with FreeSurfer
8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`),
never stored in the oracle-output cache. recon-all's call is compared with what recon-all kept of it.
"""

from __future__ import annotations

import tempfile
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_ants_n4 import (
    MEMORY,
    head,
    heads,
    mask,
    near,
    random_volume,
)
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, content, times_on_threads
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-ants-denoise"
PROGRAM = "AntsDenoiseImageFs"
MORE = {"mask": mask, "aborts": True, "near": near}


def fill(where: Path) -> None:
    rng = np.random.default_rng(23)
    (where / "dir").mkdir()
    shape = (14, 12, 11)
    v = head(rng, shape)
    odd = v.copy()
    odd[3, 4, 5], odd[6, 7, 5], odd[8, 8, 4] = np.nan, np.inf, -np.inf
    left = odd.copy()
    left[8, 8, 4] = 7
    files = {
        "left.mgz": mgh.mgh(left),
        "float.mgz": mgh.mgh(v), "bytes.mgz": mgh.mgh(head(rng, shape, mgh.UCHAR), kind=mgh.UCHAR), "short.mgz": mgh.mgh(v * 20 - 300, kind=mgh.SHORT),
        "int.mgz": mgh.mgh(v * 1000, kind=mgh.INT), "ushort.mgz": mgh.mgh(abs(v) * 300, kind=mgh.USHRT), "zeros.mgz": mgh.mgh(np.where(v < 30, 0, v)), "odd.mgz": mgh.mgh(odd),
        "frames.mgz": mgh.mgh(head(rng, (9, 8, 10, 3))), "bframes.mgz": mgh.mgh(abs(head(rng, (9, 8, 10, 2))) % 256, kind=mgh.UCHAR), "sizes.mgz": mgh.mgh(v, voxel=(0.8, 1.25, 3)),
        "thin.mgz": mgh.mgh(v[:, :, :2]), "slice.mgz": mgh.mgh(v[:, :, :1]), "row.mgz": mgh.mgh(v[:, :1, :1]), "one.mgz": mgh.mgh(np.full((1, 1, 1), 50.0)), "flat.mgz": mgh.mgh(np.full(shape, 7.0)),
        "black.mgz": mgh.mgh(np.zeros(shape)), "neg.mgz": mgh.mgh(v - 60), "smooth.mgz": mgh.mgh(1000 + v / 50), "norot.mgz": mgh.mgh(v, good=0), "nosize.mgz": mgh.mgh(v, voxel=(1, 0, 1)),
        "micro.mgz": mgh.mgh(v, voxel=(1e-3, 1e-3, 1e-3)), "huge.mgz": mgh.mgh(v * 1e30), "tiny.mgz": mgh.mgh(v * 1e-30), "tags.mgz": mgh.mgh(v, tags=[mgh.tag(31, b"id.xfm\0"), mgh.tag(3, b"mri_x y\0")]),
        "cut.mgz": mgh.mgh(v)[:900], "text.mgz": b"hello\n", "cplx.mgz": mgh.mgh(np.ones((3, 4, 5)), kind=mgh.COMPLEX),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)


#: (which NaN FreeSurfer names first depends on its threads, FS-841)
ONE = "OMP_NUM_THREADS=1"
VOLUMES = ["float", "bytes", "short", "int", "ushort", "zeros", "odd", "frames", "bframes", "sizes", "thin", "slice", "row", "one", "flat",
           "black", "neg", "smooth", "norot", "nosize", "micro", "huge", "tiny", "tags"]  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, missing and wrong words", [
        "", "--help", "-h", "--version", "--version -h", "--rician", "-i", "-i float.mgz", "-o out.mgz", "-i float.mgz -o", "-i -o out.mgz", "float.mgz out.mgz", "-i float.mgz x -o out.mgz", "-i float.mgz -o out.mgz --rician 1",
        "-i float.mgz -o out.mgz -r", "--foo", "-i float.mgz -i bytes.mgz -o o1.mgz -o out.mgz", "--rician --rician -i bytes.mgz --rician -o out.mgz", "--input bytes.mgz --output out.mgz"]),
    "volumes": ("every kind of volume with both noise models", [f"{ONE if v == 'odd' else ''} -i {v}.mgz -o out.mgz {r}" for v in VOLUMES for r in ("", "--rician")] + [
        "OMP_NUM_THREADS=1 FS_LEAVE_NANS=1 -i odd.mgz -o out.mgz", "OMP_NUM_THREADS=1 FS_LEAVE_NANS=1 -i left.mgz -o out.mgz --rician", "OMP_NUM_THREADS=3 -i float.mgz -o out.mgz"]),
    "files": ("what cannot be read or written, and in place", [
        *(f"-i {v} -o out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "float.nosuch", "''")), *(f"-i bytes.mgz -o {o}" for o in ("bytes.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "out"))]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (40, 1), "standard": (1200, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A volume ``r.mgz`` in the folder, and a line with it."""
    shape = [int(n) for n in rng.integers(1, 20, 3)]
    shape += [int(rng.integers(2, 4))] if rng.random() < 0.2 else []
    voxel = rng.choice([np.ones(3), rng.uniform(0.3, 4, 3)])
    mgh.write(where / "r.mgz", random_volume(rng, tuple(shape), voxel))
    out = rng.choice(["out.mgz", "r.mgz", "out.nii"])
    return f"-i r.mgz -o {out}{' --rician' if rng.random() < 0.5 else ''}"


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's call, against the volume it kept."""
    theirs = content((head / "mri" / "antsdn.brain.mgz").read_bytes())
    for mode, threads in (("reproduce", 1), ("reproduce", 4), ("fix", 4)):
        with tempfile.TemporaryDirectory() as folder:
            words = ["-i", str(head / "mri" / "brain.mgz"), "-o", "out.mgz"]
            env = {"OMP_NUM_THREADS": str(threads)}
            (code, _, err), said = larmorx(PROGRAM, words, Path(folder), env, mode)
            same = code == 0 and content((Path(folder) / "out.mgz").read_bytes()) == theirs
            checks(
                f"-i brain.mgz -o antsdn.brain.mgz, {threads} thread(s), {mode}: every byte, no notice",
                same and not said, detail=err[:300])  # fmt: skip


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {**MORE, "memory": MEMORY})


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
    chosen = heads()[:1] if tier == "smoke" else heads()
    what = "recon-all's call on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"head-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in chosen
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer AntsDenoiseImageFs: the clean room",
        tool="larmorx freesurfer AntsDenoiseImageFs (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's AntsDenoiseImageFs, run beside larmorx in a folder made for the case, and recon-all's own output",
        thresholds=[
            (
                "exit status, both streams (ITK's message at an abort too), the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "the same, or the spec's answer with the defect named, or the C library's last bits",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/AntsDenoiseImageFs.md` and runs of FreeSurfer's program, around larmorx's own filter (a port of ITKAdaptiveDenoising's). "
        "Not the same, and left out: `--rician` on a volume that keeps (`FS_LEAVE_NANS=1`) infinite voxels of both signs a few voxels apart.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of volume and the failures), seeded volumes, and recon-all's call on the six recorded heads: "
            "exit status, both streams and every file written.",
            *times_on_threads(PROGRAM),
        ],
    )
