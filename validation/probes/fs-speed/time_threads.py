# SPDX-License-Identifier: Apache-2.0
"""A program's real calls on a recorded head timed at equal thread counts: FreeSurfer and the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each thread count and each call (``--call``, repeatable: the program's arguments as one string,
``{m}`` the head's ``mri`` folder, ``@x`` a copy of the head's ``mri/x`` made in the call's folder
before each run, ``{d}`` the call's folder): ``--rounds`` rounds of FreeSurfer 8.2.0's official
program (``$FREESURFER_HOME/bin/<program>``, ``OMP_NUM_THREADS=<n>``, uncached: the oracle-output
cache would serve a stored run) and the port (``<larmorx-freesurfer> --n-threads <n>
--upstream-defects <mode> freesurfer <program>``) alternately, each in a folder of its own, timed on
the wall clock; both exit statuses must agree. The outputs' identity is the program's probes' and
thread tests'; this measures time only (the user's rule of 2026-11-30: the same thread count on both
sides). Run it inside a memory box on a quiet machine, never with a diagnostic setting:

    scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-speed/time_threads.py \\
        --bin <larmorx-freesurfer> --program mri_binarize --run ds000005-sub-01-classic \\
        --call '--i {m}/aseg.presurf.mgz --match 2 41 --o wm.mask.mgz' --threads 1 4 8 \\
        --rounds 3 --work <work> --json <work>/times.json
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

DIAG = re.compile(r"^-+(diag|gdiag|debug_voxel)", re.I)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--program", required=True)
    ap.add_argument("--run", default="ds000005-sub-01-classic")
    ap.add_argument("--call", action="append", required=True)
    ap.add_argument("--threads", nargs="+", type=int, default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/ (set LARMORX_WORKSPACE)")
    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs" / a.run / "subjects"
    subj = next(p for p in runs.iterdir() if p.name != "fsaverage")
    m = subj / "mri"
    fs_env = freesurfer_env()
    official = Path(fs_env["FREESURFER_HOME"]) / "bin" / a.program
    base = {"PATH": f"{official.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
            "USER": "probe", "FS_DISABLE_LANG": "1", "SUBJECTS_DIR": str(runs)}  # fmt: skip
    base.update(fs_env)
    if any(k.upper().startswith("DIAG") for k in os.environ):
        raise SystemExit("a DIAG variable is set: refused (the licence check would print)")
    rows = []
    for n in a.threads:
        for k, text in enumerate(a.call):
            words = text.split()
            if any(DIAG.match(w) for w in words):
                raise SystemExit(f"call {k}: a diagnostic setting: refused")
            times: dict[str, list[float]] = {"freesurfer": [], "port": []}
            codes: dict[str, set[int]] = {"freesurfer": set(), "port": set()}
            for _ in range(a.rounds):
                for side in ("freesurfer", "port"):
                    d = a.work / f"call{k}-t{n}-{side}"
                    if d.exists():
                        shutil.rmtree(d)
                    d.mkdir(parents=True)
                    args = []
                    for w in words:
                        if w.startswith("@"):
                            shutil.copyfile(m / w[1:], d / w[1:])
                            w = w[1:]
                        args.append(w.replace("{m}", str(m)).replace("{d}", str(d)))
                    env = dict(base, HOME=str(d), OMP_NUM_THREADS=str(n))
                    if side == "freesurfer":
                        argv_ = [str(official), *args]
                    else:
                        argv_ = [str(a.bin.resolve()), "--n-threads", str(n), "--upstream-defects",
                                 a.mode, "freesurfer", a.program, *args]  # fmt: skip
                    start = time.perf_counter()
                    p = subprocess.run(argv_, cwd=d, env=env, capture_output=True, check=False)
                    times[side].append(time.perf_counter() - start)
                    codes[side].add(p.returncode)
            ok = codes["freesurfer"] == codes["port"] and len(codes["port"]) == 1
            rows.append({"call": text, "threads": n, **times, "exit_ok": ok,
                         "exits": {s: sorted(c) for s, c in codes.items()}})  # fmt: skip
            print(f"t{n} call {k}: FreeSurfer {min(times['freesurfer']):.2f} s, port "
                  f"{min(times['port']):.2f} s{'' if ok else ' EXIT DIFFERS'}", flush=True)  # fmt: skip
    for n in a.threads:
        sel = [r for r in rows if r["threads"] == n]
        fs = sum(min(r["freesurfer"]) for r in sel)
        po = sum(min(r["port"]) for r in sel)
        print(f"TOTAL t{n}: {len(sel)} calls; FreeSurfer {fs:.2f} s, port {po:.2f} s (the best "
              f"of {a.rounds} rounds each); exits ok {all(r['exit_ok'] for r in sel)}")  # fmt: skip
    a.json.parent.mkdir(parents=True, exist_ok=True)
    a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    shutil.rmtree(a.work / "tmp", ignore_errors=True)
    print("TIMES-END")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
