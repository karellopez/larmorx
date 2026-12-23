# SPDX-License-Identifier: Apache-2.0
"""fMRIPrep's bbregister on real heads: the port's distance from FreeSurfer's, beside FreeSurfer's own spread.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each head (a BOLD reference of an fMRIPrep reference run and the FreeSurfer recording of the same subject):
FreeSurfer's ``mri_coreg`` as fMRIPrep calls it, then ``bbregister --t2 --6 --init-reg <its LTA> --lta ... --initcost ...``:
FreeSurfer's, the port's with ``reproduce`` and with the default. Then FreeSurfer's again on inputs a user could not tell
from these: ``--draws`` times one voxel in a thousand of the reference moved by a thousandth of its mean, and ``--draws``
times the first registration moved by 0.01 mm and 0.01 degrees.

The distance of two registrations: how far apart they put each vertex of the two white surfaces (mm; mean and largest).

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-segreg/heads.py \\
        --bin <larmorx-freesurfer> --json <heads.json> [--jobs 4] [--draws 3] [--runs <run,...>]
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.freesurfer.blackbox import RUNS
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
from larmorx_validation.oracle_cache.store import workspace

HEADS = (
    "ds000005-sub-01",
    "ds000228-sub-pixar008",
    "ds002422-sub-02",
    "ds005003-sub-RS001",
    "ds005454-sub-16",
)
FILES = ("surf/lh.white", "surf/rh.white", "surf/lh.thickness", "surf/rh.thickness", "label/lh.cortex.label", "label/rh.cortex.label",
         "mri/orig.mgz", "mri/brainmask.mgz", "mri/aparc+aseg.mgz")  # fmt: skip


def matrix(path: Path) -> np.ndarray:
    return np.array([[float(x) for x in ln.split()] for ln in path.read_text().splitlines()[4:8]])


def moved_lta(src: Path, dst: Path, rng: np.random.Generator) -> None:
    """The LTA with its matrix moved by 0.01 mm and 0.01 degrees, in random directions."""
    lines = src.read_text(encoding="utf-8").splitlines()
    k = next(i for i, ln in enumerate(lines) if ln.strip() == "1 4 4") + 1
    m = np.array([[float(x) for x in ln.split()] for ln in lines[k : k + 4]])
    a, t = rng.normal(size=3), rng.normal(size=3)
    a *= np.deg2rad(0.01) / np.linalg.norm(a)
    t *= 0.01 / np.linalg.norm(t)
    d = np.eye(4)
    d[:3, :3] += np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    d[:3, 3] = t
    lines[k : k + 4] = [" ".join(f"{x:.15e}" for x in r) for r in d @ m]
    dst.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--draws", type=int, default=3)
    ap.add_argument("--runs", default=",".join(HEADS))
    a = ap.parse_args()
    ws = workspace()
    env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".", "USER": "probe",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    root = ws / "oracles/inputs/fs-segreg-heads"
    shutil.rmtree(root, ignore_errors=True)
    pool = ThreadPoolExecutor(a.jobs)

    def bbr(d: Path, name: str, bold: str, lta: str, mode: str = "") -> np.ndarray:
        words = ["bbregister", "--s", "s", "--mov", bold, "--t2", "--6", "--reg", f"{name}/r.dat", "--lta", f"{name}/r.lta",
                 "--initcost", f"{name}/r.initcost", "--init-reg", lta]  # fmt: skip
        (d / name).mkdir()
        cmd = words
        if mode:
            cmd = [
                str(a.bin.resolve()),
                "--n-threads",
                "1",
                "--upstream-defects",
                mode,
                "freesurfer",
                *words,
            ]
        p = subprocess.run(cmd, cwd=d, env=env, capture_output=True, text=True)
        if p.returncode != 0:
            raise SystemExit(
                f"{d.name} {name}: exit {p.returncode}\n{p.stdout[-800:]}{p.stderr[-800:]}"
            )
        return matrix(d / name / "r.dat")

    def head(run: str) -> dict:
        d = root / run
        src = next((ws / RUNS / f"{run}-classic/subjects").glob("sub-*"))
        for f in FILES:
            (d / "s" / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src / f, d / "s" / f)
        found = sorted(
            (ws / f"oracles/fmriprep-25.2.6/{run}-noreconall/out").rglob(
                "*desc-coreg_boldref.nii.gz"
            )
        )
        shutil.copyfile(found[0], d / "bold.nii.gz")
        p = subprocess.run(["mri_coreg", "--s", "s", "--sd", ".", "--mov", "bold.nii.gz", "--lta", "coreg.lta", "--dof", "6", "--sep", "4",
                            "--ftol", "1.000000e-04", "--linmintol", "1.000000e-02", "--threads", "1"], cwd=d, env=env, capture_output=True)  # fmt: skip
        if p.returncode != 0:
            raise SystemExit(f"{run}: mri_coreg {p.returncode}")
        white = np.concatenate(
            [nb.freesurfer.read_geometry(d / f"s/surf/{h}.white")[0] for h in ("lh", "rh")]
        )
        points = np.c_[white, np.ones(len(white))].T
        img = nb.load(d / "bold.nii.gz")
        data = np.asarray(img.dataobj, np.float32)
        jobs = {"freesurfer": pool.submit(bbr, d, "fs", "bold.nii.gz", "coreg.lta")}
        for mode in ("reproduce", "fix"):
            jobs[mode] = pool.submit(bbr, d, mode, "bold.nii.gz", "coreg.lta", mode)
        for k in range(a.draws):
            rng = np.random.default_rng(k)
            x = data.copy()
            at = rng.random(x.shape) < 1e-3
            x[at] += float(data[data > 0].mean()) / 1000 * rng.choice([-1, 1], size=int(at.sum()))
            nb.save(nb.Nifti1Image(x, img.affine, img.header), d / f"voxels{k}.nii.gz")
            jobs[f"voxels {k}"] = pool.submit(bbr, d, f"v{k}", f"voxels{k}.nii.gz", "coreg.lta")
            moved_lta(d / "coreg.lta", d / f"start{k}.lta", rng)
            jobs[f"start {k}"] = pool.submit(bbr, d, f"s{k}", "bold.nii.gz", f"start{k}.lta")
        got = {k: j.result() for k, j in jobs.items()}
        out: dict = {
            "run": run,
            "bold": found[0].name,
            "vertices": len(white),
            "cost": float((d / "fs/r.dat.mincost").read_text().split()[0]),
        }
        for k, m in got.items():
            if k == "freesurfer":
                continue
            far = np.linalg.norm(((m - got["freesurfer"]) @ points)[:3], axis=0)
            out[k] = {
                "mean_mm": float(far.mean()),
                "max_mm": float(far.max()),
                "same": bool((m == got["freesurfer"]).all()),
            }
        shutil.rmtree(d)
        print(json.dumps(out), flush=True)
        return out

    with ThreadPoolExecutor(2) as heads:
        rows = list(heads.map(head, a.runs.split(",")))
    pool.shutdown()
    a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    shutil.rmtree(root, ignore_errors=True)
    print("HEADS-END")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
