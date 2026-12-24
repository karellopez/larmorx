# SPDX-License-Identifier: Apache-2.0
"""mri_segreg as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official program,
never reads it. The behaviour it checks is ``specs/mri_segreg.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s.

The subjects of a case (each in a folder of its own):

- ``small``: subject ``a``, two bumpy balls of 2,562 vertices each, with thickness, a cortex label, an annotation, a white
  and another surface; functional volumes made around them (dark inside, bright outside; the opposite; of 3
  frames; of integers; with a hole), a voxel-shift map with its registration, registrations a few millimetres
  and degrees away from the truth; ``--random <n>`` adds ``n`` calls drawn at random;
- ``big``: a recorded head (``ds000005-sub-01-classic``) with fMRIPrep's BOLD reference of the same subject:
  ``bbregister``'s two calls with fMRIPrep's settings.

    python -P validation/investigations/freesurfer-mri-segreg-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_segreg' \\
        [--modes reproduce,fix] [--only <case,...>] [--random <n>] [--seed <s>] [--no-big]

The times it prints (``OptimizationTime``, ``Search time``, the minutes of the brute-force search) and the seed it
takes from the clock are masked. The random numbers (``--rot-rand``, ``--trans-rand``, ``--noise``), which come from that
seed, are checked by ``seeded.py`` beside this file.
The official program is never given ``--debug`` (it only prints its options). Run it boxed.
"""

from __future__ import annotations

import re
import shutil
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import RUNS, Case, Probe  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME  # noqa: E402

RUN = "ds000005-sub-01"
BOLD = "out/sub-01/func/sub-01_task-mixedgamblestask_run-01_desc-coreg_boldref.nii.gz"

#: The volume info of the made surfaces (their anatomical volume).
INFO = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "made.mgz",
        "volume": np.array([64, 64, 64]), "voxelsize": np.array([2.0, 2.0, 2.0]), "xras": np.array([-1.0, 0, 0]),
        "yras": np.array([0, 0, -1.0]), "zras": np.array([0, 1.0, 0]), "cras": np.array([1.0, -2.0, 3.0])}  # fmt: skip
CENTRES = {"lh": np.array([-28.0, 0, 0]), "rh": np.array([28.0, 1, 2])}
#: The functional volume's size and voxels.
SIZE, VOXEL = (60, 40, 24), (2.0, 2.0, 3.0)
NAMES = ["unknown", "middletemporal", "fusiform", "precentral"]


def at(*words: str, mov: str = "func.mgz", reg: str = "reg.dat", out: str = "out.dat") -> list[str]:
    """A call: the volume, the registration it starts from, the registration it writes; few iterations."""
    return [
        "--mov",
        mov,
        "--init-reg",
        reg,
        "--out-reg",
        out,
        "--tol",
        "1e-3",
        "--tol1d",
        "1e-2",
        "--nmax",
        "2",
        *words,
    ]


