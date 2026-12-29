# SPDX-License-Identifier: Apache-2.0
"""Real calls of `mri_vol2surf`, `mri_surf2surf`, `mri_label2vol`, `mris_preproc`, `mri_surfcluster` and `mri_fwhm`, FreeSurfer's program beside a candidate. `mri_vol2surf`: fMRIPrep's of a whole
functional series on the subject's own vertices, on fsaverage5's and on fsaverage's, and recon-all's (inside `pctsurfcon`). `mri_surf2surf`
(`--program`): the thickness on fsaverage as `mris_preproc` takes it, recon-all's `-qcache` smoothing, a parcellation from fsaverage, a
surface moved into a functional image's space, functional series on the cortex mapped and smoothed. `mri_label2vol`: the parcellated
segmentation on a functional image's grid by both ways and back on the anatomical one, a parcellation and the cortex' label along the
normals, the ribbon filled; `mris_preproc`'s: groups of the heads on `fsaverage`; `mri_surfcluster`'s: the clusters of the heads' and
`fsaverage`'s own measures; `mri_fwhm`'s: fMRIPrep's functional series measured, smoothed and smoothed to a width, volumes filtered.

    python -P samples.py make                       # what the calls need beside heads.py's heads (copies, links): once
    python -P samples.py compare --candidate '...' [--threads 1,4] [--calls sub-01.own]   # every file and line
    python -P samples.py speed --candidate '...' [--threads 1,4,8] [--rounds 1]           # both programs in turns on as many threads, with their peaks (larmorx's default mode)

`<candidate>` is a command to which the program's arguments are added; its threads are `OMP_NUM_THREADS`. `compare` runs
FreeSurfer's program on one thread.
"""

from __future__ import annotations

import argparse
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_fwhm as width_suite
from larmorx_validation.parity import freesurfer_mris_preproc as group_suite
from larmorx_validation.parity import freesurfer_surfcluster as cluster_suite
from larmorx_validation.parity.freesurfer_lines import undated
from larmorx_validation.parity.freesurfer_segreg import ROOT

sys.path.append(str(Path(__file__).parent))
from heads import FILES, HEADS

HOME = workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
PREP = workspace() / "oracles/fmriprep-25.2.6"
SERIES = {
    "sub-01": PREP / "ds000005-sub-01-noreconall/out/sub-01/func/sub-01_task-mixedgamblestask_run-01_desc-preproc_bold.nii.gz",
    "sub-02": PREP / "ds002422-sub-02-noreconall/out/sub-02/func/sub-02_task-arithm_run-01_desc-preproc_bold.nii.gz",
    "sub-16": PREP / "ds005454-sub-16-noreconall/out/sub-16/func/sub-16_task-rest_desc-preproc_bold.nii.gz",
}  # fmt: skip


#: What `mri_label2vol`'s calls need of a head beside heads.py's files.
MORE = ("mri/ribbon.mgz", "mri/transforms/talairach.xfm", *(f for h in ("lh", "rh") for f in (f"surf/{h}.sulc", f"surf/{h}.orig.nofix", f"surf/{h}.defect_labels", f"label/{h}.nofix.cortex.label")))  # fmt: skip


def calls() -> dict[str, str]:
    """The calls by name, the output as ``@/...``."""
    out = {}
    prep = "--interp trilinear --projfrac-avg 0 1 0.2 --out_type gii"
    for s, series in SERIES.items():
        start = f"--mov {series} --reg {ROOT}/bbr/{s}/bbr.lta {prep} --srcsubject {s}"
        for name, target, h in (("own", s, "lh"), ("fsaverage5", "fsaverage5", "rh"), ("fsaverage", "fsaverage", "lh")):  # fmt: skip
            out[f"{s}.{name}"] = f"{start} --hemi {h} --trgsubject {target} --o @/out.gii"
        still = f"--mov {ROOT}/heads/{s}/mov.nii.gz --reg {ROOT}/bbr/{s}/bbr.lta"
        out[f"{s}.reference"] = f"{still} {prep} --srcsubject {s} --hemi lh --trgsubject {s} --o @/out.gii"  # fmt: skip
        for part, far in (("wm", "--projdist -1"), ("gm", "--projfrac 0.3")):
            out[f"{s}.contrast-{part}"] = (
                f"--mov {ROOT}/heads/{s}/mri/orig.mgz --hemi rh --noreshape --interp trilinear {far} --o @/out.mgh --regheader {s} --cortex"
            )
    return out


