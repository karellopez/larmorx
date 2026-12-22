# SPDX-License-Identifier: Apache-2.0
"""recon-all's ``mris_topo_fixer`` call timed at equal thread counts: FreeSurfer 8.2.0's own program and the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

No recording holds the call (recon-all runs it only when ``mris_fix_topology`` leaves a defect), so
the subject folders are ``check.py --heads``'s: a head's recorded ``orig.nofix`` and
``qsphere.nofix`` of one hemisphere with ``brain.mgz`` and ``wm.mgz``. For each case and thread count
(``OMP_NUM_THREADS`` and ``FS_OMP_NUM_THREADS`` for FreeSurfer, ``--n-threads`` for the port), the two
programs run alternately, FreeSurfer first, ``--rounds`` times; each run in its own fresh folder,
never cached; the port's surface must be FreeSurfer's (``same_result``) in every round. Kept per run:
the wall clock, the processor seconds (user and system) and the one-minute load before it. Run it
inside a memory box:

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-topo-fixer/time_heads.py \\
        <larmorx-freesurfer> --cases ds000005-sub-01-lh ... --threads 1 4 8 --rounds 3 \\
        --work <work> --json <times.json>
"""

from __future__ import annotations

import argparse
import json
import os
import resource
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from check import FS_HOME, RECON, freesurfer_env, same_result, workspace  # noqa: E402


def cpu() -> float:
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    return r.ru_utime + r.ru_stime


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("port")
    ap.add_argument("--cases", nargs="+", required=True, help="<head>-<lh|rh>")
    ap.add_argument("--threads", nargs="+", type=int, default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    fs = ws / FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "USER": "probe",
           "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    rows = []
    bad = 0
    for case in a.cases:
        head, _, hemi = case.rpartition("-")
        sub = head.split("-", 1)[1]
        run = ws / "oracles" / "freesurfer-8.2.0" / "runs" / f"{head}-classic" / "subjects" / sub
        src = a.work / case / "in"
        shutil.rmtree(a.work / case, ignore_errors=True)
        (src / "s" / "surf").mkdir(parents=True)
        (src / "s" / "mri").mkdir(parents=True)
        surf = src / "s" / "surf"
        shutil.copyfile(run / "surf" / f"{hemi}.orig.nofix", surf / f"{hemi}.orig.nofix")
        shutil.copyfile(run / "surf" / f"{hemi}.qsphere.nofix", surf / f"{hemi}.qsphere")
        for v in ("brain.mgz", "wm.mgz"):
            shutil.copyfile(run / "mri" / v, src / "s" / "mri" / v)
        for n in a.threads:
            row = {"case": case, "threads": n, "freesurfer": [], "port": [], "freesurfer_cpu": [],
                   "port_cpu": [], "load": [], "exits": [], "same": True}  # fmt: skip
            for _ in range(a.rounds):
                for side in ("freesurfer", "port"):
                    d = a.work / case / side
                    shutil.rmtree(d, ignore_errors=True)
                    shutil.copytree(src, d)
                    words = ["mris_topo_fixer", *RECON, "s", hemi]
                    if side == "freesurfer":
                        words[0] = str(fs / "bin" / words[0])
                    else:
                        words = [a.port, "--n-threads", str(n), "--upstream-defects", "reproduce",
                                 "freesurfer", *words]  # fmt: skip
                    e = {**env, "SUBJECTS_DIR": str(d), "OMP_NUM_THREADS": str(n),
                         "FS_OMP_NUM_THREADS": str(n)}  # fmt: skip
                    row["load"].append(round(os.getloadavg()[0], 1))
                    c0, t0 = cpu(), time.perf_counter()
                    p = subprocess.run(words, cwd=d, env=e, capture_output=True, check=False)
                    row[side].append(round(time.perf_counter() - t0, 3))
                    row[f"{side}_cpu"].append(round(cpu() - c0, 3))
                    row["exits"].append(p.returncode)
                name = Path("s") / "surf" / f"{hemi}.orig.premesh"
                same, why = same_result(
                    a.work / case / "freesurfer" / name, a.work / case / "port" / name
                )
                if not same:
                    bad += 1
                    row["same"] = False
                    print(f"{case} t{n}: DIFFERS: {why}", flush=True)
            rows.append(row)
            med = {k: statistics.median(row[k]) for k in
                   ("freesurfer", "port", "freesurfer_cpu", "port_cpu")}  # fmt: skip
            print(f"{case} t{n}: FreeSurfer {med['freesurfer']:.1f} s (cpu "
                  f"{med['freesurfer_cpu']:.1f}), port {med['port']:.1f} s (cpu "
                  f"{med['port_cpu']:.1f}); medians of {a.rounds}; load {min(row['load'])} to "
                  f"{max(row['load'])}; exits {sorted(set(row['exits']))}", flush=True)  # fmt: skip
            a.json.parent.mkdir(parents=True, exist_ok=True)
            a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
        shutil.rmtree(a.work / case)
    print("TIMES-END" if bad == 0 else f"TIMES-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
