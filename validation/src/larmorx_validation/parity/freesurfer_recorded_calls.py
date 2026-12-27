# SPDX-License-Identifier: Apache-2.0
"""recon-all's recorded calls of a program as cases of its parity suite: the clean room run again on each, by the replay tool
(``python -m larmorx_validation freesurfer-replay``), in a copy of the subject as it was then, against the files FreeSurfer left."""

from __future__ import annotations

import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

import larmorx
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.harness import Case, CheckList

TOOL = [sys.executable, "-m", "larmorx_validation", "freesurfer-replay"]
RUNS = "oracles/freesurfer-8.2.0/runs"


def heads() -> list[str]:
    """The recorded heads of the classic stream."""
    ws = workspace()
    folder = ws / RUNS if ws else None
    if folder is None or not folder.is_dir():
        return []
    return sorted(p.name for p in folder.iterdir() if p.name.endswith("-classic"))


def cases(tier: str, first: int | None = None) -> list[Case]:
    """A case a head, on 1 to 8 threads, with the ``first`` calls of the program or all of them; the smoke tier: one call of the first head."""
    named = heads()
    few = tier == "smoke"
    what = "recon-all's calls on a recorded head"
    threads = [2, 1, 4, 3, 8]
    return [
        Case(
            f"recorded-{h}", "recorded", what, ("recorded", h, threads[k % 5], 1 if few else first)
        )
        for k, h in enumerate(named[:1] if few else named)
    ]


def steps(head: str, program: str) -> list[str]:
    said = subprocess.run([*TOOL, "steps", head], capture_output=True, text=True, check=True).stdout
    rows = [line.split() for line in said.splitlines()]
    return [r[0] for r in rows if len(r) > 1 and r[1] == program]


def run(program: str, case: Case, checks: CheckList) -> None:
    """Each recorded call in both modes: every file FreeSurfer left, what tells of the run itself aside."""
    _, head, threads, _ = case.payload
    which = steps(head, program)[: case.payload[3]]
    # (the package that is tested, whatever the replay tool's environment holds)
    package = Path(larmorx.__file__).resolve().parents[1]
    for mode in ("fix", "reproduce"):
        wrong = []
        for step in which:
            command = shlex.join(["env", f"PYTHONPATH={package}", sys.executable, "-m", "larmorx", "--n-threads", str(threads), "--implementation", "clean-room", "--upstream-defects", mode, "freesurfer"])  # fmt: skip
            with tempfile.TemporaryDirectory(prefix="lx-replay-") as d:
                done = subprocess.run([*TOOL, "run", head, step, "--threads", str(threads), "--command", command, "--work", str(Path(d))], capture_output=True, text=True)  # fmt: skip
            if "REPLAY 1 of 1 reproduced" not in done.stdout:
                wrong.append(f"step {step}: {(done.stdout + done.stderr)[-300:]}")
        checks(f"{len(which)} calls of recon-all, {mode}", bool(which) and not wrong, detail="; ".join(wrong)[:1500])  # fmt: skip
