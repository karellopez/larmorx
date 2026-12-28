# SPDX-License-Identifier: Apache-2.0
"""First times for the evidence pages of this chain's programs: FreeSurfer's program and the clean room in turns, whole programs, the
least of the rounds, at 1, 4 and 8 threads; written to ``page_times.json``, which the pages' speed charts read.

LARMORX_WORKSPACE=<workspace> python -P page_times.py <candidate> <scratch folder> [--rounds 3] [--threads 1 4 8] [--only <program>] [--quiet]

recon-all's calls run on their steps' folders, rebuilt in the scratch folder (``freesurfer-replay rebuild``), the others on copies of a
recorded head's volumes: the recordings are only read. A call that takes FreeSurfer more than half a minute runs once a thread count.
``--quiet``: nothing else runs (the page then says so); times beside other work are first estimates.
"""

from __future__ import annotations

import argparse
import datetime
import json
import os
import shlex
import shutil
import subprocess
import time
from pathlib import Path

from larmorx_validation.evidence.freesurfer_step import recording
from larmorx_validation.freesurfer import replay
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_words import refuse

RUNS = Path(os.environ["LARMORX_WORKSPACE"]) / "oracles/freesurfer-8.2.0/runs"
ADULT, LONG, BASE = (
    "ds000005-sub-01-classic",
    "ds000114-sub-01-classic-long",
    "ds000114-sub-01-classic-base",
)
#: recon-all's own calls: program, what it is, the recording, the step.
STEPS = (
    ("mris_volmask", "the ribbon of a head", ADULT, "mris_volmask:1"),
    ("mri_surf2volseg", "aseg corrected by the ribbon", ADULT, "mri_surf2volseg:1"),
    ("mri_surf2volseg", "the cortex's regions", ADULT, "mri_surf2volseg:2"),
    ("mri_surf2volseg", "the white matter's regions", ADULT, "mri_surf2volseg:5"),
    ("mri_label2label", "the cortex's label", ADULT, "mri_label2label:1"),
    ("mri_label2label", "a label of fsaverage", ADULT, "mri_label2label:12"),
    ("mris_label2annot", "fourteen labels", ADULT, "mris_label2annot:2"),
    ("mris_jacobian", "a hemisphere", ADULT, "mris_jacobian:1"),
    ("mrisp_paint", "a hemisphere", ADULT, "mrisp_paint:1"),
    ("mris_curvature_stats", "a hemisphere", ADULT, "mris_curvature_stats:1"),
    ("mri_brainvol_stats", "a head", ADULT, "mri_brainvol_stats:1"),
    ("mri_concatenate_lta", "a transform turned round", BASE, "mri_concatenate_lta:1"),
    ("talairach_afd", "a head", ADULT, "talairach_afd:1"),
    ("mri_fuse_segmentations", "two sessions", LONG, "mri_fuse_segmentations:1"),
)
HEAD = ("mri/nu.mgz", "mri/norm.mgz", "mri/aseg.mgz", "mri/aseg.auto.mgz", "mri/aseg.auto_noCCseg.mgz", "mri/brain.mgz", "mri/wm.mgz", "mri/brainmask.mgz", "mri/brainmask.auto.mgz", "mri/brain.finalsurfs.mgz",
        "mri/transforms/talairach.m3z", "mri/transforms/talairach.xfm", "surf/lh.white", "surf/lh.pial", "surf/lh.thickness")  # fmt: skip
#: Calls that recon-all does not make on that head, in a folder that holds it as ``h``.
CALLS = (
    ("mri_diff", "a volume with itself", "h/mri/norm.mgz h/mri/norm.mgz"),
    ("mri_diff", "two volumes, sums and the difference", "h/mri/nu.mgz h/mri/norm.mgz --pix-only --ssd --rms --diff d.mgh"),
    ("mri_diff", "two morphs", "h/mri/transforms/talairach.m3z h/mri/transforms/talairach.m3z"),
    ("mri_seg_diff", "two segmentations", "--seg1 h/mri/aseg.auto_noCCseg.mgz --seg2 h/mri/aseg.auto.mgz --diff s.mgh"),
    ("mri_compile_edits", "a head", "h e.mgh"),
    ("mri_matrix_multiply", "two transforms", "-im h/mri/transforms/talairach.xfm -iim h/mri/transforms/talairach.xfm -om p.xfm"),
    ("mris_convert", "a surface to GIFTI", "--to-scanner h/surf/lh.white lh.white.gii"),
    ("mris_convert", "the thickness to GIFTI", "-c h/surf/lh.thickness h/surf/lh.white lh.thickness.gii"),
    ("mris_convert", "the volume at each vertex", "--volume h lh lh.volume.mgh"),
    ("mris_convert", "a finer surface", "--upsample 1 1 h/surf/lh.white lh.fine"),
)  # fmt: skip


