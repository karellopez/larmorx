# SPDX-License-Identifier: Apache-2.0
"""mris_fix_topology's random search chosen by the environment alone (FS-1572): the official program on
the golden inputs.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's golden inputs).

``USE_RANDOM_TOPOLOGY_CORRECTION`` in the environment makes every defect's search the random one, but
only ``-random <n>`` sets its iteration count: without it the count stays -1, no patch is scored and
the defect is retessellated with an order the program never wrote. This runs the official program
(through the oracle-output cache, never stored: memory never written) on the inputs of
``fs_fix_topology_golden`` (``-noadd``, ``-sdir .``), three times, and prints each run's exit status,
the last lines of its standard error and its outputs' digests; with ``--port`` the port's run beside
(``reproduce``). No case sets a diagnostic level.

    python -P validation/probes/fs-fix-topology/random_env.py [--port <larmorx-freesurfer>]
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

ARGS = ["-threads", "1", "-mgz", "-sdir", ".", "-sphere", "qsphere.nofix", "-inflated",
        "inflated.nofix", "-orig", "orig.nofix", "-out", "orig.premesh", "-noadd", "golden",
        "lh"]  # fmt: skip
OUTS = ["golden/surf/lh.orig.premesh", "golden/surf/lh.defect_labels"]
NEVER = "memory never written (FS-1572): the order the program retessellates with"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=Path)
    a = ap.parse_args(argv)
    ws = prog.workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / prog.FS_HOME / "bin" / prog.PROGRAM
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "FS_DISABLE_LANG": "1",
           "USE_RANDOM_TOPOLOGY_CORRECTION": "1"}  # fmt: skip
    env.update(prog.freesurfer_env())
    prog.build(8)
    for row in prog.example("env").splitlines():
        k, _, v = row.partition("=")
        env[k] = v
    root = ws / "oracles" / "inputs" / "fs-fix-topology-random-env"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    prog.example("inputs", root / "in")
    prog.safe(ARGS)
    for k in range(3):
        d = root / f"official-{k}"
        shutil.copytree(root / "in", d)
        done = prog.oracle_cache.run(
            [prog.PROGRAM, *ARGS], env=dict(env), cwd=d, outputs=[d],
            policy=prog.POLICY.but_never(NEVER), timeout=600, runner="fs-fix-topology-random-env",
            inputs=sorted(p for p in d.rglob("*") if p.is_file()),
        )  # fmt: skip
        tail = " | ".join(done.stderr.strip().splitlines()[-3:])
        dig = " ".join(prog.example("digest", d / n).strip()[:12] for n in OUTS)
        print(f"official {k}: exit {prog.status(done.returncode)}; {dig}; stderr ...{tail[-300:]}")
    if a.port is not None:
        p = root / "port"
        shutil.copytree(root / "in", p)
        r = subprocess.run(
            [str(a.port), "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
             prog.PROGRAM, *ARGS],
            env=dict(env), cwd=p, capture_output=True, text=True, timeout=600,
        )  # fmt: skip
        tail = " | ".join(r.stderr.strip().splitlines()[-3:])
        print(f"port: exit {prog.status(r.returncode)}; stderr ...{tail[-300:]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
