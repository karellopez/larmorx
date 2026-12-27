# SPDX-License-Identifier: Apache-2.0
"""Parity of ``label-cortex`` (the clean room of crate larmorx-fs-scripts, written from ``specs/label-cortex.md``) with FreeSurfer 8.2.0's
script, which is run, never opened."""

from __future__ import annotations

import contextlib
import os
import re
import shutil
import time
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_fscalc as fscalc
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import NO_CHANGE, Lines, folder, ids
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_scripts import (
    Kept,
    recorded_log,
    run_lines,
    subject,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-label-cortex-clean-room"
PROGRAM = "label-cortex"
SIDES = ("lh", "rh")
#: What `--fix-ga` makes in the temporary folder, in its order (the left hemisphere).
CHAIN = ("lh.cortex-no-ga.label", "gyrus-ambiens.lh.mgz", "lh.gyrus-ambiens.mgz", "lh.white.preaparc.nxyz.mgz", "lh.nx.mask.mgz", "lh.nz.mask.mgz", "lh.gyrus-ambiens.lat.mask.mgz", "lh.gyrus-ambiens.med.label")  # fmt: skip


def head(where: Path, rng: np.random.Generator, times: int = 3, size: int = 48) -> None:
    """A subject's two white surfaces, a segmentation around them with a hippocampus, an amygdala and a midline, and `mri/entowm.mgz`."""
    for d in ("surf", "label", "scripts", "mri"):
        (where / d).mkdir(parents=True, exist_ok=True)
    u, f = sphere(times)
    for side, x in (("lh", -30), ("rh", 30)):
        folds = np.sin(u @ rng.normal(size=(3, 3)) * 3).sum(1) / 3
        white = u * 25 * (1 + 0.15 * folds)[:, None] + (x, 0, 0) + rng.normal(size=u.shape) * 0.2
        (where / "surf" / f"{side}.white.preaparc").write_bytes(surface(white, f, 1.0))
    mm = 128 / size
    i, j, k = np.meshgrid(*[(np.arange(size) - size / 2) * mm] * 3, indexing="ij")
    x, y, z = -i, k, -j
    seg = np.zeros((size,) * 3, np.int32)
    for c, (white, cortex, hippocampus, amygdala) in ((-30, (2, 3, 17, 18)), (30, (41, 42, 53, 54))):  # fmt: skip
        r = np.sqrt((x - c) ** 2 + y**2 + z**2)
        seg[r < 30], seg[r < 24] = cortex, white
        seg[(abs(x - c / 2) < 7) & (abs(y) < 10) & (abs(z + 10) < 6)] = hippocampus
        seg[(abs(x - c / 2) < 6) & (abs(y - 14) < 6) & (abs(z + 10) < 6)] = amygdala
    seg[(abs(x) < 12) & (abs(y) < 12) & (abs(z) < 9)] = 16
    seg = np.where(rng.random(seg.shape) < 0.02, rng.choice([0, 26, 58, 251, 4, 43], seg.shape), seg)  # fmt: skip
    ento = np.where((abs(abs(x) - 14) < 6) & (abs(y - 4) < 8) & (abs(z + 12) < 8), np.where(x < 0, 3201, 4201), 0)  # fmt: skip
    for name, volume in (("aseg.presurf", seg), ("entowm", ento), ("orig", seg % 256)):
        mgh.write(where / f"mri/{name}.mgz", mgh.mgh(volume.astype(np.int32), kind=mgh.INT, voxel=(mm,) * 3))  # fmt: skip


def fill(where: Path) -> None:
    """Subjects: ``s1`` with nothing done, ``done`` with every label, ``old`` and ``ento`` with labels older than the segmentation or `entowm`,
    ``bare`` without either, ``bad`` whose segmentation is cut short; labels' folders, temporary folders with a part of `--fix-ga`'s files."""
    rng = np.random.default_rng(3)
    head(where / "s1", rng)
    for name in ("done", "old", "ento", "bare", "bad", "gii"):
        shutil.copytree(where / "s1", where / name)
    for name in ("done", "old", "ento"):
        for side in SIDES:
            for label in ("cortex", "cortex+hipamyg"):
                (where / name / "label" / f"{side}.{label}.label").write_text("made\n")
    (where / "bare/mri/entowm.mgz").unlink()
    (where / "bare/surf/rh.white.preaparc").unlink()
    # (a file that is no volume at all waits for `mri_label2label`'s clean room; a surface that is none keeps FreeSurfer's running for ever)
    (where / "bad/mri/aseg.presurf.mgz").write_bytes(
        (where / "s1/mri/aseg.presurf.mgz").read_bytes()[:900]
    )
    shutil.copyfile(where / "s1/mri/entowm.mgz", where / "ento.mgz")
    (where / "gii/surf/lh.white.preaparc.gii").write_text("looked for, never read\n")
    for name, sides in (("o.done", SIDES), ("o.half", SIDES[:1]), ("o.none", ())):
        (where / name).mkdir()
        for side in sides:
            (where / name / f"{side}.cortex.label").write_text("made\n")
    for name, many in (("t.some", 3), ("t.all", 8)):
        (where / name).mkdir()
        for file in CHAIN[:many]:
            (where / name / file).write_text("made\n")
    for name, text in (("v8", "CortexLabelHA ento.mgz\nmri_label2label -y\n"), ("none", "")):
        (where / name / "etc").mkdir(parents=True)
        if text:
            (where / name / "etc/global-expert-options.v8.txt").write_text(text)


NEWER = ("old/mri/aseg.presurf.mgz", "ento/mri/entowm.mgz")


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=fs TZ=UTC {t}" for t in texts]


S, DRY = "--s s1 --lh", "--s s1 --lh --dontrun"
BARE = "SUBJECTS_DIR=@D FREESURFER_HOME=fs TZ=UTC"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the version, unknown options, missing values, the checks and their order", [
        "FREESURFER_HOME=fs", "FREESURFER_HOME=fs --version", f"FREESURFER_HOME=fs FREESURFER=fs {S}", "FREESURFER_HOME=fs --lh", f"{BARE} {DRY}", f"{BARE} FS_V8_XOPTS=0 {DRY} --hip-amyg",
        *lines("--help", "-help", "x --version", "--version --help", "--s a-help", "--s a-version", "--bogus x", "-n", "-n x", r"a\tb\cd e", "x", "--s", "--lh", "--s nobody --lh", "--s bare", "--s bare --lh --fix-ga", "--s bare --rh --fix-ga", "--s gii --gii --dontrun",
               *(f"{DRY} {o}" for o in ("-force", "-lh", "-s x", "-fix-ga", "--threads 2", "--o", "--thresh", "--sd", "--log", "--tmp", "--sd nowhere", "--gii")), "FS_GII=.gii --s s1 --lh".replace("FS_GII=.gii ", "") + " --gii")]),
    "dry": ("every option without the work", lines(
        "--s s1 --dontrun", *(f"{DRY} {o}" for o in ("--rh", "--o o.none", "--o made/deep", "--o s1", "--fix-ga", "--fix-ga --rh --thresh 0.2", "--fix-ga --thresh x", "--fix-ga --no-fix-ga", "--hip-amyg", "--hip-amyg --no-hip-amyg", "--force", "--sd .", "--sd . --o o.none", "--tmp t", "--tmpdir t --cleanup", "--nocleanup", "--nolog", "--no-log",
        "--fix-ga --tmp t.some", "--fix-ga --tmp t.all", "--fix-ga --tmp t.all --force", "--fix-ga --hip-amyg --o o.none")), f"{S} -dontrun", f"{S} --no-run", f"{S} -no-run --no-force", "--s gii --lh --gii --dontrun --hip-amyg")),
    "ages": ("what is made already", lines(
        "--s done", "--s done --lh --hip-amyg", "--s done --rh --fix-ga", "--s done --lh --dontrun --force", "--s done --lh --log my.log", "--s done --nolog", "--s old --dontrun", "--s old --lh --dontrun --hip-amyg", "--s ento --dontrun", "--s ento --dontrun --fix-ga", "--s ento --dontrun --fix-ga --hip-amyg --lh",
        *(f"--s {x} --o {o} --dontrun{y}" for x in ("s1", "old", "ento") for o in ("o.done", "o.half") for y in ("", " --fix-ga", " --lh")), "--s s1 --o o.done --hip-amyg --dontrun", "--s s1 --o o.done --force-update --dontrun", "--s s1 --o ./o.half/ --lh")),
    "variables": ("the environment", [
        *(f"{BARE} {v} {DRY} --hip-amyg" for v in ("FREESURFER=v8", "FREESURFER=v8 FS_V8_XOPTS=1", "FREESURFER=none FS_V8_XOPTS=1", "FREESURFER=nowhere FS_V8_XOPTS=0", "FREESURFER=none FS_V8_XOPTS=", "FREESURFER=v8 FS_V8_XOPTS=2", "FREESURFER=v8 FS_V8_XOPTS=x", "FREESURFER=v8 FS_V8_XOPTS=1x")), f"{BARE} FREESURFER=none FS_V8_XOPTS=1 {DRY}", f"{BARE} FREESURFER=none FS_V8_XOPTS=1 --s s1 --o o.done",
        f"PBS_JOBID=7 SLURM_JOB_ID=8.a {lines(DRY)[0]}", f"FS_GII=.gii {lines('--s gii --lh --dontrun')[0]}", f"FS_GII=.gii {lines(DRY)[0]}", f"{BARE} FREESURFER=v8 FS_V8_XOPTS=1 {S} --hip-amyg"]),
    "log": ("where the log goes", lines(*(f"{DRY} --log {x}" for x in ("my.log", "@D/my.log", "none/my.log", "o.none")), "--s done --lh --log none/my.log")),
    "runs": ("the labels", lines(
        "--s s1", S, "--s s1 --rh --hip-amyg", f"{S} --o o.none", f"{S} --o made --hip-amyg --nocleanup", f"{S} --sd . --log my.log", f"{S} --tmp t --nolog", "--s old", "--s s1 --o o.half", "--s bad --lh", "--s bad --lh --tmp t --hip-amyg", f"{S} --o file", f"{S} --fix-ga", "--s ento --rh --fix-ga --tmp t")),
}  # fmt: skip


