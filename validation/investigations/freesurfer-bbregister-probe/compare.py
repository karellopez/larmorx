# SPDX-License-Identifier: Apache-2.0
"""bbregister as a black box (open probe): FreeSurfer 8.2.0's official script against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official script,
never reads it. The behaviour it checks is ``specs/bbregister.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s; the made subject is the one of
``freesurfer-mri-segreg-probe/compare.py``, with an anatomical volume for the first registration.

- ``small``: every option on the made subject (``a``: two bumpy balls of 2,562 vertices each);
- ``big``: a recorded head (``ds000005-sub-01-classic``) with fMRIPrep's BOLD reference of the same subject, as
  fMRIPrep calls the script: from ``mri_coreg``'s LTA, or from the scanner's coordinates.

    python -P validation/investigations/freesurfer-bbregister-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer bbregister' \\
        [--modes reproduce,fix] [--only <case,...>] [--no-big]

The candidate finds ``tkregister2_cmdl`` (a program of another licence) in ``PATH``: FreeSurfer's own here. Masked: the
times, the process numbers in the names of temporary files, the seed from the clock. Run it boxed.
"""

from __future__ import annotations

import importlib.util
import re
import shutil
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "segreg_probe", HERE.parent / "freesurfer-mri-segreg-probe" / "compare.py"
)
segreg = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(segreg)

#: Few iterations and few vertices (the script's own options for that).
QUICK = ["--tol", "1e-3", "--tol1d", "1e-2", "--nmax", "2", "--nsub", "5"]


def at(*words: str, start: tuple[str, ...] = ("--init-reg", "reg.dat"), mov: str = "func.mgz", reg: str = "out.dat",
       contrast: str = "--t2") -> list[str]:  # fmt: skip
    return [*start, "--s", "a", "--mov", mov, contrast, "--reg", reg, *QUICK, *words]


