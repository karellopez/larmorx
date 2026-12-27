# SPDX-License-Identifier: Apache-2.0
"""recon-all's recorded calls of a program as cases of its parity suite: the clean room run again on each, by the replay tool
(``python -m larmorx_validation freesurfer-replay``), in a copy of the subject as it was then, against the files FreeSurfer left and against
what it said, as recon-all's log holds it."""

from __future__ import annotations

import json
import re
import shlex
import subprocess
import sys
import tempfile
from collections import Counter
from collections.abc import Callable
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


def same_everywhere(text: str) -> str:
    """The words that tell of the run and not of its work hidden: folders, the machine, times."""
    text = re.sub(r"(?m)^(cwd|cmdline|sysname|hostname|machine|user)\b.*$", r"\1 *", text)
    return re.sub(r"(?:/[^\s/]+)+/subjects(?=[/\s])", "<SUBJECTS>", text)


def logged(head: str, step: str) -> str | None:
    """What FreeSurfer's program said in a recorded step (both streams, as recon-all's log holds them); None: called by a script, whose
    log does not tell its steps apart."""
    from larmorx_validation.freesurfer.recording import Recording

    ws = workspace()
    assert ws is not None
    where = ws / RUNS / head
    called = " ".join(Recording(where).step(int(step)).argv)
    log = "".join(
        p.read_text(encoding="utf-8", errors="replace")
        for p in sorted(where.glob("subjects/*/scripts/recon-all.log"))
    )
    found = re.search(rf"(?m)^ ?(?:/\S*/)?{re.escape(called)} *$", log)
    return log[found.end() + 1 :].split("@#@FSTIME", 1)[0] if found else None


def unlike(out: str, err: str, log: str) -> str:
    """The first line in which two streams and the log that holds both part (their lines in any order between the two); empty: none."""
    err = "".join(
        x for x in err.splitlines(True) if not x.startswith("larmorx: upstream defect")
    ).replace("\0", "")
    mine, theirs = Counter((out + err).split("\n")), Counter(log.replace("\0", "").split("\n"))
    blank = {
        "": max(mine[""], theirs[""])
    }  # (where two streams meet in a log a line's end is lost)
    mine.update(blank), theirs.update(blank)
    more, less = (mine - theirs) - Counter({"": 9**9}), (theirs - mine) - Counter({"": 9**9})
    if not more and not less:
        return ""
    # (standard output may stand inside a line of the other stream: each of its lines is taken out of the log, and the rest is that stream)
    rest, at, first = log.replace("\0", ""), 0, ""
    for line in out.splitlines(True):
        if line.strip():
            k = rest.find(line, at)
            if k < 0:
                first = f"{line!r} / {next(iter(less), '')!r}"
                break
            rest, at = rest[:k] + rest[k + len(line) :], k
    if first or rest.replace("\n", "") == err.replace("\n", ""):
        return first
    return f"{next(iter(more), '')!r} / {next(iter(less), '')!r}"


#: How a replay's numbers may be near the recorded ones: by the largest difference, or by the share of them that differ at all.
DIFFERENCE, SHARE = "largest difference", "share of the numbers that differ"


def farthest(report: Path, how: str) -> float | None:
    """How far a replay's numbers are from the recorded ones, 0 where every file is identical; none for a file that differs otherwise."""
    if not report.exists():
        return None
    far = 0.0
    for file in json.loads(report.read_text(encoding="utf-8"))[0]["files"]:
        if file["verdict"] == "identical":
            continue
        largest = re.search(r"differ, (?:numbers )?by at most ([0-9.e+-]+)", file["detail"])
        share = re.search(r"(\d+) of (\d+) (?:lines )?differ", file["detail"])
        if not largest or not share:
            return None
        if how == DIFFERENCE:
            far = max(far, float(largest[1].rstrip(".;")))
        else:
            far = max(far, int(share[1]) / int(share[2]))
    return far


def run(
    program: str,
    case: Case,
    checks: CheckList,
    mask: Callable[[str], str] = same_everywhere,
    near: tuple[str, float] | None = None,
    corrected: Callable[[str], str] = str,
) -> None:
    """Each recorded call in both modes: every file FreeSurfer left, what tells of the run itself aside, and every line it said (``mask``
    hides what differs from run to run). ``near``: by default how many numbers may differ, or how far (correctly rounded functions give other last digits);
    ``corrected``: the lines that larmorx corrects by default, hidden there."""
    _, head, threads, _ = case.payload
    which = steps(head, program)[: case.payload[3]]
    # (the package that is tested, whatever the replay tool's environment holds)
    package = Path(larmorx.__file__).resolve().parents[1]
    logs = {step: logged(head, step) for step in which}
    for mode in ("fix", "reproduce"):
        wrong, said, far = [], [], 0.0
        hide = (lambda t: corrected(mask(t))) if mode == "fix" else mask
        for step in which:
            command = shlex.join(["env", f"PYTHONPATH={package}", sys.executable, "-m", "larmorx", "--n-threads", str(threads), "--implementation", "clean-room", "--upstream-defects", mode, "freesurfer"])  # fmt: skip
            with tempfile.TemporaryDirectory(prefix="lx-replay-") as d:
                streams = Path(d) / "out", Path(d) / "err"
                command = shlex.join(["sh", "-c", f'"$@" > {streams[0]} 2> {streams[1]}', "sh", *shlex.split(command)])  # fmt: skip
                done = subprocess.run([*TOOL, "run", head, step, "--threads", str(threads), "--command", command, "--work", str(Path(d) / "work"), "--json", str(Path(d) / "report")], capture_output=True, text=True)  # fmt: skip
                off = farthest(Path(d) / "report", near[0]) if near and mode == "fix" else None
                texts = [hide(same_everywhere(s.read_text(encoding="utf-8", errors="replace"))) if s.exists() else "" for s in streams]  # fmt: skip
            if near and off is not None and off <= near[1]:
                far = max(far, off)
            elif "REPLAY 1 of 1 reproduced" not in done.stdout:
                wrong.append(f"step {step}: {(done.stdout + done.stderr)[-300:]}")
            log = logs[step]
            if log is not None and (first := unlike(*texts, hide(same_everywhere(log)))):
                said.append(f"step {step}: {first}")
        checks(f"{len(which)} calls of recon-all, {mode}", bool(which) and not wrong, detail="; ".join(wrong)[:1500])  # fmt: skip
        if near and mode == "fix":
            checks("the default's numbers", True, metric=near[0], value=far, threshold=near[1])
        told = sum(v is not None for v in logs.values())
        checks(f"{told} calls' lines in recon-all's log, {mode}", not said, detail="; ".join(said)[:1500])  # fmt: skip
