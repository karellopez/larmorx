# SPDX-License-Identifier: Apache-2.0
"""Which of larmorx's corrections move a recon-all: every recorded step made again from FreeSurfer's own inputs.

    python -P corrections.py run <recording> <folder> --larmorx <larmorx-freesurfer> [--steps N ...] [--threads 2]
    python -P corrections.py report <folder> [--all]

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replicas).

A whole run with the default (``whole_stream.py``) says how far the finished head moves, but from the first step that differs on every step
has other inputs than FreeSurfer's. Here each step is replayed alone (``freesurfer-replay``: its inputs the recording's) twice: with
``--upstream-defects fix --rounding original``, where only the corrections of FreeSurfer's defects are left, and with the default, where the
exponentials, sines and the like are also rounded exactly in most programs. A step whose files are the recording's in the first is moved by no
correction. The report names, for the others, the files and the defects that the program said it corrected.

``--short`` makes the default first and the corrections alone only where the default gives other files than the recording.

A step's folder is removed after its comparison; a step found in <folder> is not made again. Left out: ``talairach_avi`` (larmorx has no
replica), the plain copies of ``-long`` and, unless named with ``--steps``, ``mri_ca_register`` (40 minutes; its record has the default on six heads: the recording's files).
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import stat
import subprocess
import sys
from pathlib import Path

ROUNDINGS = {"original": "the corrections alone", "auto": "the default"}
#: the steps of a recording that are no replica's: the clean room's Talairach step, the copies `-long` makes, the recorder's last entry
NOT_LARMORX = ("talairach_avi", "cp", "final")
#: what a comparison says of a file that is FreeSurfer's
SAME = ("identical", "provenance", "log", "varies")
NOTICE = re.compile(r"upstream defect ([A-Z]+-\d+) \([^)]*\) corrected")


def steps(recording: str) -> list[tuple[int, str]]:
    p = subprocess.run([sys.executable, "-m", "larmorx_validation", "freesurfer-replay", "steps", recording],
                       check=True, capture_output=True, text=True, encoding="utf-8")  # fmt: skip
    rows = (line.split() for line in p.stdout.splitlines())
    return [(int(r[0]), r[1]) for r in rows if len(r) > 1 and r[0].isdigit()]


def run(a: argparse.Namespace) -> int:
    folder = a.folder.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for n, program in steps(a.recording):
        if program in NOT_LARMORX or (
            n not in a.steps if a.steps else program == "mri_ca_register"
        ):
            continue
        for rounding in reversed(ROUNDINGS) if a.short else ROUNDINGS:
            out = folder / f"{n}-{rounding}.json"
            if out.is_file():
                continue
            held = folder / f"{n}-auto.json"
            if a.short and rounding == "original" and unmoved(held):
                continue  # (nothing moved it)
            work, said = folder / f"work-{n}-{rounding}", folder / "said.txt"
            shutil.rmtree(work, ignore_errors=True)
            said.unlink(missing_ok=True)
            # the program with its standard error kept beside: the notices of the defects corrected
            script = folder / "port.sh"
            script.write_text(
                f'#!/bin/sh\n"{a.larmorx.resolve()}" --n-threads {a.threads} --rounding {rounding} '
                f'--upstream-defects fix freesurfer "$@" 2>"{said}"\ns=$?\ncat "{said}" >&2\nexit $s\n',
                encoding="utf-8",
            )
            script.chmod(script.stat().st_mode | stat.S_IXUSR)
            subprocess.run([sys.executable, "-m", "larmorx_validation", "freesurfer-replay", "run", a.recording, str(n),
                            "--threads", str(a.threads), "--work", str(work), "--json", str(work) + ".json",
                            "--command", f"{script} {{program}}"], check=False, stdout=subprocess.DEVNULL)  # fmt: skip
            result = json.loads(Path(f"{work}.json").read_text(encoding="utf-8"))[0]
            text = said.read_text(encoding="utf-8", errors="replace") if said.is_file() else ""
            result["corrected"] = sorted(set(NOTICE.findall(text)))
            out.write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
            Path(f"{work}.json").unlink()
            shutil.rmtree(work, ignore_errors=True)
            print(f"{n} {program} {rounding}: {result['verdict']}", flush=True)
    print("CORRECTIONS-DONE", flush=True)
    return 0


def unmoved(made: Path) -> bool:
    result = json.loads(made.read_text(encoding="utf-8")) if made.is_file() else None
    result = result[0] if isinstance(result, list) else result
    return result is not None and differing(result) == "the recording's"


def differing(result: dict) -> str:
    """The files of a step that are not the recording's, with the comparison's words."""
    out = []
    for f in result["files"]:
        if f["verdict"] not in SAME:
            m = re.search(r"(\d+) of (\d+) differ, by at most (\S+)", f["detail"])
            how = f" ({int(m[1]):,} of {int(m[2]):,} values, by at most {m[3]})" if m else ""
            if m and f["path"].endswith(".annot"):  # (a label's value is its colour)
                how = f" ({m[1]} of {int(m[2]):,} vertices)"
            out.append(f"`{f['path']}`{how}")
    more = f", {len(out) - 3} more" if len(out) > 3 else ""
    return (", ".join(out[:3]) + more) or "the recording's"


def report(a: argparse.Namespace) -> int:
    held: dict[int, dict[str, dict]] = {}
    for p in a.folder.glob("*-*.json"):
        n, rounding = p.stem.split("-", 1)
        if n.isdigit() and rounding in ROUNDINGS:
            made = json.loads(p.read_text(encoding="utf-8"))
            # (freesurfer-replay's own reports are lists of one)
            held.setdefault(int(n), {})[rounding] = made[0] if isinstance(made, list) else made
    print(
        "| Step | Program | With the corrections alone | Its notices | With the default |\n|---|---|---|---|---|"
    )
    same = dict.fromkeys(ROUNDINGS, 0)
    for n, by in sorted(held.items()):
        words = {r: differing(by[r]) if r in by else "not made" for r in ROUNDINGS}
        if "original" not in by and words["auto"] == "the recording's":
            words["original"] = "the recording's"  # (`--short`: the default moves nothing)
        for r in ROUNDINGS:
            same[r] += words[r] == "the recording's"
        if a.all or any(w != "the recording's" for w in words.values()):
            program = next(iter(by.values()))["step"].split("-", 1)[1]
            ids = ", ".join(
                i for i in by.get("original", {}).get("corrected", []) if i.startswith("FS-")
            )
            print(f"| {n} | `{program}` | {words['original']} | {ids} | {words['auto']} |")
    total = len(held)
    print(
        "\n"
        + "; ".join(
            f"with {ROUNDINGS[r]}, {same[r]} of {total} steps give the recording's files"
            for r in ROUNDINGS
        )
    )
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = p.add_subparsers(required=True)
    r = sub.add_parser("run")
    r.add_argument("recording")
    r.add_argument("folder", type=Path)
    r.add_argument("--larmorx", type=Path, required=True)
    r.add_argument("--steps", type=int, nargs="+", default=[])
    r.add_argument("--threads", type=int, default=2)
    r.add_argument("--short", action="store_true",
                   help="the default first; the corrections alone only for a step the default moves")  # fmt: skip
    r.set_defaults(func=run)
    e = sub.add_parser("report")
    e.add_argument("folder", type=Path)
    e.add_argument("--all", action="store_true", help="every step, not only those that move")
    e.set_defaults(func=report)
    a = p.parse_args()
    return a.func(a)


if __name__ == "__main__":
    raise SystemExit(main())