HEADER = ("--init-header",)
COREG = ("--init-coreg",)
SMALL: list[tuple[str, list[str]]] = [
    # fMRIPrep's calls
    ("fmriprep-lta", ["--s", "a", "--mov", "func.nii.gz", "--t2", "--6", "--reg", "bbregister.dat", "--lta", "bbregister.lta",
                      "--initcost", "bbregister.initcost", "--init-reg", "reg.lta"]),
    ("fmriprep-header", ["--s", "a", "--mov", "func.nii.gz", "--t2", "--6", "--init-header", "--reg", "bbregister.dat", "--lta",
                         "bbregister.lta", "--initcost", "bbregister.initcost"]),
    ("smriprep-t2w", ["--s", "a", "--mov", "func.nii.gz", "--t2", "--init-coreg", "--6", "--reg", "t2w.dat", "--lta", "t2w.lta",
                      "--gm-proj-abs", "2", "--wm-proj-abs", "1"]),
    # the first registration
    ("init-reg", at()),
    ("init-header", at(start=HEADER)),
    ("init-default", at(start=())),
    ("init-coreg-mask", at("--s", "m", start=COREG)),
    ("init-coreg-no-mask", at("--s", "m", "--no-coreg-ref-mask", start=COREG)),
    ("init-coreg-dof", at("--coreg-dof", "9", start=COREG)),
    ("init-rr", at(start=("--init-rr",))),
    ("init-fsl", at(start=("--init-fsl",))),
    ("init-spm", at("--spm-nii", start=("--init-spm",))),
    ("init-reg-out", at("--init-reg-out", "first.dat")),
    ("init-reg-missing", at(start=("--init-reg", "nosuch.dat"))),
    ("int", at("--int", "three.mgz", start=HEADER)),
    ("int-missing", at("--int", "nosuch.mgz", start=HEADER)),
    ("init-best", at("--init-best", "--init-best-coreg", "--init-best-header", start=())),
    ("init-best-one", at("--init-best", "--init-best-coreg", start=())),
    ("init-best-and-reg", at("--init-best", "--init-coreg", start=())),
    ("no-init", at("--init-best", "--no-init-best", start=())),
    ("s-from-reg", ["--s-from-reg", "reg.lta", "--mov", "func.mgz", "--t2", "--reg", "out.dat", "--init-header", *QUICK]),
    ("s-from-reg-missing", ["--s-from-reg", "nosuch.lta"]),
    ("s-after", ["--init-reg", "other.dat", "--s", "a", "--mov", "func.mgz", "--t2", "--reg", "out.dat", *QUICK]),
    ("s-before", ["--s", "a", "--init-reg", "other.dat", "--mov", "func.mgz", "--t2", "--reg", "out.dat", *QUICK]),
    # what is written
    ("lta-only", ["--init-reg", "reg.dat", "--s", "a", "--mov", "func.mgz", "--t2", "--lta", "sub.d/out.lta", *QUICK]),
    ("reg-is-lta", at(reg="out.lta")),
    ("reg-other-name", at(reg="out.txt")),
    ("fslmat", at("--fslmat", "out.mat")),
    ("rms", at("--rms", "rms.txt")),
    ("rms-lh", at("--rms", "rms.txt", "--lh-only")),
    ("rms-rh", at("--rms", "rms.txt", "--rh-only")),
    ("rms-nodir", at("--rms", "nodir/rms.txt")),
    ("rms0", at("--rms0", "rms0.txt", "--no-pass1")),
    ("o", at("--o", "moved.mgz")),
    ("template-out", at("--template-out", "template.nii.gz")),
    ("outdir", at(reg="new.d/sub/out.dat")),
    ("nolog", at("--nolog")),
    ("log-again", at(reg="old.dat")),
    ("tmpdir", at("--tmpdir", "keep")),
    ("tmp-cleanup", at("--tmp", "keep", "--cleanup")),
    ("nocleanup", at("--nocleanup")),
    ("surf-cost", at("--surf-cost", "cost", "--surf-con", "con")),
    ("init-surf-cost", at("--init-surf-cost", "cost0")),
    ("init-surf-cost-only", ["--init-reg", "reg.dat", "--s", "a", "--mov", "func.mgz", "--t2", "--init-surf-cost", "cost0", "--init-surf-cost-only"]),
    ("init-surf-cost-only-mask", ["--init-reg", "reg.dat", "--s", "a", "--mov", "func.mgz", "--t2", "--init-surf-cost", "cost0", "--init-surf-cost-only", "--epi-mask"]),
    ("init-surf-cost-only-pass2", at("--init-surf-cost", "cost0", "--init-surf-cost-only", "--no-pass1")),
    ("init-surf-cost-missing", at("--init-surf-cost-only")),
    # the volume
    ("frame", at("--frame", "2", mov="three.mgz")),
    ("frames", at(mov="three.mgz")),
    ("mid-frame", at("--mid-frame", mov="three.mgz")),
    ("frame-and-mid", at("--mid-frame", "--frame", "1", mov="three.mgz")),
    ("frame-beyond", at("--frame", "7", mov="three.mgz")),
    ("mov-missing", at(mov="nosuch.mgz")),
    ("mov-text", at(mov="reg.dat")),
    ("fwhm", at("--fwhm", "3")),
    # the cost
    ("t1", at(mov="t1.mgz", contrast="--t1")),
    ("t1-upper", at(mov="t1.mgz", contrast="--T1")),
    ("dti", at(contrast="--dti")),
    ("abs", at(contrast="--abs")),
    ("abs-initcost", at("--initcost", "i.txt", contrast="--abs")),
    ("slopes", at("--slope1", "0.3", "--slope2", "0.7", "--offset2", "2")),
    ("brute", at("--brute1max", "2", "--brute1delta", "2", "--subsamp1", "50")),
    ("no-brute2", at("--no-brute2", "--no-save-cur-reg")),
    ("no-pass1", at("--no-pass1")),
    ("nine", at("--9")),
    ("twelve", at("--12")),
    ("proj", at("--gm-proj-frac", "0.3", "--wm-proj-abs", "1.5")),
    ("proj-abs", at("--proj-abs", "1.2")),
    ("nearest", at("--nearest")),
    ("trilin", at("--nearest", "--trilin")),
    ("zeros", at("--include-zero-voxels", mov="hole.mgz")),
    ("no-zeros", at("--no-include-zero-voxels", mov="hole.mgz")),
    ("surf", at("--surf", "orig")),
    ("surf-missing", at("--surf", "nosuch")),
    ("label", at("--label", "part.label", "--lh-only")),
    ("label-missing", at("--label", "nosuch.label")),
    ("mask", at("--mask", "lh.mask.mgh", "rh.mask.mgh")),
    ("mask-missing", at("--mask", "lh.mask.mgh", "nosuch.mgh")),
    ("mask-one", at("--mask", "lh.mask.mgh")),
    ("epi-mask", at("--epi-mask", "--no-cortex-label")),
    ("no-epi-mask", at("--epi-mask", "--no-epi-mask")),
    ("target-volume", at("--target-volume", "targ.mgz", "--lta", "out.lta")),
    ("target-volume-last", at("--target-volume")),
    ("vsm", at("--vsm", "vsm.mgz")),
    ("vsm-all", at("--vsm", "vsm.mgz", "--vsm-pedir", "-1", "--vsm-reg", "vsm.lta", "--vsm-mul", "0.5", "--no-epi-mask")),
    ("vsm-pedir-bad", at("--vsm", "vsm.mgz", "--vsm-pedir", "4")),
    ("vsm-missing", at("--vsm", "nosuch.mgz")),
    ("cost-fail", at("--cost-fail", "0.0001")),
    ("cost-fail-not", at("--cost-fail", "0.9")),
    ("cost-fail-e", at("--cost-fail", "1e-3")),
    ("cost-fail-best", at("--cost-fail", "0.9", "--init-best", "--init-best-coreg", "--init-best-header", start=())),
    ("threads", at("--threads", "2", start=COREG)),
    # FSL's folder
    # (a folder of a fixed name: the volumes it keeps hold their command lines, padded to 16 bytes)
    ("feat", ["--feat", "feat.d", "--s", "a", "--tmpdir", "keep", *QUICK]),
    ("feat-missing", ["--feat", "nosuch.d"]),
    ("feat-empty", ["--feat", "empty.d"]),
    # the command line
    ("noargs", []),
    ("help", ["--help"]),
    ("h", ["-h"]),
    ("version", ["--version"]),
    ("version-inside", ["--s", "a", "--mov", "x-version"]),
    ("unknown", ["--zz", "x"]),
    ("one-dash", ["-s", "a"]),
    ("no-subject", ["--mov", "func.mgz", "--t2", "--reg", "out.dat"]),
    ("subject-missing", ["--s", "zz", "--mov", "func.mgz", "--t2", "--reg", "out.dat"]),
    ("no-mov", ["--s", "a", "--t2", "--reg", "out.dat"]),
    ("no-contrast", ["--s", "a", "--mov", "func.mgz", "--reg", "out.dat"]),
    ("no-out", ["--s", "a", "--mov", "func.mgz", "--t2"]),
    ("sd", ["--sd", "sub", "--init-reg", "sd.dat", "--mov", "func.mgz", "--t2", "--reg", "out.dat", *QUICK]),
    *[(f"last-{o[2:]}", [o]) for o in ("--s", "--feat", "--mov", "--reg", "--lta", "--init-reg", "--vsm-pedir", "--mask", "--label",
                                        "--gm-proj-frac", "--tmp", "--threads", "--cost-fail", "--surf", "--sd", "--nsub", "--rms")],
]  # fmt: skip

BIG: list[tuple[str, list[str]]] = [
    ("fmriprep-lta", ["--s", "sub-01", "--mov", "bold.nii.gz", "--t2", "--6", "--reg", "bbregister.dat", "--lta", "bbregister.lta",
                      "--initcost", "bbregister.initcost", "--init-reg", "coreg.lta"]),
    ("fmriprep-header", ["--s", "sub-01", "--mov", "bold.nii.gz", "--t2", "--6", "--init-header", "--reg", "bbregister.dat", "--lta",
                         "bbregister.lta", "--initcost", "bbregister.initcost"]),
]  # fmt: skip


def anatomy(path: Path, seg: bool = False) -> None:
    """The made subject's anatomical volume: bright inside the surfaces, darker around them, 0 far away; or its
    segmentation."""
    size, voxel = (64, 64, 64), (2.0, 2.0, 2.0)
    ijk = np.stack(np.meshgrid(*[np.arange(n) for n in size], indexing="ij"), axis=-1).reshape(
        -1, 3
    )
    ras = np.c_[ijk, np.ones(len(ijk))] @ segreg.tkreg(size, voxel).T
    val = np.zeros(len(ijk))
    for hemi, centre in segreg.CENTRES.items():
        p = ras[:, :3] - centre
        n = np.linalg.norm(p, axis=1)
        far = n - segreg.radius(p / np.maximum(n, 1e-6)[:, None], hemi)
        here = far < 8
        kind = np.select(
            [far < 0, far < 3, far < 6],
            [2 if hemi == "lh" else 41, 3 if hemi == "lh" else 42, 24],
            0,
        )
        soft = 110 / (1 + np.exp(far / 0.8)) + 75 * (
            1 / (1 + np.exp((far - 3) / 0.8)) - 1 / (1 + np.exp(far / 0.8))
        )
        val = np.where(here, kind if seg else soft, val)
    data = val.reshape(size)
    nb.save(
        nb.MGHImage(
            data.astype(np.int16 if seg else np.uint8), segreg.affine(size, voxel, (1, -2, 3))
        ),
        path,
    )


def make_small(ws: Path, d: Path) -> None:
    segreg.make_small(ws, d)
    for s in ("a", "sub/s"):
        anatomy(d / s / "mri/brainmask.mgz")
        anatomy(d / s / "mri/orig.mgz")
        for h in ("lh", "rh"):
            # (what mri_surf2surf reads for --rms)
            shutil.copyfile(d / s / f"surf/{h}.orig", d / s / f"surf/{h}.sphere.reg")
    shutil.copytree(d / "a", d / "m")
    anatomy(d / "m/mri/aparc+aseg.mgz", seg=True)
    (d / "sub.d").mkdir()
    (d / "old.log").write_text("the log before\n", encoding="utf-8")
    for name in ("feat.d", "empty.d"):
        (d / name).mkdir()
        (d / name / "keep.txt").write_text("a folder\n", encoding="utf-8")
    shutil.copyfile(d / "func.nii.gz", d / "feat.d/example_func.nii.gz")


def make_big(ws: Path, d: Path) -> None:
    segreg.make_big(ws, d)
    src = ws / blackbox.RUNS / f"{segreg.RUN}-classic" / "subjects/sub-01"
    for f in ("mri/brainmask.mgz", "mri/aparc+aseg.mgz"):
        shutil.copyfile(src / f, d / "sub-01" / f)
    bold = ws / f"oracles/fmriprep-25.2.6/{segreg.RUN}-noreconall" / segreg.BOLD
    shutil.copyfile(bold, d / "bold.nii.gz")
    img, anat = nb.load(bold), nb.load(d / "sub-01/mri/orig.mgz")
    # the first registration as an LTA between the scanner's coordinates, a little off
    kind = 1
    move = segreg.rigid((1.0, -0.5, 0.7), (1.2, -0.8, 0.5))
    rows = "".join(" ".join(f"{x:.15e}" for x in r) + "\n" for r in move)
    (d / "coreg.lta").write_text(
        f"type      = {kind} # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n{rows}"
        f"src volume info\n{geometry('bold.nii.gz', img)}dst volume info\n{geometry('orig.mgz', anat)}subject sub-01\n"
        "fscale 0.150000\n", encoding="utf-8")  # fmt: skip


def geometry(name: str, img) -> str:
    size = img.shape[:3]
    m = img.affine
    zooms = np.linalg.norm(m[:3, :3], axis=0)
    dirs = m[:3, :3] / zooms
    centre = m @ np.r_[np.array(size) / 2, 1]
    line = lambda v: " ".join(f"{x:.15e}" for x in v)  # noqa: E731
    return (f"valid = 1  # volume info valid\nfilename = {name}\nvolume = {size[0]} {size[1]} {size[2]}\nvoxelsize = {line(zooms)}\n"
            f"xras   = {line(dirs[:, 0])}\nyras   = {line(dirs[:, 1])}\nzras   = {line(dirs[:, 2])}\ncras   = {line(centre[:3])}\n")  # fmt: skip


