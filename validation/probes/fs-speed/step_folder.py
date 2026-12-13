# SPDX-License-Identifier: Apache-2.0
"""One recorded recon-all step's folder rebuilt for profiling, with a ``run.sh`` beside it.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The replay tool rebuilds the subject directory as it was before the step
(``larmorx_validation.freesurfer.replay.rebuild`` at the given thread count) into ``<dest>``, and
``<dest>/run.sh`` holds the step's environment, its working folder and two ways to run it:
``run.sh fs`` runs FreeSurfer's own program (its launcher), ``run.sh port <larmorx-freesurfer>
[larmorx options]`` the port (``--n-threads`` the given count, ``--upstream-defects reproduce``). The
profiles of relay 61 of track C (``sample.sh`` on either side) were taken on such folders:

    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-speed/step_folder.py \\
        ds000005-sub-01-classic mri_segment <work>/seg 8

(``PYTHONPATH`` the worktree's ``python`` and ``validation/src``, ``LARMORX_WORKSPACE`` set.)
"""

from __future__ import annotations

import shlex
import sys
from pathlib import Path

from larmorx_validation.freesurfer import package, replay
from larmorx_validation.freesurfer.recording import Recording
from larmorx_validation.oracle_cache.store import workspace


def main() -> int:
    run, steptext, dest, threads = sys.argv[1], sys.argv[2], Path(sys.argv[3]), int(sys.argv[4])
    ws = workspace()
    assert ws is not None, "set LARMORX_WORKSPACE"
    rec = Recording(ws / "oracles" / "freesurfer-8.2.0" / "runs" / run)
    step = rec.select(steptext)
    rb = replay.rebuild(rec, step, dest, threads=threads)
    fs = package.launcher(rb.argv[0], rb.env["FREESURFER_HOME"])
    lines = [
        "#!/usr/bin/env bash",
        "# usage: run.sh fs | run.sh port <larmorx-freesurfer> [options]",
    ]
    lines += [f"export {k}={shlex.quote(v)}" for k, v in rb.env.items()]
    lines.append(f"cd {shlex.quote(str(rb.cwd))}")
    args = " ".join(shlex.quote(x) for x in rb.argv)
    args1 = " ".join(shlex.quote(x) for x in rb.argv[1:])
    lines.append('if [ "$1" = fs ]; then exec ' + shlex.quote(str(fs)) + " " + args1 + "; fi")
    lines.append(
        f'B=$2; shift 2; exec "$B" --n-threads {threads} --upstream-defects reproduce "$@" '
        f"freesurfer {args}"
    )
    (dest / "run.sh").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("argv", rb.argv, "exit", step.exit)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
