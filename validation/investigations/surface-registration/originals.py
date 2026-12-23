# SPDX-License-Identifier: Apache-2.0
"""``python -P originals.py fs|msm|spread [--jobs N] [head ...]``: the two registrations compared
with, on fsLR's sphere, as sMRIPrep 0.19.2 (fMRIPrep 25.2.6) makes them.

- ``fs``: FreeSurfer's recorded registration (``mris_register``, to fsaverage), carried to fsLR by
  Workbench's ``-surface-sphere-project-unproject`` (sMRIPrep's ``fsLR_reg_wf``).
- ``msm``: MSMSulc (sMRIPrep's ``msm_sulc_wf``): Workbench's ``-surface-affine-regression`` of the
  sphere on ``fs``'s, ``-surface-apply-affine``, ``-surface-modify-sphere ... 100``, then ``msm
  --conf=MSMSulcStrainFinalconf`` with the turned sulcal depth and fsLR's reference map.
- ``spread``: MSM again on inputs that differ by nothing real: ``bit`` (every coordinate of its
  start sphere moved by one unit in its last place, up or down at random) and ``turn`` (its start
  sphere turned by one degree about an axis): how far MSM's own answer moves. Without names: the
  left hemispheres of three heads (each run takes half an hour).

Every program runs from fMRIPrep 25.2.6's image, as a black box, on one thread, through the
oracle cache. The results go beside the inputs (``<method>.surf.gii``, ``<method>.json``: the
command and the seconds).
"""

from __future__ import annotations

import argparse
import shutil
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from common import (
    HEADS,
    HEMIS,
    WORK,
    atlas,
    folder,
    in_image,
    read_surface,
    ref_sphere,
    ref_sulc,
    save_json,
    write_surface,
)

#: Whose left hemispheres ``spread`` runs: an adult, the child, the glioma.
SPREAD = ("ds000005", "ds000228", "ds005003")
CONF = WORK / "smriprep" / "msm" / "MSMSulcStrainFinalconf"


def freesurfer(head: str, hemi: str) -> None:
    d = folder(head, hemi)
    work = d / "fs"
    done = in_image(
        "wb_command",
        [
            "-surface-sphere-project-unproject",
            d / "sphere.reg.surf.gii",
            atlas(f"fs_{hemi}/fsaverage.{hemi}.sphere.164k_fs_{hemi}.surf.gii"),
            atlas(
                f"fs_{hemi}/fs_{hemi}-to-fs_LR_fsaverage.{hemi}_LR.spherical_std.164k_fs_{hemi}.surf.gii"
            ),
            work / "fslr.surf.gii",
        ],
        work,
    )
    xyz, faces = read_surface(work / "fslr.surf.gii")
    write_surface(d / "freesurfer.surf.gii", xyz, faces, hemi, sphere=True)
    save_json(d / "freesurfer.json", {"program": "mris_register, wb_command", "s": done.seconds})


def start(head: str, hemi: str):
    """MSM's start: the sphere turned onto FreeSurfer's registration (sMRIPrep's three steps)."""
    d = folder(head, hemi)
    work = d / "msm-start"
    in_image(
        "wb_command",
        ["-surface-affine-regression", d / "sphere.surf.gii", d / "freesurfer.surf.gii"]
        + [work / "affine.mat"],
        work,
    )
    in_image(
        "wb_command",
        ["-surface-apply-affine", d / "sphere.surf.gii", work / "affine.mat"]
        + [work / "turned.surf.gii"],
        work,
    )
    in_image(
        "wb_command",
        ["-surface-modify-sphere", work / "turned.surf.gii", "100", work / "start.surf.gii"],
        work,
    )
    return work / "start.surf.gii"


def msm(head: str, hemi: str, kind: str = "msm") -> None:
    d = folder(head, hemi)
    work = d / f"{kind}-run"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    sphere = d / "msm-start" / "start.surf.gii"
    xyz, faces = read_surface(sphere)
    rng = np.random.default_rng(20261223)
    if kind == "msm-bit":
        x = xyz.astype(np.float32)
        x = np.where(rng.random(x.shape) < 0.5, np.nextafter(x, np.float32(-1e9)), x)
        x = np.where(rng.random(x.shape) < 0.5, np.nextafter(x, np.float32(1e9)), x)
        sphere = d / "msm-start" / "start-bit.surf.gii"
        write_surface(sphere, x, faces, hemi, sphere=True)
    elif kind == "msm-turn":
        axis = np.array([1.0, 2.0, 2.0]) / 3.0
        angle = np.deg2rad(1.0)
        k = np.array(
            [[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]], float
        )
        turn = np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k
        sphere = d / "msm-start" / "start-turn.surf.gii"
        write_surface(sphere, xyz @ turn.T, faces, hemi, sphere=True)
    args = [
        f"--conf={CONF}",
        f"--indata={d / 'sulc.shape.gii'}",
        f"--inmesh={sphere}",
        f"--out={work / (hemi + '.')}",
        f"--refdata={ref_sulc(hemi)}",
        f"--refmesh={ref_sphere(hemi)}",
        "--verbose",
    ]
    done = in_image("msm", args, work)
    (work / "stdout.txt").write_text(done.stdout, encoding="utf-8")
    out, faces2 = read_surface(work / f"{hemi}.sphere.reg.surf.gii")
    assert np.array_equal(faces, faces2)
    write_surface(d / f"{kind}.surf.gii", out, faces, hemi, sphere=True)
    save_json(d / f"{kind}.json", {"program": "msm", "args": args, "s": done.seconds})


def one(job: tuple[str, str, str]) -> str:
    step, head, hemi = job
    if step == "fs":
        freesurfer(head, hemi)
    elif step == "start":
        start(head, hemi)
    else:
        msm(head, hemi, step)
    return " ".join(job)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("step", choices=("fs", "msm", "spread"))
    p.add_argument("heads", nargs="*")
    p.add_argument("--jobs", type=int, default=3)
    a = p.parse_args()
    steps = {"fs": ["fs"], "msm": ["start", "msm"], "spread": ["msm-bit", "msm-turn"]}[a.step]
    heads, hemis = a.heads or HEADS, HEMIS
    if a.step == "spread" and not a.heads:
        heads, hemis = SPREAD, ("L",)
    for step in steps:
        jobs = [(step, h, x) for h in heads for x in hemis]
        with ProcessPoolExecutor(a.jobs) as pool:
            for text in pool.map(one, jobs):
                print("done", text, flush=True)
    print("FINISHED", a.step, flush=True)


if __name__ == "__main__":
    main()
