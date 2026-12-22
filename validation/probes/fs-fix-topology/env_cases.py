# SPDX-License-Identifier: Apache-2.0
"""mris_fix_topology's cases chosen by the environment: the official program against the port on the
golden inputs.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's golden inputs).

The golden cases (``prog.py``) take arguments only; these set environment variables too, on the
inputs of ``fs_fix_topology_golden`` (``-sdir .``, one defect), each run by the official program
(through the oracle-output cache) and by the port (``--upstream-defects reproduce``), compared as
``prog.py --compare`` compares (status, masked streams, outputs' digests):

- ``random-env``: ``USE_RANDOM_TOPOLOGY_CORRECTION`` alone (FS-1572): every defect's search is the
  random one, but only ``-random <n>`` sets its iteration count; without it the count stays -1, no
  patch is scored and the defect is retessellated with an order the program never wrote. Run three
  times, never stored (memory never written); its status and last lines printed, not compared (the
  port ends with an error in both modes).
- ``debug-patch``: ``FS_DEBUG_PATCH=1`` with ``-ga`` (a short search): the defect searched is not
  number 1, so its patch is the table's order alone (``tessellatePatch``).
- ``debug-patch-n``: ``FS_DEBUG_PATCH=0`` and ``FS_DEBUG_PATCH_N=2``: the search of defect 0 stops
  after its second best patch.
- ``stats``, ``stats-greedy``: ``FREESURFER_intersectDefectEdges_stats`` (the crossing tests' counts
  printed at the 1st, 2nd, 4th, ... test) with the genetic search and with the greedy one (no context:
  the one-by-one test).
- ``old``, ``both-ways``: ``FREESURFER_intersectDefectEdges_old`` alone, and with ``_new`` (both
  tests run and checked against each other, with their counts).

No case sets a diagnostic level.

    python -P validation/probes/fs-fix-topology/env_cases.py [--port <larmorx-freesurfer>]
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import prog  # noqa: E402

BASE = ["-threads", "1", "-mgz", "-sdir", ".", "-sphere", "qsphere.nofix", "-inflated",
        "inflated.nofix", "-orig", "orig.nofix", "-out", "orig.premesh"]  # fmt: skip
GA = ["-ga", "-seed", "1234", "-niters", "3", "-patches", "4"]
TAIL = ["golden", "lh"]
OUTS = ["golden/surf/lh.orig.premesh", "golden/surf/lh.defect_labels",
        "golden/surf/lh.defect_borders", "golden/surf/lh.defect_chull"]  # fmt: skip
NEVER = "memory never written (FS-1572): the order the program retessellates with"
CASES = [
    ("random-env", {"USE_RANDOM_TOPOLOGY_CORRECTION": "1"}, [*BASE, "-noadd", *TAIL], NEVER),
    ("debug-patch", {"FS_DEBUG_PATCH": "1"}, [*BASE, *GA, *TAIL], ""),
    ("debug-patch-n", {"FS_DEBUG_PATCH": "0", "FS_DEBUG_PATCH_N": "2"}, [*BASE, *GA, *TAIL], ""),
    ("stats", {"FREESURFER_intersectDefectEdges_stats": "1"}, [*BASE, *GA, *TAIL], ""),
    ("stats-greedy", {"FREESURFER_intersectDefectEdges_stats": "1"}, [*BASE, "-noadd", *TAIL], ""),
    ("old", {"FREESURFER_intersectDefectEdges_old": "1"}, [*BASE, *GA, *TAIL], ""),
    (
        "both-ways",
        {"FREESURFER_intersectDefectEdges_old": "1", "FREESURFER_intersectDefectEdges_new": "1"},
        [*BASE, *GA, *TAIL],
        "",
    ),
]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=Path)
    a = ap.parse_args(argv)
    ws = prog.workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / prog.FS_HOME / "bin" / prog.PROGRAM
    base = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "FS_DISABLE_LANG": "1",
    }
    base.update(prog.freesurfer_env())
    prog.build(8)
    for row in prog.example("env").splitlines():
        k, _, v = row.partition("=")
        base[k] = v
    root = ws / "oracles" / "inputs" / "fs-fix-topology-env"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    prog.example("inputs", root / "in")
    bad = 0
    for name, extra, args, never in CASES:
        prog.safe(args)
        env = {**base, **extra}
        policy = prog.POLICY.but_never(never) if never else prog.POLICY
        runs = []
        for k in range(3 if never else 1):
            d = root / f"{name}-official-{k}"
            shutil.copytree(root / "in", d)
            done = prog.oracle_cache.run(
                [prog.PROGRAM, *args], env=dict(env), cwd=d, outputs=[d], policy=policy,
                timeout=600, runner="fs-fix-topology-env",
                inputs=sorted(p for p in d.rglob("*") if p.is_file()),
            )  # fmt: skip
            text = prog.masked(root, f"{name}-official-{k}", done.stdout, done.stderr)
            dig = [prog.example("digest", d / n).strip() for n in OUTS]
            runs.append((prog.status(done.returncode), text, dig))
            if never:
                tail = " | ".join(done.stderr.strip().splitlines()[-2:])
                print(f"{name} official {k}: exit {runs[-1][0]}; stderr ...{tail[-240:]}")
        line = f"{name}: official exit {runs[0][0]}"
        if a.port is not None:
            p = root / f"{name}-port"
            shutil.copytree(root / "in", p)
            r = subprocess.run(
                [str(a.port), "--n-threads", "1", "--upstream-defects", "reproduce",
                 "freesurfer", prog.PROGRAM, *args],
                env=dict(env), cwd=p, capture_output=True, text=True, timeout=600,
            )  # fmt: skip
            ptext = prog.masked(root, f"{name}-port", r.stdout, r.stderr)
            pd = [prog.example("digest", p / n).strip() for n in OUTS]
            if never:
                line += f"; port exit {prog.status(r.returncode)} (an error, FS-1572)"
            else:
                same = (prog.status(r.returncode), ptext, pd) == runs[0]
                bad += not same
                line += f"; port exit {prog.status(r.returncode)}: {'SAME' if same else 'DIFF'}"
        print(line, flush=True)
    print("ENV-PASS" if bad == 0 else f"ENV-FAIL {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
