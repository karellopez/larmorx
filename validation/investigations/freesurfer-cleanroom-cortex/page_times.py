# SPDX-License-Identifier: Apache-2.0
"""Seconds of whole calls for the evidence pages of this crate's programs: FreeSurfer's official programs and larmorx's clean rooms in turns, on 1, 4 and 8 threads.

    python -P page_times.py [--rounds 2] [--only mri_fwhm,...] [--quiet] [--candidate '<larmorx> --implementation clean-room freesurfer']

writes ``page_times.json`` beside itself, which the pages' speed charts read (``larmorx_validation.evidence.freesurfer_cortex_page``). ``--quiet``: the
machine has nothing else to do (else the times are first estimates, and the file says so). Each call runs in a folder of its own on copies of the
files; FreeSurfer's once where it takes more than half a minute."""

from __future__ import annotations

import argparse
import datetime
import json
import os
import shlex
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

import numpy as np
from larmorx_validation.evidence import freesurfer_image_surface as between
from larmorx_validation.evidence import freesurfer_registration as registration
from larmorx_validation.evidence import freesurfer_smoothness as smooth
from larmorx_validation.evidence.freesurfer_cortex_page import own, subject_of
from larmorx_validation.evidence.freesurfer_groups import RUNS
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_words

HERE = Path(__file__).parent
THREADS = (1, 4, 8)
HEAD = "ds000005-sub-01-classic"


def calls() -> list[tuple[str, str, list[str], dict[str, Path]]]:
    """A call's program, its name on the page, its arguments and the files it reads."""
    out = []
    images = registration.images()
    for key, label in (("bold-ds000005", "a functional image, begun with mri_coreg (fMRIPrep's call)"), ("t2w-ds000256", "a T2-weighted image (sMRIPrep's call)")):  # fmt: skip
        i = images[key]
        name = "image" + (".mgz" if i.file.suffix == ".mgz" else ".nii.gz")
        files = own(i.run, *registration.FILES) | {name: i.file}
        out.append(("bbregister", label, ["--s", i.subject, "--mov", name, *i.options, "--reg", "out.dat", "--lta", "out.lta"], files))  # fmt: skip
    series = {"series.nii.gz": between.prepared("desc-preproc_bold")}
    cortex = own(HEAD, "mri/orig.mgz", "surf/lh.white", "surf/lh.thickness", "surf/lh.sphere.reg", "label/lh.cortex.label", "label/lh.aparc.annot")  # fmt: skip
    out += [
        ("mri_vol2surf", "240 volumes on a hemisphere (fMRIPrep's call)", ["--mov", "series.nii.gz", "--regheader", "sub-01", "--hemi", "lh", "--interp", "trilinear", "--projfrac-avg", "0", "1", "0.2", "--o", "out.mgh"], cortex | series),
        ("mri_surf2surf", "thickness smoothed by 10 mm", ["--s", "sub-01", "--hemi", "lh", "--sval", "sub-01/surf/lh.thickness", "--sfmt", "curv", "--fwhm", "10", "--cortex", "--tval", "out.mgh"], cortex),
        ("mri_label2vol", "34 regions as voxels", ["--annot", "sub-01/label/lh.aparc.annot", "--temp", "image.nii.gz", "--regheader", "sub-01/mri/orig.mgz", "--subject", "sub-01", "--hemi", "lh", "--proj", "frac", "0", "1", "0.1", "--fillthresh", "0.3", "--o", "out.mgz"], cortex | {"image.nii.gz": between.prepared("boldref")}),
        ("mris_preproc", "five heads' thickness, smoothed by 10 mm", [*(x for r in RUNS for x in ("--s", subject_of(r))), "--target", "sub-01", "--surfreg", "sphere.reg", "--hemi", "lh", "--meas", "thickness", "--fwhm", "10", "--out", "out.mgh"], {k: v for r in RUNS for k, v in own(r, "surf/lh.thickness", "surf/lh.sphere.reg", "surf/lh.white", "label/lh.cortex.label").items()}),
        ("mri_surfcluster", "clusters on a hemisphere", ["--in", "map.mgh", "--subject", "sub-01", "--hemi", "lh", "--thmin", "2", "--sign", "abs", "--fwhm", "12", "--cwpvalthresh", "0.05", "--annot", "aparc", "--sum", "out.sum", "--ocn", "out.mgh"], cortex | own(HEAD, "mri/transforms/talairach.xfm")),
        ("mri_fwhm", "240 volumes smoothed by 6 mm", ["--i", "series.nii.gz", "--mask", "mask.nii.gz", "--fwhm", "6", "--smooth-only", "--o", "out.mgh"], {"series.nii.gz": smooth.prepared(smooth.HEAD, "desc-preproc_bold"), "mask.nii.gz": smooth.prepared(smooth.HEAD, "desc-brain_mask")}),
        ("mri_fwhm", "240 volumes measured", ["--i", "series.nii.gz", "--mask", "mask.nii.gz", "--detrend", "2", "--sum", "out.txt"], {"series.nii.gz": smooth.prepared(smooth.HEAD, "desc-preproc_bold"), "mask.nii.gz": smooth.prepared(smooth.HEAD, "desc-brain_mask")}),
    ]  # fmt: skip
    return out


