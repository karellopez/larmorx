# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_coreg`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_coreg.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes of one made-up head, registrations, points and a subject
(:mod:`~larmorx_validation.parity.freesurfer_lines`): chosen lines for every option, its values that are
no numbers and its failures, and seeded pairs of volumes with options drawn in twos and threes. FreeSurfer's
program is never started with ``--debug`` or ``--diag``, which can print the licence file: larmorx's answers to
them are written from the text and compared with nothing.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_calc import odd_values
from larmorx_validation.parity.freesurfer_convert import geometry, lta, turned
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import (
    TIMES,
    Lines,
    folder,
    ids,
    recon_all_log,
    undated,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-coreg"
PROGRAM = "mri_coreg"
#: The defects by which FreeSurfer answers from memory that is not the file's, or never ends.
MEMORY = ("FS-52", "FS-53", "FS-167", "FS-1313", "FS-1314", "FS-1316", "FS-1318", "FS-1319", "FS-1320", "FS-1321", "FS-1322", "FS-1323", "FS-1325", "FS-1326")  # fmt: skip
#: Those by which it crashes where larmorx ends with an error in both modes.
CRASHES = ("FS-309",)
#: Where the programs look for the package and the subjects.
HOME = "FREESURFER_HOME=home SUBJECTS_DIR=. OMP_NUM_THREADS=1 "


def mask(text: str) -> str:
    """The seconds hidden."""
    text = re.sub(r"(OptTimeSec|OptTimeMin|RunTimeSec) +[\d.]+", r"\1 *", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


#: The moving volume and the reference: their extent, voxels and centre.
FROM = ((20, 20, 14), (2.4, 2.4, 2.4), (1.0, -2.0, 1.5))
TO = ((32, 32, 32), (1.5, 1.5, 1.5), (0.0, 1.0, -1.0))
MOVED = np.array([[0.996, -0.05, 0.07, 1.5], [0.052, 0.998, -0.03, -1.0], [-0.068, 0.034, 0.997, 0.5], [0, 0, 0, 1]])  # fmt: skip


def head(at: np.ndarray, size: float = 1.0) -> np.ndarray:
    """The tissue of a made-up head at points in mm: 0 outside, 1 to 4 inside."""
    x, y, z = at[..., 0] / (17 * size), at[..., 1] / (21 * size), at[..., 2] / (16 * size)
    r = np.sqrt(x * x + y * y + z * z) + 0.06 * np.sin(5 * x + 3 * z) * np.cos(4 * y)
    hole = np.sqrt((3 * x - 0.4) ** 2 + (2.2 * y + 0.3) ** 2 + (3 * z - 0.2) ** 2) < 0.6
    return np.select([hole, r < 0.6, r < 0.8, r < 0.95], [4, 1, 2, 3], 0)


def points(shape: tuple[int, ...], voxel: tuple[float, ...], centre: tuple[float, ...], axes: tuple = mgh.CORONAL) -> np.ndarray:  # fmt: skip
    """The scanner's coordinates of every voxel."""
    grid = np.stack(np.meshgrid(*[np.arange(n) - n / 2 for n in shape], indexing="ij"), -1)
    return (grid * np.array(voxel)) @ np.array(axes) + np.array(centre)


def contrast(rng: np.random.Generator, tissue: np.ndarray, levels: tuple[float, ...], noise: float) -> np.ndarray:  # fmt: skip
    v = np.array(levels)[tissue] + rng.normal(size=tissue.shape) * noise
    return np.clip(np.round(v, 2), 0, None)


T1 = (2.0, 110.0, 75.0, 35.0, 25.0)
BOLD = (15.0, 420.0, 560.0, 700.0, 900.0)


def fill(where: Path) -> None:
    import nibabel as nib

    rng = np.random.default_rng(41)
    for d in ("home", "sub/mri", "bare/mri", "dir"):
        (where / d).mkdir(parents=True)
    (where / "home" / "FreeSurferColorLUT.txt").write_text(
        "0 Unknown 0 0 0 0\n2 WM 245 245 245 0\n"
    )
    (shape, voxel, centre), (size, small, middle) = FROM, TO
    here, like = {"voxel": voxel, "centre": centre}, {"voxel": small, "centre": middle}
    there = points(shape, voxel, centre)
    moved = there @ MOVED[:3, :3].T + MOVED[:3, 3]
    tissue, inside = head(moved), head(points(size, small, middle))
    bold, t1 = contrast(rng, tissue, BOLD, 12), contrast(rng, inside, T1, 2)
    labels = np.select([inside == 1, inside == 2, inside == 4], [2, 3, 4], 0)
    four = np.stack([bold, bold * 0.9, bold + 30], -1)
    oblique = turned(0.8, 0.96, 0.6)
    tilted = contrast(rng, head(points(size, small, middle, oblique)), T1, 2)
    files = {
        "m.mgz": mgh.mgh(bold, **here), "ms.mgz": mgh.mgh(np.round(bold), kind=mgh.SHORT, **here), "mu.mgz": mgh.mgh(np.clip(np.round(bold / 4), 0, 255), kind=mgh.UCHAR, **here), "mi.mgz": mgh.mgh(np.round(bold) * 1000, kind=mgh.INT, **here),
        "m4.mgz": mgh.mgh(four, **here), "mneg.mgz": mgh.mgh(bold - 300, **here), "mone.mgz": mgh.mgh(np.full(shape, 7.0), **here), "mzero.mgz": mgh.mgh(np.zeros(shape), **here), "mplane.mgz": mgh.mgh(bold[:, :, 6:7], **here),
        "modd.mgz": mgh.mgh(np.where(rng.random(shape) < 0.01, odd_values(rng, 5600).view(np.float32).reshape(shape), bold), **here), "mfar.mgz": mgh.mgh(bold, voxel=voxel, centre=(500, 0, 0)), "mthick.mgz": mgh.mgh(bold[:, :, ::3], voxel=(2.4, 2.4, 7.2), centre=centre),
        "mdither.mgz": mgh.mgh(np.round(rng.random(shape), 3), **here), "mmask.mgz": mgh.mgh(tissue > 0, kind=mgh.UCHAR, **here), "mmaskf.mgz": mgh.mgh((tissue > 0) * 0.7 + (tissue == 1) * 0.7, **here), "mnogood.mgz": mgh.mgh(bold, good=0),
        "r.mgz": mgh.mgh(np.clip(np.round(t1), 0, 255), kind=mgh.UCHAR, **like), "rf.mgz": mgh.mgh(t1, **like), "rs.mgz": mgh.mgh(np.round(t1 * 10), kind=mgh.SHORT, **like), "rob.mgz": mgh.mgh(tilted, voxel=small, centre=middle, axes=oblique),
        "rmask.mgz": mgh.mgh(inside > 0, kind=mgh.UCHAR, **like), "rmaskf.mgz": mgh.mgh(np.round(rng.normal(size=size) + (inside > 0), 2), **like), "rsmall.mgz": mgh.mgh(inside[:9, :9, :9] > 0, kind=mgh.UCHAR, **like), "rnogood.mgz": mgh.mgh(t1, good=0), "rzero.mgz": mgh.mgh(np.zeros(size), **like),
        "sub/mri/brainmask.mgz": mgh.mgh(np.where(inside == 3, 0, np.clip(np.round(t1), 0, 255)), kind=mgh.UCHAR, **like), "sub/mri/aparc+aseg.mgz": mgh.mgh(labels, kind=mgh.INT, **like), "sub/mri/other.mgz": mgh.mgh(t1, **like), "bare/mri/brainmask.mgz": mgh.mgh(t1, **like),
        "text.mgz": b"hello\n", "cut.mgh": mgh.mgh(bold)[:500],
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    affine = np.array([[-2.4, 0, 0, 24], [0, 0, 2.4, -20], [0, -2.4, 0, 22], [0, 0, 0, 1.0]])
    nib.Nifti1Image(np.round(bold).astype(np.int16), affine).to_filename(where / "m.nii.gz")
    good, to, none = geometry(*FROM), geometry(*TO), geometry(*FROM, valid=0)
    turn = np.array([[0.9, 0.1, 0, 0.5], [-0.1, 0.9, 0, 1], [0, 0, 1, -0.5], [0, 0, 0, 1]])
    singular = MOVED.copy()
    singular[2] = 0
    flat = geometry(FROM[0], (2.4, 2.4, 2.4), (1, 2, 3), axes=((0, 1, 0), (0, -1, 0), (0, 0, 1)))
    # (three axes of their own, none of them nearest to left and right)
    no_left = geometry(
        FROM[0], (2.4, 2.4, 2.4), (1, 2, 3), axes=((0, 1, 0), (0, 0, 1), (0.48, 0.6, 0.64))
    )
    texts = {
        "t.lta": lta(MOVED, 1, good, to), "v.lta": lta(MOVED, 0, good, to), "turn.lta": lta(turn, 1, good, to), "sing.lta": lta(singular, 1, good, to), "none.lta": lta(MOVED, 1, none, to), "bad.lta": "hello\n", "noleft.lta": lta(MOVED, 1, no_left, to), "flat.lta": lta(MOVED, 1, flat, to),
        "named.lta": lta(MOVED, 1, good, to) + "subject someone\nfscale 0.15\n",
        "r.dat": "sub\n2.4\n2.4\n0.15\n" + "\n".join(" ".join(f"{v:.6f}" for v in r) for r in MOVED) + "\nround\n",
    }  # fmt: skip
    rows = rng.uniform(-15, 15, (6, 3)).round(2)
    after = (rows @ MOVED[:3, :3].T + MOVED[:3, 3] + rng.normal(size=(6, 3)) * 0.2).round(3)
    pair = [f"{k} {' '.join(map(str, a))} {k} {' '.join(map(str, b))}" for k, (a, b) in enumerate(zip(rows, after, strict=True))]  # fmt: skip
    texts |= {
        "p.txt": "\n".join(pair) + "\n", "p3.txt": "\n".join(pair[:3]) + "\n", "p2.txt": "\n".join(pair[:2]) + "\n", "pgap.txt": "\n".join([*pair[:4], "", *pair[4:]]) + "\n", "pshort.txt": "\n".join([*pair[:4], "5 1 2", *pair[4:]]) + "\n", "pbad.txt": "1 2 x\n" + "\n".join(pair) + "\n", "pempty.txt": "",
        **{f"{n}.json": points_text(v) for n, v in (("a", rows), ("b", after), ("few", after[:4]))},
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)


def points_text(rows: np.ndarray) -> str:
    """A set of points as FreeSurfer's viewer saves it."""
    of = [{"coordinates": dict(zip("xyz", map(float, r), strict=True)), "legacy_stat": 1} for r in rows]  # fmt: skip
    return json.dumps({"data_type": "fs_pointset", "points": of, "vox2ras": "scanner_ras"}, indent=1)  # fmt: skip


BASE = "--mov m.mgz --ref r.mgz --reg o.lta"
#: Enough for a look at an option: one coarse separation, a short search.
SHORT = f"{BASE} --sep 4 --ftol 0.001 --linmintol 0.1 --nitersmax 1"
QUICK = f"{SHORT} --bf-nsamp 3"
#: The options with their count of values.
VALUES = {"--mov": 1, "--ref": 1, "--targ": 1, "--reg": 1, "--lta": 1, "--regdat": 1, "--s": 1, "--sd": 1, "-SDIR": 1, "--ref-mask": 1, "--mov-mask": 1, "--dof": 1, "--sep": 1, "--ftol": 1, "--linmintol": 1, "--nitersmax": 1, "--bf-lim": 1, "--bf-nsamp": 1, "--sat": 1, "--seed": 1, "--mov-idither": 1, "--ref-fwhm": 1, "--trans": 3, "--rot": 3, "--scale": 3, "--shear": 3, "--init-reg": 1, "--init-reg-save": 1, "--init-reg-save-only": 1, "--params": 1, "--final-cost": 1, "--log-cost": 1, "--init-cost-only": 1, "--movout": 1, "--threads": 1, "--nthreads": 1, "--rusage": 1, "--diag": 1, "--mat2par": 1, "--mat2par-vox": 1, "--mat2rot": 2, "--par2mat": 15, "--lrrev": 2, "--rms": 2, "--landmarks": 6, "--landmarks-2d": 6}  # fmt: skip
NUMBERS = ("0", "-1", "x", "''", "nan", "2x", "1e1", "1.7")
MOVING = ("m.mgz", "ms.mgz", "mu.mgz", "mi.mgz", "m4.mgz", "mneg.mgz", "mthick.mgz", "m.nii.gz")
P2M = "1 2 3 4 5 6 1.1 0.9 1 0.1 -0.05 0.02"


def lines(*groups: object) -> list[str]:
    """Every line with the variables before it."""
    out: list[str] = []
    for g in groups:
        out += [g] if isinstance(g, str) else list(g)  # type: ignore[call-overload]
    return [line if line.startswith("RAW ") else HOME + line for line in dict.fromkeys(out)]


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, options short of their values, checks", lines(
        "", "--help", "--HELP", "--dof 9 --nitersmax 11 --ftol 0.0123 --linmintol 1e-9 --sat 88.5 --bf-lim 7.25 --help", "--version", "-version", "--version --version", "--version2", f"--version {QUICK}", f"{QUICK} --version", f"--mov m.mgz --version {QUICK}", "--foo", "-mov m.mgz", "-", "x", "''", "--no-Dither", "--NO-SMOOTH --No-BF", "--SD x", "--sdir x", "-sdir x",
        (f"{BASE} --checkopts {o}" for o in VALUES), (f"{o} {'1 ' * (n - 1)}" for o, n in VALUES.items() if n > 1), f"--debug {BASE} --checkopts", f"{BASE} --Debug --CHECKOPTS --nocheckopts --checkopts", f"{BASE} --usage",
        "--ref r.mgz --reg o.lta", "--mov m.mgz --reg o.lta", "--mov m.mgz --ref r.mgz", "--mov m.mgz --s sub", "--mov m.mgz --s sub --reg o.lta --checkopts", "--mov m.mgz --s missing --reg o.lta", "--s sub", "--mov m.mgz --s bare --reg o.lta --checkopts",
        "FREESURFER_HOME= --mov m.mgz --ref r.mgz --reg o.lta --checkopts", "FREESURFER_HOME=no --mov m.mgz --ref r.mgz --reg o.lta --checkopts", "FREESURFER_HOME=no --mov m.mgz --s sub --reg o.lta --checkopts", "SUBJECTS_DIR=no --mov m.mgz --s sub --reg o.lta",
        (f"--mov {m} --ref {r} --reg o.lta --init-cost-only c.txt" for m, r in (("missing.mgz", "r.mgz"), ("m.mgz", "missing.mgz"), ("text.mgz", "r.mgz"), ("m.mgz", "text.mgz"), ("dir", "r.mgz"), ("cut.mgh", "r.mgz"), ("m.mgz", "cut.mgh"), ("mnogood.mgz", "r.mgz"), ("m.mgz", "rnogood.mgz"), ("mfar.mgz", "r.mgz"), ("mzero.mgz", "r.mgz"), ("mone.mgz", "r.mgz"), ("m.mgz", "rzero.mgz"), ("modd.mgz", "r.mgz"), ("mplane.mgz", "r.mgz"), ("r.mgz", "m.mgz"), ("r.mgz", "r.mgz"))),
        )),
    "cost": ("the cost before a search", lines(
        (f"{BASE} --init-cost-only c.txt {o}".strip() for o in ("", "--no-dither", "--no-coord-dither", "--no-intensity-dither", "--no-smooth", "--no-smooth --no-dither", "--sep 2", "--sep 1", "--sep 1 --no-smooth", "--sep 3 --sep 5", "--sat 95", "--sat 50 --no-dither", "--seed 7", "--mov-oob", "--mov-oob --no-mov-oob", "--no-cras0", "--regheader", "--cras0 --regheader --cras0", "--centroid", "--centroid --no-cras0", "--no-cras0 --centroid", "--centroid --cras0", "--centroid --trans 1 2 3")),
        (f"--mov {m} --ref {r} --reg o.lta --init-cost-only c.txt" for m in MOVING for r in ("r.mgz", "rf.mgz", "rs.mgz", "rob.mgz")),
        (f"{BASE} --init-cost-only c.txt --sat {n}" for n in (*NUMBERS, "100", "99.999", "120", "1e9", "-5")), (f"{BASE} --init-cost-only c.txt --seed {n}" for n in ("1", "-1", "x", "2147483563", "-2147483563", "2147483647", "9999999999", "1.7", "''")),
        (f"{BASE} --init-cost-only c.txt --sep {n}" for n in ("8", "9", "31", "100", "200", "2x")), (f"{BASE} --init-cost-only {c}" for c in ("no/c.txt", "dir")), f"{BASE} --init-cost-only c.txt --log-cost l.txt --movout v.mgz", f"{BASE} --init-cost-only c.txt --log-cost no/l.txt", f"{BASE} --init-cost-only c.txt --movout no/v.mgz",
        (f"{BASE} --init-cost-only c.txt --mov-idither {v} {o}".strip() for v in ("mdither.mgz", "missing.mgz", "r.mgz") for o in ("", "--no-intensity-dither")), (f"{BASE} --init-cost-only c.txt --ref-fwhm {n}" for n in ("3", "0", "-2", "x", "1.5 --no-smooth", "3 --ref-fwhm x")),
        )),
    "masks": ("the masks and the subject", lines(
        (f"{BASE} --init-cost-only c.txt --ref-mask {m}" for m in ("rmask.mgz", "rmaskf.mgz", "rsmall.mgz", "rzero.mgz", "missing.mgz", "r.mgz")), (f"{BASE} --init-cost-only c.txt --movout v.mgz --mov-mask {m}" for m in ("mmask.mgz", "mmaskf.mgz", "mzero.mgz", "missing.mgz", "m4.mgz")),
        "--mov m4.mgz --ref r.mgz --reg o.lta --init-cost-only c.txt --movout v.mgz --mov-mask mmask.mgz", (f"--mov {v} --ref r.mgz --reg o.lta --init-cost-only c.txt --movout v.nii.gz --mov-mask mmask.mgz" for v in MOVING), f"{BASE} --ref-mask rmask.mgz --no-ref-mask --init-cost-only c.txt",
        (f"--mov m.mgz --s sub --reg o.lta --init-cost-only c.txt {o}".strip() for o in ("", "--no-ref-mask", "--ref other.mgz", "--ref r.mgz", "--ref-mask rmask.mgz", "--ref-mask other.mgz", "--sd .", "--sd dir", "-SDIR sub")), "--mov m.mgz --no-ref-mask --s sub --reg o.lta --init-cost-only c.txt", "--mov m.mgz --s bare --reg o.lta --init-cost-only c.txt", "--mov m.mgz --s bare --no-ref-mask --reg o.lta --init-cost-only c.txt",
        "--sd dir --mov m.mgz --s sub --reg o.lta", f"--mov m.mgz --s sub --reg o.lta {QUICK.split('--reg o.lta')[1]}", "--mov m.mgz --s sub --reg o.lta --regdat o.dat --no-bf --sep 4 --nitersmax 1",
        )),
    "start": ("the first registration", lines(
        (f"{BASE} --init-cost-only c.txt {o}" for o in ("--trans 1 2 3", "--trans 1 x 3", "--rot 5 -4 3", "--rot 0 0 200", "--scale 1.1 0.9 1.05", "--scale 1 0 1", "--shear 0.1 0.05 -0.02", "--rot 5 -4 3 --trans 1 2 3 --cras0", "--rot nan 0 0", "--trans 1e30 0 0", "--rot 90 0 0 --scale 0.5 0.5 0.5 --shear 0.3 0 0")),
        (f"{BASE} --init-cost-only c.txt --init-reg {r}" for r in ("t.lta", "v.lta", "turn.lta", "sing.lta", "none.lta", "bad.lta", "missing.lta", "r.dat", "identity.nofile")), f"{BASE} --init-cost-only c.txt --init-reg t.lta --cras0", f"{BASE} --init-cost-only c.txt --init-reg t.lta --trans 1 2 3",
        (f"{BASE} {k} {f}" for k in ("--init-reg-save", "--init-reg-save-only") for f in ("i.lta --init-cost-only c.txt", "i.dat --init-cost-only c.txt", "i.xfm --init-cost-only c.txt", "no/i.lta --init-cost-only c.txt")), f"{BASE} --init-reg-save-only i.lta --s sub", f"{BASE} --init-reg-save-only i.lta --rot 5 5 5 --scale 0 1 1", f"{BASE} --init-reg-save-only i.lta --init-reg-save j.lta --init-cost-only c.txt",
        )),
    "search": ("whole registrations", lines(BASE, QUICK, SHORT, f"{BASE} --sep 4", f"{BASE} --sep 2 --no-bf", f"{BASE} --params p.txt --final-cost c.txt --log-cost l.txt --regdat o.dat", "--mov ms.mgz --ref rf.mgz --reg o.lta --dof 12 --sep 4", "--mov m.mgz --ref rob.mgz --reg o.lta --dof 9 --sep 4 --ras2ras --regdat o.dat", f"{BASE} --sep 5 --sep 3",
        (f"{QUICK} {o}" for o in ("--dof 3", "--dof 7", "--dof 9", "--dof 12", "--dof 1", "--dof 0", "--dof -2", "--dof -99", "--dof x", "--9", "--12", "--6", "--zscale", "--2dz", "--xztrans+yrot", "--xytrans+zrot", "--xytrans+zrot+xyscale+xyshear", "--2dz --12", "--zscale --dof 6", "--zscale --9", "--mov-oob", "--no-bf --bf", "--no-dither --no-smooth", "--debug", "--conf-ref", "--ras2ras", "--threads 3", "--threads 0", "--threads x", "--nthreads -2", "--nthreads 4", "--rusage u.txt", "--diag 0", "--diag -1", "--diag x")),
        "--mov mplane.mgz --ref r.mgz --reg o.lta --sep 4 --nitersmax 1 --2dz", "--mov mplane.mgz --ref r.mgz --reg o.lta --sep 4 --nitersmax 1 --xytrans+zrot --bf-lim 5",
        )),
    "powell": ("the search's settings", lines(
        (f"{SHORT} --bf-lim {n}" for n in ("10", "x", "0.5", "-3")), (f"{SHORT} --bf-nsamp {n}" for n in ("5", "x", "1", "0", "2.9")), (f"{SHORT} --bf-lim {a} --bf-nsamp {b}" for a, b in (("7.3", "4"), ("90", "6"), ("0", "0"))), (f"{QUICK} --nitersmax {n}" for n in ("0", "-1", "2", "x", "3")), (f"{QUICK} --ftol {n}" for n in ("0", "1", "x", "-1", "0.1")), (f"{QUICK} --linmintol {n}" for n in ("1", "x", "1e-6", "10")),
        )),
    "outputs": ("the files written and those that cannot be", lines(
        (f"--mov m.mgz --ref r.mgz --sep 4 --no-bf --nitersmax 1 --linmintol 1 {o}" for o in ("--lta o.lta", "--reg o.dat", "--reg o.xfm", "--reg o.fslmat", "--reg o", "--reg no/o.lta", "--reg dir", "--reg o.lta --regdat p.lta", "--reg o.lta --regdat p.dat --s sub --ref r.mgz", "--reg o.lta --regdat no/p.dat", "--reg o.lta --params no/p.txt", "--reg o.lta --final-cost no/p.txt", "--reg o.lta --params dir", "--reg o.lta --params p.txt --s sub --ref r.mgz --no-ref-mask", "--reg o.lta --log-cost l.txt", "--reg o.lta --conf-ref --params p.txt")),
        f"--mov m.mgz --ref r.mgz --sep 4 --no-bf --nitersmax 1 --linmintol 1 --reg o.lta --s {'n' * 1100} --no-ref-mask",
        )),
    "limits": ("what FreeSurfer has no room for, or never ends", lines(
        f"{BASE} {'--sep 4 ' * 10}--no-bf --nitersmax 0", f"{BASE} {'--sep 4 ' * 11}", f"{BASE} --sep 0", f"{BASE} --sep x", f"{QUICK} --dof 13", f"{QUICK} --dof 99 --2dz", f"--mov m.mgz --reg o.lta --s {'n' * 3000}",
        )),
    "alone": ("the options that are programs of their own", lines(
        (f"{k} {r}" for k in ("--mat2par", "--mat2par-vox") for r in ("t.lta", "v.lta", "turn.lta", "sing.lta", "none.lta", "bad.lta", "missing.lta", "r.dat", "identity.nofile")), (f"--mat2rot {r} o.lta" for r in ("t.lta", "v.lta", "turn.lta", "none.lta", "bad.lta", "missing.lta", "r.dat")), "--mat2rot t.lta no/o.lta", "--mat2rot t.lta o.dat",
        (f"--par2mat {P2M} {a} {b} {c}" for a, b, c in (("m.mgz", "r.mgz", "o.lta"), ("m.mgz", "rob.mgz", "o.dat"), ("missing.mgz", "r.mgz", "o.lta"), ("m.mgz", "missing.mgz", "o.lta"), ("m.mgz", "r.mgz", "no/o.lta"))), f"--s someone --par2mat {P2M} m.mgz r.mgz o.lta", "--par2mat 0 0 0 0 0 0 0 1 1 0 0 0 m.mgz r.mgz o.lta", "--par2mat x 0 0 0 0 0 1 1 1 0 0 0 m.mgz r.mgz o.lta",
        (f"--lrrev {r} o.lta" for r in ("t.lta", "v.lta", "turn.lta", "none.lta", "bad.lta", "missing.lta", "noleft.lta", "flat.lta", "named.lta")), "--lrrev t.lta no/o.lta",
        (f"--rms {o}" for o in ("50 f.txt t.lta turn.lta", "50 nofile t.lta turn.lta", "50 f.txt t.lta v.lta", "50 f.txt r.dat t.lta", "x f.txt t.lta v.lta", "0 f.txt t.lta v.lta", "-3 f.txt t.lta v.lta", ".x f.txt t.lta v.lta", "50 f.txt", "50 f.txt t.lta", "50 no/f.txt t.lta turn.lta", "50 f.txt missing.lta t.lta", "50 f.txt t.lta missing.lta", "50 f.txt t.lta t.lta", "50 f.txt t.lta turn.lta more words", "1e1 f.txt t.lta turn.lta")),
        (f"--landmarks{d} {p} stvp {k} m.mgz r.mgz o.lta" for d in ("", "-2d") for p in ("p.txt", "p3.txt", "p2.txt", "pgap.txt", "pshort.txt", "pbad.txt", "pempty.txt", "missing.txt") for k in ("RAS", "VOX", "TKR")), (f"--landmarks{d} a.json b.json {k} m.mgz r.mgz o.lta q.json" for d in ("", "-2d") for k in ("RAS", "VOX", "TKR")),
        "--landmarks a.json few.json RAS m.mgz r.mgz o.lta", "--landmarks a.json b.json ras m.mgz r.mgz o.lta", "--landmarks p.txt stvp RAS missing.mgz r.mgz o.lta", "--landmarks p.txt stvp RAS m.mgz missing.mgz o.lta", "--landmarks p.txt stvp RAS m.mgz r.mgz no/o.lta", "--landmarks p.txt stvp RAS m.mgz r.mgz o.lta q.json", "--landmarks p.txt stvp VOX m.mgz r.mgz o.dat q.json", "--landmarks json.a b.json RAS m.mgz r.mgz o.lta", "--landmarks missing.json b.json RAS m.mgz r.mgz o.lta", "--s someone --landmarks p.txt stvp RAS m.mgz r.mgz o.lta", "--landmarks p.txt stvp RAS m.mgz r.mgz o.lta q.json more",
        )),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A pair of volumes of the head in any type and position, and options for them."""
    axes = [mgh.CORONAL, ((-1, 0, 0), (0, 1, 0), (0, 0, 1)), ((0, 1, 0), (0, 0, -1), (1, 0, 0)), turned(0.96, 0.8, 1), turned(0.8, 0.96, 0.6)]  # fmt: skip
    kinds = [mgh.UCHAR, mgh.SHORT, mgh.FLOAT, mgh.INT]
    size = float(rng.uniform(0.8, 1.15))
    for name, levels, count, span in (("rm", BOLD, (12, 26), (2.0, 4.0)), ("rr", T1, (20, 38), (1.0, 2.2))):  # fmt: skip
        shape = tuple(int(n) for n in rng.integers(*count, 3))
        voxel = tuple(float(v) for v in np.round(rng.uniform(*span, 3), 2)) if rng.random() < 0.5 else (float(np.round(rng.uniform(*span), 1)),) * 3  # fmt: skip
        centre = tuple(float(v) for v in np.round(rng.normal(size=3) * 4, 2))
        at = axes[int(rng.integers(len(axes)))]
        turn = np.linalg.qr(np.eye(3) + rng.normal(size=(3, 3)) * 0.05)[0]
        turn = turn @ np.diag(np.sign(np.diag(turn)))
        v = contrast(rng, head(points(shape, voxel, centre, at) @ turn, size), levels, float(rng.uniform(0, 15)))  # fmt: skip
        kind = int(rng.choice(kinds))
        v = v if kind == mgh.FLOAT else np.round(v / (4 if kind == mgh.UCHAR and name == "rm" else 1)).clip(0, 255 if kind == mgh.UCHAR else 30000)  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(v, kind=kind, voxel=voxel, centre=centre, axes=at))
    mask = "--ref-mask rr.mgz"
    options = {
        f"--dof {rng.choice([3, 6, 7, 9, 12])}": 0.4, "--zscale": 0.05, "--2dz": 0.05, "--xytrans+zrot": 0.05, f"--seed {rng.integers(-99, 99999)}": 0.3, "--no-dither": 0.1, "--no-coord-dither": 0.1, "--no-intensity-dither": 0.1, "--no-smooth": 0.15, "--mov-oob": 0.15, f"--sat {rng.uniform(80, 99.9):.2f}": 0.2, mask: 0.2,
        "--no-cras0": 0.1, "--centroid": 0.15, f"--rot {rng.normal() * 5:.2f} {rng.normal() * 5:.2f} {rng.normal() * 5:.2f}": 0.2, f"--ref-fwhm {rng.uniform(0.5, 6):.1f}": 0.1, "--ras2ras": 0.1, "--regdat o.dat": 0.3, "--params p.txt": 0.2, "--log-cost l.txt": 0.2, "--no-bf": 0.2, "--conf-ref": 0.02,
    }  # fmt: skip
    chosen = [o for o, q in options.items() if rng.random() < q]
    seps = " ".join(f"--sep {n}" for n in rng.choice([2, 3, 4, 5, 6, 8], int(rng.integers(1, 3))))
    how = f"--nitersmax {rng.integers(1, 5)} --ftol {rng.choice([1e-7, 1e-4, 1e-2])} --linmintol {rng.choice([1e-3, 1e-2, 0.1])} --bf-nsamp {rng.integers(2, 12)}"  # fmt: skip
    return HOME + " ".join(["--mov rm.mgz --ref rr.mgz --reg o.lta", seps, how, *chosen])


RANDOM = {"smoke": (12, 1), "standard": (250, 2)}
LINES_OF = Lines(
    PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY, "crashes": CRASHES}
)
#: The recorded heads whose functional run fMRIPrep processed: the recording and fMRIPrep's run.
HEADS = {
    "ds000005-sub-01-classic": "ds000005-sub-01-noreconall",
    "ds005003-sub-RS001-classic": "ds005003-sub-RS001-noreconall",
    "ds002422-sub-02-classic": "ds002422-sub-02-noreconall",
}
#: The head with a T2-weighted image, which recon-all registered by `bbregister --init-coreg`.
WITH_T2 = "ds000256-sub-CTS203-classic-t2pial"
#: What the calls write.
OUTPUTS = ("o.lta", "o.dat", "p.txt", "c.txt")


def subject_of(recording: str) -> Path | None:
    """The recorded head's folder."""
    where = workspace()
    runs = (
        where / "oracles" / "freesurfer-8.2.0" / "runs" / recording / "subjects" if where else None
    )
    found = sorted(runs.glob("sub-*")) if runs and runs.is_dir() else []
    return found[0] if found else None


def functional(run: str) -> Path | None:
    """The functional reference that fMRIPrep registered."""
    where = workspace()
    out = where / "oracles" / "fmriprep-25.2.6" / run / "out" if where else None
    found = sorted(out.rglob("*desc-coreg_boldref.nii.gz")) if out and out.is_dir() else []
    return found[0] if found else None


def hidden(text: str) -> str:
    """The seconds, the folder and the count of threads hidden."""
    return re.sub(r"(?m)^(cwd|nthreads|cmdline) .*$", r"\1 *", mask(text))


def run_fmriprep(recording: str, checks: CheckList) -> None:
    """fMRIPrep's call (nipype's `MRICoreg`, the start of its boundary-based registration) of a functional
    reference to a recorded head, FreeSurfer's program beside: every line and every file, with `reproduce`
    on one thread and by default on four."""
    head, moving = subject_of(recording), functional(HEADS[recording])
    if head is None or moving is None:
        raise Outcome(SKIPPED, "the recorded head or fMRIPrep's run was not found")
    line = f"--dof 6 --ftol 1.000000e-04 --linmintol 1.000000e-02 --lta o.lta --regdat o.dat --params p.txt --final-cost c.txt --mov {moving} --s {head.name} --sep 4"  # fmt: skip
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", "OMP_NUM_THREADS": "1", "SUBJECTS_DIR": str(head.parent), **home}  # fmt: skip
    policy = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", volatile=(r"(OptTimeSec|OptTimeMin|RunTimeSec) +[\d.]+", r"(?m)^cwd .*$"))  # fmt: skip
    inputs = [head / "mri" / name for name in ("brainmask.mgz", "aparc+aseg.mgz")]
    with folder(lambda where: None) as at:
        done = oracle_cache.run([PROGRAM, *line.split()], env=env, cwd=at.where, outputs=list(OUTPUTS), policy=policy, timeout=1800, runner=SUITE, inputs=inputs)  # fmt: skip
        theirs = hidden(done.stdout_bytes.decode("utf-8", "replace"))
        files = at.written()
        checks("FreeSurfer's exit status", done.returncode == 0, value=done.returncode)
        for mode, threads in (("reproduce", 1), ("fix", 4)):
            mine = {"OMP_NUM_THREADS": str(threads), "SUBJECTS_DIR": str(head.parent)}
            mine["FREESURFER_HOME"] = home["FREESURFER_HOME"]
            (code, out, _), named = larmorx(PROGRAM, line.split(), at.where, mine, mode)
            ours = at.written()
            named_ids = ", ".join(sorted(set(ids(named))))
            pairs = zip(hidden(out).splitlines(), theirs.splitlines(), strict=False)
            part = next((f"{a!r} / {b!r}" for a, b in pairs if a != b), "")
            same = code == 0 and hidden(out) == theirs
            checks(f"{mode}, {threads} threads: every line", same, detail=part or named_ids)
            for name in OUTPUTS:
                # (the file's own name stands in an .lta)
                a, b = (undated(v.get(name, b"")) for v in (ours, files))
                checks(f"{mode}, {threads} threads: {name}, every byte", bool(b) and a == b)


def run_recorded(checks: CheckList) -> None:
    """`bbregister --init-coreg`'s call on the head with a T2-weighted image against the log that recon-all
    kept of it: every line, the matrices and the cost of every step of the search among them."""
    head = subject_of(WITH_T2)
    if head is None:
        raise Outcome(SKIPPED, "the recorded head was not found")
    log = recon_all_log(head)
    call = re.search(rf"(?m)^cmdline {PROGRAM} (.*)$", log)
    if call is None:
        raise Outcome(SKIPPED, "the log holds no call")
    theirs = log[log.rindex("\n$Id: mri_coreg.c", 0, call.start()) : log.index("mri_coreg done", call.end())]  # fmt: skip
    words = call[1].split()
    first, output = words[words.index("--mov") + 1], words[words.index("--reg") + 1]
    env = {"SUBJECTS_DIR": str(head.parent), "FREESURFER_HOME": freesurfer_env()["FREESURFER_HOME"]}
    with folder(lambda where: None) as at:
        # (the moving volume is the image as `mri_convert` writes it)
        larmorx("mri_convert", [str(head / "mri" / "orig" / "T2raw.mgz"), "moving.mgh"], at.where, env, "fix")  # fmt: skip
        words[words.index("--mov") + 1] = "moving.mgh"
        words[words.index("--reg") + 1] = "o.lta"
        words[words.index("--regdat") + 1] = "o.dat"
        for mode, threads in (("reproduce", 1), ("fix", 4)):
            (code, out, _), _ = larmorx(PROGRAM, words, at.where, env | {"OMP_NUM_THREADS": str(threads)}, mode)  # fmt: skip
            out = hidden(out.replace("moving.mgh", first).replace("o.lta", output))
            a, b = out.split("mri_coreg done")[0].splitlines(), hidden(theirs).splitlines()
            b = [line for line in b if not line.startswith(("sysname", "hostname", "machine", "user"))]  # fmt: skip
            a = [line for line in a if not line.startswith(("sysname", "hostname", "machine", "user"))]  # fmt: skip
            part = next((f"{x!r} / {y!r}" for x, y in zip(a, b, strict=False) if x != y), "")
            checks(f"{mode}: the recorded log's {len(b)} lines", code == 0 and a == b, metric="lines", value=len(b), threshold="all", detail=part)  # fmt: skip


def times() -> list[str]:
    """The lines of the record on the time of the calls (``coreg_time.py``'s results)."""
    path = TIMES.with_name("coreg-time.json")
    if not path.exists():
        return []
    found = json.loads(path.read_text(encoding="utf-8"))
    out = ["", "**Time** in seconds on recorded heads, the program's start, reading and writing included, each program on the same count of threads "
           f"(a first estimate: the machine's load was {found['load']:.0f}):", "", "| Call | Threads | FreeSurfer | larmorx | |", "|---|---|---|---|---|"]  # fmt: skip
    for what, row in found["calls"].items():
        for threads, t in row["threads"].items():
            a, b = (t[who][0] / 1000 for who in ("freesurfer", "larmorx"))
            out.append(f"| {what} | {threads} | {a:.1f} | {b:.2f} | {a / b:.0f} times faster |")
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "fmriprep":
        run_fmriprep(case.payload[1], checks)
    elif case.payload[0] == "recorded":
        run_recorded(checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = list(HEADS)[:1] if tier == "smoke" else list(HEADS)
    out = [Case(f"fmriprep-{h}", "recorded", "fMRIPrep's call on a recorded head", ("fmriprep", h)) for h in heads]  # fmt: skip
    if tier != "smoke":
        out.append(Case(f"bbregister-{WITH_T2}", "recorded", "bbregister's call on a recorded head", ("recorded", "")))  # fmt: skip
    return LINES_OF.cases(tier) + out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_coreg: the clean room",
        tool="larmorx freesurfer mri_coreg (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_coreg, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_coreg.md` and runs of FreeSurfer's program. FreeSurfer's program "
        "is never started with `--debug` or `--diag`, which can print its licence file: these are compared with nothing.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, schema of parameters, mask, dither, separation and output, with values that are no numbers, missing ones and names of nothing), "
            "seeded pairs of volumes of a made-up head with options drawn in twos and threes, fMRIPrep's call on three recorded heads with their functional runs, and recon-all's on a head with a T2-weighted image: exit status, "
            "both streams (every step of the search with its cost) and every file written.",
            *times(),
        ],
    )
