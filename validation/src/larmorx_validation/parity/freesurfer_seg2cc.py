# SPDX-License-Identifier: Apache-2.0
"""Parity of ``seg2cc`` (the clean room of crate larmorx-fs-scripts, written from ``specs/seg2cc.md``) with FreeSurfer 8.2.0's script, which is run,
never opened."""

from __future__ import annotations

import contextlib
import os
import re
import shutil
import time
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_cc import head
from larmorx_validation.parity.freesurfer_cc import mask as cc_mask
from larmorx_validation.parity.freesurfer_file_names import (
    available,
    freesurfer_env,
    larmorx,
    official,
)
from larmorx_validation.parity.freesurfer_lines import Lines, folder, undated
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_scripts import (
    Kept,
    mask,
    recorded_log,
    run_lines,
    subject,
    without_freesurfer,
    without_home,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-seg2cc-clean-room"
PROGRAM = "seg2cc"
GIVEN, MADE = "aseg.auto_noCCseg.mgz", "aseg.auto.mgz"
#: The edge of the cube around the seeded head, whose callosum is found.
CUBE = 168


def one(where: Path, seg: np.ndarray, norm: np.ndarray) -> None:
    (where / "mri").mkdir(parents=True)
    mgh.write(where / "mri" / GIVEN, mgh.mgh(seg, kind=mgh.INT))
    mgh.write(where / "mri/norm.mgz", mgh.mgh(norm, kind=mgh.UCHAR))


def fill(where: Path) -> None:
    """Subjects: ``s1`` and ``b`` of 32 cubed voxels (``mri_cc`` finds no head in them, but copies them for one hemisphere), ``flat`` that is not
    conformed (``conf`` with the conformed volumes made already, their callosum in five parts), ``done`` and ``old`` with a result newer or older than what it is made from, ``bare`` and ``bad`` with a part missing or cut short;
    ``whole``, a head whose callosum is found, and ``wide``, the same not conformed; expert files, a colour table."""
    rng = np.random.default_rng(5)
    small = (32,) * 3
    seg, norm = rng.choice([2, 41, 251], small), rng.integers(50, 120, small)
    one(where / "s1", seg, norm)
    one(where / "flat", seg[:, :, :30], norm[:, :, :30])
    for name in ("done", "old", "bare", "bad", "norm"):
        shutil.copytree(where / "s1", where / name)
    shutil.copytree(where / "flat", where / "conf")
    parts = rng.choice([0, 2, 41, 251, 252, 253, 254, 255], small)
    for name, v, kind in (("norm", norm, mgh.UCHAR), (GIVEN[:-4], seg, mgh.INT), (MADE[:-4], parts, mgh.INT)):  # fmt: skip
        mgh.write(where / f"conf/mri/{name}.conf.mgz", mgh.mgh(v, kind=kind))
    for name in ("done", "old", "norm"):
        shutil.copyfile(where / name / "mri" / GIVEN, where / name / "mri" / MADE)
    (where / "bare/mri/norm.mgz").unlink()
    (where / "bad/mri" / GIVEN).write_bytes((where / "bad/mri" / GIVEN).read_bytes()[:900])
    made = head(rng)
    volumes = [np.pad(made[k], [(0, CUBE - n) for n in made[k].shape]) for k in ("labels", "norm")]
    one(where / "whole", *volumes)
    one(where / "wide", *(v[:, :, :-4] for v in volumes))
    (where / "my.ctab").write_text("0 Unknown 0 0 0 0\n2 Left 245 245 245 0\n251 Back 0 0 64 0\n")
    for name, text in (("x1", "a 1\nb 2\n"), ("x2", "a 1\na 2\n"), ("x3", "\n\nb # 1\n")):
        (where / name).write_text(text)
    for name in ("d", "t"):
        (where / name).mkdir()


NEWER = (f"old/mri/{GIVEN}", "norm/mri/norm.mgz")


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D FREESURFER_HOME=@D/fs TZ=UTC {t}" for t in texts]


#: One hemisphere: the segmentation is copied, in no time.
S = "--s s1 -lh"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the help, the version, unknown options, missing values, the checks and their order", [
        *(f"FREESURFER_HOME=fs TZ=UTC {x}" for x in ("--s s1", "--cc x", "")),
        *lines("--help", "-help", "--version", "--version --help", "x-version", "--s a-help", "--bogus x", "-n", r"a\tb\cd e", "--lh", "--normvol norm", "--force", "--s", "--cc", "--nocc", "--n", "--ctab", "--threads", "--expert", "--log", "--tmp", "--cc new", "--s nobody", "--s bare", "--s s1 --nocc none", "--s s1 --n none", f"{S} --debug")]),
    "options": ("every option, on a segmentation that is copied", lines(
        S, "--s s1", "--s s1/ -rh", "--s s1 -lh -rh", *(f"--s s1 {x}" for x in ("-lh-only", "--lh-only", "-rh-only", "--rh-only")), f"{S} --cc new", f"{S} --cc sub/new", f"{S} --nocc norm --cc n2", f"{S} --n {GIVEN[:-4]}", f"{S} --ctab x --threads y", f"{S} --force-update", f"{S} --cc {GIVEN[:-4]}", "--s bad", "--s bad -lh")),
    "ages": ("what is made already", lines("--s done", "--s done --log my.log", "--s done --force-update -lh", "--s done --force-update --no-force-update", "--s old -lh", "--s norm -lh", "--s norm --cc new -rh", "--s norm --force-update -lh")),
    "experts": ("the file of options that nothing uses", lines(*(f"{S} --expert {x}" for x in ("none", "x1", "x2", "x3", "d", "@D/x2", "x1 --expert x2")))),
    "folders": ("the log and the temporary folder, relative names", lines(
        *(f"{S} {x}" for x in ("--log @D/my.log", "--log my.log", "--log none/x.log", "--log d", "--nolog", "--no-log", "--tmp @D/t", "--tmpdir @D/new/t --cleanup", "--nocleanup", "--nolog --nocleanup")), "--s s1 --log my.log") + [
        f"SUBJECTS_DIR={d} FREESURFER_HOME=@D/fs TZ=UTC {S} --log @D/my.log --tmp @D/t" for d in (".", "@D/./", "d/..")] + [f"PBS_JOBID=7.a SLURM_JOB_ID=8 {lines(S)[0]}", f"FS_TIME_ALLOW=0 {lines(S)[0]}", f"FSTIME_LOAD=0 {lines(S)[0]}"]),
    "callosum": ("a head whose callosum is found", lines("--s whole", "--s whole --n norm --cc with --log @D/my.log --tmp @D/t")),
    "other path": ("segmentations that are not conformed", [*lines(
        "--s flat", "--s flat -lh", "--s conf", "--s conf -lh -rh --cc new", "--s conf --ctab @D/my.ctab", "--s conf --ctab my.ctab --log @D/my.log", "--s conf --ctab none", "--s conf --nocleanup", "--s conf --cleanup --tmp @D/t", "--s conf --tmp @D/new/t", "--s conf --nolog", "--s conf --force-update -lh",
        # (a relative name is read from the subject's folder: the answer is not found there, and any segmentation takes this path)
        f"{S} --tmp mytmp", f"{S} --tmp mytmp --log my.log", "--s conf --tmp mytmp"),
        f"SUBJECTS_DIR=. FREESURFER_HOME=@D/fs TZ=UTC {S}", f"SUBJECTS_DIR=. FREESURFER_HOME=@D/fs TZ=UTC {S} --log @D/my.log", "SUBJECTS_DIR=. FREESURFER_HOME=@D/fs TZ=UTC --s conf", f"SUBJECTS_DIR=. FREESURFER_HOME=fs TZ=UTC {S} --log @D/my.log --tmp @D/t"]),
    "a head not conformed": ("a head whose callosum is found in volumes made to conform", lines("--s wide")),
}  # fmt: skip


