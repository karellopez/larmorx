# SPDX-License-Identifier: Apache-2.0
"""The folders of subjects that the comparisons begin from."""

from pathlib import Path

from recon import Scene

ONE = {
    "T1.nii": "image\n",
    "T1b.nii": "another image\n",
    "T2.nii": "T2\n",
    "FLAIR.nii": "FLAIR\n",
    "mask.mgz": "mask\n",
    "e.txt": "mri_deface -x 1\nmris_sphere -y 2\n",
}
#: A subject whose images are converted, and nothing else.
NEW = ONE | {"sub/mri/orig/001.mgz": "run 1\n"}
#: The files of a subject after a whole classic run.
FULL = {
    name: f"-> {to}" if to else "" if name.endswith("/") else f"{name}, made before\n"
    for name, _, to in (
        line.partition(" -> ")
        for line in (Path(__file__).parent / "full.txt").read_text().splitlines()
    )
}
DONE = ONE | FULL | {"fsaverage": "-> <FS>/subjects/fsaverage"}

SCENES = {
    "none": Scene(ONE),
    "new": Scene(NEW),
    "two": Scene(NEW | {"sub/mri/orig/002.mgz": "run 2\n"}),
    "done": Scene(DONE),
    "run": Scene(NEW | {"sub/scripts/IsRunning.lh+rh": "somebody\n"}),
    "runlh": Scene(NEW | {"sub/scripts/IsRunning.lh": "somebody\n"}),
    # a base, a time point of it and what a longitudinal run needs
    "base": Scene(
        DONE
        | {"sub/base-tps": "t1\nt2\n", "t1/mri/orig/001.mgz": "1\n", "t2/mri/orig/001.mgz": "2\n"}
    ),
}
