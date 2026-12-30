# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_register -align`'s new linear start on a head: FreeSurfer's program against ITSELF, the affine's seventh digit changed.

    WORK=<a scratch folder> python -P start_spread.py [runs]

The head is the orchestrator's of its check of relay 49: ds000228-sub-pixar008's recorded `norm.mgz` with a slope across it and noise,
recon-all's atlas, `-FIXED -levels 1 -align -A 4 -N 3 -mask`. Printed: each run's linear steps with their gains, and how far each two
runs' nodes lie apart. Two runs at a time, two threads each; about ten minutes and 4 GiB a run."""

import gzip
import itertools
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.oracle_cache.store import workspace

ORACLE = workspace() / "oracles/freesurfer-8.2.0"
FS = ORACLE / "root/usr/local/freesurfer/8.2.0"
ATLAS = FS / "average/RB_all_2020-01-02.gca"
WORK = Path(os.environ["WORK"]) / "start-spread"


def head(d: Path, k: int) -> None:
    run = next((ORACLE / "runs").glob("ds000228*-classic*"))
    mri = next(
        p / "mri" for p in (run / "subjects").glob("sub-*") if (p / "mri/norm.mgz").is_file()
    )
    d.mkdir(parents=True)
    image = nib.load(mri / "norm.mgz")
    a = np.asarray(image.dataobj).astype(float)
    slope = np.linspace(-0.05, 0.07, 256)[None, :, None]
    b = np.where(a > 0, a * (1 + slope) + np.random.default_rng(4802).normal(0, 2, a.shape), 0)
    header = image.header.copy()
    header.set_data_dtype(np.uint8)
    nib.save(nib.MGHImage(np.clip(np.rint(b), 0, 255).astype("u1"), image.affine, header), d / "norm.mgz")  # fmt: skip
    shutil.copyfile(mri / "brainmask.mgz", d / "bm.mgz")
    lines, rows = (mri / "transforms/talairach.lta").read_text().splitlines(), 0
    for i, line in enumerate(lines):
        v = line.split()
        if len(v) == 4 and re.fullmatch(r"-?\d+\.\d+(e[-+]\d+)?", v[0]) and rows < 3:
            rows += 1
            if k:
                g = np.random.default_rng(100 * k + rows)
                lines[i] = " ".join(f"{float(x) * (1 + int(g.integers(-1, 2)) * 1e-7):.15e}" for x in v)  # fmt: skip
    (d / "t.lta").write_text("\n".join(lines) + "\n")


def run(k: int) -> tuple[int, str, np.ndarray]:
    d = WORK / str(k)
    head(d, k)
    env = {
        "PATH": f"{FS}/bin:/usr/bin:/bin", "FREESURFER_HOME": str(FS), "FS_LICENSE": "/usr/local/freesurfer/license.txt", "HOME": str(d),
        "LD_LIBRARY_PATH": ":/usr/local/cuda-5.0/lib64", "USER": "me", "LC_ALL": "C", "OMP_NUM_THREADS": "2",
    }  # fmt: skip
    words = (
        f"-FIXED -levels 1 -align -A 4 -N 3 -mask bm.mgz -T t.lta norm.mgz {ATLAS} out.m3z".split()
    )
    r = subprocess.run(["mri_ca_register", *words], cwd=d, env=env, capture_output=True, text=True, errors="replace", timeout=6000)  # fmt: skip
    steps = re.findall(r"^(\d{4}): .*?\((\S+)%\).*LIN", r.stdout, re.M)
    raw = gzip.decompress((d / "out.m3z").read_bytes())
    count = int(np.prod(np.frombuffer(raw, ">i4", 3, 4)))
    node = np.dtype([("orig", ">f4", 3), ("place", ">f4", 3), ("other", ">i4", 3)])
    return k, " ".join(f"{int(a)}:{b}" for a, b in steps), np.frombuffer(raw, node, count, 24)["place"].astype(float)  # fmt: skip


def main() -> None:
    shutil.rmtree(WORK, ignore_errors=True)
    places = {}
    with ThreadPoolExecutor(2) as pool:
        for k, steps, p in pool.map(run, range(int(sys.argv[1]) if len(sys.argv) > 1 else 5)):
            places[k] = p
            print(f"run {k}: {steps}", flush=True)
    for a, b in itertools.combinations(places, 2):
        e = np.linalg.norm(places[a] - places[b], axis=1)
        print(f"{a} and {b}: farthest {e.max():.3f} voxel, mean {e.mean():.4f}")


if __name__ == "__main__":
    main()
