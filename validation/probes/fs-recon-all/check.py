# SPDX-License-Identifier: Apache-2.0
"""recon-all and its helpers against FreeSurfer 8.2.0's official programs, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's example and names its defects).

Takes a set of cases from larmorx-freesurfer-recon's example ``fs_recon_probe``
(``crates-freesurfer/larmorx-freesurfer-recon/tests/fs_recon/cases.rs``), writes each case's folder
twice, runs the official program in one (its own ``/tmp``, a clean environment, the C locale, UTC;
``FREESURFER_HOME`` a stand-in whose ``bin`` and ``python`` are the reference installation's) through
the oracle-output cache (never stored: the outputs hold the run's clock, process numbers and
temporary names), the port in the other, in both modes, and compares the canonical texts the example
makes of each run (status, both streams, every file). ``reproduce`` must give FreeSurfer's;
the default may differ only where the port names a defect. Prints the SHA-256 the recorded test holds.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-recon-all/check.py helpers \\
        [--only 3,7] [--show] [--jobs 4] [--json out.json]
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

RELEASE = REPO / "crates-freesurfer" / "target" / "release"
EXAMPLE = RELEASE / "examples" / "fs_recon_probe"
PORT = RELEASE / "larmorx-freesurfer"
NEVER = "the outputs hold the run's clock, process numbers and temporary names"


def status_of(rc: int | None) -> int:
    """An exit status as the shell reports it (a signal n as 128 + n; a time-out as 124)."""
    if rc is None:
        return 124
    return 128 - rc if rc < 0 else rc


def example(*args: str) -> str:
    env = dict(os.environ, FS_RECON_PROBE_BIN=str(workspace() / FS_HOME / "bin"))
    return subprocess.run(
        [str(EXAMPLE), *args], check=True, capture_output=True, text=True,
        errors="surrogateescape", env=env,
    ).stdout  # fmt: skip


def modes(d: Path) -> list[str]:
    """Every file and folder of a run (not the installation's) with its mode; a link without."""
    rows = []
    for top, folders, files in os.walk(d):
        if Path(top) == d:
            folders[:] = [f for f in folders if f not in ("fsh", "tmp")]
        for name in sorted(folders + files):
            p = Path(top) / name
            # (the script's copy of itself is a line of text in the port)
            if not p.is_symlink() and name != "recon-all.local-copy":
                # (an edited transform is kept under the run's date)
                shown = re.sub(r"(talairach\.xfm\.)\d{10}$", r"\1<date>", str(p.relative_to(d)))
                rows.append(f"{p.stat().st_mode & 0o7777:o} {shown}")
    return sorted(rows)


def stand_ins(top: Path, real: Path) -> Path:
    """A folder of programs that play recon-all's (tests/fs_recon/stand_in.rs), for the official script;
    asked for their version, they are the real ones."""
    to = top / "stand-ins"
    to.mkdir()
    for prog in example("stand-ins").split():
        f = to / prog
        f.write_text(
            f'#!/bin/bash\ncase "$1" in -all-info|-version|--version) exec -a {prog} {real / prog} "$@";; esac\n'
            f'exec {EXAMPLE} stand-in {prog} "$@"\n'
        )
        f.chmod(0o755)
    return to


def timing_lines(out: bytes) -> list[str]:
    """fs_time's lines (left out of the canonical text), their figures aside."""
    rows = []
    for line in out.decode(errors="replace").splitlines():
        if line.startswith(("@#@FSTIME", "@#@FSLOADPOST")):
            w = line.split()
            rows.append(" ".join([w[0], *w[2:5]]))
        elif line.startswith("Command exited with non-zero status "):
            rows.append(line)
    return rows


def side(
    name: str, case: dict, root: Path, mode: str, uname: str
) -> tuple[str, list[str], list[str], list[str]]:
    """One side of a case in a fresh folder: its canonical text, the port's notices, fs_time's lines, the
    modes of its files."""
    top = root / f"{case['k']}-{mode}"
    shutil.rmtree(top, ignore_errors=True)
    d = top / "case"
    (top / "tmp").mkdir(parents=True)
    d.mkdir()
    example("inputs", name, str(case["k"]), str(d))
    args = [a.replace("<D>", str(d)) for a in case["args"]]
    env = {k: v.replace("<D>", str(d)) for k, v in case["env"].items()}
    # both sides' temporary files in the case's own folder
    if mode == "official":
        home = workspace() / FS_HOME
        for part in ("bin", "python"):
            (d / "fsh" / part).symlink_to(home / part)
        env["PATH"] = f"{home / 'bin'}:{env['PATH']}"
        if case["stand_in"]:
            env["PATH"] = f"{stand_ins(top, home / 'bin')}:{env['PATH']}"
        env["FS_LICENSE"] = freesurfer_env()["FS_LICENSE"]
        tmp = ["bwrap", "--dev-bind", "/", "/", "--bind", str(top / "tmp"), "/tmp"]
        r = oracle_cache.run(
            [*tmp, "--chdir", str(d), "--", case["prog"], *args],
            env=env, cwd=d, timeout=600, runner="fs-recon-probe",
            policy=oracle_cache.Policy(threads=1, family="freesurfer", never=NEVER),
        )  # fmt: skip
        rc, out, err = r.returncode, r.stdout_bytes, r.stderr_bytes
    else:
        cmd = [str(PORT), "--upstream-defects", mode, "freesurfer", case["prog"], *args]
        # (recon-all asks whether there is a program for talairach_avi)
        env["LARMORX_BIN"] = str(d / "fsh" / "build-stamp.txt")
        if case["stand_in"]:
            cmd = [str(EXAMPLE), "run", name, str(case["k"]), str(d), mode]
        tmp = ["bwrap", "--dev-bind", "/", "/", "--bind", str(top / "tmp"), "/tmp"]
        r = subprocess.run(
            [*tmp, "--chdir", str(d), "--", *cmd],
            env=env, cwd=d, capture_output=True, timeout=600, check=False,
        )  # fmt: skip
        rc, out, err = r.returncode, r.stdout, r.stderr
    (top / "out").write_bytes(out)
    (top / "err").write_bytes(err)
    for part in ("bin", "python"):
        (d / "fsh" / part).unlink(missing_ok=True)
    text = example("outcome", str(d), str(status_of(rc)), str(top / "out"), str(top / "err"), uname)
    ids = example("notices", str(top / "err")).split() if mode != "official" else []
    made = modes(d)
    shutil.rmtree(top)
    return text, ids, timing_lines(out), made


class Digests:
    """The recorded test's digests: of the official texts (every case; the quick ones), and of the
    default's of the cases whose text is the same on every system (the same two)."""

    def __init__(self) -> None:
        self.of = {
            f"{w}_sha256{q}": hashlib.sha256() for w in ("official", "fix") for q in ("", "_quick")
        }

    def add(self, what: str, case: dict, text: str) -> None:
        if not case["recorded"] or (what == "fix" and not case["portable"]):
            return
        for q in ("", "_quick") if case["quick"] else ("",):
            self.of[f"{what}_sha256{q}"].update(text.encode("utf-8", "surrogateescape") + b"\n")

    def values(self) -> dict[str, str]:
        return {k: v.hexdigest() for k, v in self.of.items()}


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("set")
    p.add_argument("--only", help="case numbers, separated by commas")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--show", action="store_true", help="the differences, line by line")
    p.add_argument("--explain", action="store_true", help="the differences a notice names, too")
    p.add_argument("--json", type=Path)
    a = p.parse_args(argv)
    cases = [json.loads(line) for line in example("cases", a.set).splitlines()]
    if a.only:
        wanted = {int(k) for k in a.only.split(",")}
        cases = [c for c in cases if c["k"] in wanted]
    root = (
        workspace()
        / "oracles"
        / "inputs"
        / "fs-recon-all"
        / f"{a.set.replace(':', '-')}-{os.getpid()}"
    )
    uname = subprocess.run(["uname", "-a"], capture_output=True, text=True).stdout.strip()
    # recon-all sets a file mask of its own: both sides start from another one
    os.umask(0o077)

    def one(case: dict) -> dict:
        off, _, timed, made = side(a.set, case, root, "official", uname)
        rep, ids, timed_too, made_too = side(a.set, case, root, "reproduce", uname)
        fix, fids, _, _ = side(a.set, case, root, "fix", uname)
        times = "the same" if timed == timed_too else "DIFFERENT"
        if timed != timed_too:
            print(f"FS_TIME {case['k']}: official {timed}, port {timed_too}")
        if made != made_too:
            differ = sorted(set(made) ^ set(made_too))
            print(f"MODES {case['k']}: {len(differ)} rows: {differ[:6]}")
        return {
            "case": case,
            "off": off,
            "rep": rep,
            "ids": ids,
            "fix": fix,
            "fids": fids,
            "times": times,
            "modes": "the same" if made == made_too else "DIFFERENT",
        }

    with ThreadPoolExecutor(a.jobs) as pool:
        rows = list(pool.map(one, cases))
    shutil.rmtree(root, ignore_errors=True)
    n: Counter[str] = Counter()
    h = Digests()
    for r in rows:
        n[f"fs_time's lines: {r['times']}"] += 1
        n[f"the files' modes: {r['modes']}"] += 1
        name = f"{r['case']['k']} {r['case']['prog']} {' '.join(r['case']['args'])}"
        if "UNMODELLED" in r["ids"]:
            n["reproduce: not reproduced"] += 1
            h.add("official", r["case"], "UNMODELLED")
        else:
            h.add("official", r["case"], r["off"])
            same = r["rep"] == r["off"]
            n["reproduce: identical" if same else "reproduce: DIFFERENT"] += 1
            if not same:
                print(f"DIFFERENT {name}")
                if a.show:
                    lines = (r["off"].splitlines(), r["rep"].splitlines())
                    print(
                        "\n".join(difflib.unified_diff(*lines, "official", "port", "", "", 1, ""))
                    )
        h.add("fix", r["case"], r["fix"])
        if r["fix"] == r["off"]:
            n["default: identical"] += 1
        elif r["fids"]:
            n["default: different with a notice"] += 1
            if a.explain:
                print(f"EXPLAINED {name}: {' '.join(r['fids'])}")
                lines = (r["off"].splitlines(), r["fix"].splitlines())
                print("\n".join(difflib.unified_diff(*lines, "official", "default", "", "", 0, "")))
        else:
            n["default: DIFFERENT WITHOUT A NOTICE"] += 1
            print(f"NO NOTICE {name}")
            if a.show:
                lines = (r["off"].splitlines(), r["fix"].splitlines())
                print("\n".join(difflib.unified_diff(*lines, "official", "default", "", "", 1, "")))
    for k in sorted(n):
        print(f"{k}: {n[k]}")
    print(f"cases {len(rows)}")
    for k, v in h.values().items():
        print(k, v)
    if a.json:
        used = Counter(i for r in rows for i in r["fids"] if r["fix"] != r["off"])
        out = {"cases": len(rows), "counts": dict(n), "defects": dict(used)}
        out |= h.values()
        # each case, for the completeness table (validation/investigations/completeness)
        out["rows"] = [
            {
                "prog": r["case"]["prog"],
                "args": r["case"]["args"],
                "status": next((ln for ln in r["off"].splitlines() if "status" in ln), ""),
                "reproduce": "UNMODELLED"
                if "UNMODELLED" in r["ids"]
                else "identical"
                if r["rep"] == r["off"]
                else "different",
            }
            for r in rows
        ]
        a.json.write_text(json.dumps(out, indent=1))
    return int(any("DIFFERENT" in k and k != "default: different with a notice" for k in n))


if __name__ == "__main__":
    raise SystemExit(main())
