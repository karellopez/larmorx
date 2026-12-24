# SPDX-License-Identifier: Apache-2.0
"""``python -P curvature_reference.py``: an experiment of relay 1, a second map beside the sulcal depth.
It carries fsaverage's average curvature (``?h.avg_curv``) and inflated curvature (``?h.inflated.H``)
from the recorded recon-all to fsLR's mesh (``smriprep/<L|R>.ref-*.shape.gii``) and writes each head's
own as GIFTI (``curv.shape.gii``, ``inflated.shape.gii``, extreme values cut). Then:

``ours.py v2 --also curv:ref-avg_curv -- --importance 1,0.5``
``ours.py v5 --also inflated:ref-inflated.H --also curv:ref-avg_curv -- --importance 0.5,0.25,0.25``

FreeSurfer's data is used here to measure what a second map brings; a reference of larmorx's own
would take its place."""

import nibabel as nb
import numpy as np
from common import (
    FS_HEMI,
    HEADS,
    HEMIS,
    RUNS,
    WORK,
    Locator,
    atlas,
    folder,
    read_surface,
    ref_sphere,
    sample,
    write_map,
)


def main() -> None:
    average = RUNS / "ds000005-sub-01-classic/subjects/fsaverage/surf"
    read = nb.freesurfer.read_morph_data
    for x in HEMIS:
        h = FS_HEMI[x]
        name = f"fs_{x}/fs_{x}-to-fs_LR_fsaverage.{x}_LR.spherical_std.164k_fs_{x}.surf.gii"
        mesh, faces = read_surface(atlas(name))
        face, weight = Locator(mesh, faces).find(read_surface(ref_sphere(x))[0])
        for what in ("avg_curv", "inflated.H"):
            v = sample(read(average / f"{h}.{what}").astype(float), faces, face, weight)
            write_map(WORK / "smriprep" / f"{x}.ref-{what}.shape.gii", v, x, what)
        for head, (run, subject, _) in HEADS.items():
            surf = RUNS / run / "subjects" / subject / "surf"
            curv = np.clip(read(surf / f"{h}.curv").astype(float), -0.6, 0.6)
            write_map(folder(head, x) / "curv.shape.gii", curv, x, "curv")
            inflated = read(surf / f"{h}.inflated.H").astype(float)
            inflated = np.clip(inflated, *np.percentile(inflated, [1, 99]))
            write_map(folder(head, x) / "inflated.shape.gii", inflated, x, "inflated.H")


if __name__ == "__main__":
    main()
