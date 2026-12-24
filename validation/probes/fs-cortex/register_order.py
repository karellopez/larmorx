# SPDX-License-Identifier: Apache-2.0
"""mris_register's two streams in one pipe: FreeSurfer's lines and the port's, in the same order (relay 83 of track A).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica and its golden case's inputs).

The default's golden value of rca-surfreg (``tests/rca_surfreg_golden.rs``) holds the log of three registrations, which
FreeSurfer's script cannot run with a quick schedule (FS-2138): here ``mris_register`` alone runs with that schedule on the same
small spheres, once to its end and once without its template, both streams through ``| cat``.

    scripts/orchestration/boxed.sh 3 python -P validation/probes/fs-cortex/register_order.py <work folder>
"""

import re
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

RELEASE = REPO / "crates-freesurfer" / "target" / "release"
PORT = f"{RELEASE / 'larmorx-freesurfer'} --upstream-defects reproduce freesurfer mris_register"


def lines(side: str, template: str, work: Path) -> list[str]:
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    subprocess.run([RELEASE / "examples" / "fs_rca_surfreg_golden", "inputs", work], check=True)
    rows = (work / "quick.txt").read_text().splitlines()
    quick = next(r.split()[1:] for r in rows if r.startswith("mris_register"))
    home = str(workspace() / FS_HOME)
    env = dict(freesurfer_env())
    env |= {
        "FREESURFER_HOME": home, "FREESURFER": home, "SUBJECTS_DIR": str(work), "HOME": str(work),
        "PATH": f"{home}/bin:/usr/bin:/bin", "OMP_NUM_THREADS": "1", "LC_ALL": "C", "TZ": "UTC",
        "FS_DISABLE_LANG": "1",
    }  # fmt: skip
    call = f"-curv {' '.join(quick)} -threads 1 ./reg/surf/lh.sphere atlas/{template} ./out.reg"
    if side == "official":
        never = "the outputs hold the run's times"
        out = oracle_cache.run(
            ["bash", "-c", f"mris_register {call} 2>&1 | cat"],
            env=env, cwd=work, timeout=900, runner="fs-register-order",
            policy=oracle_cache.Policy(threads=1, family="freesurfer", never=never),
        ).stdout_bytes  # fmt: skip
    else:
        cmd = ["bash", "-c", f"{PORT} {call} 2>&1 | cat"]
        out = subprocess.run(cmd, env=env, cwd=work, capture_output=True, check=False).stdout
    text = out.decode(errors="replace").replace(str(work), "<D>")
    return [
        re.sub(r"[\d.]+", "n", row) for row in text.splitlines() if not row.startswith("larmorx: ")
    ]


def main(work: str) -> int:
    bad = 0
    for template in ("lh.t.mgh", "lh.gone.mgh"):
        a, b = (lines(side, template, Path(work) / side) for side in ("official", "port"))
        bad += a != b
        print(f"{template}: {len(a)} and {len(b)} lines, the same in the same order: {a == b}")
    return bad


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1]))