def seconds(argv: list[str], files: dict[str, Path], threads: int) -> float:
    home = workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
    with tempfile.TemporaryDirectory() as made:
        for name, src in files.items():
            (Path(made) / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, Path(made) / name)
        if (
            "map.mgh" in argv
        ):  # (a map with something to find: the thickness less its mean, in tenths of a millimetre)
            import nibabel as nib

            v = nib.freesurfer.read_morph_data(Path(made) / "sub-01/surf/lh.thickness")
            nib.save(nib.MGHImage((10 * (v - v.mean())).astype(np.float32).reshape(-1, 1, 1), np.eye(4)), Path(made) / "map.mgh")  # fmt: skip
        env = {"PATH": f"{home}/bin:/usr/bin:/bin", "FREESURFER_HOME": str(home), "FS_LICENSE": "/usr/local/freesurfer/license.txt", "SUBJECTS_DIR": made, "HOME": made,
               "OMP_NUM_THREADS": str(threads), "FS_OMP_NUM_THREADS": str(threads), "LARMORX_UPSTREAM_DEFECTS": "fix"}  # fmt: skip
        begun = time.perf_counter()
        done = subprocess.run(argv, cwd=made, env=env, capture_output=True, check=False)
        took = time.perf_counter() - begun
    if done.returncode:
        raise SystemExit(f"{shlex.join(argv)}: status {done.returncode}: {(done.stdout + done.stderr)[-600:]!r}")  # fmt: skip
    return took


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("--rounds", type=int, default=2)
    p.add_argument("--only", default="")
    p.add_argument("--quiet", action="store_true")
    p.add_argument("--candidate", default=f"{HERE.parents[2]}/target/release/larmorx --implementation clean-room freesurfer")  # fmt: skip
    a = p.parse_args()
    to = HERE / "page_times.json"
    kept = json.loads(to.read_text(encoding="utf-8"))["calls"] if a.only else []
    only = [x for x in a.only.split(",") if x]
    rows, load = [], os.getloadavg()[0]
    for program, label, args, files in calls():
        if only and program not in only:
            rows += [r for r in kept if (r["program"], r["label"]) == (program, label)]
            continue
        freesurfer_words.refuse([program, *args])
        best: dict[int, dict[str, float]] = {n: {} for n in THREADS}
        for k in range(a.rounds):
            for n in THREADS:
                for who, argv in (("original", [program, *args]), ("clean-room", [*shlex.split(a.candidate), program, *args])):  # fmt: skip
                    if k and who == "original" and best[n][who] > 30:
                        continue
                    if program in (
                        "bbregister",
                    ):  # (the script sets the threads of its programs itself)
                        argv = [*argv, "--threads", str(n)]
                    best[n][who] = min(best[n].get(who, 1e9), seconds(argv, files, n))
        rows.append({"program": program, "label": label, "seconds": {str(n): {w: round(s, 3) for w, s in best[n].items()} for n in THREADS}})  # fmt: skip
        print(program, label, rows[-1]["seconds"], flush=True)
        to.write_text(json.dumps({"date": datetime.date.today().isoformat(), "quiet": a.quiet, "load": round(max(load, os.getloadavg()[0])), "rounds": a.rounds, "calls": rows}, indent=1) + "\n", encoding="utf-8")  # fmt: skip


if __name__ == "__main__":
    main()
