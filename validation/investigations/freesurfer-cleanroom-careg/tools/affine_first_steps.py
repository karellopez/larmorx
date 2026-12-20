# SPDX-License-Identifier: Apache-2.0
"""A candidate's first steps under the affine's last-digit changes (relay 34): the candidate runs with `-levels 1 -N 1`
before recon-all's arguments on a head's recorded inputs, once as recorded (seed 0) and once per seed with the affine's
twelve entries each moved by 2^-23 of their value (the open tool's `perturb_lta`, the same realisations as FreeSurfer's
`compare.py first-steps --fs --affine-seeds`), with `LARMORX_CAREG_TRACE=1` (the clean room's diagnostic: a line per
descent step on standard error). It prints the four `init RMS` values and each registration's step size and RMS, so a
candidate's own movement under its arithmetic's last bits can be set beside FreeSurfer's (the spec's §6.3 item 9): a
difference from FreeSurfer that these realisations do not move is systematic, not a tie.

    python -P affine_first_steps.py --head ds005454-sub-16 --seeds 0,1,2,3,4,5,6 --cand '<candidate>' --threads 2

Work folders `cand-<tag>-first-n1-a<seed>` (seed 0: `cand-<tag>-first-n1-a0`, the recorded affine). Start the shell with
`export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64` (the open tool's environment) and run it in a memory box. It
reads only the open tool's files and the recorded inputs; no FreeSurfer program runs.
"""

import argparse
import re
import shlex
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--seeds", default="0,1,2,3,4,5,6")
    ap.add_argument("--cand", required=True, help="the candidate's command (its own options first)")
    ap.add_argument("--tag", default="aff")
    ap.add_argument("--threads", type=int, default=2)
    a = ap.parse_args()
    for seed in (int(s) for s in a.seeds.split(",")):
        v = f"cand-{a.tag}-first-n1-a{seed}"
        mri = compare.prepare(a.head, v, None, seed or None)
        (mri / "transforms" / "talairach.m3z").unlink(missing_ok=True)
        env = compare.official_env(a.threads, mri.parent)
        env["PATH"] = "/usr/bin:/bin"
        env["LARMORX_CAREG_TRACE"] = "1"
        cmd = [*shlex.split(a.cand), "-levels", "1", "-N", "1", *compare.fill(compare.ARGS)]
        p = subprocess.run(cmd, cwd=mri, env=env, capture_output=True, text=True)
        (mri.parent / "register.log").write_text(p.stdout)
        (mri.parent / "trace.log").write_text(p.stderr)
        rms = re.findall(r"init RMS (\S+)", p.stdout)
        steps = re.findall(
            r"trace step \d+ kind (\w) dt (\S+) retries \S+ folds \S+ rms (\S+)", p.stderr
        )
        line = "; ".join(f"{k} dt {float(t):.4f} rms {r}" for k, t, r in steps)
        print(
            f"{a.head} seed {seed} exit {p.returncode}: init RMS {' '.join(rms)}; steps {line}",
            flush=True,
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
