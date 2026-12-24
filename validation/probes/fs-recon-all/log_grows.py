# SPDX-License-Identifier: Apache-2.0
"""recon-all's log while a long program runs: its size every five seconds (relay 83).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

On a recorded subject rebuilt as it was before its registration to the atlas (never in the recordings themselves):

    python -m larmorx_validation freesurfer-replay rebuild ds000005-sub-01-classic 13 <folder>
    scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-recon-all/log_grows.py <folder>/subjects sub-01
"""

import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402


def main(subjects: str, subject: str) -> int:
    port = REPO / "crates-freesurfer" / "target" / "release" / "larmorx-freesurfer"
    home = str(workspace() / FS_HOME)
    env = dict(freesurfer_env())
    env |= {
        "FREESURFER_HOME": home, "FREESURFER": home, "SUBJECTS_DIR": subjects, "HOME": subjects,
        "PATH": "/usr/bin:/bin", "LC_ALL": "C", "TZ": "UTC",
    }  # fmt: skip
    call = ["freesurfer", "recon-all", "-s", subject, "-gcareg", "-no-v8", "-openmp", "4"]
    log = Path(subjects) / subject / "scripts" / "recon-all.log"
    start = time.time()
    run = subprocess.Popen(
        [str(port), *call], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    while run.poll() is None:
        size = log.stat().st_size if log.exists() else 0
        print(f"{time.time() - start:5.0f} s  {size} bytes", flush=True)
        time.sleep(5)
    return run.returncode


if __name__ == "__main__":
    raise SystemExit(main(*sys.argv[1:3]))