def hide(text: str) -> str:
    # (`mri_convert --conform_min` says a number of its geometry that it never set)
    text = re.sub(r"(?m)^(valid   : )-?\d+$", r"\1*", cc_mask(mask(text)))
    text = re.sub(r"(/tmp\.)\w{6}(?=[/\s])", r"\1*", text)
    return re.sub(r"(tmpdir\.seg2cc\.)\d+", r"\1*", text).replace("\0", "")


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    pick = lambda *v: str(rng.choice(v))  # noqa: E731
    more = ["--force-update", "--no-force-update", f"--cc {pick('new', 'aseg.auto', 'x-y')}", f"--nocc {pick('norm', GIVEN[:-4], 'none')}", f"--n {pick('norm', 'none', GIVEN[:-4])}", f"--ctab {pick('c', 'my.ctab', '@D/my.ctab')}", "--threads 4", f"--expert {pick('none', 'x1', 'x2')}", f"--log {pick('my.log', '@D/my.log')}", "--nolog", f"--tmp {pick('@D/t', '@D/t', 'mytmp')}", "--nocleanup", "--cleanup", pick("-bogus", "--lh-only")]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 5), replace=False)
    words = [f"--s {pick('s1', 's1', 'done', 'old', 'norm', 'bare', 'bad', 'conf', 'conf')}", pick("-lh", "-rh"), *(more[k] for k in chosen)]  # fmt: skip
    return lines(" ".join(str(w) for w in rng.permutation(words)))[0]


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (12, 1), "standard": (200, 2)}, draw, {"mask": hide})  # fmt: skip


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, NEWER, hide)