def surface_calls() -> dict[str, str]:
    """`mri_surf2surf`'s."""
    out = {}
    average = "--s fsaverage --hemi lh"
    for s in SERIES:
        there = f"--srcsubject {s} --trgsubject fsaverage"
        out[f"{s}.thickness"] = f"{there} --hemi lh --sval thickness --sfmt curv --tval @/out.mgh"
        out[f"{s}.new"] = f"{there} --hemi rh --sval thickness --sfmt curv --new --tval @/out.mgh"
        out[f"{s}.area"] = f"{there} --hemi rh --sval-area white --jac --tval @/out.mgh --srchits @/h.w --trgdist @/d.mgh"  # fmt: skip
        out[f"{s}.annot"] = f"--srcsubject fsaverage --trgsubject {s} --hemi lh --sval-annot aparc.annot --tval @/out.annot"  # fmt: skip
        out[f"{s}.moved"] = f"--s {s} --hemi lh --sval-xyz white --reg {ROOT}/bbr/{s}/bbr.lta --tval-xyz {ROOT}/heads/{s}/mov.nii.gz --tval @/out"  # fmt: skip
        out[f"{s}.series"] = f"{there} --hemi lh --sval {ROOT}/series/{s}.lh.mgh --tval @/out.mgh"
        out[f"{s}.series-smooth"] = f"--s {s} --hemi lh --sval {ROOT}/series/{s}.lh.mgh --tval @/out.mgh --fwhm 6 --cortex"  # fmt: skip
        out[f"{s}.dump"] = f"--s {s} --hemi lh --sval-nxyz white --surfreg white --tval @/out.mgh --srcdump @/d1 --trgdump @/d2"  # fmt: skip
    for w in (5, 25):
        out[f"fsaverage.cache-{w}"] = f"--prune {average} --fwhm {w} --sval thickness --sfmt curv --tval @/out.mgh --cortex"  # fmt: skip
    out["fsaverage.area"] = f"{average} --sval-area white --tval @/out.mgh"
    out["fsaverage.pial"] = f"{average} --projfrac white 0.5 --tval @/out"
    out["fsaverage5.gaussian"] = "--s fsaverage5 --hemi lh --sval thickness --sfmt curv --tval @/out.mgh --conv --fwhm 15"  # fmt: skip
    return out


