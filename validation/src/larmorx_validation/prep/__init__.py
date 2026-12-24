# SPDX-License-Identifier: Apache-2.0
"""larmorprepx against the recorded fMRIPrep runs, step by step (docs/larmorprepx/comparison.md).

``python -m larmorx_validation prep --run ds005003-sub-RS001`` runs larmorprepx's functions on
fMRIPrep's own input of each step and prints one table. ``--between`` compares instead the two
recordings of one participant: fMRIPrep's own spread; ``--beside`` shows it beside each result. The steps are in :mod:`.steps`, the
measures in :mod:`.measure`.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import tempfile
import time
import traceback
import warnings
from collections.abc import Sequence
from dataclasses import asdict, dataclass, field, replace
from pathlib import Path
from typing import Any

__all__ = ["Row", "add_arguments", "beside", "between", "cmd", "run_step", "table"]


@dataclass(frozen=True)
class Row:
    """One result of one step."""

    run: str
    step: str
    result: str
    verdict: str
    text: str
    seconds: float | None = None
    numbers: dict[str, Any] = field(default_factory=dict)
    #: fMRIPrep against itself: the participant's two recordings, where there are two.
    own: str = ""


def run_step(run: Any, step: Any, settings: Any, folder: Path) -> list[Row]:
    """larmorprepx's function of ``step`` on ``run``'s recorded input, against its record."""
    from larmorx_validation.prep.measure import compare

    recorded = step.recorded(run)
    if not recorded:
        return []
    folder.mkdir(parents=True)
    start = time.perf_counter()
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            ours = step.ours(run, settings, folder)
    except Exception as exc:
        traceback.print_exc()
        return [Row(run.short, step.name, "-", "FAILED", f"{type(exc).__name__}: {exc}")]
    seconds = time.perf_counter() - start
    rows = []
    for name, reference in recorded.items():
        d = compare(name.removeprefix("standard "), reference, ours[name])
        rows.append(Row(run.short, step.name, name, d.verdict, d.text, seconds, d.numbers))
    return rows


def between(first: Any, second: Any, step: Any) -> list[Row]:
    """The two recordings of one participant: fMRIPrep against itself."""
    from larmorx_validation.prep.measure import compare

    a, b = step.recorded(first), step.recorded(second)
    rows = []
    for name in a:
        d = compare(name.removeprefix("standard "), a[name], b[name])
        rows.append(Row(first.short, step.name, name, d.verdict, d.text, None, d.numbers))
    return rows


def _gap(numbers: dict[str, Any]) -> float:
    """One number that is larger the further two results are apart."""
    if "mean_mm" in numbers:
        return float(numbers["mean_mm"])
    if numbers.get("dice") is not None:
        return 1 - min([numbers["dice"], *numbers.get("dice_labels", {}).values()])
    return 1 - float(numbers.get("ncc", 0.0))


def beside(row: Row, own: Row) -> Row:
    """``row`` with fMRIPrep's own spread; a result beyond PLAN.md §11.3's limits that is no
    further from fMRIPrep than fMRIPrep's second recording is "as fMRIPrep's own"."""
    verdict = row.verdict
    if verdict == "BEYOND" and _gap(row.numbers) <= _gap(own.numbers):
        verdict = "as its own"
    return replace(row, verdict=verdict, own=own.text)


def table(rows: Sequence[Row]) -> str:
    """The rows as a Markdown table."""
    lines = [
        "| Run | Step | Result | Verdict | Difference | fMRIPrep against itself | Time |",
        "|---|---|---|---|---|---|---:|",
    ]
    last = None
    for r in rows:
        head = (r.run, r.step)
        run, step = head if head != last else ("", "")
        seconds = "" if r.seconds is None or head == last else f"{r.seconds:.0f} s"
        text, own = (t.replace("|", "\\|") for t in (r.text, r.own))
        cells = (run, step, r.result, r.verdict, text, own, seconds)
        lines.append("| " + " | ".join(cells) + " |")
        last = head
    return "\n".join(lines) + "\n"


