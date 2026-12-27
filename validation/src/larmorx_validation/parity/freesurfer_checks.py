# SPDX-License-Identifier: Apache-2.0
"""Parity of recon-all's small checks, ``UpdateNeeded``, ``fsr-checkxopts``, ``fs-check-os`` and ``fs-check-version`` (clean rooms of crate
larmorx-fs-scripts, written from ``specs/freesurfer-small-scripts.md``), with FreeSurfer 8.2.0's scripts, which are run, never opened."""

from __future__ import annotations

import contextlib
import itertools
import re
from collections import Counter
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env
from larmorx_validation.parity.freesurfer_lines import compare_lines
from larmorx_validation.parity.freesurfer_scripts import HERE, Kept, mask, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-checks-clean-room"
FILES = {"plain": "a 1\nb 2\n", "twice": "a 1\n  a 2\n", "noted": "a 1\na 2 # x\n", "blank": "a 1\n\nb 2\n", "blanks": "a 1\n\n\nb\n", "spaces": "a\n \n\t\n", "capitals": "a\nA\n", "tabs": "\ta 1\n a\t2\n", "open": "a\nb\na", "empty": ""}  # fmt: skip


def stamp() -> str:
    return (Path(freesurfer_env()["FREESURFER_HOME"]) / "build-stamp.txt").read_text().strip()


def fill(where: Path) -> None:
    """Files old and new, files of expert options, subjects without a version, of this one and of another, lists of versions and of systems."""
    for d in ("d", "bert/scripts", "same/scripts", "new", "other/bert", "this", "that", "both", "none", "mine"):  # fmt: skip
        (where / d).mkdir(parents=True)
    for name in ("t", "old", "late", "later"):
        (where / name).write_text(name)
    for name, text in FILES.items():
        (where / f"{name}.txt").write_text(text)
    this, other = stamp(), "freesurfer-linux-centos7_x86_64-7.2.0"
    (where / "bert/scripts/build-stamp.txt").write_text(f"{other}\n")
    (where / "same/scripts/build-stamp.txt").write_text(f"{this}\n")
    for folder, text in (("this", f"{this}\n"), ("that", f"{other}\n"), ("both", f"{other}\n{this} x\n"), ("none", "")):  # fmt: skip
        (where / folder / "fs-allowed-versions.txt").write_text(text)
        for name in ("bert", "same", "new"):
            (where / folder / name).symlink_to(f"../{name}")
    system = next(x for x in Path("/etc/os-release").read_text().splitlines() if x.startswith("PRETTY_NAME="))  # fmt: skip
    system = system.removeprefix("PRETTY_NAME=").translate({ord(c): None for c in '"()'}).replace(" ", "-")  # fmt: skip
    for folder, text in (("this", f"Rocky-9\n{system}\n"), ("that", "Rocky-9\n"), ("none", "")):
        (where / folder / "fs-allowed-os.txt").write_text(text)


NEWER = ("late", "later")
RULES = [f"{' '.join(filter(None, (r, f'SUBJECTS_DIR={f}')))} --o a{s}" for r, f, s in itertools.product(("", "REQUIRE_FS_MATCH=0", "REQUIRE_FS_MATCH=1", "REQUIRE_FS_MATCH=2", "REQUIRE_FS_MATCH=@V", "REQUIRE_FS_MATCH=x", "REQUIRE_FS_MATCH=x:@V", "REQUIRE_FS_MATCH="), (".", "this", "that", "both", "none"), ("", " --s bert", " --s same", " --s new"))]  # fmt: skip
#: Each script's lines.
LINES: dict[str, list[str]] = {
    "UpdateNeeded": ["", "t", "t old", "t t", "none old", "none none2", "t late", "t old late", "t none", "t none late", "t late none", "t old none old", "t d", "late t", "late later", "d t", "t old old old"],
    "fsr-checkxopts": ["", "none", "d", *(f"{n}.txt" for n in FILES), "plain.txt twice.txt", "@D/twice.txt"],
    "fs-check-os": [f"SUBJECTS_DIR=. {x}" for x in ("", "--help", "-help", "--version", "x-version", "--get", "--get --x", "--x y", "--check x", "--sd", "--v", "--check", "--check --v", "--no-check", "--no-check --v", "--check --no-check --v", "--check --v --sd this", "--check --v --sd that", "--sd none --check --v", "--check --sd this", "--check --sd that", "--check --v --sd nowhere")]
    + ["--check", "--v", *(f"FS_CHECK_OS={v} SUBJECTS_DIR={d} --v" for v in ("0", "1", "2", "") for d in ("this", "that")), "FS_CHECK_OS=0 SUBJECTS_DIR=that --check --v"],
    "fs-check-version": [f"SUBJECTS_DIR=. {x}" for x in ("", "--help", "--version", "--o", "--s bert", "--o a --s nobody", "--o a --x y", "--o a --s sub-version2", "--o a --log my.log --s bert", "--o a --log none/x.log", "--o a --log d", "--o t", "--o a --sd other --s bert", "--o none/x", "--o a --require-match --s bert", "--o a --require-match --no-require-match --s bert")]
    + RULES + ["REQUIRE_FS_MATCH=NotSet SUBJECTS_DIR=this --o a", "REQUIRE_FS_MATCH=NotSet SUBJECTS_DIR=. --o a --s bert", "REQUIRE_FS_MATCH=NotSet SUBJECTS_DIR=. --o a", "REQUIRE_FS_MATCH=1 SUBJECTS_DIR=. --o a --no-require-match --s bert", "PBS_JOBID=7 SLURM_JOB_ID=8 SUBJECTS_DIR=. --o a --log my.log", "SUBJECTS_DIR=. --test"],
}  # fmt: skip