def volume_calls() -> dict[str, str]:
    """`mri_label2vol`'s."""
    out = {}
    for s in SERIES:
        head, reg = ROOT / "heads" / s, f"--reg {ROOT}/bbr/{s}/bbr.lta"
        seg, bold = f"--seg {head}/mri/aparc+aseg.mgz", f"--temp {head}/mov.nii.gz"
        out[f"{s}.segmentation"] = f"{seg} {bold} {reg} --o @/out.mgz --hits @/h.mgz --pvf @/p.mgz"
        out[f"{s}.tissue"] = f"{seg} {bold} {reg} --o @/out.mgz --ttype"
        out[f"{s}.anatomy"] = f"{seg} --temp {head}/mri/orig.mgz --regheader --o @/out.mgz"
        out[f"{s}.parts"] = f"--new-aseg2vol {seg} {bold} {reg} --o @/out.mgz"
        out[f"{s}.finer"] = f"--new-aseg2vol {seg} --temp {head}/mri/orig.mgz --regheader --o @/out.mgz --ttype --resmm 0.5"  # fmt: skip
        out[f"{s}.finer-bold"] = f"--new-aseg2vol {seg} {bold} {reg} --o @/out.mgz --ttype --resmm 0.5"  # fmt: skip
        side = f"--subject {s} --hemi lh"
        annot = f"--annot {head}/label/lh.aparc.annot"
        out[f"{s}.annotation"] = f"{annot} {bold} {reg} --o @/out.nii.gz --proj frac 0 1 0.1 --fillthresh 0.3 {side}"  # fmt: skip
        out[f"{s}.annotation-anatomy"] = f"{annot} --temp {head}/mri/orig.mgz --identity --o @/out.mgz --proj frac 0 1 0.1 {side}"  # fmt: skip
        label = f"--label {head}/label/lh.cortex.label"
        out[f"{s}.label"] = f"{label} {bold} {reg} --o @/out.mgz --fillthresh 0.5"
        out[f"{s}.ribbon"] = f"{label} --fill-ribbon --identity --o @/out.mgz {side} --label-stat @/st.mgz"  # fmt: skip
        # (recon-all's own: the left hemisphere's defects on the head's grid, then the right one's beside them)
        for h, on, k in (("lh", "mri/orig.mgz", "1000 0"), ("rh", "mri/orig.mgz", "2000 1")):
            out[f"{s}.defects-{h}"] = f"--defects {head}/surf/{h}.orig.nofix {head}/surf/{h}.defect_labels {head}/{on} {k} @/out.mgz {head}/label/{h}.nofix.cortex.label"  # fmt: skip
    return out


def group_calls() -> dict[str, str]:
    """`mris_preproc`'s: groups of the three heads (their maps are kept nowhere: the subjects' folders are read only)."""
    three = " ".join(f"--s {s}" for s in SERIES)
    volumes = " ".join(f"--iv {ROOT}/heads/{s}/mov.nii.gz {ROOT}/bbr/{s}/bbr.lta" for s in SERIES)
    end = "--target fsaverage --o @/out.mgh"
    out = {
        "one.thickness": "--s sub-01 --hemi lh --meas thickness --target fsaverage --out @/out.mgh",
        "three.thickness": f"{three} --hemi lh --meas thickness {end}",
        "three.smooth-mean": f"{three} --hemi rh --meas thickness --fwhm 10 --mean {end}",
        "three.area": f"{three} --hemi lh --meas thickness --area white {end}",
        "three.volumes": f"{volumes} --hemi rh --projfrac 0.5 {end}",
    }
    return out | {
        "twenty-four.thickness": f"{' '.join([three] * 8)} --hemi lh --meas thickness {end}"
    }


def cluster_calls() -> dict[str, str]:
    """`mri_surfcluster`'s: the suite's calls of a real head, their simulations' files in ``clusters`` beside the heads."""
    out = {}
    for s in cluster_suite.HEADS:
        for name, line in zip(("thickness", "simulations", "fields", "whole"), cluster_suite.real_lines(s), strict=True):  # fmt: skip
            words = line.split()
            words = words[next(k for k, w in enumerate(words) if w.startswith("--")) :]
            text = " ".join(words).replace(f"{s}.csd", f"{ROOT}/clusters/{s}.csd").replace("./out", "out")  # fmt: skip
            out[f"{s}.{name}"] = re.sub(r"(?<= )(out[-.a-z]*)", r"@/\1", text)
    return out