FAST = ["--nsub", "20"]
SMALL: list[tuple[str, list[str]]] = [
    # bbregister's two calls
    ("pass1", ["--mov", "func.mgz", "--init-reg", "reg.dat", "--out-reg", "p1.dat", "--subsamp-brute", "100", "--subsamp", "100",
               "--tol", "1e-4", "--tol1d", "1e-3", "--brute", "-4", "4", "4", "--surf", "white", "--s", "a", "--gm-proj-frac", "0.5",
               "--gm-gt-wm", "0.5"]),
    ("pass2", ["--mov", "func.mgz", "--init-reg", "reg.dat", "--out-reg", "out.lta", "--interp", "trilinear", "--wm-proj-abs", "2",
               "--tol", "1e-8", "--tol1d", "1e-3", "--c0", "0", "--mincost", "out.mincost", "--dof", "6", "--nmax", "36", "--param",
               "out.param", "--surf", "white", "--brute", "-0.1", "0.1", "0.1", "--cur-reg", "cur.dat", "--gm-proj-frac", "0.5",
               "--nsub", "1", "--gm-gt-wm", "0.5", "--initcost", "out.initcost"]),
    ("plain", at()),
    ("default-tolerances", ["--mov", "func.mgz", "--reg", "reg.dat", "--out-reg", "out.dat", "--nsub", "4"]),
    # the registration
    ("lta-in", at(reg="reg.lta")),
    ("lta-out", at(out="out.lta")),
    ("lta-out-nodir", at(*FAST, "--sum", "x.sum", out="nodir/out.lta")),
    ("xfm-out", at(*FAST, out="out.xfm")),
    ("out-nodir", at(*FAST, "--sum", "x.sum", out="nodir/out.dat")),
    ("sum-nodir", at(*FAST, "--sum", "nodir/x.sum")),
    ("sum", at(*FAST, "--sum", "x.sum")),
    ("regheader", ["--mov", "func.mgz", "--regheader", "a", "--out-reg", "out.dat", "--nmax", "1", "--tol", "1e-3", "--tol1d", "1e-2"]),
    ("regheader-and-reg", at(*FAST, "--regheader", "a")),
    ("reg-missing", at(reg="nosuch.dat")),
    ("reg-missing-lta", at(reg="nosuch.lta")),
    ("subject", at(*FAST, "--s", "a", reg="other.dat")),
    ("subject-missing", at(*FAST, reg="other.dat")),
    ("cur-reg", at(*FAST, "--cur-reg", "cur.dat")),
    ("cur-reg-nodir", at(*FAST, "--cur-reg", "nodir/cur.dat")),
    ("target-volume", at(*FAST, "--target-volume", "targ.mgz", "--o", "moved.mgz", out="out.lta")),
    ("target-volume-missing", at(*FAST, "--target-volume", "nosuch.mgz")),
    ("no-orig", at(*FAST, "--s", "b")),
    # the start changed
    ("rot", at(*FAST, "--rot", "2", "-1", "0.5")),
    ("trans", at(*FAST, "--trans", "1", "-2", "0.5")),
    ("scale", at(*FAST, "--scale", "1.1", "0.95", "1.02")),
    ("shear", at(*FAST, "--shear", "0.05", "-0.02", "0.01")),
    ("all-pre", at(*FAST, "--rot", "1", "1", "1", "--trans", "1", "1", "1", "--scale", "1.01", "1", "1", "--shear", "0.01", "0", "0", out="out.lta")),
    # the functional volume
    ("frames", at(*FAST, mov="three.mgz")),
    ("frame", at(*FAST, "--frame", "2", mov="three.mgz")),
    ("frame-beyond", at(*FAST, "--frame", "3", mov="three.mgz")),
    ("frame-of-one", at(*FAST, "--frame", "5")),
    ("mid-frame", at(*FAST, "--mid-frame", mov="three.mgz")),
    ("integers", at(mov="int.mgz")),
    ("bytes", at(mov="byte.mgz")),
    ("int32", at(mov="int32.mgz")),
    ("nifti", at(mov="func.nii.gz", out="out.lta")),
    ("abs", at(*FAST, "--abs", mov="signed.mgz")),
    ("no-abs", at(*FAST, "--abs", "--no-abs", mov="signed.mgz")),
    ("signed", at(*FAST, mov="signed.mgz")),
    ("fwhm", at(*FAST, "--fwhm", "4")),
    ("fwhm-frames", at(*FAST, "--fwhm", "3", "--frame", "1", mov="three.mgz")),
    ("fwhm0", at(*FAST, "--fwhm", "0")),
    ("mov-missing", at(mov="nosuch.mgz")),
    ("hole", at(mov="hole.mgz")),
    ("hole-zeros", at("--include-zero-voxels", mov="hole.mgz")),
    ("hole-exclude", at("--include-zero-voxels", "--exclude-zero-voxels", mov="hole.mgz")),
    ("empty", at(*FAST, mov="zero.mgz")),
    ("empty-zeros", at(*FAST, "--include-zero-voxels", mov="zero.mgz")),
    # the interpolation
    ("nearest", at(*FAST, "--interp", "nearest")),
    ("nearest-option", at(*FAST, "--nearest")),
    ("nearest-prefix", at(*FAST, "--nearestly")),
    ("trilinear-option", at(*FAST, "--interp", "nearest", "--trilinear")),
    ("interp-tli", at(*FAST, "--interp", "tli")),
    ("cubic", at(*FAST, "--interp", "cubic")),
    ("sinc", at("--nsub", "100", "--interp", "sinc")),
    ("sinc-width", at("--nsub", "100", "--interp", "sinc", "3")),
    ("interp-unknown", at("--interp", "zz")),
    ("nearest-brute", at(*FAST, "--interp", "nearest", "--brute", "-1", "1", "1")),
    # the projections and the surfaces
    ("gm-frac", at(*FAST, "--gm-proj-frac", "0.3")),
    ("gm-abs", at(*FAST, "--gm-proj-abs", "1.5")),
    ("wm-frac", at(*FAST, "--wm-proj-frac", "0.4")),
    ("wm-abs", at(*FAST, "--wm-proj-abs", "1")),
    ("frac-after-abs", at(*FAST, "--gm-proj-abs", "1.5", "--gm-proj-frac", "0.6", "--wm-proj-frac", "0.4", "--wm-proj-abs", "1.2")),
    ("proj-zero", at(*FAST, "--gm-proj-abs", "0", "--wm-proj-abs", "0")),
    ("surf", at(*FAST, "--surf", "orig")),
    ("surf-path", at(*FAST, "--lh-only", "--surf", "a/surf/lh.orig")),
    ("surf-path-both", at(*FAST, "--surf", "a/surf/lh.orig")),
    ("surf-missing", at(*FAST, "--surf", "nosuch")),
    ("lh-only", at("--lh-only")),
    ("rh-only", at("--rh-only")),
    ("no-thickness", at(*FAST, "--s", "c")),
    ("no-thickness-abs", at(*FAST, "--s", "c", "--gm-proj-abs", "1.5")),
    ("no-thickness-wm", at(*FAST, "--s", "c", "--gm-proj-abs", "1.5", "--wm-proj-frac", "0.4")),
    ("no-right", at(*FAST, "--s", "d", "--gm-proj-abs", "1.5")),
    # the masks
    ("no-cortex-label", at("--no-cortex-label")),
    ("cortex-label-missing", at(*FAST, "--s", "c", "--gm-proj-abs", "1.5", "--no-mask")),
    ("cortex-label-too-large", at(*FAST, "--s", "e", "--gm-proj-abs", "1.5")),
    ("mask", at("--mask")),
    ("mask-lh-only", at("--mask", "--lh-only")),
    ("mask-rh-only", at("--mask", "--rh-only")),
    ("mask-missing", at("--mask", "--s", "c", "--gm-proj-abs", "1.5")),
    ("mask-off", at(*FAST, "--mask", "--no-mask")),
    ("lh-mask", at("--lh-mask", "lh.mask.mgh", "--lh-only")),
    ("two-masks", at("--lh-mask", "lh.mask.mgh", "--rh-mask", "rh.mask.mgh")),
    ("lh-mask-alone", at("--lh-mask", "lh.mask.mgh")),
    ("rh-mask-alone", at("--rh-mask", "rh.mask.mgh")),
    ("lh-mask-missing", at("--lh-mask", "nosuch.mgh")),
    ("rh-mask-missing", at("--rh-mask", "nosuch.mgh")),
    ("mask-short", at("--lh-only", "--lh-mask", "short.mgh")),
    ("label", at("--label", "part.label", "--lh-only")),
    ("label-both", at("--label", "part.label")),
    ("label-missing", at("--label", "nosuch.label")),
    ("label-empty", at("--label", "none.label")),
    ("label-beyond", at("--label", "beyond.label", "--lh-only")),
    # the voxel-shift map
    ("vsm", at("--vsm", "vsm.mgz")),
    ("vsm-pedir", at("--vsm", "vsm.mgz", "1")),
    ("vsm-pedir-minus", at("--vsm", "vsm.mgz", "-2")),
    ("vsm-pedir-3", at("--vsm", "vsm.mgz", "--vsm-pedir", "3")),
    ("vsm-pedir-bad", at("--vsm", "vsm.mgz", "4")),
    ("pedir-bad-alone", at("--vsm-pedir", "0")),
    ("vsm-scale", at("--vsm", "vsm.mgz", "--vsm-scale", "-0.5")),
    ("vsm-reg", at("--vsm", "vsm.mgz", "--vsm-reg", "vsm.lta")),
    ("vsm-reg-missing", at("--vsm", "vsm.mgz", "--vsm-reg", "nosuch.lta")),
    ("vsm-output", at(*FAST, "--vsm", "vsm.mgz", "--o", "moved.mgz")),
    ("vsm-size", at("--vsm", "vsmsmall.mgz")),
    ("vsm-missing", at("--vsm", "nosuch.mgz")),
    ("vsm-nearest", at(*FAST, "--vsm", "vsm.mgz", "--interp", "nearest")),
    # the cost
    ("t1", at("--T1", mov="t1.mgz")),
    ("t1-lower", at(*FAST, "--t1", mov="t1.mgz")),
    ("t2", at(*FAST, "--T2")),
    ("bold", at(*FAST, "--bold")),
    ("t1-wrong", at(*FAST, "--T1")),
    ("t2-wrong", at(*FAST, "--t2", mov="t1.mgz")),
    ("wm-gt-gm", at(*FAST, "--wm-gt-gm", "0.7", mov="t1.mgz")),
    ("gm-gt-wm", at(*FAST, "--gm-gt-wm", "0.2")),
    ("slope", at(*FAST, "--slope", "0.1")),
    ("offset", at(*FAST, "--offset", "10")),
    ("c0", at(*FAST, "--c0", "-5")),
    ("penalty-abs-last", at(*FAST, "--penalty-abs")),
    ("penalty-abs", at("--penalty-abs", *FAST)),
    ("penalty-abs-word", at("--penalty-abs", "x", *FAST)),
    ("ignore-neg", at("--ignore-neg", "x", *FAST)),
    ("ignore-neg-option", at("--ignore-neg", *FAST)),
    ("targ-con", at(*FAST, "--targ-con", "lh.targ.mgh", "rh.targ.mgh")),
    ("targ-con-missing", at(*FAST, "--targ-con", "lh.targ.mgh", "nosuch.mgh")),
    ("cf", ["--cf", "cost.txt"]),
    ("cf-t1", ["--T1", "--slope", "0.2", "--c0", "3", "--cf", "cost.txt"]),
    ("cf-abs", ["--include-zero-voxels", "--penalty-abs", "x", "--cf", "cost.txt"]),
    ("cf-ignore", ["--ignore-neg", "x", "--cf", "cost.txt"]),
    ("cf-nodir", ["--cf", "nodir/cost.txt"]),
    # the parameters
    ("dof9", at(*FAST, "--dof", "9", "--param", "p.txt", "--cost-eval", "eval.txt")),
    ("9", at(*FAST, "--9")),
    ("dof12", at(*FAST, "--dof", "12", "--param", "p.txt", "--cost-eval", "eval.txt")),
    ("dof3", at(*FAST, "--dof", "3", "--param", "p.txt")),
    ("dof1", at(*FAST, "--dof", "1")),
    ("dof0", at(*FAST, "--dof", "0")),
    ("dof-minus", at(*FAST, "--dof", "-2")),
    ("dof-minus-1", at(*FAST, "--dof", "-1")),
    ("dof4", at(*FAST, "--dof", "4")),
    ("dof7", at(*FAST, "--dof", "7")),
    ("dof11", at(*FAST, "--dof", "11")),
    ("dof13", at(*FAST, "--dof", "13")),
    ("nmax0", at(*FAST, "--nmax", "0")),
    ("nmax1", at(*FAST, "--nmax", "1")),
    ("tol0", at(*FAST, "--tol", "0")),
    # the searches before
    ("preopt", at(*FAST, "--1dpreopt", "-3", "3", "1", "--preopt-file", "pre.txt")),
    ("preopt-dim", at(*FAST, "--1dpreopt", "-3", "3", "1.5", "--preopt-dim", "4")),
    ("preopt-dim-bad", at(*FAST, "--1dpreopt", "-3", "3", "1.5", "--preopt-dim", "6")),
    ("preopt-only", at(*FAST, "--1dpreopt", "-2", "2", "0.5", "--preopt-only", "--preopt-file", "pre.txt")),
    ("preopt-empty", at(*FAST, "--1dpreopt", "3", "-3", "1")),
    ("preopt-nodir", at(*FAST, "--1dpreopt", "-1", "1", "1", "--preopt-file", "nodir/pre.txt")),
    ("brute", at(*FAST, "--brute", "-2", "2", "2")),
    ("brute-file", at(*FAST, "--brute", "-1", "1", "1", "--preopt-file", "pre.txt")),
    ("brute-only", at(*FAST, "--brute", "-1", "1", "1", "--preopt-only")),
    ("brute-trans", at(*FAST, "--brute", "-1", "1", "1", "--brute_trans", "-4", "4", "2")),
    ("brute-trans-alone", at(*FAST, "--brute_trans", "-3", "3", "3")),
    ("brute-many", at("--nsub", "50", "--subsamp-brute", "300", "--brute", "-1.5", "1.5", "1")),
    ("brute-empty", at(*FAST, "--brute", "2", "-2", "1")),
    ("brute-step0", at(*FAST, "--brute", "-1", "1", "0")),
    ("preopt-step0", at(*FAST, "--1dpreopt", "-1", "1", "0")),
    ("both-searches", at(*FAST, "--1dpreopt", "-3", "3", "1", "--brute", "-1", "1", "1")),
    # what is written
    ("outputs", at("--mincost", "m.txt", "--param", "p.txt", "--rms", "r.txt", "--initcost", "i.txt", "--cost", "c.txt", "--cost-eval", "e.txt")),
    ("output-volume", at(*FAST, "--o", "moved.mgz")),
    ("output-volume-nodir", at(*FAST, "--o", "nodir/moved.mgz")),
    ("mincost-nodir", at(*FAST, "--mincost", "nodir/m.txt")),
    ("param-nodir", at(*FAST, "--param", "nodir/p.txt")),
    ("rms-nodir", at(*FAST, "--rms", "nodir/r.txt")),
    ("initcost-nodir", at(*FAST, "--initcost", "nodir/i.txt")),
    ("cost-eval-nodir", at(*FAST, "--cost-eval", "nodir/e.txt")),
    ("surf-cost", at("--surf-cost", "cost")),
    ("surf-cost-nsub", at(*FAST, "--surf-cost", "cost", "--surf-con", "con")),
    ("surf-con", at("--surf-con", "con", "--lh-only")),
    ("init-surf-cost", at("--init-surf-cost", "cost0")),
    ("init-surf-cost-nsub", at(*FAST, "--init-surf-cost", "cost0", "--surf-cost", "cost")),
    ("init-surf-cost-only", at("--init-surf-cost", "cost0", "--init-surf-cost-only")),
    ("init-surf-cost-only-first", at("--init-surf-cost-only", "--init-surf-cost", "cost0")),
    ("init-surf-cost-only-word", at("--init-surf-cost-only", "x", "--rh-only", "--init-surf-cost", "cost0")),
    ("init-surf-cost-only-alone", at(*FAST, "--init-surf-cost-only")),
    ("surf-cost-diff", at("--init-surf-cost", "cost0", "--surf-cost", "cost", "--surf-cost-diff", "diff")),
    ("surf-cost-diff-no-final", at("--init-surf-cost", "cost0", "--surf-cost-diff", "diff")),
    ("surf-cost-diff-no-init", at(*FAST, "--surf-cost-diff", "diff")),
    ("surf-cost-nodir", at(*FAST, "--surf-cost", "nodir/cost")),
    ("relcost", at(*FAST, "--relcost", "rel.txt")),
    ("relcost-nodir", at(*FAST, "--relcost", "nodir/rel.txt")),
    # accepted and never used
    ("n1dmin", at(*FAST, "--n1dmin", "5")),
    ("mmd", at(*FAST, "--tx-mmd", "-1", "1", "0.5", "--ty-mmd", "0", "1", "1", "--tz-mmd", "0", "1", "1", "--ax-mmd", "0", "1", "1", "--ay-mmd", "0", "1", "1", "--az-mmd", "0", "1", "1")),
    ("mmd-none", at("--tx-mmd", "2", "0", "1")),
    ("mmd-none-angle", at("--az-mmd", "2", "0", "1")),
    ("mmd-zero", at("--ty-mmd", "0", "1", "0")),
    # the command line
    ("noargs", []),
    ("help", ["--help"]),
    ("version", ["--version"]),
    ("version-and-more", ["--version", *at(*FAST)]),
    ("all-info", ["--all-info"]),
    ("unknown", ["--zz"]),
    ("one-dash", ["-mov", "func.mgz"]),
    ("1dmin", ["--1dmin"]),
    ("no-crop", ["--no-crop"]),
    ("no-mov", ["--init-reg", "reg.dat", "--out-reg", "out.dat"]),
    ("no-reg", ["--mov", "func.mgz", "--out-reg", "out.dat"]),
    ("no-out", ["--mov", "func.mgz", "--init-reg", "reg.dat"]),
    ("upper", ["--MOV", "func.mgz", "--REG", "reg.dat", "--OUT-REG", "out.dat", "--NMAX", "1", "--NSUB", "50", "--TOL", "1e-2", "--TOL1D", "1e-2"]),
    ("sd", at(*FAST, "--sd", "sub", reg="sd.dat")),
    ("nsub0", at("--nsub", "0")),
    ("nsub-minus", at("--nsub", "-3")),
    ("nsub-large", at("--nsub", "5000")),
    ("subsamp", at("--subsamp", "7")),
    ("skip", at("--skip", "9")),
    ("numbers-text", at(*FAST, "--dof", "x", "--fwhm", "y", "--slope", "z")),
    *[(f"last-{o[2:]}", [o]) for o in ("--brute", "--brute_trans", "--gm-proj-frac", "--wm-proj-frac", "--gm-proj-abs", "--wm-proj-abs",
                                        "--lh-mask", "--rh-mask", "--sd", "--label", "--surf", "--surf-cost", "--surf-con", "--init-surf-cost",
                                        "--surf-cost-diff", "--mov", "--vsm", "--vsm-scale", "--vsm-pedir", "--vsm-reg", "--frame", "--dof",
                                        "--n1dmin", "--1dpreopt", "--preopt-file", "--preopt-dim", "--nsub", "--subsamp-brute", "--nmax",
                                        "--tol", "--tol1d", "--o", "--cost-eval", "--relcost", "--init-reg", "--s", "--regheader", "--rot",
                                        "--rot-rand", "--trans", "--scale", "--shear", "--trans-rand", "--out-reg", "--cur-reg", "--sum",
                                        "--gm-gt-wm", "--wm-gt-gm", "--slope", "--c0", "--fwhm", "--noise", "--seed", "--tx-mmd", "--ty-mmd",
                                        "--tz-mmd", "--ax-mmd", "--ay-mmd", "--az-mmd", "--target-volume", "--cost", "--targ-con",
                                        "--mincost", "--initcost", "--param", "--rms", "--cf", "--interp", "--penalty-abs", "--ignore-neg",
                                        "--init-surf-cost-only", "--9")],
]  # fmt: skip

