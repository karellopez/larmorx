# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s speed, Workbench beside larmorx at the same thread counts (README.md)."""

import argparse
import os
import resource
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import numpy as np
from larmorx_validation.parity import workbench, workbench_real

import larmorx as lx

CALLS = {
    "mask, 60 columns": "-metric-mask bold.func.gii L.roi.shape.gii out.func.gii",
    "mask, 2 columns": "-metric-mask L.maps.shape.gii L.roi.shape.gii out.shape.gii",
    "affine": "-surface-apply-affine L.white.surf.gii affine.txt out.surf.gii",
    "sphere": "-surface-sphere-project-unproject L.sphere.reg.surf.gii L.fsaverage.surf.gii L.fsLR.surf.gii out.surf.gii",
    "distance": "-create-signed-distance-volume L.white.surf.gii t1w.nii.gz out.nii.gz",
    "resample, 2 columns": "-metric-resample L.maps.shape.gii L.sphere.reg.surf.gii L.fsLR.surf.gii ADAP_BARY_AREA out.shape.gii -area-surfs L.white.surf.gii L.fsaverage.surf.gii -current-roi L.roi.shape.gii",
    "resample, 60 columns": "-metric-resample bold.func.gii L.sphere.reg.surf.gii L.fsLR.surf.gii ADAP_BARY_AREA out.func.gii -area-surfs L.white.surf.gii L.fsaverage.surf.gii -current-roi L.roi.shape.gii",
    "surface resample": "-surface-resample L.white.surf.gii L.sphere.reg.surf.gii L.fsLR.surf.gii BARYCENTRIC out.surf.gii",
    "holes": "-metric-fill-holes L.white.surf.gii L.roi.shape.gii out.shape.gii",
    "regression": "-surface-affine-regression L.white.surf.gii L.sphere.reg.surf.gii out.txt",
    "modify sphere": "-surface-modify-sphere L.sphere.reg.surf.gii 100 out.surf.gii",
}


def fill(where: Path) -> None:
    """The recorded head's left hemisphere, and a metric of 60 noisy columns."""
    workbench_real.fill("adult", where)
    maps = lx.workbench.Metric.load(where / "L.maps.shape.gii").data
    rng = np.random.default_rng(1)
    noise = rng.normal(size=(len(maps), 60)) * 3
    columns = maps[:, :1] * 100 + maps[:, 1:2] * np.arange(60) + noise
    lx.workbench.Metric(columns, structure="CortexLeft").save(where / "bold.func.gii")


def run(argv: list[str], env: dict[str, str], where: Path) -> tuple[float, float]:
    """Wall and processor time in ms."""
    before, start = resource.getrusage(resource.RUSAGE_CHILDREN), time.perf_counter()
    subprocess.run(argv, env=env, cwd=where, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)  # fmt: skip
    wall, after = time.perf_counter() - start, resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    return wall * 1000, cpu * 1000


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("calls", nargs="*", help=f"some of {', '.join(CALLS)} (default: all)")
    parser.add_argument("--runs", type=int, default=7, help="pairs of runs, one after the other")
    parser.add_argument("--threads", default="1,4,8")
    args = parser.parse_args()
    if why := workbench.available() or workbench_real.unavailable("adult"):
        raise SystemExit(why)
    program, env = workbench.official()  # type: ignore[misc]
    larmorx = workbench.candidate() or []
    print(
        "| Call | Threads | Workbench (ms, processor) | larmorx | Faster | Load |\n|---|---|---|---|---|---|"
    )
    with tempfile.TemporaryDirectory(prefix="lx-workbench-timing_") as folder:
        fill(Path(folder))
        for name in args.calls or CALLS:
            words = CALLS[name].split()
            for n in args.threads.split(","):
                pairs = [
                    (
                        run([str(program), *words], {**env, "OMP_NUM_THREADS": n}, Path(folder)),
                        run([larmorx[0], "--n-threads", n, *larmorx[1:], *words], {"PATH": env["PATH"]}, Path(folder)),
                    )
                    for _ in range(args.runs)
                ]  # fmt: skip
                a, a_cpu, b, b_cpu = (
                    statistics.median(p[i][k] for p in pairs) for i in (0, 1) for k in (0, 1)
                )
                print(
                    f"| {name} | {n} | {a:.0f} ({a_cpu:.0f}) | {b:.0f} ({b_cpu:.0f}) | {a / b:.1f} | {os.getloadavg()[0]:.0f} |",
                    flush=True,
                )


if __name__ == "__main__":
    main()