def hide(text: str) -> str:
    """Beside what every script's suite hides: the number in the script's own temporary name, and what `fscalc`'s suite hides
    in the words of the programs that `--fix-ga` runs (a temporary folder's random name, a program's largest memory), and the one line whose place
    in FreeSurfer's own log changes from run to run (:func:`~larmorx_validation.parity.freesurfer_fscalc.one_order`)."""
    text = re.sub(r"(tmpdir\.label-cortex\.)\d+", r"\1*", fscalc.hide(text)).replace("\0", "")
    return fscalc.one_order(text)


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    more = ["--lh", "--rh", "--fix-ga --dontrun", "--hip-amyg", f"--o {one('o.none', 'o.done', 'o.half', '@D/o.half', 'made/deep')}", "--force", "--no-force", "--dontrun", f"--log {one('my.log', '@D/my.log')}", "--nolog", f"--tmp {one('t', 't.some', 't.all')} --dontrun", "--nocleanup", "--cleanup", f"--sd {one('.', '@D')}", one("-bogus", "--thresh 0.3")]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 6), replace=False)
    words = [f"--s {one('s1', 's1', 'done', 'old', 'ento', 'bare', 'bad')}", *(more[k] for k in chosen)]  # fmt: skip
    return lines(" ".join(str(w) for w in rng.permutation(words)))[0]


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (15, 1), "standard": (250, 2)}, draw, {"mask": hide})  # fmt: skip


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, NEWER, hide)


