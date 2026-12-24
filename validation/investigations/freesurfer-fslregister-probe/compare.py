# SPDX-License-Identifier: Apache-2.0
"""fslregister and mni152reg as black boxes (open probe): FreeSurfer 8.2.0's official scripts against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official scripts, never reads them.
The behaviour it checks is ``specs/fslregister.md``'s; the driver, its verdicts and its options are
``larmorx_validation.freesurfer.blackbox``'s; the made subject is ``freesurfer-bbregister-probe/compare.py``'s.

    python -P validation/investigations/freesurfer-fslregister-probe/compare.py [--mni152reg] \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer fslregister' \\
        [--modes reproduce,fix] [--only <case,...>] [--random 40 --seed 1] [--no-big]

(``--mni152reg``, first: the other script, its candidate's last word ``mni152reg``.) Both sides start the FSL programs FreeSurfer
ships (``flirt.fsl`` and its like, in ``PATH``) and FreeSurfer's ``tkregister2_cmdl``: what is compared is the scripts and the
ported programs they run. Masked: the times, the machine, the process numbers in the names of temporary files. Run it boxed.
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
    "bbregister_probe", HERE.parent / "freesurfer-bbregister-probe" / "compare.py"
)
bbr = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(bbr)


def at(
    *words: str, mov: str = "func.mgz", s: str = "a", reg: str = "out.dat", own: bool = False
) -> list[str]:
    """A call; its temporary folder has a fixed name (``own``: the script's, with its process number): what a run that
    fails leaves there holds the folder's name, and the number's length would change the files'."""
    return ["--s", s, "--mov", mov, "--reg", reg, *(() if own else TMP), *words]


TMP = ("--tmp", "keep", "--cleanup")


#: One short run of FLIRT (the schedules of the full search take their time).
SHORT = ("--no-trans", "--maxangle", "0")
SMALL: list[tuple[str, list[str]]] = [
    ("plain", at(own=True)),
    ("bbregister", at("--niters", "1", "--maxangle", "90", "--tmp", "keep", "--dof", "9", "--fsvol", "brainmask.mgz", "--nobetmov")),
    ("bbregister-swap", at("--niters", "1", "--nobetmov", "--allow-swap", "--trans", "--nolog", mov="turned.nii.gz")),
    ("mni152reg", at("--dof", "12", "--tmp", "keep", "--cleanup", "--lta", "out.lta", mov="func.nii.gz")),
    # the first matrix
    ("noinitxfm", at("--noinitxfm", *SHORT, own=True)),
    ("initxfm", at("--noinitxfm", "--initxfm", *SHORT)),
    ("initfslmat", at("--initfslmat", "init.mat", *SHORT)),
    ("initfslmat-trans", at("--initfslmat", "init.mat")),
    ("initfslmat-missing", at("--initfslmat", "nosuch.mat")),
    ("initfslmat-and-initxfm", at("--initfslmat", "init.mat", "--initxfm")),
    # FLIRT's words
    ("dof", at("--dof", "7", *SHORT)),
    ("bins", at("--bins", "64", *SHORT)),
    ("cost", at("--cost", "mutualinfo", *SHORT)),
    ("cost-bad", at("--cost", "nosuch", *SHORT)),
    ("cost-bad-trans", at("--cost", "nosuch")),
    ("maxangle", at("--maxangle", "30", "--no-trans")),
    ("niters", at("--niters", "3", *SHORT)),
    ("niters-0", at("--niters", "0", *SHORT)),
    ("old-schedule", at("--no-new-schedule", *SHORT)),
    ("verbose", at("--verbose", "1", *SHORT)),
    # the volume's side
    ("swap", at(*SHORT, mov="turned.nii.gz")),
    ("swap-mgz", at(*SHORT, mov="turned.mgz")),
    ("no-swap", at("--no-allow-swap", *SHORT, mov="turned.nii.gz")),
    ("noallow-swap", at("--noallow-swap", *SHORT, mov="turned.nii.gz")),
    ("allow-swap", at("--no-allow-swap", "--allow-swap", *SHORT, mov="turned.nii.gz")),
    ("swap-out", at("--out", "moved.mgz", "--lta", "out.lta", *SHORT, mov="turned.nii.gz")),
    # the frame, the reference
    ("frame", at("--frame", "2", *SHORT, mov="three.mgz")),
    ("mid-frame", at("--mid-frame", *SHORT, mov="three.mgz")),
    ("frame-beyond", at("--frame", "9", *SHORT, mov="three.mgz")),
    ("fsvol", at("--fsvol", "orig", *SHORT)),
    ("fsvol-ext", at("--fsvol", "orig.mgz", *SHORT)),
    ("fsvol-two", at("--fsvol", "both", *SHORT)),
    ("fsvol-missing", at("--fsvol", "nosuch", *SHORT)),
    ("fsvol-rawavg", at("--fsvol", "rawavg.cor", *SHORT, s="r")),
    ("fsvol-rawavg-none", at("--fsvol", "rawavg.cor", *SHORT)),
    # the brains
    ("betmov", at("--betmov", *SHORT)),
    ("betmov-f", at("--betmov", "--betfvalue", "0.4", *SHORT)),
    ("nobetmov", at("--betmov", "--nobetmov", *SHORT)),
    ("betfunc", at("--betfunc", *SHORT)),
    ("betref", at("--betref", *SHORT)),
    # what is written
    ("fslmat", at("--fslmat", "my.mat", *SHORT)),
    ("out", at("--out", "moved.mgz", *SHORT)),
    ("out-nii", at("--out", "moved.nii.gz", *SHORT)),
    ("template-out", at("--template-out", "template.mgz", "--frame", "1", *SHORT, mov="three.mgz")),
    ("lta", at("--lta", "out.lta", *SHORT)),
    ("bbr", at("--bbr", "bbr.dat", *SHORT)),
    ("segreg-no-mask", at("--segreg", "bbr.dat", "--bbr-no-mask", *SHORT)),
    ("bbr-mask", at("--bbr", "bbr.dat", "--bbr-no-mask", "--bbr-mask", *SHORT)),
    ("bbr-no-surfaces", at("--bbr", "bbr.dat", *SHORT, s="r")),
    ("reg-again", at(*SHORT, reg="old.dat")),
    ("reg-nodir", at(*SHORT, reg="nodir/out.dat")),
    ("reg-folder", at(*SHORT, reg="sub.d/out.dat")),
    ("log-again", at(*SHORT, reg="logged.dat")),
    ("nolog", at("--nolog", *SHORT)),
    ("no-log", at("--no-log", *SHORT)),
    ("tmp", at("--tmp", "keep", *SHORT)),
    ("tmp-cleanup", at("--tmp", "keep", "--cleanup", *SHORT)),
    ("nocleanup", at("--nocleanup", *SHORT)),
    # the subject's name
    ("name-dash", at(*SHORT, s="sub-01")),
    ("name-capital", at(*SHORT, s="Bert")),
    # the command line
    ("noargs", []),
    ("help", ["--help"]),
    ("help-inside", ["--s", "a", "--mov", "x--help"]),
    ("version", ["--version"]),
    ("version-inside", ["--s", "x--version"]),
    ("one-dash-version", ["-version"]),
    ("unknown", ["--s", "a", "--zz", "x"]),
    ("no-subject", ["--mov", "func.mgz", "--reg", "out.dat"]),
    ("subject-missing", at(s="zz")),
    ("no-mov", ["--s", "a", "--reg", "out.dat"]),
    ("mov-missing", at(mov="nosuch.mgz")),
    ("mov-text", at(*SHORT, mov="reg.dat")),
    ("no-reg", ["--s", "a", "--mov", "func.mgz"]),
    *[(f"last-{o[2:]}", [o]) for o in ("--s", "--fsvol", "--mov", "--out", "--dof", "--bins", "--niters", "--cost", "--maxangle", "--betfvalue",
                                        "--initfslmat", "--fslmat", "--template-out", "--frame", "--reg", "--lta", "--bbr", "--segreg", "--tmp", "--verbose")],
]  # fmt: skip
BIG: list[tuple[str, list[str]]] = [
    ("plain", at("--lta", "out.lta", mov="bold.nii.gz", s="sub-01", own=True)),
]

WITH_FSL: list[tuple[str, list[str]]] = [
    (name, words)
    for name, words in SMALL
    if name.startswith(("swap", "allow-swap", "bbregister-swap", "bet", "nobetmov"))
]
BIG_TURNED: list[tuple[str, list[str]]] = [
    ("turned", at("--lta", "out.lta", mov="turned.nii.gz", s="sub-01")),
    ("betmov", at("--betmov", *SHORT, mov="bold.nii.gz", s="sub-01")),
]

MNI: list[tuple[str, list[str]]] = [
    ("plain", ["--s", "a"]),
    ("one", ["--s", "a", "--1"]),
    ("two", ["--s", "a", "--1", "--2"]),
    ("sym", ["--s", "a", "--sym", "--save-vol"]),
    ("o", ["--s", "a", "--o", "std.dat"]),
    ("save-vol", ["--s", "a", "--save-vol", "--o", "std.dat"]),
    ("feat", ["--s", "a", "--o", "sub.d/anat2std.register.dat"]),
    ("no-transforms", ["--s", "m"]),
    ("noargs", []),
    ("help", ["--help"]),
    ("one-dash-help", ["-help"]),
    ("help-inside", ["--s", "x-help"]),
    ("version", ["--version"]),
    ("version-inside", ["--s", "x-version"]),
    ("unknown", ["--zz"]),
    ("no-subject", ["--1"]),
    ("subject-missing", ["--s", "zz"]),
    ("last-s", ["--s"]),
    ("last-o", ["--s", "a", "--o"]),
]


def turned(src: Path, to: Path) -> None:
    """The same head with its first axis stored the other way round (a positive determinant)."""
    img = nb.load(src)
    flip = np.diag([-1.0, 1, 1, 1])
    flip[0, 3] = img.shape[0] - 1
    data = np.asanyarray(img.dataobj)[::-1]
    kind = nb.Nifti1Image if to.name.endswith((".nii", ".nii.gz")) else nb.MGHImage
    nb.save(kind(data.astype(np.float32), img.affine @ flip), to)


def make_small(ws: Path, d: Path) -> None:
    bbr.make_small(ws, d)
    turned(d / "func.nii.gz", d / "turned.nii.gz")
    turned(d / "func.nii.gz", d / "turned.mgz")
    for name in ("sub-01", "Bert", "r"):
        shutil.copytree(d / "a", d / name)
    shutil.rmtree(d / "r/surf")
    shutil.copyfile(d / "a/mri/orig.mgz", d / "r/mri/rawavg.mgz")
    shutil.copyfile(d / "a/mri/orig.mgz", d / "a/mri/both.mgz")
    nb.save(nb.load(d / "a/mri/orig.mgz"), d / "a/mri/both.nii")
    (d / "a/mri/transforms").mkdir(exist_ok=True)
    (d / "a/mri/transforms/keep.txt").write_text("a folder\n", encoding="utf-8")
    (d / "a/scripts").mkdir(exist_ok=True)
    (d / "a/scripts/mni152reg.log").write_text("the log before\n", encoding="utf-8")
    (d / "a/tmp").mkdir(exist_ok=True)
    (d / "a/tmp/keep.txt").write_text("a folder\n", encoding="utf-8")
    (d / "sub.d/keep.txt").write_text("a folder\n", encoding="utf-8")
    (d / "old.dat").write_text("the registration before\n", encoding="utf-8")
    (d / "logged.dat.fslregister.log").write_text("the log before\n", encoding="utf-8")
    m = np.eye(4)
    m[:3, 3] = (4.0, -3.0, 2.5)
    np.savetxt(d / "init.mat", m, fmt="%.8f")
    # what stands for FSL's MNI152 brains (the user's own FSL holds the real ones)
    std = d / "fsl/data/standard"
    std.mkdir(parents=True)
    func = nb.load(d / "a/mri/brainmask.mgz")
    data = np.asanyarray(func.dataobj)
    for res, name in ((1, ""), (2, ""), (1, "_symmetric"), (2, "_symmetric")):
        step = 1 if res == 1 else 2
        part = data[::step, ::step, ::step]
        if name:
            part = (part + part[::-1]) / 2
        affine = func.affine @ np.diag([step, step, step, 1.0])
        nb.save(
            nb.Nifti1Image(part.astype(np.float32), affine),
            std / f"MNI152_T1_{res}mm_brain{name}.nii.gz",
        )


def make_big(ws: Path, d: Path) -> None:
    bbr.make_big(ws, d)
    turned(d / "bold.nii.gz", d / "turned.nii.gz")


#: Times, dates, the machine, process numbers.
CLOCK = (
    *bbr.CLOCK,
    (r"(tmp\.fslregister|reg0|mni152reg)\.\d+", r"\1.PID"),
    (r"(?m)^(Started at|Ended at) .*$", r"\1 T"),
    (r"(?m)^Linux \S+ .*$", "SYSTEM"),
    (r"(\.dat)\.\d{10}\b", r"\1.DAY"),
    (r"(?m)^(SynthSeed) +-?\d+$", r"\1 S"),
)


def mask(text: str) -> str:
    import socket

    for a, b in CLOCK:
        text = re.sub(a, b, text)
    return re.sub(rf"(?m)^{re.escape(socket.gethostname())}$", "MACHINE", text)


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the volume, the first matrix, FLIRT's words, what is written."""
    chance = lambda p: rng.random() < p  # noqa: E731
    pick = lambda *x: x[rng.integers(len(x))]  # noqa: E731
    words = at(
        mov=pick("func.mgz", "func.nii.gz", "three.mgz", "turned.nii.gz", "turned.mgz"),
        s=pick("a", "a", "sub-01", "Bert"),
        reg=pick("out.dat", "old.dat", "sub.d/out.dat"),
    )
    for option, p, value in (
        ("--initfslmat", 0.2, lambda: ["init.mat"]), ("--dof", 0.4, lambda: [str(pick(3, 6, 7, 9, 12))]),
        ("--bins", 0.3, lambda: [str(pick(32, 100, 256))]), ("--niters", 0.2, lambda: [str(pick(1, 2))]),
        ("--cost", 0.4, lambda: [pick("mutualinfo", "corratio", "normcorr", "normmi", "leastsq")]),
        ("--maxangle", 0.8, lambda: [str(pick(0, 0, 20))]), ("--fsvol", 0.3, lambda: [pick("orig", "brainmask.mgz")]),
        ("--frame", 0.2, lambda: ["0"]), ("--out", 0.3, lambda: ["moved.mgz"]), ("--lta", 0.3, lambda: ["out.lta"]),
        ("--fslmat", 0.2, lambda: ["my.mat"]), ("--template-out", 0.2, lambda: ["template.nii.gz"]), ("--tmp", 0.2, lambda: ["keep"]),
        ("--bbr", 0.1, lambda: ["bbr.dat"]),
    ):  # fmt: skip
        words += [option, *value()] if chance(p) else []
    for option, p in (("--noinitxfm", 0.2), ("--no-trans", 0.7), ("--no-allow-swap", 0.3), ("--no-new-schedule", 0.2), ("--betmov", 0.2),
                      ("--nolog", 0.2), ("--nocleanup", 0.2), ("--mid-frame", 0.2)):  # fmt: skip
        words += [option] if chance(p) else []
    return words


def cases(n: int, seed: int) -> list[Case]:
    out = [Case(name, words) for name, words in SMALL]
    out += [Case(f"big-{name}", words, "big") for name, words in BIG]
    out += [blackbox.random_case(PROBE, k) for k in range(seed, seed + n)]
    # with the user's own FSL, whose programs FreeSurfer's bet.fsl and fslswapdim.fsl start
    fsl = {"FSLDIR": str(Path.home() / "fsl")}
    if Path(fsl["FSLDIR"], "bin/bet2").exists():
        out += [Case(f"fsl-{name}", words, env=fsl) for name, words in WITH_FSL]
        out += [Case(f"fsl-big-{name}", words, "big", env=fsl) for name, words in BIG_TURNED]
    out += [Case("no-home", at(*SHORT), env={"FREESURFER_HOME": None}, decided="FS-2023"),
            Case("no-subjects-dir", at(*SHORT), env={"SUBJECTS_DIR": None})]  # fmt: skip
    return out


def mni_cases(n: int, seed: int) -> list[Case]:
    del n, seed
    fsl = {"FSLDIR": "fsl"}
    out = [Case(name, words, env=fsl) for name, words in MNI]
    out += [Case("no-fsldir", ["--s", "a"]), Case("no-brain", ["--s", "a"], env={"FSLDIR": "."}),
            Case("no-home", ["--s", "a"], env=fsl | {"FREESURFER_HOME": None}, decided="FS-2023"),
            Case("no-subjects-dir", ["--s", "a"], env=fsl | {"SUBJECTS_DIR": None})]  # fmt: skip
    return out


PROBE = Probe(
    program="fslregister",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    volatile=tuple(a for a, _ in CLOCK),
    mask=mask,
    mask_files=mask,
    refused=("--debug",),
    drawn=drawn,
)
MNI_PROBE = Probe(
    program="mni152reg",
    cases=mni_cases,
    inputs={"small": make_small},
    volatile=tuple(a for a, _ in CLOCK),
    mask=mask,
    mask_files=mask,
    refused=("--debug",),
)

if __name__ == "__main__":
    probe = PROBE
    if "--mni152reg" in sys.argv:
        sys.argv.remove("--mni152reg")
        probe = MNI_PROBE
    sys.exit(blackbox.main(probe, __doc__))
