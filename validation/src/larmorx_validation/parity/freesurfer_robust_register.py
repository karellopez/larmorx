# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_robust_register`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_robust_register.md`` and ``specs/freesurfer-robust.md``) with FreeSurfer 8.2.0's program, which is
run, never opened.

Each line runs in a folder of small images of one made-up head (:mod:`~larmorx_validation.parity.freesurfer_lines`):
chosen lines for every option, measure, type, orientation and failure, and seeded pairs of images with options
drawn in twos and threes. FreeSurfer's program is never started with ``--debug`` or ``--verbose``: larmorx's answers to
them are written from the text; what ``--verbose 2`` prints is compared all the same, as the test mode (``--test``)
prints it by itself.

FreeSurfer's program runs with the C library's functions of a complex number as the project has decided them
(``validation/investigations/freesurfer-cleanroom-volumes/decided-libm``) where that library has been built: without
it a few lines in a hundred differ in their last digits.
"""

from __future__ import annotations

import re
from pathlib import Path

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_convert import geometry, lta, turned
from larmorx_validation.parity.freesurfer_coreg import T1, contrast, head, points, subject_of
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder, ids, undated
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-robust-register"
PROGRAM = "mri_robust_register"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = ("FS-1063", "FS-1067", "FS-1069", "FS-1075", "FS-1847")
#: Those by which it crashes where larmorx ends with an error in both modes.
CRASHES = ("FS-309", "FS-1068", "FS-1072", "FS-1077")


def decided() -> str:
    """The library of the decided functions, where it has been built."""
    where = workspace()
    path = where / "oracles" / "larmorx-decided-libm" / "libdecided.so" if where else None
    return str(path) if path and path.is_file() else ""


def start() -> str:
    """The variables of every line."""
    preload = f"LD_PRELOAD={decided()} " if decided() else ""
    return f"{preload}FREESURFER_HOME=home SUBJECTS_DIR=. OMP_NUM_THREADS=1 "


def mask(text: str) -> str:
    """The seconds hidden."""
    text = re.sub(r"(took) \d+ (minutes and) \d+ (seconds)", r"\1 * \2 * \3", text)
    return re.sub(r"(Entropy computation took) \d+", r"\1 *", text)


SHAPE, VOXEL, CENTRE = (24, 26, 22), (2.0, 2.0, 2.0), (1.0, -2.0, 1.5)
MOVED = np.array([[0.996, -0.05, 0.07, 1.5], [0.052, 0.998, -0.03, -1.0], [-0.068, 0.034, 0.997, 0.5], [0, 0, 0, 1]])  # fmt: skip
STILL = np.eye(4)


def scan(rng: np.random.Generator, shape=SHAPE, voxel=VOXEL, centre=CENTRE, axes=mgh.CORONAL, move=STILL, noise=2.0, ratio=1.0) -> np.ndarray:  # fmt: skip
    """The made-up head on a grid, moved, with noise."""
    at = points(shape, voxel, centre, axes) @ move[:3, :3].T + move[:3, 3]
    v = contrast(rng, head(at), T1, noise)
    return np.round(np.where(v < 6, 0, v) * ratio, 2)


def fill(where: Path) -> None:
    rng = np.random.default_rng(15)
    for d in ("home", "dir"):
        (where / d).mkdir()
    a, b = scan(rng), scan(rng, move=MOVED, ratio=1.1)
    here = {"voxel": VOXEL, "centre": CENTRE}
    kinds = {"u": mgh.UCHAR, "s": mgh.SHORT, "i": mgh.INT}
    files = {"a.mgz": mgh.mgh(a, **here), "b.mgz": mgh.mgh(b, **here)}
    for letter, kind in kinds.items():
        by = 1 if kind == mgh.UCHAR else 20
        files |= {f"{n}{letter}.mgz": mgh.mgh(np.round(v * by), kind=kind, **here) for n, v in (("a", a), ("b", b))}  # fmt: skip
    long, thick = (30, 22, 24), (24, 26, 18)
    flipped, side, oblique = ((-1, 0, 0), (0, 1, 0), (0, 0, 1)), ((0, 1, 0), (0, 0, -1), (1, 0, 0)), turned(0.8, 0.96, 0.6)  # fmt: skip
    mirrored = ((1, 0, 0), (0, 0, -1), (0, 1, 0))
    halfway = ((0.7071, 0.7071, 0), (-0.7071, 0.7071, 0), (0, 0, 1))
    others = {
        "blong.mgz": (long, VOXEL, CENTRE, mgh.CORONAL), "bthick.mgz": (thick, (2.0, 2.0, 3.0), CENTRE, mgh.CORONAL), "bfine.mgz": ((34, 34, 30), (1.5, 1.5, 1.5), CENTRE, mgh.CORONAL), "bflip.mgz": (SHAPE, VOXEL, CENTRE, flipped), "bside.mgz": (SHAPE, VOXEL, CENTRE, side),
        "bob.mgz": (SHAPE, VOXEL, CENTRE, oblique), "bmirror.mgz": (SHAPE, VOXEL, CENTRE, mirrored), "bhalf.mgz": (SHAPE, VOXEL, CENTRE, halfway), "bfar.mgz": (SHAPE, VOXEL, (60.0, 0.0, 0.0), mgh.CORONAL),
    }  # fmt: skip
    for name, (shape, voxel, centre, axes) in others.items():
        v = scan(rng, shape, voxel, centre, axes, MOVED)
        files[name] = mgh.mgh(v, voxel=voxel, centre=centre, axes=axes)
        files[name.replace(".", "s.")] = mgh.mgh(np.round(v * 20), kind=mgh.SHORT, voxel=voxel, centre=centre, axes=axes)  # fmt: skip
    plane = {"voxel": (2.0, 2.0, 2.0), "centre": CENTRE}
    big = scan(rng, (40, 40, 1)), scan(rng, (40, 40, 1), move=MOVED)
    turn = np.eye(4)
    turn[:2, :2], turn[:2, 3] = [[0.998, -0.06], [0.06, 0.998]], [1.1, -0.7]
    files |= {
        "p.mgz": mgh.mgh(big[0], **plane), "q.mgz": mgh.mgh(scan(rng, (40, 40, 1), move=turn), **plane), "pu.mgz": mgh.mgh(np.round(big[0]), kind=mgh.UCHAR, **plane), "qu.mgz": mgh.mgh(np.round(big[1]), kind=mgh.UCHAR, **plane),
        "tiny.mgz": mgh.mgh(a[:14, :14, :14], **here), "four.mgz": mgh.mgh(np.stack([a, b], -1), **here), "zero.mgz": mgh.mgh(np.zeros(SHAPE), **here), "seven.mgz": mgh.mgh(np.full(SHAPE, 7.0), **here), "white.mgz": mgh.mgh(np.where(b == 0, 250, b), **here), "awhite.mgz": mgh.mgh(np.where(a == 0, 250, a), **here),
        "neg.mgz": mgh.mgh(b - 60, **here), "mask.mgz": mgh.mgh(a > 60, kind=mgh.UCHAR, **here), "maskb.mgz": mgh.mgh((b > 60) * 0.4, **here), "masksmall.mgz": mgh.mgh(a[:20, :20, :20] > 0, kind=mgh.UCHAR, **here), "nogood.mgz": mgh.mgh(b, good=0), "cut.mgh": mgh.mgh(a)[:500], "text.mgz": b"hello\n",
        "large.mgz": mgh.mgh(scan(rng, (40, 38, 36), (1.4, 1.4, 1.4)), voxel=(1.4, 1.4, 1.4), centre=CENTRE), "larger.mgz": mgh.mgh(scan(rng, (40, 38, 36), (1.4, 1.4, 1.4), move=MOVED), voxel=(1.4, 1.4, 1.4), centre=CENTRE),
    }  # fmt: skip
    for name, content in files.items():
        mgh.write(where / name, content)
    good, none = geometry(SHAPE, VOXEL, CENTRE), geometry(SHAPE, VOXEL, CENTRE, valid=0)
    other = geometry((30, 30, 30), (1.0, 1.5, 2.0), (0, 1, 2))
    back = np.linalg.inv(MOVED)
    singular = np.diag([1.0, 1, 0, 1])
    # (from b to a: b shows the head at MOVED of its own places)
    texts = {
        "t.lta": lta(MOVED, 1, good, good), "v.lta": lta(MOVED, 0, good, good), "back.lta": lta(back, 1, good, good), "none.lta": lta(MOVED, 1, none, none), "other.lta": lta(MOVED, 1, other, other), "sing.lta": lta(singular, 1, good, good), "bad.lta": "hello\n",
        "is.txt": "1.05", "isword.txt": "word", "isempty.txt": "", "isblank.txt": " \n ", "istwo.txt": "0.9 7", "ishuge.txt": "1e999",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)


PAIR = "--mov b.mgz --dst a.mgz --lta o.lta"
BASE = f"{PAIR} --sat 6"
#: Two iterations are enough for a look at an option.
QUICK = f"{BASE} --maxit 2"
#: The options that take a value.
VALUES = ("--mov", "-m", "--dst", "-D", "--lta", "--ixform", "--transform", "--cost", "--entradius", "--radius", "--entdst", "--entmov", "--maxit", "--highit", "--epsit", "--maxsize", "--minsize", "--sat", "--wlimit", "--subsample", "--powelltol", "--weights", "--warp", "--mapmov", "--mapmovhdr", "--halfmov", "--halfdst", "--halfweights", "--halfmovlta", "--halfdstlta", "--maskmov", "--maskdst", "--test", "--iscaleout", "--iscalein")  # fmt: skip
#: Every option that takes none, but those that show the program at work.
PLAIN = "--vox2vox --affine -a --isoscale --initscaling --iscale -i --iscaleonly --transonly --initorient --noinit --leastsquares --entball --entcorrection --sobel --nomulti --satit --satest --doubleprec --conform --floattype --oneminusw --nosym --whitebgmov --whitebgdst --uchar"  # fmt: skip
OUTPUTS = "--weights w.mgz --mapmov m.mgz --mapmovhdr h.mgz --halfmov hm.mgz --halfdst hd.mgz --halfweights hw.mgz --halfmovlta hm.lta --halfdstlta hd.lta"
POWELL = ("LS", "NCC", "TB", "LNCC", "SAD", "MI", "NMI", "ECC", "SCR", "SB")


def lines(*groups: object) -> list[str]:
    """Every line with the variables before it."""
    out: list[str] = []
    for g in groups:
        out += [g] if isinstance(g, str) else list(g)  # type: ignore[call-overload]
    return [start() + line for line in dict.fromkeys(out)]


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, options short of their values, checks", lines(
        "", "--help", "-h", "--version", "--version2", f"--version {QUICK}", "--foo", "-Foo", "---foo", "--foo-bar x", "-", "x", "''", f"{PLAIN}", f"{PLAIN.upper()}", VALUES, (f"{o} x" for o in VALUES if o != "--test"), (f"{o} 3.7" for o in VALUES if o not in ("--cost", "--test")), (f"--cost {c}" for c in ("ls", "RoB", "robent", "x", "''")),
        "--mov a.mgz", "--dst a.mgz", "--mov b.mgz --dst a.mgz", "--mov b.mgz --dst a.mgz --sat 5", PAIR, f"{PAIR} --sat 0", f"{PAIR} --sat -1", f"{PAIR} --sat x", f"{QUICK} --mapmov w.mgz --weights w.mgz", f"{BASE} --maxit 0", f"{BASE} --maxit -3", f"{BASE} --maxit x", f"{QUICK} x --iscale", f"x {QUICK}",
        (f"--mov {m} --dst {d} --lta o.lta --sat 6" for m, d in (("missing.mgz", "a.mgz"), ("b.mgz", "missing.mgz"), ("four.mgz", "a.mgz"), ("b.mgz", "four.mgz"), ("text.mgz", "a.mgz"), ("cut.mgh", "a.mgz"), ("dir", "a.mgz"))),
        )),
    "robust": ("the robust registration and its settings", lines(
        BASE, f"{BASE} --iscale", f"{PAIR} --satit", f"{PAIR} --satit --iscale", f"{PAIR} --leastsquares", f"{PAIR} --leastsquares --iscale", (f"{PAIR} --sat {n} --iscale" for n in ("1", "2.5", "4.685", "30", "1e9", "0.01", "nan")), (f"{BASE} --{m} {i}".strip() for m in ("affine", "transonly", "isoscale", "iscaleonly") for i in ("", "--iscale")), f"{QUICK} --affine --transonly", f"{QUICK} --transonly --isoscale", f"{QUICK} --affine --isoscale", f"{QUICK} --iscaleonly --affine",
        (f"{BASE} --maxit {n}" for n in (1, 3, 9)), (f"{QUICK} --highit {n}" for n in (0, 1, 3, -4)), (f"{BASE} --epsit {n}" for n in ("0", "1", "0.5", "1e-5", "x", "-1")), f"{BASE} --nomulti", f"{BASE} --nomulti --iscale --maxit 7", f"{PAIR} --satit --nomulti", f"{QUICK} --nosym", f"{BASE} --nosym --iscale", f"{QUICK} --noinit", f"{QUICK} --noinit --nosym --affine", (f"{QUICK} --initorient {o}".strip() for o in ("", "--nosym", "--iscale")), f"{QUICK} --initscaling", f"{QUICK} --initscaling --nosym", f"{QUICK} --initscaling --nosym --initorient",
        (f"{PAIR} --satit --wlimit {n}" for n in ("0.05", "0.3", "0.9", "0", "-1", "x")), (f"{QUICK} --subsample {n}" for n in ("10", "20", "0", "-1", "-7", "200", "x")), f"{BASE} --subsample 15 --iscale", f"{BASE} --subsample 15 --affine", f"{BASE} --subsample 12 --transonly --nosym", f"{PAIR} --satit --subsample 10",
        f"{QUICK} --doubleprec", f"{BASE} --doubleprec --affine", f"{BASE} --doubleprec --transonly", f"{PAIR} --satit --doubleprec", f"{QUICK} --floattype", f"{QUICK} --satest --conform",
        )),
    "levels": ("the levels of the pyramids", lines(
        (f"--mov larger.mgz --dst large.mgz --lta o.lta --sat 6 --maxit 2 {o}".strip() for o in ("", "--maxsize 40", "--maxsize 41", "--maxsize 30", "--maxsize 20", "--maxsize 5", "--maxsize 0", "--minsize 18", "--minsize 19", "--minsize 36", "--minsize 37", "--minsize 5", "--minsize 17 --maxsize 30", "--highit 0", "--maxsize 30 --highit 0", "--maxsize 30 --nomulti", "--minsize 30 --highit 0")), "--mov larger.mgz --dst large.mgz --lta o.lta --satit --iscale", "--mov larger.mgz --dst large.mgz --lta o.lta --satit --maxsize 30",
        "--mov b.mgz --dst large.mgz --lta o.lta --sat 6 --maxit 2", "--mov tiny.mgz --dst a.mgz --lta o.lta --sat 6", "--mov b.mgz --dst tiny.mgz --lta o.lta --sat 6", "--mov tiny.mgz --dst tiny.mgz --lta o.lta --sat 6 --nomulti",
        )),
    "images": ("types, orientations, extents and planes", lines(
        (f"--mov b{k}.mgz --dst a{d}.mgz --lta o.lta --sat 6 --maxit 2 {o}".strip() for k, d in (("u", "u"), ("s", "s"), ("i", "i"), ("u", ""), ("s", "u"), ("", "i")) for o in ("", "--iscale", "--floattype --mapmov m.mgz")), (f"--mov b{k}.mgz --dst a{k}.mgz --lta o.lta --sat 6 --maxit 2 --uchar {o}".strip() for k in ("", "u", "s") for o in ("", "--iscale --mapmov m.mgz")), f"--mov bs.mgz --dst as.mgz --lta o.lta --satit --iscale {OUTPUTS}", f"--mov bu.mgz --dst au.mgz --lta o.lta --satit --iscale {OUTPUTS}",
        (f"--mov {m} --dst a.mgz --lta o.lta --sat 6 --maxit 2 {o}".strip() for m in ("blong.mgz", "bthick.mgz", "bfine.mgz", "bflip.mgz", "bside.mgz", "bob.mgz", "bmirror.mgz", "bhalf.mgz", "bfar.mgz", "bthicks.mgz", "bsides.mgz", "neg.mgz", "nogood.mgz", "white.mgz", "seven.mgz") for o in ("", "--iscale --vox2vox", "--nosym", f"--iscale {OUTPUTS}")), (f"--mov b.mgz --dst {d} --lta o.lta --sat 6 --maxit 2 --mapmov m.mgz" for d in ("blong.mgz", "bthick.mgz", "bside.mgz", "bob.mgz", "awhite.mgz")),
        "--mov zero.mgz --dst a.mgz --lta o.lta --sat 6", "--mov b.mgz --dst zero.mgz --lta o.lta --sat 6", "--mov zero.mgz --dst a.mgz --lta o.lta --sat 6 --noinit", "--mov a.mgz --dst a.mgz --lta o.lta --sat 6", "--mov a.mgz --dst a.mgz --lta o.lta --satit --iscale", "--mov white.mgz --dst awhite.mgz --lta o.lta --sat 6 --whitebgmov --whitebgdst --maxit 2 --mapmov m.mgz", f"{QUICK} --whitebgmov",
        (f"--mov q.mgz --dst p.mgz --lta o.lta --sat 6 --maxit 2 {o}".strip() for o in ("", "--iscale", "--affine", "--transonly", "--isoscale", "--isoscale --iscale", "--nosym", "--initorient", "--initscaling --nosym", "--subsample 20", f"--iscale {OUTPUTS}", "--iscaleonly", "--floattype")), "--mov qu.mgz --dst pu.mgz --lta o.lta --satit --iscale", "--mov q.mgz --dst p.mgz --lta o.lta --satit", "--mov q.mgz --dst a.mgz --lta o.lta --sat 6", "--mov a.mgz --dst p.mgz --lta o.lta --sat 6",
        )),
    "start": ("transforms and intensities that are known, masks", lines(
        (f"{QUICK} --ixform {t} {o}".strip() for t in ("t.lta", "v.lta", "back.lta", "none.lta", "other.lta", "sing.lta", "bad.lta", "missing.lta", "identity.nofile") for o in ("", "--iscale --nosym")), f"{PAIR} --satit --iscale --ixform t.lta", f"{BASE} --nomulti --ixform t.lta", "--mov bside.mgz --dst a.mgz --lta o.lta --sat 6 --maxit 2 --ixform t.lta", "--mov bthick.mgz --dst a.mgz --lta o.lta --sat 6 --maxit 2 --ixform t.lta --affine",
        (f"{QUICK} --iscale --iscalein {f}" for f in ("is.txt", "isword.txt", "isempty.txt", "isblank.txt", "istwo.txt", "ishuge.txt", "missing.txt", "dir")), f"{QUICK} --iscalein is.txt", f"{PAIR} --satit --iscale --iscalein is.txt", f"{QUICK} --iscaleonly --iscalein is.txt",
        (f"{QUICK} --maskmov {m}" for m in ("maskb.mgz", "mask.mgz", "masksmall.mgz", "missing.mgz", "zero.mgz")), (f"{QUICK} --maskdst {m} --mapmov m.mgz" for m in ("mask.mgz", "missing.mgz")), f"{PAIR} --satit --maskmov maskb.mgz --maskdst mask.mgz", (f"{QUICK} --sobel {o}".strip() for o in ("", "--maskmov maskb.mgz --maskdst mask.mgz", "--iscale --mapmov m.mgz")),
        )),
    "outputs": ("the files written and those that cannot be", lines(
        f"{BASE} {OUTPUTS}", f"{BASE} --iscale {OUTPUTS} --iscaleout is.out", f"{BASE} {OUTPUTS} --oneminusw --vox2vox", f"{BASE} {OUTPUTS} --nosym", f"{BASE} {OUTPUTS} --affine --iscale", f"{BASE} {OUTPUTS} --iscaleonly", f"{BASE} {OUTPUTS} --subsample 15", f"{BASE} {OUTPUTS} --doubleprec", f"{BASE} {OUTPUTS} --leastsquares", f"{PAIR} --satit {OUTPUTS} --highit 0",
        (f"{QUICK} {o}" for o in ("--weights w.mgz", "--weights w.mgz --mapmovhdr h.mgz", "--halfmov hm.mgz", "--halfweights hw.mgz", "--halfdstlta hd.lta", "--mapmovhdr h.nii.gz", "--mapmov m.nii", "--weights no/w.mgz", "--mapmov no/m.mgz", "--mapmovhdr no/h.mgz", "--halfmovlta no/h.lta", "--halfmov no/h.mgz", "--iscaleout is.out", "--iscaleout no/is.out", "--iscaleout is.out --iscaleonly")),
        (f"--mov b.mgz --dst a.mgz --sat 6 --maxit 1 --lta {o}" for o in ("o.xfm", "o.dat", "o.fslmat", "o", "no/o.lta", "dir", "o.b.lta", ".lta")), "--mov b.mgz --dst a.mgz --sat 6 --iscaleonly --maxit 2", "--mov b.mgz --dst a.mgz --sat 6 --iscaleonly --maxit 2 --iscaleout is.out --mapmov m.mgz", f"--mov b.mgz --dst a.mgz --sat 6 --maxit 1 --lta {'n' * 1024}", f"--mov b.mgz --dst a.mgz --sat 6 --maxit 1 --lta {'n' * 200}/{'n' * 200}",
        )),
    "entropy": ("the entropy images", lines(
        (f"{QUICK} --cost ROBENT --entmov em.mgz --entdst ed.mgz {o}".strip() for o in ("--entradius 2", "--radius 1", "--entradius 0", "--entradius 9", "--entradius 12", "--entradius 2 --entball", "--entradius 1 --entcorrection", "--entradius 0 --entcorrection", "--entradius -1", "--entradius 646", "--entradius 2 --iscale --mapmov m.mgz --weights w.mgz", "--entradius 2 --maskmov maskb.mgz --maskdst mask.mgz", "--entradius 2 --sobel", "--entradius 2 --satit", "--entradius 2 --affine --iscale")), f"{QUICK} --cost ROBENT", f"{QUICK} --cost ROBENT --entradius 2 --entcorrection",
        (f"--mov q.mgz --dst p.mgz --lta o.lta --sat 6 --maxit 2 --cost ROBENT --entmov em.mgz {o}" for o in ("--entradius 2", "--entradius 2 --entball", "--entradius 1 --entcorrection", "--entradius -1", "--entradius -2")), "--mov bu.mgz --dst as.mgz --lta o.lta --sat 6 --maxit 2 --cost ROBENT --entradius 2 --entmov em.mgz",
        )),
    "powell": ("the measures that Powell's method minimizes", lines(
        (f"{PAIR} --cost {c}" for c in POWELL), (f"{PAIR} --cost {c} --transonly --iscale" for c in ("LS", "NMI", "SAD")), (f"{PAIR} --cost {c} --transonly" for c in POWELL), (f"{PAIR} --cost NMI {o}" for o in ("--nosym", "--iscale", "--nomulti", "--affine --powelltol 0.01", "--isoscale --powelltol 0.01", "--iscaleonly --powelltol 0.1", "--subsample 15", "--powelltol 0.1", "--powelltol x", "--satit", "--ixform t.lta", "--nomulti --ixform t.lta", "--noinit", "--highit 0", f"{OUTPUTS}", f"{OUTPUTS} --nosym", "--sat 3 --leastsquares")),
        (f"--mov b{k}.mgz --dst a{k}.mgz --lta o.lta --cost MI --powelltol 0.01" for k in ("u", "s", "i")), (f"--mov q.mgz --dst p.mgz --lta o.lta --cost {c} {o}".strip() for c in ("NMI", "LS", "NCC", "SB") for o in ("", "--isoscale", "--affine --powelltol 0.01")), "--mov bthick.mgz --dst a.mgz --lta o.lta --cost NMI --powelltol 0.01", "--mov bside.mgz --dst a.mgz --lta o.lta --cost SB", "--mov blong.mgz --dst a.mgz --lta o.lta --cost SB --nosym", "--mov seven.mgz --dst a.mgz --lta o.lta --cost NMI", "--mov bfar.mgz --dst a.mgz --lta o.lta --cost MI --noinit",
        )),
    "test": ("the test mode, whose registration tells all it does", lines(
        (f"--test {n} {i}" for n in (0, 1, 2, 3, 4, 5, 6, 7, 9, 30, 8, -1, "x") for i in ("large.mgz", "au.mgz")), (f"--test {n} {i}" for n in (1, 5) for i in ("as.mgz", "tiny.mgz", "p.mgz", "missing.mgz", "a.mgz")), "--iscale --test 0 large.mgz --foo", "--test 3 a.mgz",
        )),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """Two images of the head in any type and position, and options for them."""
    axes = [mgh.CORONAL, mgh.CORONAL, ((-1, 0, 0), (0, 1, 0), (0, 0, 1)), ((0, 1, 0), (0, 0, -1), (1, 0, 0)), turned(0.96, 0.8, 1), turned(0.8, 0.96, 0.6)]  # fmt: skip
    first = axes[int(rng.integers(len(axes)))]
    side = float(np.round(rng.uniform(1.4, 2.4), 1))
    flat = rng.random() < 0.1
    kinds = [mgh.UCHAR, mgh.SHORT, mgh.FLOAT, mgh.FLOAT, mgh.INT]
    kind = int(rng.choice(kinds))
    for name in ("rb", "ra"):
        shape = tuple(int(n) for n in rng.integers(18, 40, 3))
        shape = (*(max(n, 24) for n in shape[:2]), 1) if flat else shape
        voxel = (side,) * 3 if rng.random() < 0.7 else tuple(float(v) for v in np.round(rng.uniform(1.3, 2.6, 3), 2))  # fmt: skip
        centre = tuple(float(v) for v in np.round(rng.normal(size=3) * (0 if flat else 3), 2))
        at = first if rng.random() < 0.7 else axes[int(rng.integers(len(axes)))]
        turn = np.linalg.qr(np.eye(3) + rng.normal(size=(3, 3)) * 0.04)[0]
        move = np.eye(4)
        if not flat:
            move[:3, :3], move[:3, 3] = turn @ np.diag(np.sign(np.diag(turn))), rng.normal(size=3)
        v = scan(rng, shape, voxel, centre, at, move, float(rng.uniform(0, 8)), float(rng.uniform(0.8, 1.2)))  # fmt: skip
        own = kind if rng.random() < 0.8 else int(rng.choice(kinds))
        v = v if own == mgh.FLOAT else np.round(v if own == mgh.UCHAR else v * 15).clip(0, 255 if own == mgh.UCHAR else 30000)  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(v, kind=own, voxel=voxel, centre=centre, axes=at))
    options = {
        "--iscale": 0.5, "--affine": 0.15, "--transonly": 0.1, "--iscaleonly": 0.03, "--nosym": 0.15, "--nomulti": 0.1, "--noinit": 0.1, "--initorient": 0.1, f"--subsample {rng.integers(8, 30)}": 0.15, "--floattype": 0.1, "--uchar": 0.05, "--sobel": 0.05, f"--highit {rng.integers(0, 3)}": 0.05, f"--maxsize {rng.integers(16, 40)}": 0.05,
        "--mapmov m.mgz": 0.3, "--weights w.mgz": 0.3, OUTPUTS.split("--weights w.mgz ")[1].replace("--mapmov m.mgz ", ""): 0.15, "--iscaleout is.out": 0.1, "--vox2vox": 0.1, "--ixform t.lta": 0.05,
    }  # fmt: skip
    chosen = [o for o, q in options.items() if rng.random() < q]
    how = "--satit" if rng.random() < 0.3 else f"--sat {rng.uniform(2, 15):.2f}"
    if rng.random() < 0.2:
        chosen = [o for o in chosen if o in ("--nosym", "--affine", "--nomulti", "--mapmov m.mgz", "--noinit")]  # fmt: skip
        how = f"--cost {rng.choice(POWELL)} --powelltol {rng.choice([1e-3, 1e-2, 0.1])}"
    return start() + " ".join(["--mov rb.mgz --dst ra.mgz --lta o.lta", how, f"--maxit {rng.integers(1, 5)}", *chosen])  # fmt: skip


RANDOM = {"smoke": (8, 1), "standard": (150, 2)}
#: Kept by default, and named.
KEPT = ("FS-1062",)
LINES_OF = Lines(
    PROGRAM,
    fill,
    LINES,
    RANDOM,
    draw,
    {"mask": mask, "memory": MEMORY, "crashes": CRASHES, "kept": KEPT},
)
#: The recorded heads: each one's T1 as recon-all made it onto its scan, as fMRIPrep registers them.
HEADS = ("ds000005-sub-01-classic", "ds004173-sub-603309-classic", "ds005003-sub-RS001-classic", "ds000228-sub-pixar008-classic", "ds002422-sub-02-classic", "ds005454-sub-16-classic")  # fmt: skip


def call(program: str, line: str, inputs: list[Path], outputs: list[str], suite: str, checks: CheckList, seconds: int = 3600) -> None:  # fmt: skip
    """A call on whole heads by FreeSurfer's program (its answer kept in the oracle-output cache) and by larmorx in
    both modes, on one thread and on four: every line and every file."""
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", "OMP_NUM_THREADS": "1", "SUBJECTS_DIR": ".", **home}  # fmt: skip
    if decided():
        env["LD_PRELOAD"] = decided()
    volatile = (r"(took) \d+ (minutes and) \d+ (seconds)",)
    policy = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", volatile=volatile)  # fmt: skip
    with folder(lambda where: None) as at:
        done = oracle_cache.run([program, *line.split()], env=env, cwd=at.where, outputs=outputs, policy=policy, timeout=seconds, runner=suite, inputs=inputs)  # fmt: skip
        theirs = [mask(b.decode("utf-8", "replace")) for b in (done.stdout_bytes, done.stderr_bytes)]  # fmt: skip
        files = at.written()
        checks("FreeSurfer's exit status", done.returncode == 0, value=done.returncode)
        for mode, threads in (("reproduce", 1), ("fix", 4)):
            mine = {"OMP_NUM_THREADS": str(threads), "SUBJECTS_DIR": ".", "FREESURFER_HOME": home["FREESURFER_HOME"]}  # fmt: skip
            (code, out, err), named = larmorx(program, line.split(), at.where, mine, mode)
            ours = at.written()
            said = ", ".join(sorted(set(ids(named))))
            pairs = zip(mask(out).splitlines(), theirs[0].splitlines(), strict=False)
            part = next((f"{a!r} / {b!r}" for a, b in pairs if a != b), "")
            same = code == 0 and mask(out) == theirs[0] and err == theirs[1]
            checks(f"{mode}, {threads} threads: every line", same, detail=part or said)
            for name in outputs:
                a, b = (undated(v.get(name, b"")) for v in (ours, files))
                checks(f"{mode}, {threads} threads: {name}, every byte", bool(b) and a == b)


def run_head(recording: str, checks: CheckList) -> None:
    """fMRIPrep's call: the head's `T1.mgz` onto its scan."""
    head = subject_of(recording)
    if head is None:
        raise Outcome(SKIPPED, "the recorded head was not found")
    moving, target = head / "mri" / "T1.mgz", head / "mri" / "rawavg.mgz"
    line = f"--satit --iscale --mov {moving} --dst {target} --lta o.lta"
    call(PROGRAM, line, [moving, target], ["o.lta"], SUITE, checks)


def times(results: str) -> list[str]:
    """The lines of a record on the time of the calls (``robust_time.py``'s results)."""
    import json

    from larmorx_validation.parity.freesurfer_lines import TIMES

    path = TIMES.with_name(results)
    if not path.exists():
        return []
    found = json.loads(path.read_text(encoding="utf-8"))
    out = ["", "**Time** in seconds, the program's start, reading and writing included, each program on the same count of threads "
           f"(a first estimate: the machine's load was {found['load']:.0f}):", "", "| Call | Threads | FreeSurfer | larmorx | |", "|---|---|---|---|---|"]  # fmt: skip
    for what, row in found["calls"].items():
        for threads, t in row["threads"].items():
            a, b = (t[who][0] / 1000 for who in ("freesurfer", "larmorx"))
            out.append(f"| {what} | {threads} | {a:.1f} | {b:.1f} | {a / b:.1f} times faster |")
    return out


#: What the suites of the two programs ask.
THRESHOLDS = [
    (
        "exit status, standard output, standard error, the files written",
        "identical with `reproduce`",
    ),
    (
        "the default",
        "identical but for FS-01's byte 0, or the spec's answer with the defect named",
    ),
]


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "head":
        run_head(case.payload[1], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = HEADS[:1] if tier == "smoke" else HEADS
    return LINES_OF.cases(tier) + [Case(f"head-{h}", "recorded", "fMRIPrep's call on a recorded head", ("head", h)) for h in heads]  # fmt: skip


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_robust_register: the clean room",
        tool="larmorx freesurfer mri_robust_register (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_robust_register, run beside larmorx in a folder made for the case",
        thresholds=THRESHOLDS,
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_robust_register.md`, `specs/freesurfer-robust.md` and runs of FreeSurfer's program, which is never "
        "started with `--debug` or `--verbose`: what they print is written from the text (`--verbose 2`'s lines are those of `--test`, which is compared). "
        "FreeSurfer's program takes `cabs`, `csqrt`, `clog` and `acos` as the project has decided them (correctly rounded, `validation/investigations/freesurfer-cleanroom-volumes/decided-libm`).",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, model, measure, type, orientation, plane, level of the pyramids, known transform, mask and output, with values that are no numbers and names of nothing), "
            "seeded pairs of images of a made-up head with options drawn in twos and threes, and fMRIPrep's call on six recorded heads: exit status, both streams (every iteration's change among them) and every file written.",
            *times("robust-time.json"),
        ],
    )
