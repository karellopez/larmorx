# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_robust_template`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_robust_template.md`` and ``specs/freesurfer-robust.md``) with FreeSurfer 8.2.0's program, which is run,
never opened.

Each line runs in a folder of small images of one made-up head (:mod:`~larmorx_validation.parity.freesurfer_lines`):
chosen lines for every option, type, orientation and failure, and seeded sets of images with options drawn in twos
and threes; then sMRIPrep's and recon-all's calls on the scans of two subjects. FreeSurfer's program is never started
with ``--debug``.
"""

from __future__ import annotations

import os
from pathlib import Path

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_convert import geometry, lta, turned
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder, ids
from larmorx_validation.parity.freesurfer_robust_register import (
    CENTRE,
    MOVED,
    SHAPE,
    VOXEL,
    decided,
    mask,
    scan,
    start,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-robust-template"
PROGRAM = "mri_robust_template"
#: The defects by which FreeSurfer answers from memory that is not the file's, or the clock.
#: (FS-1841: zeros everywhere, some of them -0; FS-1846: the voxels past the end of a smaller image.)
MEMORY = ("FS-1063", "FS-1067", "FS-1083", "FS-1311", "FS-1841", "FS-1846")
#: Those by which it crashes where larmorx ends with an error in both modes, or goes on.
CRASHES = (
    "FS-309",
    "FS-1065",
    "FS-1068",
    "FS-1077",
    "FS-1084",
    "FS-1088",
    "FS-1092",
    "FS-1094",
    "FS-1095",
)
#: Kept by default, and named.
KEPT = ("FS-1062", "FS-1091", "FS-1097")

#: Where the head lies in each input.
MOVES = [np.eye(4), MOVED, np.linalg.inv(MOVED), MOVED @ MOVED]


def fill(where: Path) -> None:
    rng = np.random.default_rng(16)
    for d in ("home", "dir", "out"):
        (where / d).mkdir()
    here = {"voxel": VOXEL, "centre": CENTRE}
    ratios = (1.0, 1.1, 0.95, 1.03)
    heads = [scan(rng, move=m, ratio=r) for m, r in zip(MOVES, ratios, strict=True)]
    files = {}
    for k, v in enumerate(heads, 1):
        files |= {f"{k}.mgz": mgh.mgh(v, **here), f"{k}u.mgz": mgh.mgh(np.round(v), kind=mgh.UCHAR, **here), f"{k}s.mgz": mgh.mgh(np.round(v * 20), kind=mgh.SHORT, **here), f"m{k}.mgz": mgh.mgh(v > 40, kind=mgh.UCHAR, **here)}  # fmt: skip
    oblique, side = turned(0.8, 0.96, 0.6), ((0, 1, 0), (0, 0, -1), (1, 0, 0))
    for name, shape, voxel, axes in (("long", (28, 24, 26), VOXEL, mgh.CORONAL), ("thick", (24, 26, 18), (2.0, 2.0, 2.4), mgh.CORONAL), ("ob", SHAPE, VOXEL, oblique), ("side", SHAPE, VOXEL, side)):  # fmt: skip
        files[f"{name}.mgz"] = mgh.mgh(scan(rng, shape, voxel, CENTRE, axes, MOVED), voxel=voxel, centre=CENTRE, axes=axes)  # fmt: skip
    turn = np.eye(4)
    turn[:2, :2], turn[:2, 3] = [[0.998, -0.06], [0.06, 0.998]], [1.1, -0.7]
    planes = {f"p{k}.mgz": mgh.mgh(scan(rng, (40, 40, 1), move=np.linalg.matrix_power(turn, k - 1)), **here) for k in (1, 2, 3)}  # fmt: skip
    small = rng.uniform(0, 100, (7, 6, 5))
    spread = [np.round(small + rng.normal(size=small.shape) * 3 + 80 * (rng.random(small.shape) < 0.1), 2) for _ in range(5)]  # fmt: skip
    files |= planes | {f"v{k}.mgz": mgh.mgh(v) for k, v in enumerate(spread, 1)}
    files |= {f"w{k}.mgz": mgh.mgh(np.round(v), kind=mgh.UCHAR) for k, v in enumerate(spread, 1)}
    files |= {
        "four.mgz": mgh.mgh(np.stack(heads[:3], -1), **here), "fourm.mgz": mgh.mgh(np.stack([v > 40 for v in heads[:3]], -1), kind=mgh.UCHAR, **here), "two.mgz": mgh.mgh(np.stack(heads[:2], -1), **here), "zero.mgz": mgh.mgh(np.zeros(SHAPE), **here), "tiny.mgz": mgh.mgh(heads[0][:14, :14, :14], **here),
        "dark.mgz": mgh.mgh(np.where(np.arange(24)[:, None, None] > 15, heads[0], 0) * (np.arange(26)[None, :, None] > 16) * (np.arange(22)[None, None, :] > 14), **here), "cut.mgh": mgh.mgh(heads[0])[:500], "text.mgz": b"hello\n", "huge.mgz": mgh.mgh(heads[0] * 1e8, **here), "faint.mgz": mgh.mgh(heads[0] * 1e-5, **here),
    }  # fmt: skip
    for name, content in files.items():
        mgh.write(where / name, content)
    # a mask on a larger grid (its voxels' numbers are others) and one that lies elsewhere
    big = np.zeros((30, 28, 24))
    big[3:27, 1:27, 1:23] = heads[1] > 40
    mgh.write(where / "mbig.mgz", mgh.mgh(big, kind=mgh.UCHAR, **here))
    mgh.write(
        where / "mside.mgz",
        mgh.mgh(heads[0] > 40, kind=mgh.UCHAR, voxel=VOXEL, centre=(5.0, -4.0, 3.5)),
    )
    good, none = geometry(SHAPE, VOXEL, CENTRE), geometry(SHAPE, VOXEL, CENTRE, valid=0)
    stretch = np.diag([1.04, 0.97, 1.02, 1.0]) @ MOVED
    texts = {
        "t1.lta": lta(np.eye(4), 1, good, good), "t2.lta": lta(MOVED, 1, good, good), "t3.lta": lta(np.linalg.inv(MOVED), 0, good, good), "t4.lta": lta(stretch, 1, good, good), "none.lta": lta(MOVED, 1, none, good), "nodst.lta": lta(MOVED, 1, good, none), "bad.lta": "hello\n",
        "i1.txt": "1", "i2.txt": "0.9", "i3.txt": "word", "i4.txt": "",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)


def names(prefix: str, n: int, suffix: str) -> str:
    return " ".join(f"{prefix}{k}{suffix}" for k in range(1, n + 1))


TWO, THREE = "--mov 1.mgz 2.mgz --template t.mgz", "--mov 1.mgz 2.mgz 3.mgz --template t.mgz"
BASE, EACH = f"{TWO} --sat 6 --inittp 1", f"{THREE} --sat 6 --inittp 1"
QUICK = f"{EACH} --maxit 1 --pairmaxit 2"
#: sMRIPrep's call and its longitudinal one, recon-all's of several scans.
SMRIPREP = "--satit --inittp 1 --iscale --subsample 200 --fixtp --noit"
LONGITUDINAL = "--satit --inittp 1 --iscale --subsample 200"
RECON_ALL = "--average 1 --satit --inittp 1 --fixtp --noit --iscale --subsample 200"
GIVEN = "--ixforms t1.lta t2.lta t3.lta --noit"
VALUES = ("--mov", "--template", "--lta", "--masks", "--iscaleout", "--iscalein", "--ixforms", "--weights", "--warp", "--mapmov", "--mapmovhdr", "--average", "--maxit", "--highit", "--epsit", "--pairmaxit", "--pairepsit", "--sat", "--subsample", "--test", "--conform", "--inittp", "--seed", "--res-thresh", "--frobnorm-thresh", "--threads")  # fmt: skip
PLAIN = "--vox2vox --affine -a --iscale -i --transonly --iscaleonly --nomulti --leastsquares -l --satit --noit --fixtp --allow-diff-vox-size --doubleprec --floattype --finalnearest --oneminusw --cras"  # fmt: skip


def outputs(n: int) -> str:
    return f"--lta {names('', n, '.lta')} --mapmov {names('m', n, '.out.mgz')} --mapmovhdr {names('h', n, '.mgz')} --iscaleout {names('', n, '.txt')} --weights {names('w', n, '.out.mgz')}"  # fmt: skip


def lines(*groups: object) -> list[str]:
    """Every line with the variables before it."""
    out: list[str] = []
    for g in groups:
        out += [g] if isinstance(g, str) else list(g)  # type: ignore[call-overload]
    return [start() + line for line in dict.fromkeys(out)]


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, options short of their values, checks", lines(
        "", "--help", "-h", "-U", "--usage", "--version", f"--version {BASE}", "--foo", "-Foo x", "-", "x", "''", PLAIN, PLAIN.upper(), VALUES, (f"{o} x" for o in VALUES if o != "--test"), (f"{o} 3.7" for o in VALUES if o != "--test"), (f"{o} -1" for o in VALUES if o != "--test"), "--mov 1.mgz --mov 2.mgz 3.mgz", "--lta --mov 1.mgz", "--seed 99999999999", "--inittp 0", "--res-thresh 0.0123456789",
        "--mov 1.mgz", "--template t.mgz", "--mov 1.mgz 2.mgz", TWO, f"{TWO} --sat 0", f"{TWO} --sat x", f"{TWO} --noit", (f"{BASE} --{o} a" for o in ("warp", "mapmov", "mapmovhdr", "lta", "ixforms", "weights", "iscalein", "iscaleout")), f"{BASE} --ixforms t1.lta t2.lta --iscalein i1.txt", f"{THREE} --ixforms t1.lta t2.lta --noit", f"{BASE} x --iscale",
        (f"--mov 1.mgz {m} --template t.mgz --sat 6 --inittp 1" for m in ("missing.mgz", "four.mgz", "text.mgz", "cut.mgh", "dir", "thick.mgz", "tiny.mgz", "zero.mgz", "p1.mgz")), "--mov missing.mgz 1.mgz --template t.mgz --sat 6", "--mov 1.mgz --template t.mgz --sat 6", "--mov missing.mgz --template t.mgz --sat 6",
        )),
    "first": ("the registrations onto the initial target", lines(
        BASE, f"{BASE} {SMRIPREP}", f"{THREE} {SMRIPREP}", f"{TWO} {RECON_ALL} {outputs(2)}", f"{THREE} {RECON_ALL} --lta {names('', 3, '.lta')} --iscaleout {names('', 3, '.txt')}", "--mov 1s.mgz 2s.mgz 3s.mgz --template rawavg.mgz " + RECON_ALL, f"{TWO} --satit", (f"{BASE} --fixtp {o}".strip() for o in ("", "--iscale", "--transonly", "--affine", "--iscaleonly", "--nomulti", "--nomulti --satit", "--leastsquares", "--doubleprec", "--floattype", "--vox2vox", "--highit 0", "--highit 1", "--subsample 15", "--subsample 0", "--subsample -1")),
        (f"{THREE} --sat 6 --fixtp --noit --inittp {n}" for n in (1, 2, 3, 4)), (f"--mov {a} --template t.mgz --sat 6 --inittp 1 --fixtp --noit {o}".strip() for a in ("1u.mgz 2u.mgz", "1s.mgz 2s.mgz 4s.mgz", "1.mgz long.mgz", "1.mgz ob.mgz", "1.mgz side.mgz", "1u.mgz 2s.mgz 3.mgz", "p1.mgz p2.mgz", "p1.mgz p2.mgz p3.mgz") for o in ("", "--iscale")),
        (f"{BASE} --fixtp --masks {m}" for m in ("m1.mgz m2.mgz", "m1.mgz", "m1.mgz missing.mgz", "m1.mgz fourm.mgz", "m1.mgz mbig.mgz", "mside.mgz m2.mgz", "m1.mgz m2.mgz m3.mgz")), (f"--mov 1.mgz thick.mgz --template t.mgz --sat 6 --inittp 1 --fixtp --noit {o}" for o in ("--res-thresh 0.5", "--allow-diff-vox-size", "--res-thresh 0.3")), "--mov 1.mgz 1.mgz --template t.mgz --satit --inittp 1 --iscale", "--mov 1.mgz zero.mgz --template t.mgz --sat 6 --inittp 1", "--mov zero.mgz 1.mgz --template t.mgz --sat 6 --inittp 1",
        )),
    "mean": ("the space in the middle, and its grid", lines(
        f"{EACH} --noit", f"{EACH} --noit --iscale {outputs(3)}", f"{BASE} --iscale --iscaleout 1.txt 2.txt --lta 1.lta 2.lta", (f"{BASE} {o}" for o in ("--cras", "--transonly", "--iscaleonly", "--iscaleonly --lta 1.lta 2.lta --mapmov m1.out.mgz m2.out.mgz", "--affine", "--affine --cras", "--finalnearest", "--vox2vox --lta 1.lta 2.lta", "--frobnorm-thresh 1e-9", "--frobnorm-thresh 0.5", "--fixtp --affine --lta 1.lta 2.lta")), f"{THREE} --sat 6 --noit --inittp 3 --lta 1.lta 2.lta 3.lta",
        (f"--mov {a} --template t.mgz --sat 6 --inittp 1 --noit --lta 1.lta 2.lta" for a in ("1.mgz long.mgz", "long.mgz 1.mgz", "1.mgz ob.mgz", "ob.mgz side.mgz", "1.mgz side.mgz", "side.mgz 1.mgz", "p1.mgz p2.mgz", "1u.mgz 2u.mgz", "1s.mgz 2s.mgz", "1.mgz 1.mgz")), "--mov 1.mgz thick.mgz --template t.mgz --sat 6 --inittp 1 --allow-diff-vox-size --lta 1.lta 2.lta", "--mov 1.mgz thick.mgz --template t.mgz --sat 6 --inittp 1 --res-thresh 0.5 --frobnorm-thresh 0.9", "--mov 1.mgz ob.mgz side.mgz long.mgz --template t.mgz --sat 6 --inittp 2 --noit",
        f"{TWO} --average 1 --sat 4.685 --lta 1.lta 2.lta",
        )),
    "drawn": ("the initial target that is drawn", lines(
        (f"{TWO} --sat 6 --lta 1.lta 2.lta --seed {n}" for n in (0, 1, 2, 7, 1234, -1, "x", 4294967295)), f"{TWO} --sat 6", f"{THREE} --sat 6 --noit", f"{THREE} --sat 6 --noit --inittp -3", "--mov 4.mgz 3.mgz 2.mgz 1.mgz --template t.mgz --sat 6 --noit", "--mov 1u.mgz 2u.mgz 3u.mgz --template t.mgz --sat 6 --noit", "--mov faint.mgz faint.mgz --template t.mgz --sat 6", "--mov huge.mgz huge.mgz huge.mgz --template t.mgz --sat 6 --noit --fixtp", "--mov dark.mgz dark.mgz --template t.mgz --sat 6", f"{TWO} --sat 6 --threads 2", "--mov p1.mgz p2.mgz p3.mgz --template t.mgz --sat 6 --noit",
        )),
    "iterations": ("the registrations onto the template, again and again", lines(
        f"{EACH} --lta 1.lta 2.lta 3.lta", f"{THREE} {LONGITUDINAL} --lta 1.lta 2.lta 3.lta", f"{EACH} --iscale {outputs(3)}", (f"{EACH} --maxit {n}" for n in (0, 1, 2, -1, -2, 9)), (f"{EACH} --epsit {n}" for n in ("0", "1", "1e-9", "-1", "x")), (f"{QUICK} {o}" for o in ("--fixtp", "--affine --fixtp", "--transonly", "--iscaleonly", "--nomulti", "--nomulti --satit", "--leastsquares", "--leastsquares --weights w1.out.mgz w2.out.mgz w3.out.mgz", "--finalnearest", "--weights w1.out.mgz w2.out.mgz w3.out.mgz --oneminusw", "--vox2vox --lta 1.lta 2.lta 3.lta", "--pairepsit 1", "--pairmaxit 1", "--highit 0", "--floattype", "--average 0", "--subsample 15", "--cras", "--doubleprec")),
        f"{THREE} --sat 6 --maxit 1 --inittp 2 --fixtp --lta 1.lta 2.lta 3.lta", f"{THREE} --sat 6 --ixforms t1.lta t2.lta t3.lta --maxit 2 --lta 1.lta 2.lta 3.lta --mapmovhdr h1.mgz h2.mgz h3.mgz", f"{THREE} --sat 6 --ixforms t1.lta t2.lta t3.lta --iscalein i1.txt i2.txt i1.txt --iscale --maxit 1 --iscaleout 1.txt 2.txt 3.txt", "--mov 1u.mgz 2u.mgz 3u.mgz --template t.mgz --sat 6 --inittp 1 --maxit 1 --iscale", "--mov 1s.mgz 2s.mgz 3s.mgz 4s.mgz --template t.mgz --sat 6 --inittp 1 --maxit 1", "--mov p1.mgz p2.mgz p3.mgz --template t.mgz --sat 6 --inittp 1 --maxit 2",
        (f"{THREE} --sat 6 --inittp 0 {o}".strip() for o in ("--maxit 0", "--maxit 0 --vox2vox --lta 1.lta 2.lta 3.lta", "", "--noit", "--iscaleonly --maxit 1", "--nomulti --maxit 1")), f"{TWO} --sat 6 --inittp 0",
        )),
    "given": ("transforms and intensities that are known, the averages", lines(
        f"{THREE} {GIVEN}", f"{THREE} {GIVEN} --finalnearest --average 0", f"{THREE} {GIVEN} {outputs(3)}", f"{THREE} {GIVEN} --iscale --iscalein i1.txt i2.txt i3.txt", f"{THREE} {GIVEN} --iscalein i1.txt i2.txt i4.txt", f"{THREE} {GIVEN} --iscale --iscalein i1.txt missing.txt i1.txt", f"{THREE} {GIVEN} --iscale --iscalein i1.txt dir i1.txt", (f"{TWO} --noit --ixforms t1.lta {t}" for t in ("t2.lta", "t4.lta", "none.lta", "nodst.lta", "bad.lta", "missing.lta", "identity.nofile", "t3.lta")), f"{TWO} --ixforms t1.lta t2.lta --sat 6",
        (f"--mov {names(k, n, '.mgz')} --template t.mgz --noit --ixforms {'identity.nofile ' * n} --average {a}" for k in ("v", "w") for n in (2, 3, 4, 5) for a in (0, 1, 3)), (f"--mov {names('v', 4, '.mgz')} --template t.mgz --noit --ixforms {'identity.nofile ' * 4} --average {a}" for a in (2, 4, -1, "x")), f"--mov {names('v', 3, '.mgz')} --template t.mgz --noit --ixforms {'identity.nofile ' * 3} --average 2 --sat 3", f"{THREE} {GIVEN} --average 2", f"{THREE} {GIVEN} --average 3",
        )),
    "frames": ("one input of several frames", lines(
        (f"--mov four.mgz --template t.mgz --sat 6 {o}".strip() for o in ("", "--inittp 1 --noit", "--inittp 1 --noit --fixtp", "--inittp 2 --noit --fixtp", "--inittp 1 --noit --fixtp --masks fourm.mgz", "--noit --fixtp --masks m1.mgz", "--noit --fixtp --masks missing.mgz", "--noit --fixtp --masks fourm.mgz fourm.mgz", "--inittp 1 --noit --fixtp --iscale --mapmov all.mgz", "--inittp 1 --noit --lta 1.lta --mapmovhdr h.mgz --iscaleout 1.txt", "--ixforms t1.lta --noit", "--inittp 1 --maxit 1 --weights w.mgz --mapmov all.mgz")), "--mov two.mgz --template t.mgz --sat 6 --mapmov all.mgz", "--mov two.mgz --template t.mgz --satit --iscale --inittp 1",
        )),
    "outputs": ("the files written and those that cannot be", lines(
        f"{BASE} --fixtp {outputs(2)}", f"{BASE} {outputs(2)} --vox2vox", f"{BASE} {outputs(2)} --affine --fixtp", f"--mov 1s.mgz 2s.mgz --template t.mgz --sat 6 --inittp 1 --iscale {outputs(2)}", (f"{TWO.replace('t.mgz', o)} --sat 6 --inittp 1 --fixtp" for o in ("t.nii.gz", "t.nii", "no/t.mgz", "dir", "out/t.mgz", "t")), (f"{BASE} --fixtp {o}" for o in ("--lta no/1.lta 2.lta", "--lta 1.xfm 2.dat", "--mapmov no/1.mgz m2.out.mgz", "--mapmovhdr no/1.mgz h2.mgz", "--mapmovhdr h1.nii.gz h2.mgz", "--iscaleout no/1.txt 2.txt", "--weights w1.out.mgz w2.out.mgz", "--conform c.mgz", "--conform no/c.mgz")), f"{QUICK} --weights no/w.mgz w2.out.mgz w3.out.mgz",
        "--test 1 1u.mgz", "--mov x --test 30 1.mgz", "--test 5 missing.mgz", "--test 8 1.mgz",
        )),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """Two to four images of the head in any type and position, and options for them."""
    axes = [mgh.CORONAL, mgh.CORONAL, ((-1, 0, 0), (0, 1, 0), (0, 0, 1)), ((0, 1, 0), (0, 0, -1), (1, 0, 0)), turned(0.96, 0.8, 1), turned(0.8, 0.96, 0.6)]  # fmt: skip
    first, side = axes[int(rng.integers(len(axes)))], float(np.round(rng.uniform(1.6, 2.4), 1))
    shape = tuple(int(n) for n in rng.integers(18, 32, 3))
    voxel = (side,) * 3 if rng.random() < 0.8 else tuple(float(v) for v in np.round(rng.uniform(1.6, 2.6, 3), 2))  # fmt: skip
    kind = int(rng.choice([mgh.UCHAR, mgh.SHORT, mgh.FLOAT, mgh.FLOAT]))
    n = int(rng.choice([2, 2, 3, 3, 4]))
    for k in range(1, n + 1):
        own = shape if rng.random() < 0.8 else tuple(int(v) for v in rng.integers(18, 32, 3))
        at = first if rng.random() < 0.8 else axes[int(rng.integers(len(axes)))]
        centre = tuple(float(v) for v in np.round(rng.normal(size=3) * 2, 2))
        turn = np.linalg.qr(np.eye(3) + rng.normal(size=(3, 3)) * 0.04)[0]
        move = np.eye(4)
        move[:3, :3], move[:3, 3] = turn @ np.diag(np.sign(np.diag(turn))), rng.normal(size=3)
        v = scan(rng, own, voxel, centre, at, move, float(rng.uniform(0, 8)), float(rng.uniform(0.8, 1.2)))  # fmt: skip
        v = v if kind == mgh.FLOAT else np.round(v if kind == mgh.UCHAR else v * 15).clip(0, 255 if kind == mgh.UCHAR else 30000)  # fmt: skip
        mgh.write(where / f"r{k}.mgz", mgh.mgh(v, kind=kind, voxel=voxel, centre=centre, axes=at))
    several = {k: names(k, n, s) for k, s in (("", ".lta"), ("m", ".out.mgz"), ("h", ".mgz"), ("w", ".out.mgz"))}  # fmt: skip
    options = {
        "--iscale": 0.5, "--fixtp": 0.3, "--noit": 0.4, "--transonly": 0.1, "--iscaleonly": 0.03, "--nomulti": 0.1, "--affine --fixtp": 0.1, f"--inittp {rng.integers(1, n + 1)}": 0.5, f"--seed {rng.integers(0, 999)}": 0.2, f"--subsample {rng.integers(8, 26)}": 0.15, "--floattype": 0.1, "--cras": 0.15, "--finalnearest": 0.1,
        f"--average {rng.integers(0, 2)}": 0.3, f"--lta {several['']}": 0.6, f"--mapmov {several['m']}": 0.2, f"--mapmovhdr {several['h']}": 0.15, f"--weights {several['w']}": 0.2, f"--iscaleout {names('', n, '.txt')}": 0.15, "--vox2vox": 0.1, "--oneminusw": 0.05,
    }  # fmt: skip
    chosen = [o for o, q in options.items() if rng.random() < q]
    how = "--satit" if rng.random() < 0.3 else f"--sat {rng.uniform(2, 15):.2f}"
    return start() + " ".join([f"--mov {names('r', n, '.mgz')} --template t.mgz", how, f"--maxit {rng.integers(1, 3)} --pairmaxit {rng.integers(1, 5)}", *chosen])  # fmt: skip


RANDOM = {"smoke": (5, 1), "standard": (100, 2)}
LINES_OF = Lines(
    PROGRAM,
    fill,
    LINES,
    RANDOM,
    draw,
    {"mask": mask, "memory": MEMORY, "crashes": CRASHES, "kept": KEPT},  # fmt: skip
)
#: The scans of two people as sMRIPrep and recon-all take them: their files by a letter each.
PEOPLE = {
    "ds004173-sub-603309": ("bids-views/ds004173/sub-603309/anat", ("acq-standard", "acq-headmotion1", "acq-headmotion2")),
}  # fmt: skip
#: The calls, `{mov}` and `{n}` for the scans and their outputs.
CALLS = {
    "smriprep-2": (2, SMRIPREP), "smriprep-3": (3, SMRIPREP), "longitudinal-3": (3, LONGITUDINAL),
    "recon-all-2": (2, RECON_ALL), "base-2": (2, "--average 1 --sat 4.685"),
}  # fmt: skip


def scans(person: str) -> list[Path]:
    where = workspace()
    folder_of, runs = PEOPLE[person]
    if where is None:
        return []
    found = [next(iter((where / "oracles" / folder_of).glob(f"*_{r}_T1w.nii.gz")), None) for r in runs]  # fmt: skip
    return [f for f in found if f is not None]


def run_person(person: str, which: str, checks: CheckList) -> None:
    """A pipeline's call on the scans of a person."""
    from larmorx_validation.parity.freesurfer_robust_register import call

    n, options = CALLS[which]
    files = scans(person)[:n]
    if len(files) < n:
        raise Outcome(SKIPPED, "the scans were not found")
    transforms = [f"{k}.lta" for k in range(1, n + 1)]
    line = f"--mov {' '.join(map(str, files))} --template t.mgz {options} --lta {' '.join(transforms)}"  # fmt: skip
    call(PROGRAM, line, files, ["t.mgz", *transforms], SUITE, checks)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "person":
        run_person(*case.payload[1], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    calls = list(CALLS)[:1] if tier == "smoke" else list(CALLS)
    return LINES_OF.cases(tier) + [Case(f"{c}-{person}", "recorded", "a pipeline's call on the scans of a person", ("person", (person, c))) for person in PEOPLE for c in calls]  # fmt: skip


def suite() -> Suite:
    from larmorx_validation.parity.freesurfer_robust_register import THRESHOLDS, times

    return Suite(
        name=SUITE,
        title="FreeSurfer mri_robust_template: the clean room",
        tool="larmorx freesurfer mri_robust_template (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_robust_template, run beside larmorx in a folder made for the case",
        thresholds=THRESHOLDS,
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_robust_template.md`, `specs/freesurfer-robust.md` and runs of FreeSurfer's program, which is never "
        "started with `--debug`: what it prints is written from the text. FreeSurfer's program takes `cabs`, `csqrt`, `clog` and `acos` as the project has decided "
        "them (correctly rounded, `validation/investigations/freesurfer-cleanroom-volumes/decided-libm`). The affine mean space (`--affine` without `--fixtp`) is "
        "memory contents in FreeSurfer's program (FS-1311): larmorx's is the method's, checked by the crate's tests.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, initial target, average, type, orientation, plane, known transform, mask and output, with values that are no numbers and names of nothing), "
            "seeded sets of two to four images of a made-up head with options drawn in twos and threes, and sMRIPrep's calls (`--longitudinal`'s too) and recon-all's on the three scans of a person: exit status, both streams and every file written.",
            *times("robust-time.json"),
        ],
    )
