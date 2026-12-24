# SPDX-License-Identifier: Apache-2.0
"""The clean room's speed beside Workbench's, at the same thread counts, on a recorded head's left hemisphere and a
functional series (README.md). It needs the ``larmorx`` program alone. The files are made once in the folder that
is given; the series is ``bold.nii.gz`` with 20 volumes and its head's surfaces under ``series/``."""

import argparse
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path

import nibabel
import numpy as np
from larmorx_validation.parity import workbench, workbench_real
from larmorx_validation.parity.workbench_files import array, gifti

CALLS = {
    "mask, 60 columns": "-metric-mask bold.func.gii L.roi.shape.gii out.func.gii",
    "mask, 2 columns": "-metric-mask L.maps.shape.gii L.roi.shape.gii out.shape.gii",
    "affine": "-surface-apply-affine L.white.surf.gii affine.txt out.surf.gii",
    "modify sphere": "-surface-modify-sphere L.sphere.reg.surf.gii 100 out.surf.gii",
    "regression": "-surface-affine-regression L.white.surf.gii L.sphere.reg.surf.gii out.txt",
    "sphere": "-surface-sphere-project-unproject L.sphere.reg.surf.gii L.fsaverage.surf.gii L.fsLR.surf.gii out.surf.gii",
    "resample, 2 columns": "-metric-resample L.maps.shape.gii L.sphere.reg.surf.gii L.fsLR.surf.gii ADAP_BARY_AREA out.shape.gii -area-surfs L.white.surf.gii L.fsaverage.surf.gii -current-roi L.roi.shape.gii",
    "resample, 60 columns": "-metric-resample bold.func.gii L.sphere.reg.surf.gii L.fsLR.surf.gii ADAP_BARY_AREA out.func.gii -area-surfs L.white.surf.gii L.fsaverage.surf.gii -current-roi L.roi.shape.gii",
    "fill holes": "-metric-fill-holes L.white.surf.gii L.roi.shape.gii out.shape.gii",
    "remove islands": "-metric-remove-islands L.white.surf.gii L.roi.shape.gii out.shape.gii",
    "dilate nearest, 60 columns": "-metric-dilate bold-holes.func.gii L.white.surf.gii 10 out.func.gii -nearest",
    "dilate weighted, 60 columns": "-metric-dilate bold-holes.func.gii L.white.surf.gii 10 out.func.gii",
    "dilate linear, 2 columns": "-metric-dilate L.maps.shape.gii L.white.surf.gii 3 out.shape.gii -linear",
    "signed distance": "-create-signed-distance-volume L.white.surf.gii t1w.nii.gz out.nii.gz",
    "ribbon, 20 volumes": "-volume-to-surface-mapping series/bold.nii.gz series/L.midthickness.surf.gii out.func.gii -ribbon-constrained series/L.white.surf.gii series/L.pial.surf.gii -volume-roi series/good.nii.gz",
    "trilinear, 20 volumes": "-volume-to-surface-mapping series/bold.nii.gz series/L.midthickness.surf.gii out.func.gii -trilinear",
    "warpfield": "-surface-apply-warpfield series/L.white.surf.gii warp.nii.gz out.surf.gii",
    "surface resample": "-surface-resample L.white.surf.gii L.sphere.reg.surf.gii L.fsLR.surf.gii BARYCENTRIC out.surf.gii",
}


def fill(where: Path) -> None:
    """The adult head's files and a metric of 60 noisy columns."""
    workbench_real.fill("adult", where)
    n = 123004
    x = np.random.default_rng(1).normal(size=(60, n)) * 3
    trend = np.sin(np.arange(n) / 900) * 100 + 700
    columns = [
        array(trend + k * 0.1 + v, intent="NORMAL", names={"Name": f"volume {k}"})
        for k, v in enumerate(x)
    ]
    text = gifti(*columns, entries={"AnatomicalStructurePrimary": "CortexLeft"})
    (where / "bold.func.gii").write_text(text, encoding="utf-8")
    # the same with holes, as a series mapped from a volume has them
    holes = np.isin(np.arange(n) // 23, np.random.default_rng(2).integers(0, n // 23, 400))
    columns = [
        array(
            np.where(holes, 0, trend + k * 0.1 + v), intent="NORMAL", names={"Name": f"volume {k}"}
        )
        for k, v in enumerate(x)
    ]
    text = gifti(*columns, entries={"AnatomicalStructurePrimary": "CortexLeft"})
    (where / "bold-holes.func.gii").write_text(text, encoding="utf-8")


def fill_series(where: Path) -> None:
    """The series, its head, and a field of displacements over the head."""
    shutil.copytree(workbench_real.series("adult", 20), where / "series")
    field = np.random.default_rng(3).normal(size=(91, 109, 91, 3)).astype(np.float32)
    affine = np.diag([-2.0, 2, 2, 1])
    affine[:3, 3] = [90, -126, -72]
    nibabel.save(nibabel.Nifti1Image(field, affine), where / "warp.nii.gz")


def run(argv: list[str], env: dict[str, str], where: Path) -> tuple[float, float]:
    """Wall time and processor time in ms."""
    start = time.perf_counter()
    p = subprocess.Popen(
        argv, env=env, cwd=where, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    _, status, used = os.wait4(p.pid, 0)
    wall = time.perf_counter() - start
    if status != 0:
        raise SystemExit(f"{argv[0]} failed on {argv[1:3]}")
    return wall * 1000, (used.ru_utime + used.ru_stime) * 1000


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("calls", nargs="*", help=f"some of {', '.join(CALLS)} (default: all)")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--threads", default="1,4,8")
    args = parser.parse_args()
    if not args.folder.exists():
        args.folder.mkdir(parents=True)
        fill(args.folder)
    if not (args.folder / "series").exists():
        fill_series(args.folder)
    found = workbench.official()
    larmorx = workbench.candidate(clean_room=True)
    if found is None or larmorx is None:
        raise SystemExit("no official program, or no larmorx program")
    program, env = found
    print(
        "| Call | Threads | Workbench (ms, processor) | larmorx | Faster | Load |\n|---|---|---|---|---|---|"
    )
    for name in args.calls or CALLS:
        words = CALLS[name].split()
        for n in args.threads.split(","):
            both = ([], [])
            for _ in range(args.runs):
                both[0].append(
                    run([str(program), *words], {**env, "OMP_NUM_THREADS": n}, args.folder)
                )
                both[1].append(
                    run(
                        [larmorx[0], "--n-threads", n, *larmorx[1:], *words],
                        {"PATH": env["PATH"]},
                        args.folder,
                    )
                )
            a, b = ([statistics.median(r[k] for r in runs) for k in range(2)] for runs in both)
            load = os.getloadavg()[0]
            print(f"| {name} | {n} | {a[0]:.0f} ({a[1]:.0f}) | {b[0]:.0f} ({b[1]:.0f}) | {a[0] / b[0]:.1f} | {load:.0f} |", flush=True)  # fmt: skip


if __name__ == "__main__":
    main()