def width_calls() -> dict[str, str]:
    """`mri_fwhm`'s: a functional series measured within its brain mask, smoothed by a width and to one, its median and a motion blur; a
    head's anatomical volume smoothed and filtered."""
    out = {}
    for s, series in SERIES.items():
        mask = str(series).replace("desc-preproc_bold", "desc-brain_mask")
        start = f"--i {series} --mask {mask}"
        out[f"{s}.measured"] = f"{start} --detrend 2 --sum @/s --ar1 @/a.mgh --fwhmvol @/v.mgh"
        out[f"{s}.smoothed"] = f"{start} --so --fwhm 6 --o @/out.mgh"
        if s != "sub-16":
            out[f"{s}.to-width"] = f"{start} --to-fwhm 8 --to-fwhm-tol .1 --to-fwhm-file @/t --o @/out.mgh"  # fmt: skip
            out[f"{s}.median"] = f"--i {series} --so --median 3 --o @/out.mgh"
            out[f"{s}.motion"] = f"--i {series} --so --mb-rad 3 2 --o @/out.mgh"
        head = ROOT / "heads" / s / "mri"
        out[f"{s}.anatomy"] = f"--i {head}/orig.mgz --so --fwhm 6 --o @/out.mgz"
        out[f"{s}.anatomy-median"] = f"--i {head}/orig.mgz --so --median 5 --o @/out.mgz"
    return out


def make() -> None:
    runs = workspace() / "oracles/freesurfer-8.2.0/runs"
    for s in SERIES:
        for f in (*FILES, *MORE):
            to = ROOT / "heads" / s / f
            if not to.exists():
                to.parent.mkdir(exist_ok=True)
                shutil.copyfile(runs / f"{HEADS[s][0]}-classic/subjects" / s / f, to)
    for s in ("fsaverage", "fsaverage5"):
        if not (ROOT / "heads" / s).exists():
            (ROOT / "heads" / s).symlink_to(HOME / "subjects" / s)
    (ROOT / "clusters").mkdir(exist_ok=True)
    cluster_suite.real_fill(ROOT / "clusters")
    (ROOT / "series").mkdir(exist_ok=True)
    for s in SERIES:
        to = ROOT / "series" / f"{s}.lh.mgh"
        if not to.exists():
            call = calls()[f"{s}.own"].replace("--out_type gii", "").replace("@/out.gii", str(to))
            with tempfile.TemporaryDirectory() as made:
                run(["mri_vol2surf"], call, 1, Path(made))


def run(
    command: list[str], call: str, threads: int, folder: Path
) -> tuple[int, str, dict, float, float]:
    env = {
        "PATH": f"{HOME}/bin:/usr/bin:/bin", "FREESURFER_HOME": str(HOME), "SUBJECTS_DIR": str(ROOT / "heads"), "HOME": "/nowhere",
        "FS_LICENSE": "/usr/local/freesurfer/license.txt", "OMP_NUM_THREADS": str(threads), "USER": "someone", "FREESURFER_SEED": "1234",
        "LARMORX_UPSTREAM_DEFECTS": os.environ.get("LARMORX_UPSTREAM_DEFECTS", "reproduce"),
    }  # fmt: skip
    folder.mkdir(parents=True, exist_ok=True)
    # (`time` tells the program's own peak: a child of this process begins with this one's)
    peak = folder / "peak"
    args = [
        "/usr/bin/time",
        "-q",
        "-o",
        str(peak),
        "-f",
        "%M",
        *command,
        *shlex.split(call.replace("@", str(folder))),
    ]
    begun = time.perf_counter()
    with (folder / "said").open("wb") as said:
        status = subprocess.run(
            args, env=env, stdout=said, stderr=subprocess.STDOUT, check=False
        ).returncode
    seconds = time.perf_counter() - begun
    text = (folder / "said").read_text(errors="replace").replace(str(folder), "<dir>")
    text = "".join(x for x in text.splitlines(True) if not x.startswith("larmorx: "))
    text = re.sub(r"nthreads=\d+|(?<=done t = )[-\d.e]+", "*", text)
    group = "mris_preproc" in command[-1]
    text = group_suite.mask(text) if group else text
    # (some outputs hold the command line, and with it the folder's name)
    files = {
        p.name: undated(p.read_bytes()).replace(str(folder).encode(), b"<dir>")
        for p in folder.iterdir()
        if p.name not in ("said", "peak")
    }
    if "mri_fwhm" in command[-1]:
        files = {n: width_suite.report(b) for n, b in files.items()}
    if "mri_surfcluster" in command[-1]:
        text = re.sub(r"\S*bin/(?=mri_surfcluster)", "", text)
        files = {n: cluster_suite.table(b) for n, b in files.items()}
    if group:
        plain = lambda b: group_suite.mask(b.decode("latin-1")).encode("latin-1")  # noqa: E731
        files = {n: plain(b) if n.endswith(".log") else group_suite.temporary(b) for n, b in files.items()}  # fmt: skip
    return status, text, files, seconds, int(peak.read_text().split()[-1]) / 1024