#: Cases whose end depends on what the official program's memory held.
MEMORY: set[str] = {"dof1", "dof4", "dof7", "dof11", "dof13", "mask-short", "preopt-dim-bad"}
#: Cases the official program never ends.
ENDLESS: set[str] = {"nsub0", "brute-trans-alone", "brute-step0", "preopt-step0"}

PASS1 = ["--mov", "template.mgh", "--init-reg", "reg.dat", "--out-reg", "bbr.pass1.dat", "--subsamp-brute", "100", "--subsamp",
         "100", "--tol", "1e-4", "--tol1d", "1e-3", "--brute", "-4", "4", "4", "--surf", "white", "--s", "sub-01", "--gm-proj-frac",
         "0.5", "--gm-gt-wm", "0.5"]  # fmt: skip
PASS2 = ["--mov", "template.mgh", "--init-reg", "reg.dat", "--out-reg", "out.dat", "--interp", "trilinear", "--wm-proj-abs", "2",
         "--tol", "1e-8", "--tol1d", "1e-3", "--c0", "0", "--mincost", "out.dat.mincost", "--dof", "6", "--nmax", "36", "--param",
         "out.dat.param", "--surf", "white", "--brute", "-0.1", "0.1", "0.1", "--cur-reg", "reg.curopt.dat", "--gm-proj-frac", "0.5",
         "--nsub", "1", "--gm-gt-wm", "0.5", "--initcost", "bbregister.initcost"]  # fmt: skip
