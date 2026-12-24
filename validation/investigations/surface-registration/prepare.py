# SPDX-License-Identifier: Apache-2.0
"""``python -P prepare.py [head ...]``: the bench's inputs, from the recorded heads (read only).

For every head and hemisphere, in ``oracles/inputs/surface-registration/heads/<head>/<L|R>/``:

- ``sphere.surf.gii``: FreeSurfer's sphere before any registration (``?h.sphere``), its numbers;
- ``sphere.reg.surf.gii``: FreeSurfer's own registration (``?h.sphere.reg``), on fsaverage's sphere;
- ``sulc.shape.gii``: the sulcal depth with its sign turned, as sMRIPrep gives it to MSM;
- ``maps.npz``: sulc (turned), curv, thickness, the grey-white contrast, the parcels of ``aparc``
  and ``aparc.a2009s``, the cortex mask, the white and the middle surface.

And sMRIPrep's package data (its atlas spheres, the reference sulcal map, MSM's configuration)
and TemplateFlow's fsLR meshes copied out of fMRIPrep's image into ``smriprep/``.
"""

import subprocess
import sys

import nibabel as nb
import numpy as np
from common import (
    AGAIN,
    FS_HEMI,
    HEADS,
    HEMIS,
    IMAGE,
    RUNS,
    WORK,
    folder,
    write_map,
    write_surface,
)

PACKAGE = "/app/.pixi/envs/fmriprep/lib/python3.12/site-packages/smriprep/data"
#: The image's TemplateFlow: fsLR's meshes of 32k vertices, the ones fMRIPrep's CIFTI files use.
FSLR = "/home/fmriprep/.cache/templateflow/tpl-fsLR"


def package_data() -> None:
    out = WORK / "smriprep"
    if all((out / d).is_dir() for d in ("atlases", "msm", "tpl-fsLR")):
        return
    out.mkdir(parents=True, exist_ok=True)
    copy = f"cp -r {PACKAGE}/atlases {PACKAGE}/msm {FSLR} /out/ && chmod -R u+w /out"
    subprocess.run(
        [
            "apptainer",
            "exec",
            "--cleanenv",
            "--no-home",
            "--bind",
            f"{out}:/out",
            str(IMAGE),
            "bash",
            "-c",
            copy,
        ],
        check=True,
    )


def head(name: str) -> None:
    run, subject, _ = (HEADS | AGAIN)[name]
    base = RUNS / run / "subjects" / subject
    for hemi in HEMIS:
        h = FS_HEMI[hemi]
        surf, label = base / "surf", base / "label"
        out = folder(name, hemi)
        xyz, faces = nb.freesurfer.read_geometry(surf / f"{h}.sphere")
        write_surface(out / "sphere.surf.gii", xyz, faces, hemi, sphere=True)
        reg, faces2 = nb.freesurfer.read_geometry(surf / f"{h}.sphere.reg")
        assert np.array_equal(faces, faces2)
        write_surface(out / "sphere.reg.surf.gii", reg, faces, hemi, sphere=True)
        white, _ = nb.freesurfer.read_geometry(surf / f"{h}.white")
        pial, _ = nb.freesurfer.read_geometry(surf / f"{h}.pial")
        sulc = -nb.freesurfer.read_morph_data(surf / f"{h}.sulc")
        write_map(out / "sulc.shape.gii", sulc, hemi, f"{name}_{hemi}_sulc")
        cortex = np.zeros(len(xyz), bool)
        cortex[nb.freesurfer.read_label(label / f"{h}.cortex.label")] = True
        contrast = np.asarray(nb.load(surf / f"{h}.w-g.pct.mgh").dataobj).ravel()
        np.savez(
            out / "maps.npz",
            sulc=sulc.astype(np.float64),
            curv=nb.freesurfer.read_morph_data(surf / f"{h}.curv").astype(np.float64),
            thickness=nb.freesurfer.read_morph_data(surf / f"{h}.thickness").astype(np.float64),
            contrast=contrast.astype(np.float64),
            aparc=nb.freesurfer.read_annot(label / f"{h}.aparc.annot")[0],
            a2009s=nb.freesurfer.read_annot(label / f"{h}.aparc.a2009s.annot")[0],
            cortex=cortex,
            white=white,
            middle=(white + pial) / 2,
        )
        print(name, hemi, len(xyz), "vertices", int(cortex.sum()), "in the cortex", flush=True)


def main() -> None:
    package_data()
    for name in sys.argv[1:] or (*HEADS, *AGAIN):
        head(name)


if __name__ == "__main__":
    main()