#: Times, dates, process numbers.
CLOCK = (
    *segreg.TIMES,
    (r"(tmp\.bbregister|islta|init\.reg|reg0|spmregister)\.\d+", r"\1.PID"),
    (r"((?:Opt|Run)Time(?:Sec|Min)) +.*", r"\1 T"),
    (r"(?m)^(Started at|Ended   at|#I# \w+) .*$", r"\1 T"),
    (r"(BBR-Run-Time-Sec) \d+", r"\1 T"),
    (r"(Registration took) .*", r"\1 T"),
    (r"(?m)^\w{3} \w{3} [ \d]\d \d\d:\d\d:\d\d \w+ \d{4}$", "DATE"),
)


def mask(text: str) -> str:
    for a, b in CLOCK:
        text = re.sub(a, b, text)
    return text


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the first registration, the volume and its contrast, the cost's and the search's options, what is
    written."""
    chance = lambda p: rng.random() < p  # noqa: E731
    pick = lambda *x: x[rng.integers(len(x))]  # noqa: E731
    number = lambda lo, hi: f"{rng.uniform(lo, hi):.2f}"  # noqa: E731
    start = pick(("--init-reg", "reg.dat"), ("--init-reg", "reg.lta"), HEADER, HEADER, COREG)
    t1 = chance(0.2)
    words = at(
        start=start,
        mov="t1.mgz" if t1 else pick("func.mgz", "func.nii.gz", "three.mgz", "hole.mgz"),
        contrast="--t1" if t1 else pick("--t2", "--t2", "--bold", "--dti"),
        reg=pick("out.dat", "out.lta"),
    )
    words += [pick("--9", "--12")] if chance(0.3) else []
    for option, p, value in (
        ("--gm-proj-frac", 0.2, lambda: [number(0.2, 0.8)]), ("--gm-proj-abs", 0.15, lambda: [number(0.5, 2.5)]),
        ("--wm-proj-abs", 0.3, lambda: [number(0.5, 2.5)]), ("--slope1", 0.15, lambda: [number(0.1, 1)]),
        ("--lta", 0.4, lambda: ["more.lta"]), ("--initcost", 0.3, lambda: ["i.txt"]), ("--rms", 0.15, lambda: ["rms.txt"]),
        ("--fslmat", 0.15, lambda: ["out.mat"]), ("--o", 0.15, lambda: ["moved.mgz"]), ("--surf-cost", 0.15, lambda: ["cost"]),
        ("--brute1max", 0.2, lambda: [str(pick(1, 2)), "--brute1delta", "1", "--subsamp1", str(pick(50, 200))]),
        ("--vsm", 0.1, lambda: ["vsm.mgz"]), ("--label", 0.1, lambda: ["part.label", "--lh-only"]), ("--surf", 0.15, lambda: ["orig"]),
    ):  # fmt: skip
        words += [option, *value()] if chance(p) else []
    for option, p in (("--nearest", 0.15), ("--epi-mask", 0.2), ("--no-pass1", 0.1), ("--no-brute2", 0.15), ("--no-cortex-label", 0.15),
                      ("--include-zero-voxels", 0.15), ("--nolog", 0.1)):  # fmt: skip
        words += [option] if chance(p) else []
    return words


def cases(n: int, seed: int) -> list[Case]:
    out = [Case(name, words) for name, words in SMALL]
    out += [Case(f"big-{name}", words, "big") for name, words in BIG]
    out += [blackbox.random_case(PROBE, k) for k in range(seed, seed + n)]
    out += [Case("tolerance", at(), env={"BBR_TEST_TOLERANCE": "1e-2"}),
            Case("fs-threads", at(start=COREG), env={"FS_OMP_NUM_THREADS": "2"}),
            Case("no-home", at(), env={"FREESURFER_HOME": None}),
            Case("no-subjects-dir", at(), env={"SUBJECTS_DIR": None})]  # fmt: skip
    return out


PROBE = Probe(
    program="bbregister",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    volatile=tuple(a for a, _ in CLOCK),
    mask=mask,
    mask_files=mask,
    refused=("--debug",),
    drawn=drawn,
)

if __name__ == "__main__":
    sys.exit(blackbox.main(PROBE, __doc__))
