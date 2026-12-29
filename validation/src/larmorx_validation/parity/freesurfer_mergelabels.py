# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_mergelabels`` (the clean room of crate larmorx-fs-scripts, written from ``specs/mri_mergelabels.md``) with FreeSurfer 8.2.0's
script, which is run, never opened."""

from __future__ import annotations

import contextlib
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines, run
from larmorx_validation.parity.freesurfer_scripts import Kept, run_lines, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-mri-mergelabels-clean-room"
PROGRAM = "mri_mergelabels"
ROWS = "1  1.0 2.0 3.0 0.5\n7  1 1 1 0\n"
FILES = {
    "a": f"#!ascii label  , from subject s1 vox2ras=TkReg\n2\n{ROWS}", "b": "#!ascii   label\t , b\n1\n3  1.0 2.0 3.0 0.5\n", "cut": "c\n 2 \n4 1\n5 1", "none": "none\n0\n", "bare": "bare\n0",
    "word": "x\nword\n1 1\n", "upper": "x\nWord\n1 1\n", "decimal": "x\n2.50\n1 1\n", "minus": "x\n-3\n1 1\n", "two": "x\n1 2\n1 1\n", "one": "only\n", "empty": "", "blank": "x\n\n1 1\n", "newline": "\n", "tab": "a\\tb \\c c\n1\n9 1\n", "dash": "-n\n1\n9 1\n", "dashes": "-n x\n1\n9 1\n",
}  # fmt: skip


def fill(where: Path) -> None:
    for d in ("d", "e", "d/sub.label"):
        (where / d).mkdir(exist_ok=True)
    (where / "d/sub.label").rmdir()
    for name, text in FILES.items():
        (where / f"{name}.label").write_text(text)
    for name, to in (("a", "z"), ("b", "B"), ("cut", "a"), ("b", ".hidden")):
        (where / f"d/{to}.label").write_text(FILES[name])
    (where / "d/other.txt").write_text("not a label\n")


TWO = "-i a.label -i b.label"
#: What FreeSurfer's script says in every run without `fsfast/bin` on the PATH, as here, and larmorx only with `reproduce`, without a notice by
#: default (FS-1972).
SAID = "getpwdcmd: Command not found.\n"


def hide(text: str) -> str:
    return text.replace(SAID, "")


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the usage, the version, options that are none, what is missing", [
        "", "-i", "-o", "-d", "-i a.label", "-i a.label -i none.txt", "-d none", TWO, "-help", "--help", "--version", "-version", "-version -i", "-i a.label -version", "-bogus", "-o out.label", "-i a.label -o out.label", "a.label b.label", "-n", "-i a.label -o"]),
    "merges": ("labels one after the other", [
        f"{TWO} -o out.label", f"{TWO} -o sub/deep/out.label", "-i b.label -i a.label -i a.label -o ./out.label", "-i a.label -i none.label -i b.label -o out.label", "-i none.label -i bare.label -o out.label", "-d d -o out.label", "-i cut.label -d d -o out.label", "-d e -o out.label", "-d e -d d -o out.label", "-o a.txt -i b.label -o out.label -i a.label",
        "-i a.label -i cut.label -i b.label -o out.label", "-i a.label -i cut.label -o out.label", "-i tab.label -i a.label -o out.label", "-i dash.label -i a.label -o out.label", "-i dashes.label -i a.label -o out.label"]),
    "wrong": ("files that are no labels, outputs that are inputs or cannot be written", [
        *(f"-i {x}.label -i {y}.label -o out.label" for w in ("word", "upper", "decimal", "minus", "two", "one", "empty", "blank", "newline") for x, y in ((w, "a"), ("a", w))), "-i a.label -i empty.label -i b.label -o out.label", "-i empty.label -i empty.label -o out.label", "-i d -i a.label -o out.label", "-i a.label -i d -o out.label",
        f"{TWO} -o a.label", f"{TWO} -o ./b.label", f"{TWO} -o d", f"{TWO} -o a.label/x", f"{TWO} -o e/"]),
}  # fmt: skip
GROUPS = {k: (what, [f"FREESURFER_HOME=fs {line}" for line in lines]) for k, (what, lines) in GROUPS.items()}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    names = [str(rng.choice(["a", "b", "cut", "none", "decimal", "one", "blank", *FILES])) for _ in range(rng.integers(2, 6))]  # fmt: skip
    # (`*` and its like are never in a name: FS-1277)
    words = [f"-i {n}.label" for n in names] + (["-d d"] if rng.random() < 0.3 else [])
    output = "out.label" if rng.random() < 0.8 else f"{rng.choice(names)}.label"
    return " ".join(
        ["FREESURFER_HOME=fs", *(words[k] for k in rng.permutation(len(words))), "-o", output]
    )


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (20, 1), "standard": (300, 2)}, draw, {"mask": hide})


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made)


def cases(tier: str) -> list[Case]:
    return [] if available() else LINES.cases(tier)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.id == "messages":
        with opened(fill) as at:
            r = run(PROGRAM, "FREESURFER_HOME=fs", at)
        said = [a[0][2].replace("\n", "") for a in (r.theirs, r.reproduce, r.default)]
        checks("what every run says", said == [SAID[:-1], SAID[:-1], ""], detail=str(said))
    run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification, files that are no labels) and drawn ones: every byte of the merged label."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_mergelabels: the clean room",
        tool="larmorx freesurfer mri_mergelabels (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's mri_mergelabels, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_mergelabels.md` and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip
