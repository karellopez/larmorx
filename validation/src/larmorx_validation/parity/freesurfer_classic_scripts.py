# SPDX-License-Identifier: Apache-2.0
"""Parity of ``fs_temp_dir`` and ``extract_talairach_avi_QA.awk`` (the clean rooms of crate larmorx-fs-scripts, written from
``specs/freesurfer-classic-small.md``) with FreeSurfer 8.2.0's own, which are run, never opened."""

from __future__ import annotations

import re
import shlex
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import (
    available,
    freesurfer_env,
    larmorx,
    official,
)
from larmorx_validation.parity.freesurfer_lines import folder, ids
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-classic-scripts-clean-room"
TALAIRACH, FOLDER = "extract_talairach_avi_QA.awk", "fs_temp_dir"

TITLE = "second partial in parameter space"
ROWS = "1 2 3 4 5 6\n7 8 9 10 11 12.5\n-0.4 2.5 1e3 x 5 6"
#: Logs of the registration, right and odd.
LOGS = {
    "one": f"{TITLE}\n1 2 3 4 5 6\n7 8 9 10 11 12.5\neta,q 0.123456 7\n", "rows": f"{TITLE}\n{ROWS}\neta,q 0.1 7\n", "twice": f"{TITLE}\n1 2 3 4 5 6\n{TITLE}\n{ROWS}\neta,q 0.9 7\n",
    "first": f"{ROWS}\neta,q 0.25\n{TITLE}\n", "none": "", "text": "nothing of it\n", "cut": f"{TITLE}\n1 2 3 4 5 6", "blanks": f"x {TITLE}\r\n 1   2\t3 4 5 6 \n1 2 3 4 5\nfoo eta,q 0.9\n1 2 3 4 5 6\n{TITLE}\n0x10 nan inf 1e400 +5 .5\n",
    "words": f"{TITLE}\na b c d e f\n1e 2x -3.5 4.5 5.5 -0.4\neta,q\n", "signs": f"{TITLE}\n-1 -2 -0 0.5 1.5 123456\n1 2 3 4 5 6\neta,q -0.000001 1\n",
}  # fmt: skip
ANSWERS = [*LOGS, "one rows", "rows one", "twice first one", "none none", "nofile", "one nofile", "x=1 one", "-- one", ". one", "'' one"]  # fmt: skip
HERE = "@D"
FOLDERS = [
    "", "--base d", "-b d", "--base @D/d", "--base d/", "--base none", "--base file", "--base ''", "--scratch", "--scratch --base d", "FS_TMPDIR=d ", "FS_TMPDIR=d --scratch", "FS_TMPDIR=d --base e", "FS_TMPDIR=none TMPDIR=d ", "TMPDIR=d --base none", "TMPDIR=none TMP=e ", "TEMPDIR=none ", "FS_TMPDIR= TEMP=d ",
    "--help", "-h", "--version", "--base", "-b --scratch", "--foo", "x", "--base d x", "--base d --base e", "-version", "--suffix x",
]  # fmt: skip


def fill(where: Path) -> None:
    for name, text in LOGS.items():
        (where / name).write_bytes(text.encode())
    for name in ("d", "e"):
        (where / name).mkdir()
    (where / "file").write_text("a file\n")


def hide(text: str, where: Path) -> str:
    # (without a folder that can be used both make theirs in /tmp or in what the machine has for it)
    text = text.replace(str(where), "<D>")
    return re.sub(r"\btmp\.[A-Za-z0-9]{6}\b", "tmp.******", text)


def one(program: str, line: str, at, how: Counter[str]) -> str:
    """What is wrong with larmorx's answers to a line (empty: nothing)."""
    words = shlex.split(line.replace(HERE, str(at.where)))
    env = {}
    while words and re.match(r"[A-Z_]+=", words[0]):
        name, _, env[name] = words.pop(0).partition("=")
    answers, named = [], []
    for who in ("freesurfer", "reproduce", "fix"):
        if who == "freesurfer":
            script = [f"{freesurfer_env()['FREESURFER_HOME']}/bin/{program}"]
            call = ("awk", ["-f", *script, *words]) if program == TALAIRACH else (program, words)
            answer = official(*call, at.where, env)
        else:
            answer, notices = larmorx(program, words, at.where, {**freesurfer_env(), **env}, who)
            named = ids(notices)
        code, out, err = answer
        made = sorted(hide(str(p.relative_to(at.where)), at.where) for p in at.where.rglob("tmp.*"))
        for p in at.where.rglob("tmp.*"):
            p.rmdir()
        elsewhere = Path(out.strip()) if program == FOLDER and out.startswith("/") else None
        if elsewhere and re.fullmatch(r"tmp\.\w{6}", elsewhere.name) and elsewhere.is_dir():
            elsewhere.rmdir()
        answers.append((code, hide(out, at.where), hide(err, at.where).replace("\0", ""), made))
    theirs, reproduce, default = answers
    if reproduce != theirs:
        return f"{line!r}: reproduce: {reproduce} / {theirs}"
    how["the same" if default == theirs else ", ".join(named)] += 1
    return "" if default == theirs or named else f"{line!r}: default: {default} / {theirs}"


def drawn(rng: np.random.Generator) -> str:
    """A log at random: titles, rows of about six words, the quality, other lines."""
    word = lambda: str(rng.choice([f"{rng.normal() * 50:.3f}", str(rng.integers(-99, 999)), f"{rng.normal():.4e}", "x", ".", "-"], p=[0.4, 0.4, 0.1, 0.04, 0.03, 0.03]))  # noqa: E731  # fmt: skip
    row = lambda n: str(rng.choice([" ", "  ", "\t"])).join(word() for _ in range(n))  # noqa: E731
    kinds = [lambda: TITLE, lambda: row(6), lambda: row(6), lambda: row(int(rng.integers(0, 9))), lambda: f"eta,q {word()} {word()}", lambda: "other words here"]  # fmt: skip
    return "\n".join(kinds[rng.integers(len(kinds))]() for _ in range(rng.integers(3, 25))) + "\n"


def cases(tier: str) -> list[Case]:
    if available():
        return []
    n = 40 if tier == "smoke" else 400
    return [
        Case("answers", "lines", "the last answer of logs, right and odd; files that are not there", ("lines", (TALAIRACH, ANSWERS))),
        Case("folders", "lines", "a temporary folder: every option, variable and failure", ("lines", (FOLDER, FOLDERS))),
        Case(f"random-{n}", "random", f"{n} logs drawn", ("random", (n, 5))),
        Case("recorded", "recorded", "the logs of recon-all's recorded heads, and the numbers it kept", ("recorded", None)),
    ]  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    how: Counter[str] = Counter()
    wrong = []
    with folder(fill) as at:
        if kind == "lines":
            wrong = [one(what[0], line, at, how) for line in what[1]]
        elif kind == "random":
            rng = np.random.default_rng(what[1])
            for _ in range(what[0]):
                (at.where / "log").write_text(drawn(rng))
                wrong.append(one(TALAIRACH, "log", at, how))
        else:
            for log in (h / "mri/transforms/talairach_avi.log" for h in recorded()):
                if not log.is_file():
                    continue
                (at.where / "log").write_bytes(log.read_bytes())
                wrong.append(one(TALAIRACH, "log", at, how))
                (_, out, _), _ = larmorx(TALAIRACH, ["log"], at.where, {}, "fix")
                kept = log.with_name("talairach_avi_QA.log")
                # (that machine's language writes a comma, and its awk read every number up to its point: FS-1679)
                whole = lambda t: [round(float(x.replace(",", "."))) for x in t.split()[:12]]  # noqa: E731
                if kept.is_file() and whole(out) != whole(kept.read_text()):
                    wrong.append(f"{log.parents[2].name}: {out!r} / {kept.read_text()!r}")
    wrong = [w for w in wrong if w]
    checks("every answer", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="calls", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    return [
        f"**Compared:** {len(ANSWERS)} calls on logs right and odd, drawn ones and those of every recorded head; {len(FOLDERS)} calls of `fs_temp_dir`.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer fs_temp_dir and extract_talairach_avi_QA.awk: the clean rooms",
        tool="larmorx freesurfer fs_temp_dir, extract_talairach_avi_QA.awk (the clean rooms, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's own, run beside larmorx in a folder made for the case; recon-all's own logs",
        thresholds=[
            ("exit status, standard output, standard error, the folders", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/freesurfer-classic-small.md` and runs of FreeSurfer's, which were never opened.",
        highlights=highlights,
    )  # fmt: skip