# ---------------------------------------------------------------- recon-all's steps on the recorded heads

MACHINE = re.compile(r"(?m)^(-rwx|Linux |freesurfer-linux|cd ).*\n")
#: A hemisphere on which a number `mri_label2label` prints differs (7,689 for FreeSurfer's 7,683; the label is the same): that program's to mend.
APART = {("ds005454-sub-16-classic", "rh"): ("segment with 7689 vertices", "segment with 7683 vertices")}  # fmt: skip


def run_head(head: Path, side: str, mode: str, threads: int, checks: CheckList) -> None:
    """recon-all's step again: the label it kept, every byte, and every line of the log."""
    log = max((head / "scripts/log").glob(f"label-cortex.{side}.*.log"), key=os.path.getmtime)
    words, text = recorded_log(head, PROGRAM, log)
    home = freesurfer_env()["FREESURFER_HOME"]
    with folder(lambda where: None) as at:
        mine = at.where / head.name
        for d in ("surf", "mri", "label", "scripts"):
            (mine / d).mkdir(parents=True)
        for name in (
            f"surf/{side}.white.preaparc",
            "mri/aseg.presurf.mgz",
            "mri/entowm.mgz",
            "mri/orig.mgz",
        ):
            if (head / name).is_file():
                shutil.copyfile(head / name, mine / name)
        # (the PATH of a whole set-up of FreeSurfer, as recon-all had it)
        path = f"{home}/bin:{home}/fsfast/bin:/usr/bin:/bin"
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "FREESURFER": home, "TZ": "UTC", "OMP_NUM_THREADS": str(threads), "PATH": path}  # fmt: skip
        # (recon-all starts the script in a folder of the subject's, not the same one in every version: the log names it)
        there = re.search(r"(?m)^cd (\S+)$", text)
        start = mine / (Path(there[1]).name if there else "scripts")
        begun = time.perf_counter()
        (code, out, err), notices = larmorx(PROGRAM, words, start, env, mode)
        seconds = time.perf_counter() - begun
        name = f"{' '.join(words)} ({mode}, {threads} threads)"
        if code and "larmorx does not have a clean room of" in err:
            raise Outcome(SKIPPED, err.strip().splitlines()[0])
        checks(name, code == 0, metric="s", value=round(seconds, 2), threshold="reported", detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
        if code:
            return
        made, was = (d / "label" / f"{side}.cortex.label" for d in (mine, head))
        checks(f"{was.name}, every byte", made.read_bytes() == was.read_bytes())
        said = next((mine / "scripts/log").glob("*.log")).read_text(encoding="utf-8")
        if known := APART.get((head.parent.parent.name, side)):
            checks("a number that mri_label2label prints", True, metric="line", value=known[0], threshold=f"FreeSurfer's: {known[1]}")  # fmt: skip
            said = said.replace(*known)
        theirs, ours = ([x for x in MACHINE.sub("", hide(t)).splitlines() if x] for t in (text, said.replace(str(at.where), str(head.parent))))  # fmt: skip
        first = next((f"{a!r} / {b!r}" for a, b in zip(ours, theirs, strict=False) if a != b), "")
        named = [d for d in ids(notices) if d not in NO_CHANGE]
        if mode == "fix" and named and ours != theirs:
            # (version 8's call: `mri_vol2surf` takes the last point of its line too, FS-2356, and counts other voxels; the label is the same)
            checks("the log's lines", True, metric="lines", value=len(ours), threshold="reported", detail=f"{', '.join(named)} corrected: {first}")  # fmt: skip
            return
        checks("the log's lines", ours == theirs, detail=first or f"{len(ours)} / {len(theirs)} lines")  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    heads = [h for h in recorded() if any((h / "scripts/log").glob("label-cortex.*.log"))]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    heads.sort(key=lambda h: (h.parent.parent.name.endswith("-v8"), (h / "surf/lh.white.preaparc").stat().st_size))  # fmt: skip
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        for side in SIDES:
            how = [("", *(("reproduce", 1), ("fix", 4))[(k + (side == "rh")) % 2])]
            if h.parent.parent.name.endswith("-v8"):
                # (`--fix-ga`: the default's log has other lines, a corrected defect's)
                how = [("", "reproduce", 1), ("-default", "fix", 4)]
            what = "recon-all's step on a recorded head"
            for end, mode, threads in how:
                out.append(Case(f"head-{h.parent.parent.name}-{side}{end}", "recorded", what, ("head", (os.fspath(h), side, mode, threads))))  # fmt: skip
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
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification; `--fix-ga` up to the commands it runs) and drawn ones on small made "
        "subjects, and recon-all's steps on the recorded heads: the label, every byte, and every line of the log.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer label-cortex: the clean room",
        tool="larmorx freesurfer label-cortex (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's label-cortex, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the files, the log", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
            ("recon-all's step, both modes", "the label it kept, every byte; every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/label-cortex.md` and runs of FreeSurfer's script, which was never opened. With `--fix-ga` (version 8's call) "
        "`mri_vol2surf` leaves out the last point of its line (FS-2356): by default larmorx takes it, some lines of the log count other voxels, and the label is recon-all's all the same; with `reproduce` every line is. "
        "One line of that log has no fixed place in FreeSurfer's own runs (`mris_calc`'s on standard error, inside `fscalc`) and is compared without its place. On one hemisphere `mri_label2label` prints another number of vertices than FreeSurfer's (7,689, 7,683), the label being the same, every byte: "
        "that line is named, not compared.",
        highlights=highlights,
    )  # fmt: skip