def compare(
    program: str, calls: dict[str, str], command: list[str], names: list[str], threads: list[int]
) -> int:
    wrong = 0
    for name in names:
        with tempfile.TemporaryDirectory() as made:
            theirs = run([program], calls[name], 1, Path(made) / "fs1")
            for n in threads:
                mine = run(command, calls[name], n, Path(made) / f"lx{n}")
                bad = [what for what, a, b in zip(("status", "lines", "files"), mine, theirs, strict=False) if a != b]  # fmt: skip
                wrong += bool(bad)
                if "lines" in bad:
                    pairs = zip(mine[1].splitlines(), theirs[1].splitlines(), strict=False)
                    print("   first:", next(((a, b) for a, b in pairs if a != b), "one is longer"))
                more = f"FreeSurfer {theirs[3]:.2f} s, {theirs[4]:.0f} MiB; candidate {mine[3]:.2f} s, {mine[4]:.0f} MiB"
                print(f"{name} ({n} threads): {', '.join(bad) or 'the same files and lines'} (status {theirs[0]}; {more})", flush=True)  # fmt: skip
    return wrong


def speed(
    program: str,
    calls: dict[str, str],
    command: list[str],
    names: list[str],
    threads: list[int],
    rounds: int,
) -> None:
    # (as people run it: `reproduce` also makes FreeSurfer's own compressed bytes, which takes zlib's time on one thread)
    os.environ.setdefault("LARMORX_UPSTREAM_DEFECTS", "fix")
    for name in names:
        best: dict[str, tuple[float, float]] = {}
        with tempfile.TemporaryDirectory() as made:
            for _ in range(rounds):
                both = [("FreeSurfer", [program]), ("candidate", command)]
                for who, c, n in [(f"{w} {n}", c, n) for w, c in both for n in threads]:
                    r = run(c, calls[name], n, Path(made) / re.sub(r"\W", "", who))
                    best[who] = min(best.get(who, (9e9, 0)), (r[3], r[4]))
        times = "; ".join(f"{who} {s:.2f} s ({m:.0f} MiB)" for who, (s, m) in best.items())
        print(f"{name}: {times}; load {os.getloadavg()[0]:.0f}", flush=True)


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("what", choices=("make", "compare", "speed"))
    a.add_argument(
        "--program",
        choices=(
            "mri_vol2surf",
            "mri_surf2surf",
            "mri_label2vol",
            "mris_preproc",
            "mri_surfcluster",
            "mri_fwhm",
        ),
        default="mri_vol2surf",
    )
    a.add_argument("--candidate", default="")
    a.add_argument("--threads", default="1,4")
    a.add_argument("--calls", default="")
    a.add_argument("--rounds", type=int, default=1)
    o = a.parse_args()
    all_calls = {
        "mri_surf2surf": surface_calls,
        "mri_label2vol": volume_calls,
        "mris_preproc": group_calls,
        "mri_surfcluster": cluster_calls,
        "mri_fwhm": width_calls,
    }.get(o.program, calls)()
    chosen = [
        c for c in all_calls if not o.calls or any(c.startswith(x) for x in o.calls.split(","))
    ]
    count = [int(n) for n in o.threads.split(",")]
    if o.what == "make":
        make()
    elif o.what == "compare":
        raise SystemExit(
            1 if compare(o.program, all_calls, shlex.split(o.candidate), chosen, count) else 0
        )
    else:
        speed(o.program, all_calls, shlex.split(o.candidate), chosen, count, o.rounds)
