# SPDX-License-Identifier: Apache-2.0
"""`mris_volmask` on more made heads than the open probe has: beside `../freesurfer-mris-volmask-probe/compare.py`, whose driver it uses.

- `plane-*`: surfaces with a side that lies in, or a hair's breadth from, the voxels' centres: what the last bits of a distance are made of, and which voxels
  lie on the surface itself;
- `edit-*`: `--edit_aseg` on segmentations of other types, on surfaces at the volume's faces, outside it, crossing each other, of other geometries;
- `far-*`: distances farther than a face looks itself.

    python -P volmask_more.py --candidate '<command line with {mode}>' [--only ...] [--random <n>]
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.freesurfer import blackbox
from larmorx_validation.freesurfer.blackbox import Case, Probe

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location(
    "volmask_probe", HERE.parent / "freesurfer-mris-volmask-probe" / "compare.py"
)
vm = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(vm)


def surfaces(name: str, *words: str) -> list[str]:
    return ["--surf_white", f"{name}w", "--surf_pial", f"{name}p", *words, "subj"]


def make_planes(ws: Path, d: Path) -> None:
    vm.make_small(ws, d)
    surf = d / "subj/surf"
    unit, faces = vm.ball(4, ws)
    rng = np.random.default_rng(6)
    mirror = vm.AFFINE.copy()
    mirror[0] *= -1
    info = vm.geometry(mirror, vm.DIMS)
    for name, noise in (("exact", (0, 0)), ("hair", (1e-3, 3e-5)), ("breath", (3e-8, 1e-6))):
        for hemi, slope in (("lh", 0.0), ("rh", 0.5)):
            for kind, eps in zip("wp", noise, strict=True):
                xy = unit[:, :2] * (9, 13) + (22, 20) + rng.normal(size=(len(unit), 2)) * 0.05
                xy = np.round(xy * 64) / 64
                plane = 18 + (xy[:, 0] - 22) * slope
                top = plane + eps * rng.normal(size=len(unit))
                z = np.where(unit[:, 2] > 0, top, plane + 6 * unit[:, 2])
                vm.save_surface(surf / f"{hemi}.{name}{kind}", np.c_[xy, z], faces)
                vm.save_surface(surf / f"{hemi}.m{name}{kind}", np.c_[xy, z], faces, info)
    seg = np.asarray(nb.load(d / "subj/mri/aseg.mgz").dataobj)
    for name, kind, add in (("short", np.int16, 0), ("int", np.int32, 0), ("float", np.float32, 0.0), ("half", np.float32, 0.5), ("below", np.float32, -0.25)):  # fmt: skip
        nb.save(nb.MGHImage((seg + add).astype(kind), vm.AFFINE), d / f"subj/mri/{name}.mgz")
    two = np.stack([seg, seg[::-1]], axis=3)
    nb.save(nb.MGHImage(two, vm.AFFINE), d / "subj/mri/two.mgz")


PLANES = ("exact", "hair", "breath")
SHAPES = ("cross", "near", "low", "part", "out", "turn", "other", "none", "mirror", "flat", "flat0")
MORE: list[tuple[str, list[str]]] = [
    *[(f"plane-{n}", surfaces(n, "--save_distance", "--save_ribbon")) for n in PLANES],
    *[(f"plane-{n}-1", surfaces(n, "--save_distance", "--cap_distance", "1")) for n in PLANES],
    *[(f"plane-mirror-{n}", surfaces(f"m{n}", "--save_distance")) for n in PLANES],
    *[(f"plane-{n}-edit", surfaces(n, "--edit_aseg")) for n in PLANES],
    *[(f"edit-{n}", ["--edit_aseg", "--aseg_name", n, "subj"]) for n in ("short", "int", "float", "half", "below", "two", "shifted", "coarse", "float2")],
    *[(f"edit-{n}", surfaces(n, "--edit_aseg")) for n in SHAPES],
    *[(f"limit-{c}", ["--cap_distance", c, "--save_distance", "--save_ribbon", "subj"]) for c in ("1e10", "1e18", "1e19", "1.8446742e19", "1.8446744e19", "1e20", "1e30", "1e39", "1e155", "1e300", "0x1p4", "1.0000001", "0.9999999")],
    *[(f"far-{n}", surfaces(n, "--save_distance", "--cap_distance", c)) for n, c in (("near", "4.5"), ("cross", "12"), ("part", "100"), ("out", "30"), ("low", "4"), ("turn", "6.25"))],
    ("limit-text", ["--cap_distance", "nan", "--save_distance", "subj"]),
    ("limit-large", ["--cap_distance", "inf", "--save_distance", "subj"]),
    ("label-plus", ["--label_left_white", "+7", "--label_right_white", " 9", "subj"]),
    ("label-minus-0", ["--label_left_white", "-0", "subj"]),
    ("verbatim-names", ["--surf_white", "../surf/white", "subj"]),
    ("lh-edit-distance", ["--edit_aseg", "--lh-only", "--save_distance", "--save_ribbon", "subj"]),
]  # fmt: skip


def cases(n: int, seed: int) -> list[Case]:
    return [Case(name, words) for name, words in MORE]


PROBE = Probe(
    program="mris_volmask",
    cases=cases,
    inputs={"small": make_planes},
    volatile=(vm.TOOK,),
    mask=vm.mask,
    refused=("--verbose",),
)

if __name__ == "__main__":
    sys.exit(blackbox.main(PROBE, __doc__))
