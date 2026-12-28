# SPDX-License-Identifier: Apache-2.0
"""The cases of a FreeSurfer replica's record, one entry a comparison, for the documentation
site's case explorer (:mod:`larmorx_validation.evidence`): recon-all's recorded steps replayed, and
the command lines of a program's probe beside FreeSurfer's own program.

Each entry: ``id``, ``category``, ``description``, ``command``, ``outcome`` (pass, both-error,
expected-divergence, fail), ``verdict`` (the site's taxonomy), ``checks`` and ``reason``."""

from __future__ import annotations

import re
import statistics
from collections.abc import Iterable
from pathlib import Path, PurePath

VERDICT = {"pass": "bit-identical", "both-error": "both-reject", "expected-divergence": "divergence", "corrected": "d13", "fail": "open"}  # fmt: skip


def command(program: str, args: Iterable[str]) -> str:
    """A command line without the folders it ran in."""
    return " ".join([program, *(PurePath(a).name if a.startswith("/") else a for a in args)])


def entry(cid: str, category: str, description: str, cmd: str, outcome: str, checks: str, reason: str) -> dict:  # fmt: skip
    return {"id": cid, "category": category, "description": description, "command": cmd,
            "outcome": outcome, "verdict": VERDICT[outcome], "checks": checks, "reason": reason}  # fmt: skip


def recorded(
    steps: list[dict], what: dict[str, tuple[str, str]], corrected: str = ""
) -> list[dict]:
    """recon-all's recorded steps (``run``, ``step``, ``mode``, ``verdict``), one case a step.
    ``what``: the step's kind ("1st", ...; :func:`kinds`) -> (description, command); a run with other steps of the
    same places: "<run>/1". ``corrected``: the defect whose correction ``fix`` shows where ``reproduce`` alone is FreeSurfer's."""
    out = []
    for run, step in sorted({(s["run"], s["step"]) for s in steps}):
        of = [s for s in steps if (s["run"], s["step"]) == (run, step)]
        good = [s["mode"] for s in of if s["verdict"] == "reproduced"]
        kind = kinds(steps)[(run, step)]
        text, cmd = what.get(f"{run}/{kind}") or (what[kind] if kind in what else what[""])
        ok = len(good) == len(of)
        fixed = bool(corrected) and not ok and good == ["reproduce"]
        modes = " and in ".join(f"`{m}`" for m in dict.fromkeys(s["mode"] for s in of))
        reason = (
            f"the recorded file's values and header, every byte but the command line it keeps, and the exit status, in {modes}"
            if ok
            else f"the recorded file's values and header, every one, in `reproduce`; the default corrects {corrected}"
            if fixed
            else "not reproduced: "
            + ", ".join(f"`{s['mode']}`" for s in of if s["mode"] not in good)
        )
        out.append(
            entry(
                f"{run}/{step}",
                "recon-all",
                text,
                cmd,
                "pass" if ok else "corrected" if fixed else "fail",
                f"{len(good)}/{len(of)}",
                reason,
            )
        )
    return out


#: A step's line in the replay tool's text (``freesurfer-replay run``).
STEP = re.compile(
    r"^(\S+) (\S+) \((\w+), (\d+) threads?\): (\w+); exit (\d+) recorded, (\d+) replayed; "
    r"([\d.]+) s recorded, ([\d.]+) s now$",
    re.M,
)


def recorded_steps(texts: dict[str, Path]) -> list[dict]:
    """Each recorded step of each mode's replay (``mode`` -> the replay tool's text): its run, name and verdict."""
    return [
        {"run": m[1], "step": m[2], "mode": mode, "verdict": m[5].lower()}
        for mode, path in texts.items()
        for m in STEP.finditer(path.read_text(encoding="utf-8"))
    ]


def probe_cases(program: str, probes: list[dict], memory: tuple[str, ...]) -> list[dict]:
    """The command lines of a volume program's open probe (``compare.py``'s rows: ``case``, ``args``, ``folder``,
    ``official_exit``, each mode's ``notices`` and ``differ``), one case each. ``memory``: the defects by which FreeSurfer
    reads or writes memory it does not own, so that a case that names one is counted, not compared."""
    out = []
    for p in probes:
        for r in p["rows"]:
            rep, fix, v = r["reproduce"], r["fix"], r["verdict"]
            ids = ", ".join(x for x in rep["notices"] if x in memory)
            if v["reproduce"].endswith("skip"):
                outcome, why = "expected-divergence", f"FreeSurfer reads or writes memory it does not own ({ids}): its answer is not one to compare"  # fmt: skip
            elif rep["differ"]:
                outcome, why = "fail", "; ".join(rep["differ"])[:240]
            else:
                outcome = "both-error" if r["official_exit"] else "pass"
                why = "FreeSurfer's exit status, lines and files, every one, in `reproduce`"
                why += "; in `fix` the same" if not fix["differ"] else f"; in `fix` the corrections it names: {', '.join(fix['notices'])}"  # fmt: skip
            what = f"a recorded head ({r['folder']})" if r["case"] >= 1000 else f"a made-up head (seed {p['seed']})"  # fmt: skip
            args = [a if len(a) < 60 else f"{a[:8]}…({len(a)} letters)" for a in r["args"]]
            out.append(entry(f"options/{p['seed']}-{r['case']:03d}", "options", what, command(program, args), outcome,
                             "0/1" if outcome == "fail" else "1/1", why))  # fmt: skip
    return out


def black_box(program: str, rows: list[dict], what: dict[str, str]) -> list[dict]:
    """The command lines of an open probe (``blackbox.py --json``'s rows), one case each. ``what``: the probe's kinds of
    inputs in words ("" for the others)."""
    out = []
    for r in rows:
        rep, fix = r["reproduce"], r.get("fix") or r["reproduce"]
        ids = ", ".join(dict.fromkeys(re.findall(r"FS-\d+", " ".join(map(str, fix["notices"])))))
        ok = rep["verdict"] == "SAME"
        crash = r["exit"] in (134, 136, 139) or r["exit"] < 0
        outcome = "fail" if not ok else "corrected" if crash and fix["differ"] else "both-error" if r["exit"] else "pass"  # fmt: skip
        why = "FreeSurfer's exit status, lines and files, every one, in `reproduce`"
        why += f"; in `fix` the corrections it names: {ids}" if fix["differ"] and ids else "; in `fix` the same" if not fix["differ"] else "; `fix` says what it corrects"  # fmt: skip
        args = [a if len(a) < 60 else f"{a[:8]}…({len(a)} letters)" for a in r["args"]]
        out.append(entry(f"options/{r['case']}", "options", what.get(r["inputs"], what[""]), command(program, args), outcome,
                         "1/1" if ok else "0/1", why if ok else "; ".join(rep["differ"])[:240]))  # fmt: skip
    return out


def kinds(steps: list[dict]) -> dict[tuple[str, str], str]:
    """Each recorded step's place among its run's steps of the program: "1", "2", ..."""
    out = {}
    for run in {s["run"] for s in steps}:
        for k, step in enumerate(sorted({s["step"] for s in steps if s["run"] == run}), 1):
            out[(run, step)] = str(k)
    return out


def speed_rows(
    per: dict[tuple[str, str, int], dict], labels: dict[str, str], steps: list[dict]
) -> list[dict]:
    """The record's speed rows: ``per[(run, step, threads)]`` the seconds of each side
    (``freesurfer``, ``port`` and, when it ran, ``base``: the clean room), as medians. ``steps``: every recorded step of the
    program, which gives a timed one its place in its run ("1", ...: ``labels``)."""
    out = []
    order = kinds(steps)
    for run, step in sorted({(r, s) for r, s, _t in per}):
        th = {}
        for (r, s, t), row in sorted(per.items()):
            if (r, s) != (run, step):
                continue
            th[str(t)] = {"runs": len(row["port"]), "official_s": round(statistics.median(row["freesurfer"]), 2),
                          "port_s": round(statistics.median(row["port"]), 2)}  # fmt: skip
            if row.get("base"):
                th[str(t)]["clean_s"] = round(statistics.median(row["base"]), 2)
            if row.get("recorded"):  # FreeSurfer's one run is the recorded one
                th[str(t)]["recorded"] = True
        out.append({"head": run, "step": step, "threads": th, "clean_room": any("clean_s" in x for x in th.values()),
                    "label": f"{labels.get(order[(run, step)], step)}, {re.sub(r'-(classic|v8).*$', '', run)}"})  # fmt: skip
    return out


def check_log(
    log: str, args: dict[str, list[str]], program: str, what: str, port_only: str
) -> list[dict]:
    """The command lines of a probe's log (a program's ``check.py``: ``<name>: SAME (exit 0, 2 files)``, ``port only``
    or ``DIFFERS``), one case each. ``args``: a case's arguments; ``what``: what the probe's inputs are; ``port_only``: why a
    case has no run of FreeSurfer's to compare."""
    out = []
    for line in log.splitlines():
        m = re.match(
            r"^(\S+): (SAME \(exit (\d+), (\d+) files\)|port only, exit (\d+)|DIFFERS:? ?(.*))",
            line,
        )
        if not m or m[1] not in args:
            continue
        checks = "1/1"
        if m[2].startswith("SAME"):
            n = int(m[4])
            outcome = "both-error" if int(m[3]) else "pass"
            files = (
                f"and the {n} file{'' if n == 1 else 's'} it writes" if n else "(it writes no file)"
            )
            why = f"FreeSurfer's exit status and lines {files}, every one, in `reproduce`"
        elif m[2].startswith("port only"):
            outcome, checks, why = "expected-divergence", "0/0", port_only
        else:
            outcome, checks, why = "fail", "0/1", m[6][:240]
        cmd = command(program, [a if len(a) < 60 else f"{a[:8]}…({len(a)} letters)" for a in args[m[1]]])  # fmt: skip
        out.append(entry(f"options/{m[1]}", "options", what, cmd, outcome, checks, why))
    return out


def speed_lines(rows: list[dict]) -> list[str]:
    """The record's speed, a line a call."""
    out = []
    for s in rows:
        parts = [
            f"{t} thread{'s' if t != '1' else ''}: FreeSurfer {v['official_s']} s, larmorx {v['port_s']} s"
            + (f", the clean room {v['clean_s']} s" if "clean_s" in v else "")
            + (
                f" ({v['runs']} runs of each port, FreeSurfer's own recorded one)"
                if v.get("recorded")
                else f" ({v['runs']} runs each)"
            )
            for t, v in s["threads"].items()
        ]
        out.append(f"- {s['label']}: " + "; ".join(parts) + ".")
    return out


def speed_from(files: Iterable, labels: dict[str, str], steps: list[dict]) -> list[dict]:
    """:func:`speed_rows` of ``time_steps.py``'s JSON files."""
    import json

    # (a file may hold several programs' steps: those of ``steps`` count)
    of = {(s["run"], s["step"]) for s in steps}
    per = {}
    for f in files:
        for r in json.loads(f.read_text(encoding="utf-8")):
            if (r["run"], r["step"]) in of:
                per[(r["run"], r["step"], int(r["threads"]))] = r
    return speed_rows(per, labels, steps)