BIG: list[tuple[str, list[str]]] = [
    ("pass1", PASS1),
    ("pass2", PASS2),
    ("pass2-dof9", [*PASS2, "--dof", "9"]),
]


def ball(order: int, ws: Path) -> tuple[np.ndarray, np.ndarray]:
    """The distribution's icosahedron of an order: its unit vertices and its faces, turned so that the normals point
    outwards."""
    t = (ws / FS_HOME / f"lib/bem/ic{order}.tri").read_text(encoding="utf-8").split()
    n = int(t[0])
    v = np.array(t[1 : 1 + 4 * n], float).reshape(n, 4)[:, 1:]
    m = int(t[1 + 4 * n])
    f = np.array(t[2 + 4 * n : 2 + 4 * n + 4 * m], int).reshape(m, 4)[:, :0:-1] - 1
    return v / np.linalg.norm(v, axis=1)[:, None], f


def turn(angles: np.ndarray) -> np.ndarray:
    """A small rotation from three angles (radians)."""
    (x, y, z) = angles
    a = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    t = np.linalg.norm(angles)
    if t == 0:
        return np.eye(3)
    return np.eye(3) + np.sin(t) / t * a + (1 - np.cos(t)) / t**2 * a @ a


def rigid(angles, shift) -> np.ndarray:
    m = np.eye(4)
    m[:3, :3] = turn(np.deg2rad(np.array(angles, float)))
    m[:3, 3] = shift
    return m


#: The registration (anatomical to functional, in tkregister's coordinates) the volumes are made with, and the one
#: the runs start from.
TRUE = rigid((3.0, -4.0, 6.0), (1.5, -2.0, 1.0))
START = rigid((1.5, -1.0, 1.0), (1.2, -1.0, 0.8)) @ TRUE


def radius(unit: np.ndarray, hemi: str) -> np.ndarray:
    k = np.random.default_rng(3 if hemi == "lh" else 4).normal(size=(4, 3)) * 2.2
    return 22 + 1.6 * np.sin(unit @ k.T).sum(axis=1)


def thick(unit: np.ndarray) -> np.ndarray:
    return 2.6 + 0.5 * np.sin(3 * unit[:, 0] + 2 * unit[:, 1])


def surfaces(d: Path, name: str, v: np.ndarray, f: np.ndarray, hemis=("lh", "rh"), thickness: bool = True, label: bool = True,
             annot: bool = True) -> None:  # fmt: skip
    surf, lab = d / name / "surf", d / name / "label"
    surf.mkdir(parents=True)
    lab.mkdir()
    for hemi in hemis:
        r = radius(v, hemi)
        white = v * r[:, None] + CENTRES[hemi]
        nb.freesurfer.write_geometry(
            surf / f"{hemi}.white", white, f, create_stamp="made", volume_info=INFO
        )
        orig = v * (r + 0.4)[:, None] + CENTRES[hemi]
        nb.freesurfer.write_geometry(
            surf / f"{hemi}.orig", orig, f, create_stamp="made", volume_info=INFO
        )
        if thickness:
            nb.freesurfer.write_morph_data(
                surf / f"{hemi}.thickness", thick(v).astype(np.float32), fnum=len(f)
            )
        if label:
            write_label(
                lab / f"{hemi}.cortex.label",
                np.flatnonzero(v[:, 0] * (1 if hemi == "rh" else -1) > -0.8),
                white,
            )
        if annot:
            part = (v[:, 2] > 0.3).astype(int) + 2 * (v[:, 1] > 0)
            table = np.array(
                [[25, 5, 25, 0], [160, 100, 50, 0], [180, 220, 140, 0], [60, 20, 220, 0]]
            )
            nb.freesurfer.write_annot(
                lab / f"{hemi}.aparc.annot", part, table, NAMES, fill_ctab=True
            )


def write_label(path: Path, inside: np.ndarray, white: np.ndarray) -> None:
    path.write_text(
        f"#!ascii label  , from subject a vox2ras=TkReg\n{len(inside)}\n"
        + "".join(
            "{} {:.3f} {:.3f} {:.3f} 0.0\n".format(i, *white[i % len(white)]) for i in inside
        ),
        encoding="utf-8",
    )


def register(path: Path, subject: str, m: np.ndarray) -> None:
    rows = "".join(" ".join(f"{x:.9f}" for x in r) + "\n" for r in m)
    path.write_text(f"{subject}\n2.000000\n3.000000\n0.150000\n{rows}round\n", encoding="utf-8")


def tkreg(size, voxel) -> np.ndarray:
    """Voxels to tkregister's coordinates."""
    (c, r, s), (x, y, z) = size, voxel
    return np.array(
        [[-x, 0, 0, c * x / 2], [0, 0, z, -s * z / 2], [0, -y, 0, r * y / 2], [0, 0, 0, 1]]
    )


def affine(size, voxel, centre) -> np.ndarray:
    m = tkreg(size, voxel)
    m[:3, 3] += centre
    return m


def tissue(true: np.ndarray, dark: float, cortex: float, outside: float) -> np.ndarray:
    """A functional volume: the values inside the white surfaces, in a shell of 3 mm around them and outside."""
    ijk = np.stack(np.meshgrid(*[np.arange(n) for n in SIZE], indexing="ij"), axis=-1).reshape(
        -1, 3
    )
    ras = np.c_[ijk, np.ones(len(ijk))] @ (np.linalg.inv(true) @ tkreg(SIZE, VOXEL)).T
    val = np.full(len(ijk), outside)
    for hemi, centre in CENTRES.items():
        p = ras[:, :3] - centre
        n = np.linalg.norm(p, axis=1)
        far = n - radius(p / np.maximum(n, 1e-6)[:, None], hemi)
        w = 1 / (1 + np.exp(far / 0.8))
        g = 1 / (1 + np.exp((far - 3) / 0.8))
        val = np.where(g > 0.01, dark * w + cortex * (g - w) + outside * (1 - g), val)
    x = ras[:, :3] / 40
    val = val * (1 + 0.03 * np.sin(x @ np.array([2.0, 1.0, -1.5])))
    return val.reshape(SIZE)


def volume(
    path: Path, data: np.ndarray, dtype=np.float32, size=SIZE, voxel=VOXEL, centre=(3.0, -4.0, 5.0)
) -> None:
    kind = nb.Nifti1Image if path.name.endswith(".nii.gz") else nb.MGHImage
    nb.save(kind(data.astype(dtype), affine(size, voxel, centre)), path)


def per_vertex(path: Path, v: np.ndarray) -> None:
    nb.save(nb.MGHImage(v.reshape(-1, 1, 1).astype(np.float32), np.diag([-1.0, 1, 1, 1])), path)


