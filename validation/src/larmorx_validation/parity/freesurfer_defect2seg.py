# SPDX-License-Identifier: Apache-2.0
"""Parity of ``defect2seg`` (the clean room of crate larmorx-fs-scripts, written from ``specs/defect2seg.md``) with FreeSurfer 8.2.0's script, which is
run, never opened."""

from __future__ import annotations

import contextlib
import re
import shutil
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_fscalc import hide as hide_volumes
from larmorx_validation.parity.freesurfer_inflate import sphere
from larmorx_validation.parity.freesurfer_label_cortex import head
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_register import values
from larmorx_validation.parity.freesurfer_scripts import Kept, run_lines, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-defect2seg-clean-room"
PROGRAM = "defect2seg"


def fill(where: Path) -> None:
    """Subjects: ``s1`` with uncorrected surfaces and three defects each; ``bare`` and ``half`` with a part missing; ``bad`` whose segmentation is cut short;
    the left hemisphere's files beside them."""
    rng = np.random.default_rng(3)
    s = where / "s1"
    head(s, rng, times=3)
    unit, faces = sphere(3)
    for side in ("lh", "rh"):
        (s / "surf" / f"{side}.white.preaparc").rename(s / "surf" / f"{side}.orig.nofix")
        number = np.zeros(len(unit))
        for k, at in enumerate(rng.normal(size=(3, 3)), 1):
            number[unit @ (at / np.linalg.norm(at)) > 0.95] = k
        (s / "surf" / f"{side}.defect_labels").write_bytes(values(number, len(faces)))
    for name in ("bare", "half", "bad"):
        shutil.copytree(s, where / name)
    (where / "bare/mri/orig.mgz").unlink()
    (where / "half/surf/rh.defect_labels").unlink()
    shutil.rmtree(where / "half/scripts")
    (where / "bad/mri/aseg.presurf.mgz").write_bytes((s / "mri/aseg.presurf.mgz").read_bytes()[:900])  # fmt: skip
    for name in ("surf/lh.orig.nofix", "surf/lh.defect_labels", "mri/orig.mgz"):
        shutil.copyfile(s / name, where / name.rsplit("/", 1)[1])
    (where / "file").write_text("x\n")
    (where / "d").mkdir()


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D FREESURFER_HOME=fs TZ=UTC FREESURFER_SEED=1234 {t}" for t in texts]


BARE = "FREESURFER_HOME=fs TZ=UTC FREESURFER_SEED=1234"
LEFT = "--lh lh.orig.nofix lh.defect_labels lh.points 100"
FILES = f"--o out.mgz --t orig.mgz {LEFT}"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the help, the version, unknown options, missing values, the checks and their order", [
        f"{BARE} --s s1", f"{BARE} --s s1 --sd @D/d",
        *lines("", "--help", "-help", "--version", "--version --help", "x-version", "--s a-help", "--bogus x", "-n", r"a\tb\cd e", "--o", "--t", "--lh", "--lh a b c", "--rh a b", "--s", "--subject", "--sd", "--log", "--tmp", "--s nobody", "--s bare", "--s half", "--s half --lh-only --t none --sd nowhere", "--subject bare --rh-only", "--t none.mgz",
               "--o out.mgz --t orig.mgz", f"--o out.mgz {LEFT}", f"--t orig.mgz {LEFT}", f"--o out.mgz --t none.mgz {LEFT}", "--o out.mgz --t orig.mgz --lh none lh.defect_labels p 1", "--o out.mgz --t orig.mgz --lh lh.orig.nofix none p 1", f"{FILES} --rh a b c d", f"{FILES} --cortex", "--lh-only", "--cortex")]),
    # (each stops at the first program that has no clean room yet, `mri_label2vol`)
    "runs": ("the subject's and the given files", [*lines(
        "--s s1", "--s s1 --cortex", "--s s1 --lh-only", "--s s1 --rh-only --cortex", "--s s1 --rh-only --lh-only --no-cortex", "--s s1 --log my.log", "--s s1 --nolog --cortex", "--s s1 --tmp t", FILES, f"{FILES} --rh s1/surf/rh.orig.nofix s1/surf/rh.defect_labels rh.points 200", f"{FILES} --log my.log --nocleanup", f"{FILES} --tmp t",
        "--o new/out.mgz --t orig.mgz --rh s1/surf/rh.orig.nofix s1/surf/rh.defect_labels rh.points 200"), f"{BARE} {FILES}", f"PBS_JOBID=7 SLURM_JOB_ID=8 {lines('--s s1')[0]}", f"FS_GII=.gii {lines('--s s1')[0]}"]),
    "failures": ("what ends the script before its second step", lines("--s bad --cortex", "--s bad --cortex --log my.log --nocleanup", "--s bad --cortex --rh-only --tmp t", f"{FILES} --log none/x.log", f"{FILES} --log d", "--o file/out.mgz --t orig.mgz " + LEFT, "--o file/x/out.mgz --t orig.mgz " + LEFT)),
}  # fmt: skip


def hide(text: str) -> str:
    return re.sub(r"(?m)^pid \d+$", "pid *", hide_volumes(text)).replace("\0", "")


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    more = ["--cortex", "--no-cortex", "--lh-only", "--rh-only", "--log my.log", "--nolog", "--tmp t", "--nocleanup", "--cleanup", "--o out.mgz", "--t orig.mgz", LEFT, one("--lh a b", "--bogus", "--sd d")]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 6), replace=False)
    words = [f"--s {one('s1', 'bad', 'bad', 'bare', 'half', 'nobody')}", *(more[k] for k in chosen)]
    return lines(" ".join(str(w) for w in rng.permutation(words)))[0]


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (12, 1), "standard": (150, 2)}, draw, {"mask": hide})  # fmt: skip


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, (), hide)


def cases(tier: str) -> list[Case]:
    return [] if available() else LINES.cases(tier)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    return []


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer defect2seg: the clean room",
        tool="larmorx freesurfer defect2seg (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's defect2seg, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files, the log", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/defect2seg.md` and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip
