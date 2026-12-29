# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mergeseg`` (the clean room of crate larmorx-fs-scripts, written from ``specs/mergeseg.md``) with FreeSurfer 8.2.0's script, which is run,
never opened."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_fscalc import hide, opened, volumes
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_scripts import run_lines, without_home
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-mergeseg-clean-room"
PROGRAM = "mergeseg"


def fill(where: Path) -> None:
    volumes(where, np.random.default_rng(3))
    (where / "my.ctab").write_text("0 Unknown 0 0 0 0\n2 White 245 245 245 0\n5 Five 1 2 3 0\n17 Hippocampus 220 216 20 0\n")  # fmt: skip


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D FREESURFER_HOME=fs TZ=UTC {t}" for t in texts]


BARE = "FREESURFER_HOME=fs TZ=UTC"
S = "--src seg.mgz --merge m.mgh --o out.mgz"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the help, the version, unknown options, missing values, what is missing", [
        f"{BARE} {S}", f"{BARE} SUBJECTS_DIR= {S}", f"{BARE} SUBJECTS_DIR=nowhere {S}",
        *lines("", "--help", "-help", "--version", "--version --help", "x-version", "--o a-help", "--bogus x", "-n", r"a\tb\cd e", "--src", "--src none.mgz", "--merge none.mgz --src none2.mgz", "--merge", "--o", "--segid", "--i", "--segid-only", "--segid-erode", "--ctab", "--log", "--tmp",
               "--merge m.mgh --o out.mgz", "--src seg.mgz --o out.mgz", "--src seg.mgz --merge m.mgh", "--o out.mgz", "-src seg.mgz", f"{S} x")]),
    "merges": ("what is merged, and as which value", lines(
        S, f"{S} --segid 5", f"{S} --i 5", f"{S} --segid 2000", f"{S} --segid-only 5", f"{S} --segid-only 5 --segid 7", f"{S} --segid 7 --segid-only 5", f"{S} --segid-only 5 --segid-erode 1", f"{S} --segid-only 1 --segid-erode 2 --segid 9", f"{S} --segid-only 99", f"{S} --segid-erode x", f"{S} --segid 0", f"{S} --segid x",
        *(f"--src seg.mgz --merge {m} --o out.mgz" for m in ("bin.mgz", "x.mgz", "g.mgh", "s.mgz", "seg.mgz")), "--src x.mgz --merge bin.mgz --o out.mgz", "--src bin.mgz --merge seg.mgz --o out.mgz", "--src seg.mgz --merge m.mgh --o seg.mgz", "--src seg.mgz --merge m.mgh --o m.mgh", "--src four.mgz --merge bin.mgz --o out.mgz",
        "--src @D/seg.mgz --merge @D/m.mgh --o @D/new/out.mgz --segid 5", f"{S} --ctab my.ctab", f"{S} --segid 5 --ctab my.ctab", f"{S} --ctab none.ctab", "--src seg.mgz --merge m.mgh --o out.nii.gz --segid 5")),
    "erosions": ("the number of erosions as the shell reads it", lines(*(f"{S} --segid-only 1 --segid-erode {n}" for n in ("0", "01", "-1", "x", "1x", "-", "1.5", "-x", "-er", "-x1", "-a", "+1", "99999999999999999999", "18446744073709551617")))),
    "folders": ("the temporary folder, the log, the output's folder", lines(
        *(f"--src seg.mgz --merge m.mgh --segid 5 {x}" for x in ("--o new/deep/out.mgz", "--o new//out.mgz --nocleanup", "--o out.mgz --tmp t", "--o out.mgz --tmpdir t/u --cleanup", "--o out.mgz --log my.log", "--o out.mgz --log none/x.log", "--o out.mgz --log d", "--o out.mgz --nolog", "--o out.mgz --no-log --nocleanup", "--o file/out.mgz",
                                                                "--o file/x/out.mgz", "--o out.xyz", "--o d", "--o d/../out.mgz", "--o out.mgz --tmp file", "--o out.mgz --debug")))),
    "wrong": ("inputs that are no volumes or do not fit", lines(*(f"--src {a} --merge {b} --o out.mgz" for a, b in (("seg.mgz", "o.mgz"), ("o.mgz", "m.mgh"), ("empty.mgz", "m.mgh"), ("seg.mgz", "empty.mgz"), ("seg.mgz", "text.mgh"), ("file", "m.mgh"), ("seg.mgz", "turned.mgz"), ("seg.mgz", "four.mgz"), ("d", "m.mgh"))))),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    files = ("seg.mgz", "s.mgz", "bin.mgz", "m.mgh", "g.mgh", "x.mgz")
    label = lambda: one("0", "1", "5", "40", "251", "2000")  # noqa: E731
    words = [f"--src {one(*files, 'o.mgz')}", f"--merge {one(*files, 'turned.mgz')}", f"--o {one('out.mgz', 'out.mgh', 'new/out.mgz', 'out.nii.gz')}"]  # fmt: skip
    more = [f"--segid {label()}", f"--segid-only {label()}", f"--segid-only {label()} --segid-erode {one('0', '1', '2')}", "--ctab my.ctab", "--nocleanup", "--tmp t", "--log my.log", "--nolog"]  # fmt: skip
    words += [more[k] for k in rng.choice(len(more), rng.integers(0, 5), replace=False)]
    return lines(" ".join(words[k] for k in rng.permutation(len(words))))[0]


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (12, 1), "standard": (200, 2)}, draw, {"mask": hide})


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return [
        *LINES.cases(tier),
        Case("home", "lines", "FreeSurfer's folder not named or not there", ("home", "")),
    ]


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.id == "home":
        without_home(checks, LINES, opened, f"SUBJECTS_DIR=x TZ=UTC {S}")
        return
    run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on small volumes of every type: the merged segmentation, every byte, "
        "its embedded colour table, the temporary volumes where they are kept, the log."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mergeseg: the clean room",
        tool="larmorx freesurfer mergeseg (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's mergeseg, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mergeseg.md` and runs of FreeSurfer's script, which was never opened. Hidden before the comparison: dates, the random part of a temporary folder's name, the largest memory that `mris_calc` tells.",
        highlights=highlights,
    )  # fmt: skip
