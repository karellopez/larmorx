# SPDX-License-Identifier: Apache-2.0
"""recon-all's reading of its arguments against FreeSurfer 8.2.0's script, variable by variable.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's example and a copy of
FreeSurfer's script, and names its variables).

A copy of the official script, made at each run in the work folder, gets two lines after its checks
(`check_params_return:`): it writes all its variables (tcsh's `set`) and its environment into a file and
ends. The port's example gives its own at the same place. For every case of a set (``flags``: every flag
by every name in both streams; ``calls``: sMRIPrep's calls, the longitudinal stream, every refusal;
``random``: 400 calls of three to eight flags) the exit statuses, the messages and every variable must be
the same, in ``reproduce``; the default may differ only where the port names a defect.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-recon-all/variables.py flags \\
        [--only 3,7] [--show] [--jobs 4]
"""

from __future__ import annotations

import argparse
import difflib
import json
import os
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check import (
    EXAMPLE,
    FS_HOME,
    NEVER,
    Digests,
    example,
    freesurfer_env,
    oracle_cache,
    status_of,
    workspace,
)

DUMP = 'set > "$RECON_DUMP"\nprintenv | sed "s/^/%/;s/=/\\t/" >> "$RECON_DUMP"\nexit 0\n'


def instrumented(root: Path) -> Path:
    """The copy of the script that dumps its variables."""
    script = workspace() / FS_HOME / "bin" / "recon-all"
    text = script.read_text()
    mark = "\ncheck_params_return:\n"
    assert text.count(mark) == 1
    d = root / "script"
    d.mkdir(parents=True)
    (d / "recon-all").write_text(text.replace(mark, mark + DUMP))
    (d / "recon-all").chmod(0o755)
    return d


def one(name: str, case: dict, root: Path, script: Path, uname: str) -> dict:
    """The three runs of a case: statuses, messages, variables, the port's notices."""
    got = {}
    for mode in ("official", "reproduce", "fix"):
        top = root / f"{case['k']}-{mode}"
        d = top / "case"
        (top / "tmp").mkdir(parents=True)
        d.mkdir()
        example("inputs", name, str(case["k"]), str(d))
        ids: list[str] = []
        if mode == "official":
            home = workspace() / FS_HOME
            for part in ("bin", "python"):
                (d / "fsh" / part).symlink_to(home / part)
            env = {k: v.replace("<D>", str(d)) for k, v in case["env"].items()}
            env["PATH"] = f"{script}:{home / 'bin'}:{env['PATH']}"
            env["FS_LICENSE"] = freesurfer_env()["FS_LICENSE"]
            env["RECON_DUMP"] = str(top / "vars")
            args = [a.replace("<D>", str(d)) for a in case["args"]]
            tmp = ["bwrap", "--dev-bind", "/", "/", "--bind", str(top / "tmp"), "/tmp"]
            r = oracle_cache.run(
                [*tmp, "--chdir", str(d), "--", "recon-all", *args],
                env=env, cwd=d, timeout=600, runner="fs-recon-variables",
                policy=oracle_cache.Policy(threads=1, family="freesurfer", never=NEVER),
            )  # fmt: skip
            status = status_of(r.returncode)
            (top / "out").write_bytes(r.stdout_bytes)
            (top / "err").write_bytes(r.stderr_bytes)
        else:
            status = int(example("variables", name, str(case["k"]), str(d), mode))
            ids = example("notices", str(top / "err")).split()
        text = f"status {status}\n"
        for part in ("out", "err"):
            text += f"--{part}\n" + example("mask", str(top / part), str(d), uname)
        dump = top / "vars"
        text += "--variables\n" + (
            example("variables-text", str(dump), str(d)) if dump.exists() else ""
        )
        got[mode] = (text.replace(str(script), "<FSBIN>"), ids)
        shutil.rmtree(top)
    return got


def differences(a: str, b: str) -> list[str]:
    """What differs between two sides."""
    if a == b:
        return []
    return list(
        difflib.unified_diff(a.splitlines(), b.splitlines(), "official", "port", "", "", 0, "")
    )


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("set")
    p.add_argument("--only", help="case numbers, separated by commas")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--show", action="store_true", help="every difference, not the first three")
    p.add_argument("--json", type=Path)
    a = p.parse_args(argv)
    cases = [json.loads(line) for line in example("cases", a.set).splitlines()]
    if a.only:
        wanted = {int(k) for k in a.only.split(",")}
        cases = [c for c in cases if c["k"] in wanted]
    root = workspace() / "oracles" / "inputs" / "fs-recon-all" / f"variables-{a.set}-{os.getpid()}"
    script = instrumented(root)
    uname = subprocess.run(["uname", "-a"], capture_output=True, text=True).stdout.strip()
    with ThreadPoolExecutor(a.jobs) as pool:
        rows = list(pool.map(lambda c: one(a.set, c, root, script, uname), cases))
    shutil.rmtree(root, ignore_errors=True)
    n: Counter[str] = Counter()
    used: Counter[str] = Counter()
    compared = 0
    each = []  # each case, for the completeness table (validation/investigations/completeness)
    h = Digests()
    for case, got in zip(cases, rows, strict=True):
        name = f"{case['k']} recon-all {' '.join(case['args'])}"
        off = got["official"]
        compared += off[0].partition("--variables\n")[2].count("\n")
        n[f"official: status {off[0].split()[1]}"] += 1
        h.add("official", case, "UNMODELLED" if "UNMODELLED" in got["reproduce"][1] else off[0])
        h.add("fix", case, got["fix"][0])
        for mode in ("reproduce", "fix"):
            left = differences(off[0], got[mode][0])
            ids = got[mode][1]
            if mode == "reproduce":
                same = "UNMODELLED" if "UNMODELLED" in ids else "different" if left else "identical"
                each.append(
                    {
                        "prog": "recon-all",
                        "args": case["args"],
                        "status": off[0].split("\n")[0],
                        "reproduce": same,
                    }
                )
            if not left:
                n[f"{mode}: identical"] += 1
            elif mode == "fix" and ids:
                n["fix: different with a notice"] += 1
                used.update(ids)
            elif mode == "reproduce" and "UNMODELLED" in ids:
                n["reproduce: not reproduced"] += 1
            else:
                n[f"{mode}: DIFFERENT"] += 1
                print(f"{mode.upper()} {name}")
                print("\n".join("    " + x for x in (left if a.show else left[:3])))
    for k in sorted(n):
        print(f"{k}: {n[k]}")
    print(
        "the defects named by the default:", " ".join(f"{k}:{v}" for k, v in sorted(used.items()))
    )
    print(f"cases {len(rows)}, variables compared {compared}")
    for k, v in h.values().items():
        print(k, v)
    if a.json:
        out = {
            "cases": len(rows),
            "counts": dict(n),
            "variables": compared,
            "defects": dict(used),
            "rows": each,
        }
        a.json.write_text(json.dumps(out | h.values(), indent=1))
    return int(any("DIFFERENT" in k for k in n))


if __name__ == "__main__":
    assert EXAMPLE.exists(), "cargo build --release --examples -p larmorx-freesurfer-recon"
    raise SystemExit(main())