def hide(text: str) -> str:
    """Beside what every script's suite hides: the line of the script's own file, and the self-test's temporary names."""
    text = re.sub(r"(?m)^-rwx.*\n", "", text)
    text = re.sub(r"\S*/tmp\.[A-Za-z0-9]{6}(?:/answer)?", "<answer>", text)
    return re.sub(r"\S*fs-check-version-test-\d+", "<test>", mask(text))


def lines_of(script: str) -> list[str]:
    env = f"FREESURFER_HOME={HERE}/fs TZ=UTC"
    return [f"{env} {x}".replace("@V", stamp()) for x in LINES[script]]


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, NEWER, hide)


def draw_script(rng: np.random.Generator) -> tuple[str, str]:
    """A script and a line for it."""
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    env = f"FREESURFER_HOME={HERE}/fs TZ=UTC"
    match one(*LINES):
        case "UpdateNeeded":
            names = [one("t", "old", "late", "later", "d", "none") for _ in range(rng.integers(1, 5))]  # fmt: skip
            return "UpdateNeeded", f"{env} {' '.join(names)}"
        case "fsr-checkxopts":
            return "fsr-checkxopts", f"{env} {one(*FILES)}.txt"
        case "fs-check-os":
            words = rng.permutation(["--v", one("--check", "--no-check"), f"--sd {one('this', 'that', 'none', '.')}"])[: rng.integers(1, 4)]  # fmt: skip
            return "fs-check-os", f"{env} SUBJECTS_DIR={one('this', 'that', '.')} FS_CHECK_OS={one('0', '1')} {' '.join(words)}"  # fmt: skip
        case _:
            return "fs-check-version", f"{env} {one(*RULES)}".replace("@V", stamp())


def compare_all(script: str, lines: list[str], checks: CheckList) -> None:
    how: Counter[str] = Counter()
    with opened(fill) as at:
        lines = [x.replace(HERE, str(at.where)) for x in lines]
        wrong = compare_lines(script, lines, at, how, mask=hide)
    checks(f"{script}: {len(lines)} lines", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks(f"{script}: how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", f"every option, message and rule of {k}", ("lines", k)) for k in LINES]
    n, seed = (20, 1) if tier == "smoke" else (300, 2)
    return [*out, Case(f"random-{tier}", "random", f"{n} lines drawn", ("random", (n, seed)))]


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "lines":
        compare_all(what, lines_of(what), checks)
        return
    n, seed = what
    rng = np.random.default_rng(seed)
    drawn = [draw_script(rng) for _ in range(n)]
    for script in LINES:
        compare_all(script, [line for s, line in drawn if s == script], checks)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for v in LINES.values())
    return [
        f"**Compared:** {n} chosen lines (every option and message, and every combination of `fs-check-version`'s rule: the variable, the list of versions, the subject's version) and "
        "drawn ones: the exit status, both streams, every file; `fs-check-version --test`, the script's own test of its rule, line for line."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer UpdateNeeded, fsr-checkxopts, fs-check-os and fs-check-version: the clean rooms",
        tool="larmorx freesurfer UpdateNeeded, fsr-checkxopts, fs-check-os, fs-check-version (the clean rooms, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/freesurfer-small-scripts.md`, the open probe's calls and runs of FreeSurfer's scripts, which were never opened.",
        highlights=highlights,
    )  # fmt: skip
