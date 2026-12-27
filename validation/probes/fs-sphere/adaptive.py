# SPDX-License-Identifier: Apache-2.0
"""mris_sphere's adaptive step on a real hemisphere (FS-2197): FreeSurfer 8.2.0's program, the port with ``reproduce``
and by default: the vertices that differ from FreeSurfer's sphere and the folded faces of each.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-sphere/adaptive.py <larmorx-freesurfer> <folder>

``<folder>`` holds a copy of a recorded head's ``lh.inflated.nofix`` and ``lh.smoothwm.nofix`` (the finding's: ds000228
sub-pixar008, the classic stream); the spheres are written there. About four minutes on 4 threads.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

CALL = ["-q", "-adaptive", "-a", "64", "-p", "6", "-seed", "1234", "lh.inflated.nofix"]


def main(program: str, folder: str) -> int:
    path = f"{workspace() / FS_HOME / 'bin'}:/usr/bin:/bin"
    env = {"PATH": path, "LC_ALL": "C", "OMP_NUM_THREADS": "4", "USER": "probe", "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    port = lambda mode: [program, "--n-threads", "4", "--upstream-defects", mode, "freesurfer"]  # noqa: E731
    spheres = {}
    for side, head in {"official": [], "reproduce": port("reproduce"), "fix": port("fix")}.items():
        subprocess.run([*head, "mris_sphere", *CALL, f"lh.{side}"], cwd=folder, env=env, check=True, capture_output=True, timeout=3000)  # fmt: skip
        v, faces = nib.freesurfer.read_geometry(Path(folder) / f"lh.{side}")
        corners = v[faces]
        normal = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
        folded = int(((normal * corners.mean(1)).sum(1) < 0).sum())
        spheres[side] = v
        other = int((v != spheres["official"]).any(1).sum())
        print(f"{side}: {len(v)} vertices, {other} other than FreeSurfer's; {folded} folded faces", flush=True)  # fmt: skip
    return int((spheres["reproduce"] != spheres["official"]).any())


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:3]))