def seconds(argv: list[str], cwd: Path, env: dict[str, str], threads: int) -> float:
    began = time.perf_counter()
    subprocess.run(argv, cwd=cwd, env={**env, "OMP_NUM_THREADS": str(threads), "FS_OMP_NUM_THREADS": str(threads)}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)  # fmt: skip
    return time.perf_counter() - began


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("candidate")
    ap.add_argument("scratch", type=Path)
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--threads", type=int, nargs="*", default=[1, 4, 8])
    ap.add_argument("--only", default="")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()
    out = Path(__file__).with_name("page_times.json")
    args.scratch.mkdir(parents=True, exist_ok=True)
    home = {
        "PATH": f"{freesurfer_env()['FREESURFER_HOME']}/bin:/usr/bin:/bin",
        "LC_ALL": "C",
        **freesurfer_env(),
    }
    program = Path(freesurfer_env()["FREESURFER_HOME"]) / "bin"
    data = (
        json.loads(out.read_text(encoding="utf-8"))
        if out.is_file() and args.only
        else {"calls": []}
    )
    data["calls"] = [c for c in data["calls"] if c["program"] != args.only]
    load = [os.getloadavg()[0]]

    def timed(name: str, label: str, words: list[str], cwd: Path, env: dict[str, str]) -> None:
        refuse(words, env)
        row: dict = {"program": name, "label": label, "seconds": {}}
        for n in args.threads:
            swapped = [
                str(n) if k and words[k - 1] == "--threads" else w for k, w in enumerate(words)
            ]
            best = {"original": float("inf"), "clean-room": float("inf")}
            for _ in range(args.rounds):
                best["original"] = min(
                    best["original"], seconds([str(program / name), *swapped], cwd, env, n)
                )
                best["clean-room"] = min(
                    best["clean-room"], seconds([args.candidate, name, *swapped], cwd, env, n)
                )
                if best["original"] > 30:
                    best["clean-room"] = min(best["clean-room"], *(seconds([args.candidate, name, *swapped], cwd, env, n) for _ in range(args.rounds - 1)))  # fmt: skip
                    break
            row["seconds"][str(n)] = {k: round(v, 3) for k, v in best.items()}
        load.append(os.getloadavg()[0])
        data["calls"].append(row)
        print(name, label, row["seconds"], flush=True)

    for name, label, run, step in STEPS:
        if args.only and name != args.only:
            continue
        where = args.scratch / "step"
        shutil.rmtree(where, ignore_errors=True)
        rec = recording(run)
        rb = replay.rebuild(rec, rec.select(step), where, threads=4)
        timed(
            name,
            label,
            [str(a) for a in rb.argv[1:]],
            Path(rb.cwd),
            {**home, **{k: str(v) for k, v in rb.env.items()}},
        )
        shutil.rmtree(where)
    folder = args.scratch / "calls"
    shutil.rmtree(folder, ignore_errors=True)
    source = next((RUNS / ADULT / "subjects").glob("sub-*"))
    for name in HEAD:
        (folder / "h" / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / name, folder / "h" / name)
    for name, label, words in CALLS:
        if not args.only or name == args.only:
            timed(name, label, shlex.split(words), folder, {**home, "SUBJECTS_DIR": str(folder)})
    shutil.rmtree(folder)
    data |= {"date": datetime.date.today().isoformat(), "rounds": args.rounds, "quiet": args.quiet, "load": f"{min(load):.0f} to {max(load):.0f}", "threads": args.threads}  # fmt: skip
    out.write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
