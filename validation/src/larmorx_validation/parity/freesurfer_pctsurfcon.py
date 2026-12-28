# SPDX-License-Identifier: Apache-2.0
"""Parity of ``pctsurfcon`` (the clean room of crate larmorx-fs-scripts, written from ``specs/pctsurfcon.md``) with FreeSurfer 8.2.0's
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

from larmorx_validation.parity import freesurfer_segreg as segreg
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder, folder_then, undated
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_scripts import Kept, mask, run_lines, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-pctsurfcon-clean-room"
PROGRAM = "pctsurfcon"


def fill(where: Path) -> None:
    """The subject ``s1`` and the volumes of ``freesurfer-segreg``, with what the script reads: `mri/rawavg.mgz`, a pial surface; ``part`` and ``bare``
    lack a parcellation and a label; registrations that name a subject, none or two."""
    segreg.fill(where, 2)
    s = where / "s1"
    for name in ("s2", "s3", "s4"):
        shutil.rmtree(where / name, ignore_errors=True)
    shutil.copyfile(where / "t1.mgz", s / "mri/rawavg.mgz")
    for side in ("lh", "rh"):
        shutil.copyfile(where / f"{side}.elsewhere", s / f"surf/{side}.pial")
    for name in ("scripts", "stats"):
        (s / name).mkdir()
    for name in ("part", "bare", "old"):
        shutil.copytree(s, where / name)
    (where / "part/label/rh.aparc.annot").unlink()
    (where / "bare/label/lh.cortex.label").unlink()
    (where / "bare/scripts").rmdir()
    (where / "old/scripts/pctsurfcon.log").write_text("an earlier log\n")
    array = (where / "vsm.lta").read_text()
    texts = {"named.lta": f"{array}subject s1\nfscale 0.1\n", "two.lta": f"{array}subject s1\nsubject s2\n", "other.dat": (where / "tk.dat").read_text().replace("s1", "nobody", 1), "words.dat": " s1 b\n", "empty.dat": ""}  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)
    # (the array between the functional volume's grid and the anatomical one's)
    (where / "tk.lta").write_text((where / "tk.dat").read_text())


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D FREESURFER_HOME=fs TZ=UTC {t}" for t in texts]


L, BOLD = "--s s1 --lh-only", "--mov bold.mgz --reg tk.dat --lh-only"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the version, unknown options, missing values, the checks and their order", [
        "FREESURFER_HOME=fs --s s1", "FREESURFER_HOME=fs --lh-only", "FREESURFER_HOME=nowhere --version",
        *lines("", "--help", "--version", "--help --version", "x-version", "x-help", "--s", "--lh-only", "--s none", "--s s1 --fsvol none", "--s s1 --mov none", "--s s1 --reg none", "--mov none --reg none", "--s s1 --gm-proj-abs 1 --gm-proj-frac 0.2", "--s none --gm-proj-frac 1 --gm-proj-abs 1", "--bogus x", "-n", "--s s1 -lh-only", "--s s1 --sd .",
               "--s s1 --cleanup", "--s s1 --o x", *(f"--mov bold.mgz --reg {r}" for r in ("vsm.lta", "two.lta", "tk.lta", "other.dat", "words.dat", "empty.dat")), f"{BOLD} --s nobody", *(f"--s s1 {o}" for o in ("--fsvol", "--mov", "--reg", "--b", "--gm-proj-frac", "--gm-proj-abs", "--wm-proj-abs", "--tmp")))]),
    "runs": ("the contrast and its statistics: every option", lines(
        "--s s1", L, "--s s1 --rh-only --neg --pial --no-mask --mgz --nearest --gm-proj-abs 1.5 --wm-proj-abs 2 --nocleanup --b x", f"{BOLD} --tmp t --nii.gz --trilin", f"{BOLD} --s none/s1 --trilinear --pos --mgh --nolog", "--reg tk.dat --no-rh", "--s x/s1/ --no-lh --nolog --neg --pos", "--s s1 --no-lh --no-rh", f"{L} --fsvol orig --gm-proj-frac 0.6",
        f"{L} --nolog --tmpdir @D/deep/er", "--s s1 --lh-only --reg round.dat --mov four.mgz", "--s old --lh-only", f"{L} --mov bold.nii.gz --wm-proj-abs 0")),
    "failures": ("what is not there, what cannot be written", [*lines("--s part", "--s bare --lh-only --nolog", "--s bare --lh-only", "--mov bold.mgz --reg named.lta --lh-only", f"{L} --gm-proj-frac x", f"{L} --wm-proj-abs x --nolog"), f"SUBJECTS_DIR=. FREESURFER_HOME=fs TZ=UTC {L}"]),
}  # fmt: skip


def hide(text: str) -> str:
    # (a file's own time, to the second)
    text = re.sub(r"(?m)^(# \S*TimeStamp +).+$", r"\1*", segreg.mask(mask(text)))
    return re.sub(r"(tmp\.pctsurfcon\.)\d+", r"\1*", text)


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    more = [one("--lh-only", "--rh-only", "--no-lh", "--no-rh"), one("--neg", "--pos"), "--pial", "--no-mask", one("--mgz", "--mgh", "--nii.gz"), one("--nearest", "--trilin", "--trilinear"), f"--gm-proj-abs {rng.uniform(0, 4):.2f}", f"--gm-proj-frac {rng.uniform(0, 1.2):.2f}", f"--wm-proj-abs {rng.uniform(0, 4):.2f}", "--nocleanup", "--nolog", "--tmp t", "--b x", f"--fsvol {one('orig', 'rawavg')}"]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 6), replace=False)
    first = one("--s s1", "--s s1", "--s part", f"--mov {one('bold.mgz', 't1.mgz', 'four.mgz')} --reg {one('tk.dat', 'round.dat', 'bare.dat')}")  # fmt: skip
    return lines(" ".join([first, *(more[k] for k in chosen)]))[0]


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (8, 1), "standard": (120, 2)}, draw, {"mask": hide})


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, (), hide, (".log", ".old", ".stats"))


# ---------------------------------------------------------------- recon-all's steps on the recorded heads

#: The lines of the statistics that describe the run.
RUN = re.compile(rb"(?m)^# (cmdline|ColorTable|sysname|hostname|machine|user|cvs_version|generating_program|SUBJECTS_DIR|AnatomicalFileTimestamp|\S*Time[Ss]tamp).*\n")  # fmt: skip


def run_head(head: Path, side: str, mode: str, threads: int, checks: CheckList) -> None:
    """recon-all's step of a hemisphere again: the map, every byte but its tags, and the table of its statistics."""
    home = freesurfer_env()["FREESURFER_HOME"]
    with folder(lambda where: None) as at:
        mine = at.where / head.name
        for d in ("surf", "mri", "label", "stats", "scripts"):
            (mine / d).mkdir(parents=True)
        for name in (f"surf/{side}.white", f"surf/{side}.thickness", f"label/{side}.cortex.label", f"label/{side}.aparc.annot", "mri/rawavg.mgz", "mri/orig.mgz"):  # fmt: skip
            shutil.copyfile(head / name, mine / name)
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "TZ": "UTC", "OMP_NUM_THREADS": str(threads)}  # fmt: skip
        words = ["--s", head.name, f"--{side}-only"]
        begun = time.perf_counter()
        (code, out, err), _ = larmorx(PROGRAM, words, mine / "scripts", env, mode)
        seconds = time.perf_counter() - begun
        checks(f"{' '.join(words)} ({mode}, {threads} threads)", code == 0, metric="s", value=round(seconds, 2), threshold="reported", detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
        if code:
            return
        made, was = (undated((d / "surf" / f"{side}.w-g.pct.mgh").read_bytes()) for d in (mine, head))  # fmt: skip
        end = 284 + 4 * int(np.prod(np.frombuffer(was, ">i4", 4, 4)))
        checks(f"{side}.w-g.pct.mgh: the header and every value", made[:end] == was[:end])
        # (each table with its own folder of the subjects, as it was named when it was made)
        folders = {mine: at.where, head: folder_then(head).rsplit("/", 1)[0]}
        made, was = (RUN.sub(b"", (d / "stats" / f"{side}.w-g.pct.stats").read_bytes()).replace(str(folders[d]).encode(), b"") for d in (mine, head))  # fmt: skip
        first = next((f"{a!r} / {b!r}" for a, b in zip(made.splitlines(), was.splitlines(), strict=False) if a != b), "")  # fmt: skip
        checks(f"{side}.w-g.pct.stats: every line but the run's", made == was, detail=first)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    heads = [h for h in recorded() if (h / "stats/rh.w-g.pct.stats").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    heads.sort(key=lambda h: (h / "surf/lh.white").stat().st_size)
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        for side in ("lh", "rh"):
            mode, threads = (("reproduce", 1), ("fix", 4))[(k + (side == "rh")) % 2]
            what = "recon-all's step on a recorded head"
            out.append(Case(f"head-{h.parent.parent.name}-{side}", "recorded", what, ("head", (os.fspath(h), side, mode, threads))))  # fmt: skip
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
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on a small made subject, and recon-all's steps on the "
        "recorded heads: the map of the contrast and the table of its statistics.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer pctsurfcon: the clean room",
        tool="larmorx freesurfer pctsurfcon (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's pctsurfcon, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the files, the log", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
            ("recon-all's step, both modes", "every value of the map, every line of the statistics but those that describe the run"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/pctsurfcon.md` and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip
