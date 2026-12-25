# SPDX-License-Identifier: Apache-2.0
"""The lines of a suite of this crate's programs, FreeSurfer's program beside a candidate program: every difference shown.

``PYTHONPATH=python:validation/src python -P lines.py <suite module> [--groups a,b] [--random n] [--seed s] [--candidate cmd] [--jobs n]
[--full] [line ...]``: ``<suite module>`` is ``freesurfer_tkregister2``, ``freesurfer_bbregister``, ...; without ``--candidate`` larmorx's
installed ``_core`` answers. ``--full`` shows the texts of the lines that differ side by side.
"""

import argparse
import contextlib
import difflib
import importlib
import os
import shlex
import subprocess
from collections import Counter
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from larmorx_validation.parity import freesurfer_lines as fl


def candidate(command: str):
    def larmorx(program, args, where, env, mode):
        full = {
            **{k: v for k, v in os.environ.items() if k in ("PATH", "HOME", "LD_LIBRARY_PATH")},
            **env,
            "LARMORX_UPSTREAM_DEFECTS": mode,
        }
        done = subprocess.run([*shlex.split(command), program, *args], cwd=where, env=full, capture_output=True, check=False)  # fmt: skip
        out, err = (b.decode("utf-8", "replace") for b in (done.stdout, done.stderr))
        lines = err.splitlines(True)
        notices = [s for s in lines if s.startswith("larmorx: ")]
        return (done.returncode, out, "".join(s for s in lines if s not in notices)), notices

    return larmorx


def chunk(module: str, lines: list[str], command: str, full: bool) -> tuple[list[str], Counter]:
    suite = importlib.import_module(f"larmorx_validation.parity.{module}")
    if command:
        fl.larmorx = candidate(command)
    how: Counter[str] = Counter()
    maker = getattr(suite, "subject", None)
    with maker(suite.fill) if maker else fl.folder(suite.fill) as at:
        wrong = fl.compare_lines(suite.PROGRAM, lines, at, how, **suite.LINES.more)
        if full and wrong:
            for line in lines:
                r = fl.run(suite.PROGRAM, line, at, suite.LINES.more.get("mask", str))
                for k, name in ((1, "out"), (2, "err")):
                    d = difflib.unified_diff(r.theirs[0][k].splitlines(), r.reproduce[0][k].splitlines(), "freesurfer", "larmorx", lineterm="", n=1)  # fmt: skip
                    wrong += [f"   {name}: {x}" for x in d][:40]
                for f in sorted(set(r.theirs[1]) | set(r.reproduce[1])):
                    a, b = (s[1].get(f, b"(none)") for s in (r.theirs, r.reproduce))
                    if a != b and b"\0" in a + b:
                        wrong += [f"   {f}: {len(a)} and {len(b)} bytes"]
                    elif a != b:
                        d = difflib.unified_diff(a.decode("latin1").splitlines(), b.decode("latin1").splitlines(), "freesurfer", "larmorx", lineterm="", n=0)  # fmt: skip
                        wrong += [f"   {f}: {x[:200]}" for x in d][:30]
                wrong += [f"   notices: {r.said} / {r.named}"]
    return wrong, how


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("module")
    a.add_argument("--groups", default="")
    a.add_argument("--random", type=int, default=0)
    a.add_argument("--seed", type=int, default=1)
    a.add_argument("--candidate", default="")
    a.add_argument("--jobs", type=int, default=3)
    a.add_argument("--full", action="store_true")
    a.add_argument("lines", nargs="*")
    o = a.parse_args()
    suite = importlib.import_module(f"larmorx_validation.parity.{o.module}")
    lines = list(o.lines)
    names = list(suite.GROUPS) if o.groups == "all" else [g for g in o.groups.split(",") if g]
    for g in names:
        lines += suite.GROUPS[g][1]
    rng = np.random.default_rng(o.seed)
    with contextlib.suppress(AttributeError):
        lines += [suite.draw(rng, None) for _ in range(o.random)]
    size = 1 if o.full else max(1, min(8, len(lines) // o.jobs + 1))
    parts = [lines[k : k + size] for k in range(0, len(lines), size)]
    total: Counter[str] = Counter()
    bad = 0
    with ProcessPoolExecutor(o.jobs) as pool:
        for wrong, how in pool.map(chunk, [o.module] * len(parts), parts, [o.candidate] * len(parts), [o.full] * len(parts)):  # fmt: skip
            total += how
            bad += sum(not w.startswith("   ") for w in wrong)
            for w in wrong:
                print(w[:900], flush=True)
    print(f"LINES-DONE {len(lines)} lines, {bad} wrong; {dict(total)}")
