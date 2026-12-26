# SPDX-License-Identifier: Apache-2.0
"""``mris_convert --splitgifti`` on GIFTI files with statistics (FS-394, FS-2145): what the official
program and larmorx (both modes) leave of runs of arrays of one kind, each file read by nibabel.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

    scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-cortex/statistics_overlays.py \\
        <larmorx-freesurfer> <folder for the runs> [TTEST,TTEST,ZSCORE ...]
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import FS_HOME, freesurfer_env, workspace

RUNS = (
    "TTEST",
    "TTEST,TTEST",
    "TTEST,ZSCORE",
    "SHAPE,TTEST",
    "TTEST,SHAPE",
    "TTEST,TTEST,TTEST,TTEST,ZSCORE",
    "NONE,NONE,ZSCORE,NONE",
)
VERTICES = np.array([[0, 0, 0], [3, 0, 0], [0, 3, 0], [0, 0, 3]], "f4")
FACES = np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]], "i4")
SURFACE = (1008, 1009)


def make(path: Path, kinds: list[str]) -> None:
    """A tetrahedron with an array of each kind; the k-th holds 10 k, 10 k + 1, ..."""
    g = nib.gifti
    arrays = [
        g.GiftiDataArray(VERTICES, "NIFTI_INTENT_POINTSET", "NIFTI_TYPE_FLOAT32"),
        g.GiftiDataArray(FACES, "NIFTI_INTENT_TRIANGLE", "NIFTI_TYPE_INT32"),
    ]
    for k, kind in enumerate(kinds, 1):
        named = {"Name": "thick", "ShapeDataType": "Thickness"} if kind == "SHAPE" else {}
        values = np.arange(4, dtype="f4") + 10 * k
        intent = f"NIFTI_INTENT_{kind}"
        arrays.append(
            g.GiftiDataArray(values, intent, "NIFTI_TYPE_FLOAT32", meta=g.GiftiMetaData(named))
        )
    nib.save(g.GiftiImage(darrays=arrays), path)


def left(folder: Path) -> dict[str, list]:
    """Each file's arrays beside its surface: kind and first value."""
    out = {}
    for p in sorted(folder.glob("split/*.gii")):
        arrays = [a for a in nib.load(p).darrays if a.intent not in SURFACE]
        names = nib.nifti1.intent_codes.niistring
        out[p.name] = [(names[a.intent][13:], float(np.ravel(a.data)[0])) for a in arrays]
    return out


def main() -> None:
    port, root, *runs = sys.argv[1:]
    official = workspace() / FS_HOME / "bin" / "mris_convert"
    env = {k: str(v) for k, v in freesurfer_env().items()}
    env |= {"OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1"}
    for kinds in runs or RUNS:
        for who in ("official", "reproduce", "fix"):
            folder = Path(root).resolve() / f"{kinds.replace(',', '-')}.{who}"
            (folder / "split").mkdir(parents=True)
            make(folder / "in.gii", kinds.split(","))
            ours = [port, "--upstream-defects", who, "freesurfer", "mris_convert"]
            program = [str(official)] if who == "official" else ours
            args = ["--splitgifti", "--giftioutdir", "split", "in.gii", "o.gii"]
            p = subprocess.run(
                [*program, *args], cwd=folder, env=env, capture_output=True, timeout=60, check=False
            )
            print(f"{kinds:32} {who:10} status {p.returncode:4} {left(folder)}")


if __name__ == "__main__":
    main()