# ---------------------------------------------------------------- recon-all's steps on the recorded heads

MACHINE = re.compile(r"(?m)^(Linux |freesurfer-linux|cd ).*\n")


def run_head(kept: Path, mode: str, threads: int, checks: CheckList) -> None:
    """recon-all's step again: the segmentation it kept (its header and every voxel), the transform, every line of the log."""
    words, text = recorded_log(kept, PROGRAM)
    home = freesurfer_env()["FREESURFER_HOME"]
    with folder(lambda where: None) as at:
        mine = at.where / kept.name
        (mine / "mri").mkdir(parents=True)
        for name in (GIVEN, "norm.mgz"):
            shutil.copyfile(kept / "mri" / name, mine / "mri" / name)
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "TZ": "UTC", "OMP_NUM_THREADS": str(threads)}  # fmt: skip
        begun = time.perf_counter()
        (code, out, err), _ = larmorx(PROGRAM, words, mine / "mri", env, mode)
        seconds = time.perf_counter() - begun
        name = f"{' '.join(words)} ({mode}, {threads} threads)"
        checks(name, code == 0, metric="s", value=round(seconds, 2), threshold="reported", detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
        if code:
            return
        ours, theirs = (undated((d / "mri" / MADE).read_bytes()) for d in (mine, kept))
        # (after the voxels and five numbers come the tags, which name the subjects' folder)
        count = int(np.prod(np.frombuffer(theirs, ">i4", 7)[1:5]))
        end = 284 + count * {0: 1, 1: 4, 3: 4, 4: 2}[int(np.frombuffer(theirs, ">i4", 7)[5])] + 20
        differ = sum(a != b for a, b in zip(ours[:end], theirs[:end], strict=False)) if ours[:end] != theirs[:end] else 0  # fmt: skip
        checks(f"{MADE}, the header and every voxel", differ == 0 and len(ours) >= end, metric="bytes that differ", value=differ, threshold=0)  # fmt: skip
        plain = lambda d: [x for x in (d / "mri/transforms/cc_up.lta").read_text().splitlines() if not x.startswith(("#", "filename"))]  # noqa: E731  # fmt: skip
        checks("transforms/cc_up.lta", plain(mine) == plain(kept))
        said = (mine / "scripts/seg2cc.log").read_text(encoding="utf-8")
        logs = [[x for x in MACHINE.sub("", hide(t)).splitlines() if x] for t in (said.replace(str(at.where), str(kept.parent)), text)]  # fmt: skip
        first = next((f"{a!r} / {b!r}" for a, b in zip(*logs, strict=False) if a != b), "")
        checks("the log's lines", logs[0] == logs[1], detail=first[:400] or f"{len(logs[0])} / {len(logs[1])} lines")  # fmt: skip


def run_cut(kept: Path, checks: CheckList) -> None:
    """A recorded head with a slice taken off both volumes: the callosum is found in volumes made to conform and brought back, by both programs."""
    import nibabel as nib

    home = freesurfer_env()["FREESURFER_HOME"]
    made: dict[str, tuple[bytes, str, str]] = {}
    for who in ("freesurfer", "reproduce", "fix"):
        with folder(lambda where: None) as at:
            mine = at.where / "one"
            (mine / "mri").mkdir(parents=True)
            for name in (GIVEN, "norm.mgz"):
                nib.save(
                    nib.load(str(kept / "mri" / name)).slicer[:, :, :-1], str(mine / "mri" / name)
                )
            env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "TZ": "UTC", "OMP_NUM_THREADS": "4"}  # fmt: skip
            begun = time.perf_counter()
            if who == "freesurfer":
                code, *said = official(PROGRAM, ["--s", "one"], at.where, env, 600)
            else:
                (code, *said), _ = larmorx(PROGRAM, ["--s", "one"], at.where, env, who)
            seconds = round(time.perf_counter() - begun, 1)
            checks(f"{who} (4 threads)", code == 0, metric="s", value=seconds, threshold="reported", detail="" if code == 0 else "".join(said)[-300:])  # fmt: skip
            if code:
                return
            plain = [x for x in (mine / "mri/transforms/cc_up.lta").read_text().splitlines() if not x.startswith(("#", "filename"))]  # fmt: skip
            log = hide((mine / "scripts/seg2cc.log").read_text(encoding="utf-8")).replace(str(at.where), "<DIR>")  # fmt: skip
            made[who] = (undated((mine / "mri" / MADE).read_bytes()), "\n".join(plain), log)
    for who in ("reproduce", "fix"):
        ours, theirs = (np.frombuffer(made[w][0][284:], ">i4", 256 * 256 * 255) for w in (who, "freesurfer"))  # fmt: skip
        differ = int((ours != theirs).sum())
        checks(f"{who}: {MADE}, every voxel", differ == 0, metric="voxels that differ", value=differ, threshold=0)  # fmt: skip
        checks(f"{who}: transforms/cc_up.lta", made[who][1] == made["freesurfer"][1])
        same = made[who][2] == made["freesurfer"][2]
        first = next((f"{a!r} / {b!r}" for a, b in zip(*(made[w][2].splitlines() for w in (who, "freesurfer")), strict=False) if a != b), "")  # fmt: skip
        checks(f"{who}: the log's lines", same, detail=first[:400])


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [*LINES.cases(tier), Case("home", "lines", "FreeSurfer's folder not named or not there; no FreeSurfer", ("home", ""))]  # fmt: skip
    heads = [h for h in recorded() if (h / "scripts/seg2cc.log").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    heads.sort(key=lambda h: (h / "mri" / GIVEN).stat().st_size)
    if tier != "smoke" and heads:
        out.append(Case("head-cut", "recorded", "a recorded head with a slice taken off: volumes that are not conformed", ("cut", os.fspath(heads[-1]))))  # fmt: skip
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        mode, threads = (("fix", 4), ("reproduce", 1))[k % 2]
        what = "recon-all's step on a recorded head"
        out.append(Case(f"head-{h.parent.parent.name}", "recorded", what, ("head", (os.fspath(h), mode, threads))))  # fmt: skip
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(Path(what[0]), *what[1:], checks)
    elif kind == "cut":
        run_cut(Path(what), checks)
    elif kind == "home":
        without_home(checks, LINES, opened, f"SUBJECTS_DIR=@D TZ=UTC {S} --log @D/my.log")
        without_freesurfer(checks, LINES, opened, "--s conf", ["FreeSurferColorLUT.txt"], [f"conf/mri/{MADE}"])  # fmt: skip
    else:
        run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on small made subjects, and recon-all's steps on the recorded heads: "
        "the segmentation with the callosum, every voxel, the transform, every line of the log.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer seg2cc: the clean room",
        tool="larmorx freesurfer seg2cc (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's seg2cc, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the files, the log", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
            ("recon-all's step, both modes", "the segmentation it kept, every voxel; the transform; every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/seg2cc.md` and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip
