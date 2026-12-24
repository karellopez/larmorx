# SPDX-License-Identifier: Apache-2.0
"""``python -P prepare.py [head ...]``: the bench's inputs, from the recorded heads (read only) or, for the
new heads (``new``, ``drawn``, ``standard``, ``tumours``), from what ``new_heads.py``, ``drawn_heads.py``,
``standard_heads.py`` and ``tumours.py`` fetched; those files are removed afterwards.

For every head and hemisphere, in ``oracles/inputs/surface-registration/heads/<head>/<L|R>/``:

- ``sphere.surf.gii``: FreeSurfer's sphere before any registration (``?h.sphere``), its numbers;
- ``sphere.reg.surf.gii``: FreeSurfer's own registration (``?h.sphere.reg``), on fsaverage's sphere;
- ``sulc.shape.gii``: the sulcal depth with its sign turned, as sMRIPrep gives it to MSM;
- ``maps.npz``: sulc (turned), curv, thickness, the grey-white contrast, the parcels of ``aparc``
  and ``aparc.a2009s``, the cortex mask, the white and the middle surface; of the people of
  ``drawn_heads.py`` the parcels drawn by hand (``drawn``) and no contrast (their FreeSurfer had none).

And sMRIPrep's package data (its atlas spheres, the reference sulcal map, MSM's configuration)
and TemplateFlow's fsLR meshes copied out of fMRIPrep's image into ``smriprep/``.
"""

import subprocess
import sys
from pathlib import Path

import nibabel as nb
import numpy as np
from common import (
    AGAIN,
    DRAWN,
    FS_HEMI,
    HEADS,
    HEMIS,
    IMAGE,
    NEW,
    RUNS,
    STANDARD,
    TUMOURS,
    WORK,
    folder,
    named,
    write_map,
    write_surface,
)

PACKAGE = "/app/.pixi/envs/fmriprep/lib/python3.12/site-packages/smriprep/data"
#: The image's TemplateFlow: fsLR's meshes of 32k vertices, the ones fMRIPrep's CIFTI files use.
FSLR = "/home/fmriprep/.cache/templateflow/tpl-fsLR"

#: The heads whose files were fetched, not recorded here.
FETCHED = NEW | DRAWN | STANDARD | TUMOURS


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


#: The parcels of Mindboggle's protocol (DKT31).
DKT = [
    "caudalanteriorcingulate",
    "caudalmiddlefrontal",
    "cuneus",
    "entorhinal",
    "fusiform",
    "inferiorparietal",
    "inferiortemporal",
    "isthmuscingulate",
    "lateraloccipital",
    "lateralorbitofrontal",
    "lingual",
    "medialorbitofrontal",
    "middletemporal",
    "parahippocampal",
    "paracentral",
    "parsopercularis",
    "parsorbitalis",
    "parstriangularis",
    "pericalcarine",
    "postcentral",
    "posteriorcingulate",
    "precentral",
    "precuneus",
    "rostralanteriorcingulate",
    "rostralmiddlefrontal",
    "superiorfrontal",
    "superiorparietal",
    "superiortemporal",
    "supramarginal",
    "transversetemporal",
    "insula",
]


def drawn(path: Path) -> np.ndarray:
    """Each vertex's hand-drawn parcel: its place in ``DKT``, -1 where there is none."""
    labels, _, names = nb.freesurfer.read_annot(path)
    names = [n.decode() for n in names]
    odd = [n for i, n in enumerate(names) if n not in DKT and (labels == i).any()]
    if set(odd) - {"unknown", "corpuscallosum"}:
        print(path, "names outside the protocol:", odd)
    number = np.array([DKT.index(n) if n in DKT else -1 for n in names])
    return np.where(labels < 0, -1, number[labels])


def parcels(path: Path) -> np.ndarray:
    """Each vertex's parcel as its number in the first recorded head's list (-1: none), so that two
    versions of FreeSurfer with their parcels in another order compare by name."""
    run, subject, _ = HEADS["ds000005"]
    listed = RUNS / run / "subjects" / subject / "label" / path.name
    order = {n: i for i, n in enumerate(nb.freesurfer.read_annot(listed)[2])}
    labels, _, names = nb.freesurfer.read_annot(path)
    number = np.array([order.get(n, len(order) + i) for i, n in enumerate(names)])
    return np.where(labels < 0, -1, number[labels])


def head(name: str) -> None:
    if name in FETCHED:
        surf = label = WORK / "downloads" / name
    else:
        run, subject, _ = (HEADS | AGAIN)[name]
        surf, label = (RUNS / run / "subjects" / subject / d for d in ("surf", "label"))
    for hemi in HEMIS:
        h = FS_HEMI[hemi]
        out = folder(name, hemi)
        xyz, faces = nb.freesurfer.read_geometry(surf / f"{h}.sphere")
        write_surface(out / "sphere.surf.gii", xyz, faces, hemi, sphere=True)
        reg, faces2 = nb.freesurfer.read_geometry(surf / f"{h}.sphere.reg")
        assert np.array_equal(faces, faces2)
        write_surface(out / "sphere.reg.surf.gii", reg, faces, hemi, sphere=True)
        white, _ = nb.freesurfer.read_geometry(surf / f"{h}.white")
        outer = surf / f"{h}.pial"
        pial, _ = nb.freesurfer.read_geometry(outer if outer.exists() else surf / f"{h}.pial.T1")
        sulc = -nb.freesurfer.read_morph_data(surf / f"{h}.sulc")
        write_map(out / "sulc.shape.gii", sulc, hemi, f"{name}_{hemi}_sulc")
        cortex = np.zeros(len(xyz), bool)
        inside = nb.freesurfer.read_label(label / f"{h}.cortex.label")
        if inside.max() < len(xyz):
            cortex[inside] = True
        else:
            # HLN-12-2's left label (and its aparc.a2009s) are of an earlier surface; its aparc fits
            region, _, names = nb.freesurfer.read_annot(label / f"{h}.aparc.annot")
            wall = [i for i, n in enumerate(names) if n in (b"unknown", b"corpuscallosum")]
            cortex = (region >= 0) & ~np.isin(region, wall)
            print(name, hemi, "the cortex from aparc: cortex.label is of another surface")
        more = {}
        if (surf / f"{h}.w-g.pct.mgh").exists():
            contrast = np.asarray(nb.load(surf / f"{h}.w-g.pct.mgh").dataobj).ravel()
            more["contrast"] = contrast.astype(np.float64)
        if (label / f"{h}.aparc.a2009s.annot").exists():
            region = parcels(label / f"{h}.aparc.a2009s.annot")
            if len(region) == len(xyz):
                more["a2009s"] = region
        if name in DRAWN:
            more["drawn"] = drawn(label / f"{h}.labels.DKT31.manual.annot")
        np.savez_compressed(
            out / "maps.npz",
            sulc=sulc.astype(np.float64),
            curv=nb.freesurfer.read_morph_data(surf / f"{h}.curv").astype(np.float64),
            thickness=nb.freesurfer.read_morph_data(surf / f"{h}.thickness").astype(np.float64),
            aparc=parcels(label / f"{h}.aparc.annot"),
            cortex=cortex,
            white=white.astype(np.float32),
            middle=((white + pial) / 2).astype(np.float32),
            **more,
        )
        print(name, hemi, len(xyz), "vertices", int(cortex.sum()), "in the cortex", flush=True)
    if name in FETCHED:
        # the BOLD series and its files stay for function.py; the rest can be fetched again
        for f in surf.iterdir():
            if f.name.split(".")[0] in ("lh", "rh"):
                f.unlink()


def main() -> None:
    package_data()
    for name in named(sys.argv[1:] or [*HEADS, *AGAIN]):
        head(name)


if __name__ == "__main__":
    main()
