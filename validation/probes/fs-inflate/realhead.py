# SPDX-License-Identifier: Apache-2.0
"""mris_inflate's -curv, -sphere and -lm on a recorded head's surface: the official program against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded runs hold no call of these paths, so this takes one recorded head's ``lh.smoothwm``
(``ds000005-sub-01-classic``, about 123,000 vertices) and runs ``-curv 0.5``, ``-sphere 0.5 -n 3`` and
``-lm -spring 0.3 -n 2`` with the official program (through the oracle-output cache, one thread) and
with the port (``--upstream-defects reproduce`` at the thread count given), and compares the exit
status, standard output (masked as ``check.py`` masks it) and every file (provenance aside). Run it
inside a memory box (relay 71 of track D):

    scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-inflate/realhead.py <larmorx-freesurfer> 8

Prints one line per case and ``REALHEAD-PASS`` or ``REALHEAD-FAIL <n>``.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / "validation" / "src"))

import check  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer.files import same_result  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

RUN = "ds000005-sub-01-classic"
CASES = {
    "curv": ["-curv", "0.5"],
    "sphere": ["-sphere", "0.5", "-n", "3"],
    "lm": ["-lm", "-spring", "0.3", "-n", "2"],
}


def main() -> int:
    port, nt = sys.argv[1], sys.argv[2]
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / "mris_inflate"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    src = ws / "oracles/freesurfer-8.2.0/runs" / RUN / "subjects/sub-01/surf/lh.smoothwm"
    root = ws / "oracles/inputs/fs-inflate/realhead"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    shutil.copyfile(src, root / "in" / "lh.in")
    bad = 0
    for name, a in CASES.items():
        args = [*a, "lh.in", "lh.inflated"]
        res = {}
        for side in ("fs", "port"):
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            if side == "fs":
                done = oracle_cache.run(
                    ["mris_inflate", *args], env=dict(env), cwd=d, outputs=[d],
                    policy=check.POLICY, timeout=7200, runner="fs-inflate-realhead",
                    inputs=[d / "lh.in"],
                )  # fmt: skip
                rc, out = done.returncode, done.stdout
            else:
                p = subprocess.run(
                    [port, "--n-threads", nt, "--upstream-defects", "reproduce", "freesurfer",
                     "mris_inflate", *args],
                    env=env, cwd=d, capture_output=True, text=True, timeout=7200,
                )  # fmt: skip
                rc, out = p.returncode, p.stdout
            files = {f.name: f for f in d.iterdir() if f.is_file() and f.name != "lh.in"}
            res[side] = (rc, check.mask(out), files)
        (r0, o0, f0), (r1, o1, f1) = res["fs"], res["port"]
        diffs = [] if (r0, o0) == (r1, o1) else ["exit or stdout"]
        if set(f0) != set(f1):
            diffs.append(f"files {sorted(f0)} vs {sorted(f1)}")
        for k in sorted(set(f0) & set(f1)):
            same, why = same_result(f0[k], f1[k])
            if not same:
                diffs.append(f"{k}: {why}")
        bad += bool(diffs)
        print(f"{name} t{nt}: {'SAME' if not diffs else 'DIFFERS ' + '; '.join(diffs)}", flush=True)
    print("REALHEAD-PASS" if not bad else f"REALHEAD-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
