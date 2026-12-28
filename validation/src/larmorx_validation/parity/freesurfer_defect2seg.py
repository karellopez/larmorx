# SPDX-License-Identifier: Apache-2.0
"""Parity of ``defect2seg`` (the clean room of crate larmorx-fs-scripts, written from ``specs/defect2seg.md``) with FreeSurfer 8.2.0's script, which is
run, never opened."""

from __future__ import annotations

import contextlib
import gzip
import os
import re
import shutil
import time
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_fscalc import hide as hide_volumes
from larmorx_validation.parity.freesurfer_inflate import sphere
from larmorx_validation.parity.freesurfer_label_cortex import head
from larmorx_validation.parity.freesurfer_lines import Lines, folder, undated
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_register import values
from larmorx_validation.parity.freesurfer_scripts import Kept, recorded_log, run_lines, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-defect2seg-clean-room"
PROGRAM = "defect2seg"


def uncorrected(s: Path, rng: np.random.Generator, times: int = 3, size: int = 48) -> None:
    """A subject's surfaces before their correction with some defects each, its segmentation and `orig`."""
    head(s, rng, times, size)
    unit, faces = sphere(times)
    for side in ("lh", "rh"):
        (s / "surf" / f"{side}.white.preaparc").rename(s / "surf" / f"{side}.orig.nofix")
        number = np.zeros(len(unit))
        for k, at in enumerate(rng.normal(size=(3, 3)), 1):
            number[unit @ (at / np.linalg.norm(at)) > 0.95] = k
        (s / "surf" / f"{side}.defect_labels").write_bytes(values(number, len(faces)))


def fill(where: Path) -> None:
    """Subjects: ``s1`` with uncorrected surfaces and three defects each; ``bare`` and ``half`` with a part missing; ``bad`` whose segmentation is cut short;
    the left hemisphere's files beside them."""
    s = where / "s1"
    uncorrected(s, np.random.default_rng(3))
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
    "runs": ("the subject's and the given files", [*lines(
        "--s s1", "--s s1 --cortex", "--s s1 --lh-only", "--s s1 --rh-only --cortex", "--s s1 --rh-only --lh-only --no-cortex", "--s s1 --log my.log", "--s s1 --nolog --cortex", "--s s1 --tmp t", FILES, f"{FILES} --rh s1/surf/rh.orig.nofix s1/surf/rh.defect_labels rh.points 200", f"{FILES} --log my.log --nocleanup", f"{FILES} --tmp t",
        "--o new/out.mgz --t orig.mgz --rh s1/surf/rh.orig.nofix s1/surf/rh.defect_labels rh.points 200"), f"{BARE} {FILES}", f"PBS_JOBID=7 SLURM_JOB_ID=8 {lines('--s s1')[0]}", f"FS_GII=.gii {lines('--s s1')[0]}"]),
    "failures": ("what ends the script before its second step", lines("--s bad --cortex", "--s bad --cortex --log my.log --nocleanup", "--s bad --cortex --rh-only --tmp t", f"{FILES} --log none/x.log", f"{FILES} --log d", "--o file/out.mgz --t orig.mgz " + LEFT, "--o file/x/out.mgz --t orig.mgz " + LEFT)),
}  # fmt: skip


def hide(text: str) -> str:
    text = re.sub(r"(?m)^(#VMPC# mris_defects_pointset )\d+$", r"\1*", hide_volumes(text))
    return re.sub(r"(?m)^pid \d+$", "pid *", text).replace("\0", "")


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


# ---------------------------------------------------------------- recon-all's steps on the recorded heads

#: What a head's log says of the machine and the process.
MACHINE = re.compile(r"(?m)^(Linux .*|pid .*)\n")


def run_head(head: Path, mode: str, threads: int, checks: CheckList) -> None:
    """recon-all's step again: both labels and both sets of points, every byte; the volume, every voxel (its table of colours is drawn from the clock); every
    line of the log."""
    log = head / "scripts/defect2seg.log"
    words, text = recorded_log(head, PROGRAM, log)
    home = freesurfer_env()["FREESURFER_HOME"]
    with folder(lambda where: None) as at:
        mine = at.where / head.name
        for d in ("surf", "mri", "label", "scripts"):
            (mine / d).mkdir(parents=True)
        for name in ("mri/orig.mgz", "mri/aseg.presurf.mgz", *(f"surf/{s}.{n}" for s in ("lh", "rh") for n in ("orig.nofix", "defect_labels"))):  # fmt: skip
            shutil.copyfile(head / name, mine / name)
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "TZ": "UTC", "OMP_NUM_THREADS": str(threads)}  # fmt: skip
        begun = time.perf_counter()
        (code, out, err), notices = larmorx(PROGRAM, words, mine / "scripts", env, mode)
        seconds = time.perf_counter() - begun
        checks(f"{' '.join(words)} ({mode}, {threads} threads)", code == 0, metric="s", value=round(seconds, 2), threshold="reported", detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
        if code:
            return
        for name in (f"{d}/{s}.{n}" for s in ("lh", "rh") for d, n in (("label", "nofix.cortex.label"), ("surf", "defects.pointset"))):  # fmt: skip
            made, was = (undated((d / name).read_bytes()) for d in (mine, head))
            checks(f"{name}: every byte", made == was, detail=first_line(made, was))
        made, was = (gzip.decompress((d / "mri/surface.defects.mgz").read_bytes()) for d in (mine, head))  # fmt: skip
        end = 284 + 4 * int(np.prod(np.frombuffer(was, ">i4", 4, 4)))
        checks("surface.defects.mgz: the header and every voxel", made[:end] == was[:end])
        said = (mine / "scripts/defect2seg.log").read_text(encoding="utf-8")
        theirs, ours = ([x for x in MACHINE.sub("", hide(t)).splitlines() if x] for t in (text, said.replace(str(at.where), str(head.parent))))  # fmt: skip
        first = next((f"{a!r} / {b!r}" for a, b in zip(ours, theirs, strict=False) if a != b), "")
        checks("the log's lines", ours == theirs, detail=first or f"{len(ours)} / {len(theirs)} lines; {', '.join(notices)[:200]}")  # fmt: skip


def first_line(a: bytes, b: bytes) -> str:
    return next((f"{x!r} / {y!r}"[:300] for x, y in zip(a.splitlines(), b.splitlines(), strict=False) if x != y), "")  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    heads = [h for h in recorded() if (h / "mri/surface.defects.mgz").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    heads.sort(key=lambda h: (h / "surf/lh.orig.nofix").stat().st_size)
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        mode, threads = (("reproduce", 1), ("fix", 4))[k % 2]
        what = "recon-all's step on a recorded head"
        out.append(Case(f"head-{h.parent.parent.name}", "recorded", what, ("head", (os.fspath(h), mode, threads))))  # fmt: skip
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(Path(what[0]), *what[1:], checks)
    else:
        run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on small made subjects, and recon-all's step on the "
        "recorded heads: the labels, the points, every voxel of the volume, every line of the log.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer defect2seg: the clean room",
        tool="larmorx freesurfer defect2seg (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's defect2seg, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files, the log", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
            ("recon-all's step, both modes", "every byte of the labels and points, every voxel, every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/defect2seg.md` and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip
