# SPDX-License-Identifier: Apache-2.0
"""The folders of subjects that the comparisons begin from."""

from pathlib import Path

from larmorx_validation.recon_all.recon import Scene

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


def person(name: str, files: dict[str, str], **more: str) -> dict[str, str]:
    """The files of another subject."""
    return {k.replace("sub/", f"{name}/", 1): v for k, v in files.items()} | {
        f"{name}/{k}": v for k, v in more.items()
    }


#: Two finished time points and their finished base.
LONG = (
    ONE
    | person("t1", FULL | {"sub/mri/orig/001.mgz": "1\n"})
    | person("t2", FULL | {"sub/mri/orig/001.mgz": "2\n"})
    | person("b", FULL)
)
LONG |= {"b/base-tps": "t1\nt2\n", "fsaverage": "-> <FS>/subjects/fsaverage"}
LONG |= {f"b/mri/transforms/{t}_to_b.lta": f"{t} to b\n" for t in ("t1", "t2")} | {
    f"b/mri/transforms/b_to_{t}.lta": f"b to {t}\n" for t in ("t1", "t2")
}


def person(name: str, files: dict[str, str]) -> dict[str, str]:
    """The files of another subject."""
    return {k.replace("sub/", f"{name}/", 1): v for k, v in files.items()}


#: Two finished time points and their finished base.
LONG = (
    ONE
    | person("t1", FULL | {"sub/mri/orig/001.mgz": "1\n"})
    | person("t2", FULL | {"sub/mri/orig/001.mgz": "2\n"})
    | person("b", FULL)
)
LONG |= {
    "b/base-tps": "t1\nt2\n",
    "fsaverage": "-> <FS>/subjects/fsaverage",
    "b/mri/aseg.auto_noCCseg.label_intensities.txt": "a table\n",
}
LONG |= {f"b/mri/transforms/{t}_to_b.lta": f"{t} to b\n" for t in ("t1", "t2")}
LONG |= {f"b/mri/transforms/b_to_{t}.lta": f"b to {t}\n" for t in ("t1", "t2")}

SCENES = {
    "none": Scene(ONE),
    "new": Scene(NEW),
    "two": Scene(NEW | {"sub/mri/orig/002.mgz": "run 2\n"}),
    "done": Scene(DONE),
    "run": Scene(NEW | {"sub/scripts/IsRunning.lh+rh": "somebody\n"}),
    "runlh": Scene(NEW | {"sub/scripts/IsRunning.lh": "somebody\n"}),
    "long": Scene(LONG),
    "global": Scene(
        FULL | {"global-expert-options.txt": "recon-all -nosmooth2 -openmp 2\nmris_inflate -n 7\n"}
    ),
    # a base, a time point of it and what a longitudinal run needs
    "base": Scene(
        DONE
        | {"sub/base-tps": "t1\nt2\n", "t1/mri/orig/001.mgz": "1\n", "t2/mri/orig/001.mgz": "2\n"}
    ),
}
