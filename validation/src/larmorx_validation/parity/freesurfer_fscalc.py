# SPDX-License-Identifier: Apache-2.0
"""Parity of ``fscalc`` (the clean room of crate larmorx-fs-scripts, written from ``specs/fscalc.md``) with FreeSurfer 8.2.0's script, which is run,
never opened. The made volumes and the names of temporary folders are ``mergeseg``'s suite's too."""

from __future__ import annotations

import contextlib
import re
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_scripts import (
    Kept,
    mask,
    run_lines,
    subject,
    without_home,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-fscalc-clean-room"
PROGRAM = "fscalc"
SIZE = (12, 10, 8)


def volumes(where: Path, rng: np.random.Generator) -> None:
    """Small volumes of every type: numbers, one with values that are none, labels, masks, one of another size, files that are no volumes."""
    x = (rng.normal(size=SIZE) * 3).astype(np.float32)
    x[0, 0, 0], x[1, 0, 0], x[2, 0, 0] = np.nan, np.inf, -np.inf
    made = {
        "f.mgz": ((rng.normal(size=SIZE) * 50 + 20).astype(np.float32), mgh.FLOAT), "g.mgh": ((rng.normal(size=SIZE) * 3).astype(np.float32), mgh.FLOAT), "x.mgz": (x, mgh.FLOAT),
        "seg.mgz": (rng.choice([0, 2, 3, 17, 251, 1001], SIZE).astype(np.int32), mgh.INT), "s.mgz": (rng.integers(-300, 300, SIZE).astype(np.int16), mgh.SHORT), "bin.mgz": ((rng.random(SIZE) < 0.3).astype(np.uint8), mgh.UCHAR),
        "m.mgh": (np.where(rng.random(SIZE) < 0.3, rng.choice([1, 5, 40], SIZE), 0).astype(np.uint8), mgh.UCHAR), "o.mgz": (np.ones((6, 5, 4), np.uint8), mgh.UCHAR), "four.mgz": (rng.normal(size=(*SIZE, 3)).astype(np.float32), mgh.FLOAT),
    }  # fmt: skip
    for name, (values, kind) in made.items():
        mgh.write(where / name, mgh.mgh(values, kind=kind))
    # (the same grid turned: another geometry)
    mgh.write(where / "turned.mgz", mgh.mgh(made["bin.mgz"][0], kind=mgh.UCHAR, centre=(5, 0, 0)))
    (where / "empty.mgz").write_bytes(b"")
    (where / "text.mgh").write_text("no volume\n")
    (where / "file").write_text("x\n")
    (where / "d").mkdir(exist_ok=True)


def hide(text: str) -> str:
    """The names of temporary folders and a program's largest memory hidden, beside what every script's suite hides."""
    text = re.sub(r"(?m)^(#VMPC# \S+ VmPeak +)\d+$", r"\1*", text)
    # (`mris_calc` with two volumes that hold no numbers names the first voxel once; its clean room still names each volume's)
    text = re.sub(
        r"(NaN found at voxel.*\n(?:(?!#VMPC#).*\n)*?)NaN found at voxel.*\n", r"\1", text
    )
    # (the clock's seed, which a constant volume does not use)
    text = re.sub(r"(?m)^seed 1[789]\d{8}$", "seed *", text)
    return re.sub(r"\btmp\.[A-Za-z0-9]{6}\b(?!\.)", "tmp.******", mask(text))


def one_order(text: str) -> str:
    """The log of a script that takes both streams of ``fscalc`` from one pipe. ``fscalc`` passes its steps' standard output on through `tee` and their
    standard error past it, so FreeSurfer's own log has `mris_calc`'s line on standard error in one of several places (three in eight runs of one
    call), or cut in two by the others: it is put behind the command here."""

    def step(m: re.Match[str]) -> str:
        said = m[2]
        begins = re.search(r" *Saving result to '.*?\(type = \w+ *\)", said)
        ends = re.search(r" +\[ ok \]\n", said[begins.end() :]) if begins else None
        if not begins or not ends:
            return m[0]
        a, b = begins.end() + ends.start(), begins.end() + ends.end()
        rest = said[: begins.start()] + said[begins.end() : a] + said[b:]
        return m[1] + begins[0] + ends[0] + rest

    return re.sub(r"(?m)(^mris_calc -o .*\n)((?:(?!-{22}$).*\n)*)", step, text)


def lines(*texts: str) -> list[str]:
    return [f"FREESURFER_HOME=fs TZ=UTC {t}" for t in texts]


TWO = ["mul", "div", "mod", "add", "sum", "sub", "sub0", "sqd", "atan2", "mag", "eq", "lt", "lte", "gt", "gte", "upl", "lrl", "and", "or", "andbw", "orbw", "masked", "pow", "bcor", "pctdiff", "pctdiff0", "sratio"]  # fmt: skip
ONE = ["sqr", "sqrt", "abs", "log", "log10", "sign", "norm", "inv", "sig2p", "not"]
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the help, the version, missing values, what is missing", [
        "FREESURFER_HOME=nowhere --version",
        *lines("", "--help", "-help", "--version", "--version --help", "a-help f.mgz -o out.mgz", "x-version", "f.mgz mul 2", "f.mgz -o out.mgz", "-o out.mgz", "f.mgz mul 2 -o", "--odt", "f.mgz mul 2 --tmp", "--log", r"f.mgz a\tb -o out.mgz", "f.mgz foo -o out.mgz", "f.mgz mul -o out.mgz", "f.mgz - -o out.mgz", "f.mgz -n -o out.mgz",
               "f.mgz mul 2 -mul -o out.mgz", "f.mgz --abs -o out.mgz", "none.mgz mul 2 -o out.mgz", "d/none.nii.gz mul 2 -o out.mgz", ".mgz mul 2 -o out.mgz", "none mul 2 -o out.mgz", "none mul f.mgz -o out.mgz", "5 mul 2 -o out.mgz", "-5 mul 2 -o out.mgz", "-x mul f.mgz -o out.mgz")]),
    "operations": ("every operation", lines(*(f"f.mgz {op} g.mgh -o out.mgz" for op in TWO), *(f"f.mgz -{op} 2.5 -o out.mgz" for op in TWO), *(f"g.mgh {op} -o out.mgh" for op in ONE))),
    "chains": ("several operations, inputs of every type", lines(
        "f.mgz mul 2 add g.mgh abs sub 3 -o out.mgz", "x.mgz abs sum f.mgz -o out.mgz", "x.mgz and f.mgz -o out.mgz", "seg.mgz mul 2 -o out.mgz", "seg.mgz mul 1.5 -o out.mgz", "seg.mgz mul 1.5 -o out.mgz --float", "s.mgz sum bin.mgz -o out.mgz", "bin.mgz sum seg.mgz -o out.mgz", "-float bin.mgz sum seg.mgz -o out.mgz",
        "bin.mgz sum turned.mgz -o out.mgz", "four.mgz mul 2 -o out.mgz", "four.mgz mul f.mgz -o out.mgz", "f.mgz mul 2 -o f.mgz", "f.mgz mul 2 -o out.nii.gz", "f.mgz mul 2 -o out.nii", "@D/f.mgz mul @D/g.mgh -o @D/new/out.mgz", *(f"f.mgz mul 2 -o out.mgz --odt {k}" for k in ("uchar", "short", "int", "float", "nothing")), "bin.mgz mul 2 -odt float --o out.mgz")),
    "numbers": ("a number as the first input", lines("3 mul f.mgz -o out.mgz", "3 mul f.mgz add seg.mgz -o out.mgz", "-2.5 mul f.mgz -o out.mgz", "1e2 sub seg.mgz -o out.mgz", "3 mul 2 add f.mgz -o out.mgz", "2abc mul f.mgz -o out.mgz", "3 mul empty.mgz -o out.mgz", "3 mul f.mgz -o out.mgz --no-run")),
    "folders": ("the temporary folder, the log, the output's folder", lines(
        *(f"f.mgz mul 2 {x}" for x in ("-o new/deep/out.mgz", "-o new//out.mgz --nocleanup", "-o out.mgz --tmp t", "-o out.mgz --tmpdir t/u --cleanup", "-o out.mgz --tmp d", "-o out.mgz --log my.log", "-o out.mgz --log @D/d/my.log --nocleanup", "-o out.mgz --log none/x.log", "-o out.mgz --log d", "-o out.mgz --nolog", "-o out.mgz --no-log --nocleanup",
                                       "-o out.mgz --no-run", "-o out.mgz --no-run --nocleanup", "-o file/out.mgz", "-o file/x/out.mgz", "-o out.xyz", "-o d", "-o out.mgz --tmp file", "-o out.mgz --tmp file/x --log my.log", "-o out.mgz --debug")))),
    "wrong": ("inputs that are no volumes, operations that fail", lines("empty.mgz mul 2 -o out.mgz", "text.mgh mul 2 -o out.mgz", "file mul 2 -o out.mgz", "d mul 2 -o out.mgz", "f.mgz mul none.mgz -o out.mgz", "f.mgz mul none -o out.mgz", "f.mgz mul o.mgz -o out.mgz", "f.mgz mul empty.mgz -o out.mgz", "f.mgz mul 2 mul o.mgz add 3 -o out.mgz", "f.mgz abs 2 -o out.mgz")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    files = ("f.mgz", "g.mgh", "x.mgz", "seg.mgz", "s.mgz", "bin.mgz", "m.mgh", "turned.mgz")
    words = [one(*files, *files, "3", "o.mgz", "none.mgz")]
    for _ in range(rng.integers(1, 5)):
        two = rng.random() < 0.75
        words.append(("-" if rng.random() < 0.3 else "") + (one(*TWO) if two else one(*ONE)))
        if two:
            words.append(one(*files, *files, "2", "-1.5", "0", "1e3", "o.mgz", "none.mgz"))
    more = ["--float", f"--odt {one('uchar', 'short', 'int', 'float')}", "--nocleanup", "--tmp t", "--log my.log", "--nolog", "--no-run"]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 3), replace=False)
    out = one("out.mgz", "out.mgh", "out.nii.gz", "new/out.mgz")
    return lines(" ".join([*words, "-o", out, *(more[k] for k in chosen)]))[0]


LINES = Lines(PROGRAM, lambda where: volumes(where, np.random.default_rng(3)), GROUPS, {"smoke": (15, 1), "standard": (250, 2)}, draw, {"mask": hide})  # fmt: skip


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, (), hide)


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
        without_home(checks, LINES, opened, "TZ=UTC f.mgz mul 2 -o out.mgz")
        return
    run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every operation, option, message and failure of the specification) and drawn ones on small volumes of every type: the output, every "
        "byte, the temporary volume where it is kept, the log."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer fscalc: the clean room",
        tool="larmorx freesurfer fscalc (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's fscalc, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/fscalc.md` and runs of FreeSurfer's script, which was never opened. Hidden before the comparison: dates, the random part of a temporary folder's name, the largest memory that `mris_calc` tells.",
        highlights=highlights,
    )  # fmt: skip
