# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_brainvol_stats`` (the clean room of crate larmorx-fs-measures, written from ``specs/mri_brainvol_stats.md``)
with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with small subjects made for it: closed surfaces of two hemispheres, a segmentation of every kind of label, a brain mask, a
transform; subjects that lack a file each. recon-all's own call is run again on the recorded heads by the replay tool.
"""

from __future__ import annotations

import shlex
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_mri_info import mgh
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-brainvol-stats"
PROGRAM = "mri_brainvol_stats"

#: Every label the statistics know by a name, and some they do not.
LABELS = [0, 0, 2, 2, 3, 3, 4, 5, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17, 18, 24, 26, 27, 28, 30, 31, 41, 42, 43, 44, 46, 47, 49, 50, 51, 52, 53, 54, 58, 59, 60, 62, 63, 72, 77, 77, 78, 79, 80, 85, 90, 101, 251, 252, 253, 254, 255, 1003, 2030, 9999]  # fmt: skip
FILES = ("mri/aseg.mgz", "mri/brainmask.mgz", "mri/transforms/talairach.xfm", "surf/lh.white", "surf/rh.white", "surf/lh.pial", "surf/rh.pial")  # fmt: skip
XFM = "MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n{};\n"


def head(where: Path, rng: np.random.Generator, *, steps: int = 3, voxel: tuple = (1.0, 1.0, 1.0), kind: int = mgh.INT, axes: tuple = mgh.CORONAL) -> None:  # fmt: skip
    """A subject ``where``."""
    for d in ("mri/transforms", "surf", "stats"):
        (where / d).mkdir(parents=True, exist_ok=True)
    u, f = sphere(steps)
    for hemi, side in (("lh", -9.0), ("rh", 9.0)):
        r = 7 + rng.normal(size=len(u)) * 0.3
        for name, more in (("white", 0.0), ("pial", 1.7)):
            at = u * (r[:, None] + more) + [side, 1, -2]
            (where / f"surf/{hemi}.{name}").write_bytes(surface(at, f, 1.0))
    dims = (30, 22, 24)
    seg = rng.choice(LABELS, size=dims)
    if kind == mgh.UCHAR:
        seg = seg % 256
    data = seg.astype({mgh.INT: np.int32, mgh.UCHAR: np.uint8, mgh.FLOAT: np.float32}[kind])
    if kind == mgh.FLOAT:
        data = data + np.float32(0.6)
    mgh.write(where / "mri/aseg.mgz", mgh.mgh(data, kind=kind, voxel=voxel, axes=axes, centre=(1.5, -2, 3)))  # fmt: skip
    mask = np.where(rng.random(dims) < 0.7, rng.integers(0, 120, dims), 0).astype(np.uint8)
    mgh.write(where / "mri/brainmask.mgz", mgh.mgh(mask, kind=mgh.UCHAR, voxel=voxel, axes=axes))
    affine = np.eye(4)[:3] + np.c_[rng.normal(size=(3, 3)) * 0.08, rng.normal(size=3) * 5]
    rows = "\n".join(" ".join(f"{v:.6f}" for v in r) for r in affine)
    (where / "mri/transforms/talairach.xfm").write_text(XFM.format(rows))


def fill(where: Path) -> None:
    rng = np.random.default_rng(3)
    head(where / "a", rng)
    head(where / "b", rng, steps=4, voxel=(1.1, 0.9, 1.3), kind=mgh.UCHAR)
    turned = ((0.0, 1.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0))
    head(where / "c", rng, kind=mgh.FLOAT, axes=turned)
    for k, name in enumerate(FILES):
        shutil.copytree(where / "a", where / f"no{k}")
        (where / f"no{k}" / name).unlink()
    shutil.copytree(where / "a", where / "nostats")
    (where / "nostats/stats").rmdir()
    shutil.copytree(where / "a", where / "small")
    shutil.copyfile(where / "b/mri/aseg.mgz", where / "small/mri/aseg.mgz")
    data = np.ones((20, 20, 20), np.uint8)
    mgh.write(where / "small/mri/brainmask.mgz", mgh.mgh(data, kind=mgh.UCHAR))
    (where / "sd").mkdir()
    shutil.copytree(where / "a", where / "sd/x")


LINES: dict[str, tuple[str, list[str]]] = {
    "calls": ("whole subjects", ["--subject a", "-s b", "--subject c", "--sd sd --subject x", "--subject x --sd sd", "-s a -s b", "--subject small", "--subject ./a"]),
    "messages": ("the command line, and subjects that lack a file", [
        "", "--help", "-h", "--version", "--all-info", "--zz", "a", "--subject", "--sd", "--sd sd", "--subject a b", "--subject nosuch", *(f"--subject no{k}" for k in range(len(FILES))), "--subject nostats", "--version --subject a", "--subject a --help", "--subject --help", "--sd -h --subject a", "--subject a --version",
    ]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (6, 1), "standard": (80, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A subject of its own."""
    kind = int(rng.choice([mgh.INT, mgh.UCHAR, mgh.FLOAT]))
    voxel = tuple(float(v) for v in np.round(rng.uniform(0.5, 2, 3), 3))
    head(where / "r", rng, steps=int(rng.integers(2, 5)), voxel=voxel, kind=kind)
    return "--subject r"


def _here(line: str, folder: str = "SUBJECTS_DIR=. ") -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    return f"{folder}FREESURFER_HOME={home} {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
CALLED["messages"][1].extend([_here("--subject a", ""), _here("--subject x --sd sd", ""), "SUBJECTS_DIR=. FREESURFER_HOME=nosuch --subject a"])  # fmt: skip
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"memory": ("FS-1639",), "aborts": True})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        freesurfer_recorded_calls.run(PROGRAM, case, checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return LINES_OF.cases(tier) + freesurfer_recorded_calls.cases(tier)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_brainvol_stats: the clean room",
        tool="larmorx freesurfer mri_brainvol_stats (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mri_brainvol_stats, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the file written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
            ("recon-all's calls", "every file it left, in both modes"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_brainvol_stats.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines and seeded subjects: exit status, both streams and the file of statistics.",
        ],
    )  # fmt: skip