def make_small(ws: Path, d: Path) -> None:
    v, f = ball(4, ws)
    v2, f2 = ball(3, ws)
    surfaces(d, "a", v, f)
    surfaces(d, "b", v, f)
    surfaces(d, "c", v, f, thickness=False, label=False, annot=False)
    surfaces(d, "d", v, f, hemis=("lh",))
    surfaces(d, "e", v2, f2)
    write_label(d / "e/label/lh.cortex.label", np.array([1, 2, 900]), v2)
    surfaces(d / "sub", "s", v, f)
    for name in ("a", "c", "d", "e", "sub/s"):
        (d / name / "mri").mkdir()
        nb.save(
            nb.MGHImage(
                np.ones((64, 64, 64), np.uint8), affine((64, 64, 64), (2, 2, 2), (1, -2, 3))
            ),
            d / name / "mri/orig.mgz",
        )
    nb.save(
        nb.MGHImage(np.ones((20, 24, 28), np.int16), affine((20, 24, 28), (5, 4, 4), (0, 1, 2))),
        d / "targ.mgz",
    )
    func = tissue(TRUE, 100, 110, 120) + np.random.default_rng(5).normal(size=SIZE) * 1.5
    volume(d / "func.mgz", func)
    volume(d / "func.nii.gz", func)
    volume(d / "t1.mgz", tissue(TRUE, 118, 105, 90))
    volume(d / "int.mgz", np.rint(func * 20), np.int16)
    volume(d / "int32.mgz", np.rint(func * 300000), np.int32)
    volume(d / "byte.mgz", np.rint(func), np.uint8)
    volume(d / "zero.mgz", func * 0)
    noise = np.random.default_rng(6).normal(size=(*SIZE, 3)) * 12
    volume(d / "three.mgz", func[..., None] * np.array([1.0, 0.8, 1.2]) + noise)
    sign = np.where(np.indices(SIZE).sum(axis=0) % 7 < 2, -1, 1)
    volume(d / "signed.mgz", func * sign)
    hole = func.copy()
    hole[:18] = 0
    hole[40:46, 10:30, 8:20] = 0
    volume(d / "hole.mgz", hole)
    i, j, k = np.indices(SIZE)
    shift = 1.5 * np.sin(i / 9) * np.cos(j / 7 + k / 5)
    shift[:6] = 0
    volume(d / "vsm.mgz", shift)
    volume(d / "vsmsmall.mgz", shift[:50], size=(50, 40, 24))
    register(d / "reg.dat", "a", START)
    register(d / "other.dat", "z", START)
    register(d / "sd.dat", "s", START)
    lta(
        d / "reg.lta",
        START,
        "a",
        ("func.mgz", SIZE, VOXEL, (3.0, -4.0, 5.0)),
        ("orig.mgz", (64, 64, 64), (2, 2, 2), (1, -2, 3)),
        14,
    )
    slip = np.eye(4)
    slip[:3, :3] = turn(np.array([0.01, -0.02, 0.015]))
    slip[:3, 3] = (0.6, -0.4, 0.3)
    lta(
        d / "vsm.lta",
        slip,
        "a",
        ("vsm.mgz", SIZE, VOXEL, (3.0, -4.0, 5.0)),
        ("func.mgz", SIZE, VOXEL, (3.0, -4.0, 5.0)),
        0,
    )
    keep = np.flatnonzero((v[:, 1] > -0.2) & (v[:, 0] < 0.9))
    white = v * 22
    write_label(d / "part.label", keep, white)
    write_label(d / "none.label", keep[:0], white)
    write_label(d / "beyond.label", np.r_[keep, 2562, 9000], white)
    per_vertex(d / "lh.mask.mgh", v[:, 2] > -0.3)
    per_vertex(d / "rh.mask.mgh", v[:, 1] < 0.4)
    per_vertex(d / "short.mgh", np.ones(700))
    per_vertex(d / "lh.targ.mgh", 20 + 5 * v[:, 0])
    per_vertex(d / "rh.targ.mgh", 22 - 4 * v[:, 1])


def lta(path: Path, m: np.ndarray, subject: str, src, dst, kind: int) -> None:
    """A transform of the type ``kind`` (14: tkregister's, 0: voxels to voxels) with its volumes."""

    def geometry(name, size, voxel, centre) -> str:
        return (
            f"valid = 1  # volume info valid\nfilename = {name}\nvolume = {size[0]} {size[1]} {size[2]}\nvoxelsize = "
            + " ".join(f"{float(s):.15e}" for s in voxel)
            + "\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\ncras   = "
            + " ".join(f"{float(c):.15e}" for c in centre)
            + "\n"
        )

    rows = "".join(" ".join(f"{x:.15e}" for x in r) + "\n" for r in m)
    path.write_text(
        f"type      = {kind}\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n{rows}src volume info\n"
        f"{geometry(*src)}dst volume info\n{geometry(*dst)}subject {subject}\nfscale 0.150000\n",
        encoding="utf-8",
    )


def make_big(ws: Path, d: Path) -> None:
    src = ws / RUNS / f"{RUN}-classic" / "subjects/sub-01"
    for h in ("lh", "rh"):
        for f in (f"surf/{h}.white", f"surf/{h}.thickness", f"label/{h}.cortex.label"):
            (d / "sub-01" / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src / f, d / "sub-01" / f)
    (d / "sub-01/mri").mkdir()
    shutil.copyfile(src / "mri/orig.mgz", d / "sub-01/mri/orig.mgz")
    bold = nb.load(ws / f"oracles/fmriprep-25.2.6/{RUN}-noreconall" / BOLD)
    anat = nb.load(d / "sub-01/mri/orig.mgz")
    zooms = bold.header.get_zooms()[:3]
    nb.save(nb.MGHImage(np.asarray(bold.dataobj, np.float32), bold.affine), d / "template.mgh")
    # the scanners' coordinates taken as they are (tkregister's --regheader), then moved
    head = (
        tkreg(bold.shape[:3], zooms)
        @ np.linalg.inv(bold.affine)
        @ anat.affine
        @ np.linalg.inv(tkreg(anat.shape, (1, 1, 1)))
    )
    register(d / "reg.dat", "sub-01", rigid((1.0, -1.0, 0.5), (1.0, -0.5, 1.0)) @ head)


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the volume, the projections, the masks, the cost and the searches together."""
    chance = lambda p: rng.random() < p  # noqa: E731
    pick = lambda *x: str(x[rng.integers(len(x))])  # noqa: E731
    number = lambda lo, hi: f"{rng.uniform(lo, hi):.3f}"  # noqa: E731
    t1 = chance(0.25)
    mov = (
        "t1.mgz"
        if t1
        else pick("func.mgz", "int.mgz", "three.mgz", "hole.mgz", "byte.mgz", "func.nii.gz")
    )
    words = ["--mov", mov, "--init-reg", pick("reg.dat", "reg.lta"), "--out-reg", pick("out.dat", "out.lta"),
             "--nmax", pick(1, 2, 3), "--tol", pick("1e-2", "1e-4"), "--tol1d", pick("1e-2", "1e-3"), "--nsub", pick(3, 7, 20)]  # fmt: skip
    words += ["--T1"] if t1 else []
    for option, p, value in (
        ("--dof", 0.4, lambda: pick(3, 6, 9, 12)), ("--gm-proj-frac", 0.3, lambda: number(0.1, 0.9)),
        ("--gm-proj-abs", 0.2, lambda: number(0.5, 3)), ("--wm-proj-abs", 0.3, lambda: number(0.5, 3)),
        ("--wm-proj-frac", 0.2, lambda: number(0.2, 1)), ("--slope", 0.3, lambda: number(0.05, 1)), ("--c0", 0.3, lambda: number(-10, 10)),
        ("--interp", 0.3, lambda: pick("nearest", "trilinear", "trilinear", "cubic")), ("--label", 0.15, lambda: "part.label"),
        ("--fwhm", 0.2, lambda: number(1, 5)), ("--vsm", 0.2, lambda: "vsm.mgz"), ("--frame", 0.3, lambda: pick(0, 1, 2)),
        ("--subsamp-brute", 0.3, lambda: pick(50, 200)), ("--surf", 0.2, lambda: "orig"), ("--mincost", 0.2, lambda: "m.txt"),
        ("--param", 0.2, lambda: "p.txt"), ("--rms", 0.2, lambda: "r.txt"), ("--surf-cost", 0.15, lambda: "cost"),
    ):  # fmt: skip
        words += [option, value()] if chance(p) else []
    for option, p in (
        ("--lh-only", 0.2),
        ("--rh-only", 0.15),
        ("--no-cortex-label", 0.3),
        ("--include-zero-voxels", 0.3),
        ("--abs", 0.1),
    ):
        words += [option] if chance(p) else []
    if chance(0.3) and "--rh-only" not in words:
        words += ["--mask"]
    for option, p, n in (("--rot", 0.2, 3), ("--trans", 0.2, 3)):
        words += [option, *(number(-3, 3) for _ in range(n))] if chance(p) else []
    if chance(0.4):
        words += ["--brute", "-1", "1", "1"]
    elif chance(0.3):
        words += ["--1dpreopt", "-3", "3", pick(1, 0.75), "--preopt-dim", str(rng.integers(6))]
    return words


#: The times the program prints, the minutes of its brute-force search and the seed from the clock.
TIMES = (
    (r"(OptimizationTime|Search time) \S+ sec", r"\1 T sec"),
    (r"(?m)^( *\d+(?: +-?[\d.]+){6} {4} *\S+ +\S+) +[\d.]+$", r"\1 T"),
    (r"(SynthSeed|Seed =) \d+", r"\1 S"),
)


#: The rotations printed with each new best point: with ``--dof 3`` the official program prints what its memory held.
ROTATIONS = r"(?m)^( *\d+(?: +\S+){3})(?: +\S+){3}(   \d+\.\d{10})$"


def mask(text: str) -> str:
    for a, b in TIMES:
        text = re.sub(a, b, text)
    if re.search(r"(?m)^dof 3$", text):
        text = re.sub(ROTATIONS, r"\1 R R R\2", text)
    return text


def cases(n: int, seed: int) -> list[Case]:
    out = [Case(name, words, memory=name in MEMORY) for name, words in SMALL if name not in ENDLESS]
    out += [Case(f"big-{name}", words, "big") for name, words in BIG]
    out += [Case("no-subjects-dir", at(), env={"SUBJECTS_DIR": None}),
            Case("sd-no-subjects-dir", at(*FAST, "--sd", "sub", reg="sd.dat"), env={"SUBJECTS_DIR": None})]  # fmt: skip
    for k in range(seed, seed + n):
        out.append(Case(f"random-{k}", drawn(np.random.default_rng(k))))
    return out


PROBE = Probe(
    program="mri_segreg",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    volatile=tuple(a for a, _ in TIMES),
    mask=mask,
    mask_files=mask,
    refused=("--debug",),
    drawn=drawn,
)

if __name__ == "__main__":
    sys.exit(blackbox.main(PROBE, __doc__))
