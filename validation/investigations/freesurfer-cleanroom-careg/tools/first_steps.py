# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's and a candidate's first steps side by side (relay 32): both run with `-levels 1 -N k` (k steps per
descent, one level) and the given options, on a head's recorded inputs or a band realisation `p<k>`; with one level
each registration's `init RMS` line follows the previous registration's k steps (registration 2's: registration 1's,
with the renormalised atlas, which follows the affine's placement only: the spec's FS-1482), so the lines show where
the two programs' steps part. With `-levels 1` both run one blur sub-level per level (the spec's §4.5 step 3, relay
34; relay 32's candidate needed `LARMORX_CAREG_X=ONESUB` for it, removed in relay 33). FreeSurfer runs through the
open tool's runner (the oracle-output cache, work folder `exp-r32<vtag>-n<k>-<realisation>`), the candidate in `cand-r32<ctag><vtag>-n<k>-<realisation>`; no
labels are made.

    python -P first_steps.py --head ds005003-sub-RS001 --real p2 --ks 1,2,4 --threads 8 --fs \\
        --cand '<candidate>' [--vtag fx20 --extra='-FIXED -dt 20']

Start the shell with `export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64` (the cache's key) and run it in a memory box.
It reads only the open tool's files and the recorded inputs.
"""

import argparse
import shlex
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare


def rms_lines(log: Path) -> list[str]:
    if not log.is_file():
        return []
    return [
        s.split("init RMS")[1].strip()
        for s in log.read_text(errors="replace").splitlines()
        if "init RMS" in s
    ]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--real", default="recorded")
    ap.add_argument("--ks", required=True)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--cand", default="", help="the candidate's command (its own options first)")
    ap.add_argument(
        "--fs", action="store_true", help="run FreeSurfer too (else only read its folders)"
    )
    ap.add_argument("--extra", default="", help="options for both, before recon-all's arguments")
    ap.add_argument("--ctag", default="c")
    ap.add_argument("--vtag", default="")
    a = ap.parse_args()
    seed = compare.realisation_seed(a.real)
    for k in a.ks.split(","):
        extra = ("-levels", "1", "-N", k, *shlex.split(a.extra))
        v = f"exp-r32{a.vtag}-n{k}-{a.real}"
        cv = f"cand-r32{a.ctag}{a.vtag}-n{k}-{a.real}"
        if a.fs:
            r = compare.register(a.head, v, a.threads, seed, extra)
            print(f"FreeSurfer {v}: {r}", flush=True)
        if a.cand:
            mri = compare.prepare(a.head, cv, seed)
            (mri / "transforms" / "talairach.m3z").unlink(missing_ok=True)
            env = compare.official_env(a.threads, mri.parent)
            env["PATH"] = "/usr/bin:/bin"
            t0 = time.monotonic()
            p = subprocess.run([*shlex.split(a.cand), *extra, *compare.fill(compare.ARGS)], cwd=mri, env=env,
                               capture_output=True, text=True)  # fmt: skip
            (mri.parent / "register.log").write_text(p.stdout + p.stderr)
            print(f"candidate {cv}: exit {p.returncode}, {time.monotonic() - t0:.1f} s", flush=True)
        print(f"k={k}: FreeSurfer " + " ".join(rms_lines(compare.work(a.head, v) / "register.log")))
        print(
            f"k={k}: candidate  " + " ".join(rms_lines(compare.work(a.head, cv) / "register.log")),
            flush=True,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