def add_arguments(p: argparse.ArgumentParser) -> None:
    p.add_argument("--run", nargs="+", default=[], help="recorded runs, or 'all'")
    p.add_argument("--steps", nargs="+", help="steps (default: all but the long ones); 'all'")
    p.add_argument("--list", action="store_true", help="list the steps and stop")
    p.add_argument(
        "--between",
        action="store_true",
        help="compare the two recordings of each participant instead (fMRIPrep's own spread)",
    )
    p.add_argument(
        "--beside",
        action="store_true",
        help="show fMRIPrep's own spread beside each result, where the participant was recorded twice",
    )
    p.add_argument("--implementation", choices=("replica", "clean-room"), default="replica")
    p.add_argument("--upstream-defects", choices=("reproduce", "fix"), default="reproduce")
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--keep", help="keep larmorprepx's files in this folder")
    p.add_argument(
        "--report", nargs="+", help="run nothing: write the record from these --json files"
    )
    p.add_argument("--out", default="docs/validation", help="the folder of --report's record")
    p.add_argument("--json", help="add the rows, with every number, to this file (one per line)")


def cmd(args: argparse.Namespace) -> int:
    from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings, Versions
    from larmorx_validation.environment import _git_commit
    from larmorx_validation.prep.record import Recorded, again, all_runs
    from larmorx_validation.prep.steps import STEPS

    names = [s.name for s in STEPS]
    if args.list:
        for s in STEPS:
            print(f"{s.name:20} {s.covers}{' (long)' if s.long else ''}")
        return 0
    if args.report:
        from larmorx_validation.prep.report import write

        print(write([Path(f) for f in args.report], Path(args.out)))
        return 0
    wanted = args.steps or [s.name for s in STEPS if not s.long]
    wanted = names if wanted == ["all"] else wanted
    if unknown := set(wanted) - set(names):
        raise SystemExit(f"unknown steps {sorted(unknown)}: {', '.join(names)}")
    reproduce = args.upstream_defects == "reproduce"
    settings = Settings(
        implementation=args.implementation,
        upstream_defects=args.upstream_defects,
        n_threads=args.threads,
        versions=FMRIPREP_25_2_6 if reproduce else Versions(),
    )
    commit = os.environ.get("LARMORX_COMMIT") or _git_commit(Path(__file__).parents[4])
    rows: list[Row] = []
    kept = Path(args.keep).absolute() if args.keep else None
    scratch = kept or Path(tempfile.mkdtemp(prefix="larmorprepx-"))
    try:
        for name in all_runs() if args.run == ["all"] else args.run:
            run = Recorded(name)
            for step in (s for s in STEPS if s.name in wanted):
                if args.between:
                    other = again(run.name)
                    new = between(run, Recorded(other), step) if other else []
                else:
                    folder = scratch / f"{run.short}-{step.name}"
                    shutil.rmtree(folder, ignore_errors=True)
                    new = run_step(run, step, settings, folder)
                    if args.beside and (other := again(run.name)) and new:
                        own = {r.result: r for r in between(run, Recorded(other), step)}
                        new = [beside(r, own[r.result]) if r.result in own else r for r in new]
                    if kept is None:
                        shutil.rmtree(folder, ignore_errors=True)
                rows += new
                for r in new:
                    print(
                        f"{r.run} {r.step} {r.result}: {r.verdict}: {r.text}"
                        + (f" [own: {r.own}]" if r.own else ""),
                        flush=True,
                    )
                if args.json and new:
                    mode = (
                        "between"
                        if args.between
                        else f"{args.implementation} {args.upstream_defects}"
                    )
                    with open(args.json, "a", encoding="utf-8") as f:
                        for r in new:
                            f.write(
                                json.dumps({"mode": mode, **asdict(r)}, default=str) + os.linesep
                            )
    finally:
        if kept is None:
            shutil.rmtree(scratch, ignore_errors=True)
    print()
    print(table(rows))
    return 1 if any(r.verdict == "FAILED" for r in rows) else 0
