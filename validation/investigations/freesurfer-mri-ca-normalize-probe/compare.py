# SPDX-License-Identifier: Apache-2.0
"""mri_ca_normalize as a black box: FreeSurfer 8.2.0's official program against a candidate, case by case.

An open probe (``README.md``; ``specs/mri_ca_normalize.md`` §14): it writes seeded synthetic inputs into
``<workspace>/oracles/inputs/fs-canorm-open/<seed>/``: a small atlas in the atlas file format of
``specs/freesurfer-io.md`` §132 (16^3 prior points of 2 voxels, 8^3 nodes of 4 voxels over a 32^3 template of 1 mm:
white matter, cortex, ventricles, cerebrospinal fluid, cerebellum and brain stem in both hemispheres), the same as a
parameter atlas and as FLASH atlases of one and two sequences; a 32^3 head of the same pattern moved by a few voxels
(bytes, with bright vessel voxels in the white matter), a ``float`` head, a mask (with a few edited-off voxels), a
T2-like volume, a segmentation, voxel-to-voxel and RAS-to-RAS transforms, a control-point file, a control-point
volume, renormalisation and tissue files; then runs each case's command line through the official program
(``$FREESURFER_HOME/bin/mri_ca_normalize``, found on the ``PATH`` by its name as recon-all runs it) by the
oracle-output cache at one thread, and through the candidate (``--candidate``, a command line whose ``{mode}``
becomes ``reproduce`` and then ``fix``), each in a folder of its own holding a copy of the case's files. Compared: the
exit status, standard output and error (the run's time, the case's folder and the candidate's ``larmorx:`` notices
aside) and every file written (FreeSurfer's provenance aside: ``larmorx_validation.freesurfer.files``).
``reproduce`` must give FreeSurfer's on every case; ``fix`` may differ only with a notice. ``--heads`` adds cases on
recorded heads (their ``nu.mgz``, ``brainmask.mgz`` and ``transforms/talairach.lta`` with FreeSurfer's atlas; and
each classic head's nonlinear morph, ``transforms/talairach.m3z``, in its place).

No case gives the official program a diagnostic setting (``-v``, ``-diag`` or any ``DIAG*`` variable): its licence
check prints the licence file from a diagnostic level of 1. The probe refuses such a case.

    python -P validation/investigations/freesurfer-mri-ca-normalize-probe/compare.py --seed 1 \\
        --candidate '<program> --upstream-defects {mode} freesurfer mri_ca_normalize' [--heads]
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import re
import shutil
import struct
import subprocess
import sys
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer import files as fsfiles  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

#: The defects (``larmorx_core::defects``) whose cases are counted, not compared: FreeSurfer reads or writes memory
#: it does not own or never wrote there (the spec's both-mode answers are not FreeSurfer's).
NOT_COMPARABLE = frozenset(
    {
        "FS-22",
        "FS-52",
        "FS-53",
        "FS-615",
        "FS-1462",
        "FS-1463",
        "FS-1467",
        "FS-1472",
        "FS-1474",
        "FS-1477",
    }
)
#: FreeSurfer's runs compared with their entries: the reports and the timing line hold the run's time.
POLICY = oracle_cache.Policy(
    threads=1,
    family="freesurfer",
    formats="freesurfer",
    volatile=(r"TimeStamp: \S+", r"normalization took \d+ minutes and \d+ seconds\."),
)
STAMP = re.compile(r"TimeStamp: \S+")
TIMING = re.compile(r"^(normalization took) \d+ minutes and \d+ seconds\.$", re.M)
#: Never a diagnostic setting on the official program (its own options or the variables).
DIAG_ARG = re.compile(r"^-(-?diag|v)", re.I)
DIAG_ENV = re.compile(r"^(DIAG|diag)")
N = 32
#: The template's and the heads' grid: LIA, 1 mm, the centre at (0.5, -2, 1).
CENTRE = (0.5, -2.0, 1.0)
MDC = ((-1.0, 0.0, 0.0), (0.0, 0.0, -1.0), (0.0, 1.0, 0.0))  # the x, y, z axes' directions
#: The recorded heads (``oracles/freesurfer-8.2.0/runs/<run>/``) for ``--heads``.
HEAD_RUNS = ("ds000005-sub-01-classic", "ds004173-sub-603309-v8")
#: The recorded heads whose nonlinear morph (``transforms/talairach.m3z``) ``--heads`` also uses.
MORPH_RUNS = (
    "ds000005-sub-01-classic",
    "ds000228-sub-pixar008-classic",
    "ds002422-sub-02-classic",
    "ds004173-sub-603309-classic",
    "ds005003-sub-RS001-classic",
    "ds005454-sub-16-classic",
)
ATLAS = "RB_all_2020-01-02.gca"
#: ``--keep``: each case's folders and its sides' standard output and error kept in the work folder
KEEP = False


def affine() -> np.ndarray:
    """The voxel-to-RAS matrix of the 32^3 grid: the directions as columns, the centre at voxel (16, 16, 16)."""
    m = np.array(MDC).T
    p0 = np.array(CENTRE) - m @ np.full(3, N / 2)
    a = np.eye(4)
    a[:3, :3], a[:3, 3] = m, p0
    return a


def save(
    path: Path, data: np.ndarray, mr: tuple[float, float, float] = (2300.0, 0.15707963, 2.98)
) -> Path:
    """``data`` as an MGZ file on the 32^3 grid with TR, flip angle (radians) and TE ``mr``."""
    path.parent.mkdir(parents=True, exist_ok=True)
    img = nib.MGHImage(data, affine())
    h = img.header
    h["tr"], h["flip_angle"], h["te"], h["ti"] = mr[0], mr[1], mr[2], 900.0
    nib.save(img, str(path))
    return path


def tissue(
    n: int = N, shift: tuple[int, int, int] = (0, 0, 0)
) -> tuple[np.ndarray, np.ndarray, tuple]:
    """The label and the intensity of the head pattern at every voxel (the pattern moved by ``shift``), and the
    pattern's coordinates."""
    x, y, z = np.meshgrid(*(np.arange(n) - s for s in shift), indexing="ij")
    c = n // 2
    dx, dy, dz = x - c, y - c, z - c
    r2 = 16 * (dx * dx * 100 + dy * dy * 81 + dz * dz * 64) // (n * n)
    left = dx < 0

    def side(lab: int, rab: int) -> np.ndarray:
        return np.where(left, lab, rab)

    conds = [
        r2 >= 900,
        r2 >= 600,
        (np.abs(dx) <= 1) & (dz < 0) & (r2 < 300),
        (dz < -(n // 6)) & (r2 < 300),
        dz < -(n // 6),
        r2 < 40,
        r2 < 300,
    ]
    labels = np.select(
        conds, [0, 24, 16, side(7, 46), side(8, 47), side(4, 43), side(2, 41)], side(3, 42)
    )
    values = np.select(conds, [2, 30, 95, 100, 80, 35, 110], 75)
    return labels.astype(np.int32), values.astype(np.int64), (x, y, z)


def head(
    rng: np.random.Generator, shift: tuple[int, int, int], kind: str, noise: int, gain: int
) -> np.ndarray:
    """A head: the pattern moved by ``shift``, bright vessels (175) in the white matter, times ``gain / 16``, noise
    0 to ``noise`` added; ``kind`` ``"uchar"`` or ``"float"`` (quarter steps added)."""
    lab, v, (x, y, z) = tissue(N, shift)
    vessel = np.isin(lab, (2, 41)) & ((x * 7 + y * 5 + z * 3) % 29 == 0)
    v = np.where(vessel, 175, v) * gain // 16 + rng.integers(0, noise + 1, v.shape)
    if kind == "float":
        return (v + 0.25 * rng.integers(0, 4, v.shape)).astype(np.float32)
    return np.clip(v, 0, 255).astype(np.uint8)


BASE = {0: 2, 24: 30, 4: 35, 43: 35, 2: 110, 41: 110, 3: 75, 42: 75, 7: 100, 46: 100, 8: 80, 47: 80}


def atlas(kind: int = 0, var: int = 25, mrf: bool = False, seq: tuple = ()) -> bytes:
    """An atlas file of version 5 (``specs/freesurfer-io.md`` §132): prior grid 16^3 (spacing 2), node grid 8^3
    (spacing 4) over the 32^3 template; each prior point the label at its block's centre (prior 0.75) and at its
    corner when different (0.25; else the centre's alone, 1); each node every label of its eight prior points, the
    tissue's mean plus a small node-dependent change, a variance. ``kind`` 0 normal, 1 FLASH (``seq``: one (TR, flip
    angle, TE) per input), 2 parameters (T1, PD); ``mrf``: with neighbour statistics."""
    lab, _, _ = tissue(N)
    f32 = np.float32

    def prior_labels(xp: int, yp: int, zp: int) -> list[tuple[int, float]]:
        c = int(lab[2 * xp + 1, 2 * yp + 1, 2 * zp + 1])
        k = int(lab[2 * xp, 2 * yp, 2 * zp])
        return [(c, 1.0)] if c == k else [(c, 0.75), (k, 0.25)]

    d = bytearray()

    def i(v: int) -> None:
        d.extend(struct.pack(">i", v))

    def f(v: float) -> None:
        d.extend(struct.pack(">f", v))

    np_, nn = N // 2, N // 4
    ninputs = {2: 2, 1: max(1, len(seq))}.get(kind, 1)
    f(5.0)
    f(2.0)
    f(4.0)
    for v in (np_, np_, np_, nn, nn, nn, ninputs, 0 if mrf else 1):
        i(v)
    corners = [
        (0, 0, 0),
        (1, 0, 0),
        (0, 1, 0),
        (1, 1, 0),
        (0, 0, 1),
        (1, 0, 1),
        (0, 1, 1),
        (1, 1, 1),
    ]
    for x in range(nn):
        for y in range(nn):
            for z in range(nn):
                ls: list[int] = []
                for cx, cy, cz in corners:
                    for lb, _ in prior_labels(2 * x + cx, 2 * y + cy, 2 * z + cz):
                        if lb not in ls:
                            ls.append(lb)
                i(len(ls))
                i(20 + x + y)
                for k, lb in enumerate(ls):
                    mean = BASE.get(lb, 95) + (x + 2 * y + 3 * z + k) % 5 - 2
                    vv = f32(var + lb % 7 + k)
                    i(lb)
                    if kind == 2:
                        f(f32(3000.0) - f32(18.0) * f32(mean))
                        f(f32(60.0) + f32(0.3) * f32(mean))
                        f(f32(40.0) * vv)
                        f(2.0)
                        f(vv / f32(4.0))
                    elif kind == 1:
                        for q in range(len(seq)):
                            f(f32(mean + 7 * q) * (f32(1.0) - f32(0.2) * f32(q)))
                        for r in range(len(seq)):
                            for c in range(r, len(seq)):
                                f(vv if r == c else 3.0)
                    else:
                        f(float(mean))
                        f(vv)
                    if mrf:
                        nl = len(ls)
                        tot = f32(nl * (nl + 1) // 2)
                        for nb in range(6):
                            i(nl)
                            for j in range(nl):
                                i(ls[(j + nb) % nl])
                                f(f32(j + 1) / tot)
    for x in range(np_):
        for y in range(np_):
            for z in range(np_):
                pl = prior_labels(x, y, z)
                i(len(pl))
                i(20)
                for lb, p in pl:
                    i(lb)
                    f(p)
    i(0xAB2C)
    if kind != 0:
        i(2)  # the type: one integer skipped, then the type
        i(1)
        i(kind)
    if kind == 1:
        i(1)  # the MR parameters: a count, then TR, flip angle, TE per input
        i(3)
        for tr, fa, te in seq:
            f(tr)
            f(fa)
            f(te)
    i(3)  # the geometry
    for v in (*MDC[0], *MDC[1], *MDC[2], *CENTRE):
        f(v)
    for v in (N, N, N):
        i(v)
    for _ in range(3):
        f(1.0)
    return bytes(d)


def lta(m: list[float], ltype: int) -> str:
    """A one-transform LTA (``ltype`` 0 voxel to voxel, 1 RAS to RAS) without volume geometries."""
    name = "LINEAR_VOX_TO_VOX" if ltype == 0 else "LINEAR_RAS_TO_RAS"
    rows = "".join(" ".join(f"{v:.15e}" for v in m[4 * r : 4 * r + 4]) + " \n" for r in range(4))
    return (
        f"# transform file x.lta\ntype      = {ltype} # {name}\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\n"
        f"sigma     = 1.0000\n1 4 4\n{rows}src volume info\nvalid = 0  # volume info invalid\ndst volume info\n"
        "valid = 0  # volume info invalid\nsubject unknown\nfscale 0.100000\n"
    )


def small(d: Path, rng: np.random.Generator) -> None:
    """The synthetic inputs in ``s``: see the module's text."""
    s = d / "s"
    s.mkdir(parents=True, exist_ok=True)
    shift = (2, -1, 1)
    (s / "atlas.gca").write_bytes(atlas())
    save(s / "in.mgz", head(rng, shift, "uchar", 4, 16))
    save(s / "inf.mgz", head(rng, (1, 0, -1), "float", 3, 15))
    lab, _, _ = tissue(N, shift)
    m = np.where(np.isin(lab, (0, 24)), 0, 110).astype(np.uint8)
    m[14:16, 14:16, 18] = 1  # edited-off voxels
    save(s / "mask.mgz", m)
    t2 = np.select([lab == 0, np.isin(lab, (24, 4, 43))], [3, 200], 60) + rng.integers(
        0, 3, lab.shape
    )
    save(s / "t2.mgz", t2.astype(np.uint8))
    save(s / "aseg.mgz", lab.astype(np.uint8))
    save(s / "aseg_float.mgz", lab.astype(np.float32))
    ident = [1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0]
    init = [1.0, 0.01, 0, -2.0, -0.01, 1.0, 0, 1.0, 0, 0, 1.0, -1.0, 0, 0, 0, 1.0]
    (s / "init.lta").write_text(lta(init, 0), encoding="utf-8")
    (s / "ident.lta").write_text(lta(ident, 0), encoding="utf-8")
    (s / "ras.lta").write_text(lta(init, 1), encoding="utf-8")
    (s / "renorm.txt").write_text(
        "# label intensity\n2 105\n41  100.5\n3 70\n17 80\n4 0\n", encoding="utf-8"
    )
    (s / "renorm_bad.txt").write_text("2 105\n41\n3 70\n", encoding="utf-8")
    (s / "renorm_first.txt").write_text("x 1\n2 105\n", encoding="utf-8")
    (s / "control.dat").write_text(
        "5 2 3\n-6 1 2\n4 -3 -2\n-5 -2 4\n3 4 -1\ninfo\nnumpoints 5\nuseRealRAS 0\n",
        encoding="utf-8",
    )
    # a control-point volume of three passes: labels in frames 0-2, means in frames 3-5
    c = np.zeros((N, N, N, 6), np.float32)
    x, y, z = np.meshgrid(*(np.arange(N),) * 3, indexing="ij")
    wm = np.isin(lab, (2, 41)) & ((x + 2 * y + 3 * z) % 3 == 0)
    for fr in range(3):
        sel = wm & ((x + y + z + fr) % 2 == 0)
        c[..., fr] = np.where(sel, lab, 0)
        c[..., fr + 3] = np.where(sel, 105 + (x * 7 + y * 3 + z) % 9, 0)
    save(s / "ctrl_in.mgz", c)
    # FLASH inputs and atlases
    s20 = (20.0, 0.5235988, 3.0)
    s25 = (25.0, 0.3490659, 3.0)
    save(s / "flash20.mgz", head(rng, shift, "uchar", 3, 16), s20)
    save(s / "flash25.mgz", head(rng, shift, "uchar", 3, 16), s25)
    (s / "atlas_param.gca").write_bytes(atlas(kind=2, mrf=True))
    (s / "atlas_flash.gca").write_bytes(atlas(kind=1, mrf=True, seq=(s20,)))
    (s / "atlas_flash2.gca").write_bytes(atlas(kind=1, mrf=True, seq=(s20, s25)))
    (s / "tissue.txt").write_text(
        "# label T1 PD\n2 800 80\n41 820 78\n3 1300 90\n42 1290 91\n4 3000 100\n", encoding="utf-8"
    )
    (s / "tissue_bad.txt").write_text("2 800 80\nx 1 2\n", encoding="utf-8")


def official() -> Path:
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    return ws / FS_HOME / "bin" / "mri_ca_normalize"


def base_env(home: Path) -> dict[str, str]:
    exe = official()
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "HOME": str(home), "USER": "probe",
           "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    return env


def inputs(ws: Path, seed: int) -> Path:
    """The inputs of ``seed`` (written once: a marker file says they are complete)."""
    d = ws / "oracles" / "inputs" / "fs-canorm-open" / str(seed)
    done = d / ".complete-v1"
    if done.exists():
        return d
    if d.exists():
        shutil.rmtree(d)
    small(d, np.random.default_rng(seed))
    done.write_text("complete\n", encoding="utf-8")
    return d


@dataclass
class Case:
    """A command line, the input folder whose files the case's folder holds, the variables it adds."""

    args: list[str]
    folder: str = "s"
    env: dict[str, str] = field(default_factory=dict)


BASE_ARGS = ["in.mgz", "atlas.gca", "init.lta", "out.mgz"]
#: The options of the seeded combinations.
POOL: list[list[str]] = [
    ["-mask", "mask.mgz"], ["-c", "ctrl.mgz"], ["-n", "1"], ["-n", "2"], ["-prior", "0.5"], ["-prior", "0.7"],
    ["-sigma", "3"], ["-f", "control.dat"], ["-extra_norm", "0.1"], ["-novar"], ["-lh"], ["-rh"],
    ["-nocerebellum"], ["-renorm", "renorm.txt"], ["-dilate", "1"], ["-noedit", "1"], ["-aseg", "aseg.mgz", "0.5"],
    ["-fsamples", "fs.mgz"], ["-nsamples", "ns.mgz"], ["-p", "0.3"],
]  # fmt: skip


def cases(seed: int, n: int) -> list[Case]:
    c: list[Case] = [
        # the command line
        Case([]),
        Case(["in.mgz", "atlas.gca", "init.lta"]),
        *[
            Case([h])
            for h in ("-u", "--help", "--usage", "-h", "-?", "-uns", "--version", "--all-info")
        ],
        Case(["-zzz", *BASE_ARGS]),
        Case(["-", *BASE_ARGS]),
        *[Case([o]) for o in ("-mask", "-sigma", "-t2mask", "-c", "-n", "-fsamples", "-renorm")],
        Case(["-example", "in.mgz"]),
        Case(["nothere.mgz", "atlas.gca", "init.lta", "out.mgz"]),
        Case(["in.mgz", "nothere.gca", "init.lta", "out.mgz"]),
        Case(["in.mgz", "atlas.gca", "nothere.lta", "out.mgz"]),
        Case(["in.mgz", "atlas.gca", "ras.lta", "out.mgz"]),
        Case(["in.mgz", "in.mgz", "atlas.gca", "init.lta", "o1.mgz", "o2.mgz"]),
        Case(["in.mgz", "in.mgz", "atlas.gca", "init.lta", "o1.mgz"]),
        Case(["-mask", "mask.mgz", "in.mgz", "atlas.gca", "init.lta", "nodir/out.mgz"]),
    ]
    # every option on the masked head (recon-all's -mask), and alone
    for opts in (
        [], ["-c", "ctrl.mgz"], ["-noedit", "1"], ["-dilate", "2"], ["-mask", "nothere.mgz"], ["-fsamples", "fs.mgz"],
        ["-nsamples", "ns.mgz", "-n", "1"], ["-n", "2"], ["-n", "0"], ["-n", "0", "-c", "ctrl.mgz"], ["-prior", "0.3"],
        ["-p", "0.5"], ["-sigma", "2", "-f", "control.dat"], ["-fonly", "control.dat"], ["-f", "nothere.dat"],
        ["-extra_norm", "0.2"], ["-novar"], ["-lh"], ["-rh"], ["-lh", "-rh"], ["-nocerebellum"],
        ["-renorm", "renorm.txt"], ["-renorm", "renorm_bad.txt"], ["-renorm", "renorm_first.txt"],
        ["-renorm", "nothere.txt"], ["-t2mask", "t2.mgz", "150"], ["-amask", "aseg.mgz", "t2.mgz", "150"],
        ["-t2mask", "nothere.mgz", "150"], ["-mask", "mask.mgz", "-t2mask", "nothere.mgz", "150"],
        ["-aseg", "aseg.mgz", "0.5"], ["-aseg", "nothere.mgz", "0.5"], ["-seg", "aseg.mgz"],
        ["-seg", "aseg_float.mgz"], ["-seg", "nothere.mgz"], ["-long", "aseg.mgz"], ["-long", "aseg.mgz", "-seg", "aseg.mgz"],
        ["-long", "nothere.mgz"], ["-r", "ctrl_in.mgz"], ["-r", "ctrl_in.mgz", "-c", "ctrl.mgz"], ["-r", "nothere.mgz"],
        ["-W"], ["-debug_voxel", "16", "16", "16"], ["-debug_voxel", "16", "16", "16", "-c", "ctrl.mgz"],
        ["-debug_node", "4", "4", "4"], ["-tr", "20", "-te", "3", "-alpha", "30"], ["-example", "in.mgz", "aseg.mgz"],
        ["-example", "in.mgz", "nothere.mgz"], ["-example", "nothere.mgz", "aseg.mgz"], ["-PRIOR", "0.5"],
    ):  # fmt: skip
        a = list(opts)
        if not any(o.endswith("mask") for o in opts):
            a += ["-mask", "mask.mgz"]
        c.append(Case([*a, *BASE_ARGS]))
    # the head without a mask (its background above 0), a float input, the identity
    c.append(Case(list(BASE_ARGS)))
    c.append(Case(["-c", "ctrl.mgz", "inf.mgz", "atlas.gca", "init.lta", "out.mgz"]))
    c.append(Case(["-mask", "mask.mgz", "in.mgz", "atlas.gca", "ident.lta", "out.mgz"]))
    # FLASH and parameter atlases: one and two sequences
    for a in (
        ["flash20.mgz", "atlas_flash.gca", "init.lta", "out.mgz"],
        ["flash25.mgz", "atlas_flash.gca", "init.lta", "out.mgz"],
        ["flash20.mgz", "flash25.mgz", "atlas_flash2.gca", "init.lta", "o1.mgz", "o2.mgz"],
        ["flash20.mgz", "flash25.mgz", "atlas_param.gca", "init.lta", "o1.mgz", "o2.mgz"],
        ["-flash", "tissue.txt", *BASE_ARGS],
        ["-flash", "tissue_bad.txt", *BASE_ARGS],
    ):
        c.append(Case(a))
    # seeded combinations
    rng = np.random.default_rng(1000 + seed)
    for _ in range(n):
        a: list[str] = []
        for _ in range(int(rng.integers(1, 4))):
            a += POOL[int(rng.integers(0, len(POOL)))]
        if rng.integers(0, 4) and "-mask" not in a:
            a += ["-mask", "mask.mgz"]
        inp = "inf.mgz" if rng.integers(0, 4) == 0 else "in.mgz"
        xf = "ident.lta" if rng.integers(0, 3) == 0 else "init.lta"
        c.append(Case([*a, inp, "atlas.gca", xf, "out.mgz"]))
    return c


def heads(ws: Path) -> tuple[Path, list[Case]]:
    """The recorded heads' files (``nu.mgz``, ``brainmask.mgz``, ``talairach.lta``, and ``talairach.m3z`` where
    the stream made one) copied once, and their cases."""
    root = ws / "oracles" / "inputs" / "fs-canorm-open" / "heads"
    atl = str(ws / FS_HOME / "average" / ATLAS)
    out: list[Case] = []
    for run in dict.fromkeys(HEAD_RUNS + MORPH_RUNS):
        d = root / run
        if not (d / ".complete-v3").exists():
            subj = next(p for p in (ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects").iterdir()
                        if p.name != "fsaverage")  # fmt: skip
            d.mkdir(parents=True, exist_ok=True)
            for name in ("nu.mgz", "brainmask.mgz"):
                shutil.copy2(subj / "mri" / name, d / name)
            (d / "transforms").mkdir(exist_ok=True)
            for name in ("talairach.lta", "talairach.m3z"):
                if (subj / "mri" / "transforms" / name).exists():
                    shutil.copy2(subj / "mri" / "transforms" / name, d / "transforms" / name)
            (d / ".complete-v3").write_text("complete\n", encoding="utf-8")
    # recon-all's spelling of the transform's name (the cache keys a file by its content)
    call = ["-mask", "brainmask.mgz", "nu.mgz", atl, "transforms/talairach.lta", "norm.mgz"]
    for run in HEAD_RUNS:
        out.append(Case(["-c", "ctrl_pts.mgz", *call], folder=f"heads/{run}"))
    first = f"heads/{HEAD_RUNS[0]}"
    for opts in (["-n", "2"], ["-prior", "0.5"], ["-extra_norm", "0.1"], ["-noedit", "1", "-dilate", "1"],
                 ["-fsamples", "fs.mgz", "-n", "1"]):  # fmt: skip
        out.append(Case([*opts, *call], folder=first))
    # the nonlinear morph in place of the linear transform: recon-all's call on each head, then
    # the options that map the atlas through it on the first
    mcall = ["-mask", "brainmask.mgz", "nu.mgz", atl, "transforms/talairach.m3z", "norm.mgz"]
    for run in MORPH_RUNS:
        out.append(Case(["-c", "ctrl_pts.mgz", *mcall], folder=f"heads/{run}"))
    mfirst = f"heads/{MORPH_RUNS[0]}"
    for opts in (["-n", "2"], ["-fsamples", "fs.mgz", "-n", "1"], ["-nsamples", "ns.mgz", "-n", "1"],
                 ["-debug_voxel", "120", "110", "130", "-n", "1"]):  # fmt: skip
        out.append(Case([*opts, *mcall], folder=mfirst))
    return root.parent, out


def mask(text: str, port: bool, folder: Path) -> str:
    """The messages without what differs between the sides: the time (``--all-info``'s report and the timing line),
    the case's folder, the candidate's notices."""
    text = STAMP.sub("TimeStamp: <time>", text)
    text = TIMING.sub(r"\1 <time>", text)
    text = text.replace(str(folder), "<folder>")
    if port:
        text = "".join(x for x in text.splitlines(True) if not x.startswith("larmorx: "))
    return text


def status(code: int | None) -> int | None:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``; ``None`` for a run
    stopped at its time limit."""
    if code is None:
        return None
    return 128 - code if code < 0 else code


def notices(text: str) -> list[str]:
    return sorted(
        {m.group(1) for m in re.finditer(r"^larmorx: upstream defect (\S+) ", text, re.M)}
    )


def listing(folder: Path) -> dict[str, tuple[int, int]]:
    return {str(p.relative_to(folder)): (p.stat().st_size, p.stat().st_mtime_ns)
            for p in sorted(folder.rglob("*")) if p.is_file()}  # fmt: skip


def written(folder: Path, before: dict[str, tuple[int, int]]) -> dict[str, Path]:
    """The files the run made or changed."""
    return {k: folder / k for k, v in listing(folder).items() if before.get(k) != v}


def prepare(src: Path, d: Path, case: Case) -> dict[str, tuple[int, int]]:
    if d.exists():
        shutil.rmtree(d)
    shutil.copytree(src / case.folder, d)
    for p in d.glob(".complete*"):
        p.unlink()
    return listing(d)


def run_case(
    i: int, case: Case, src: Path, work: Path, env: dict[str, str], candidate: list[str],
    modes: tuple[str, ...], ctx: fsfiles.Context, runner: str,
) -> dict:  # fmt: skip
    if any(DIAG_ENV.match(k) for k in case.env) or any(DIAG_ARG.match(a) for a in case.args):
        raise SystemExit(f"case {i}: a diagnostic setting on the official program")
    sides = {}
    for side in ("official", *modes):
        d = work / f"{i:04d}" / side
        before = prepare(src, d, case)
        e = dict(env)
        e.update(case.env)
        # the case's own arguments in the oracle cache's key (an ``FS*`` variable, which the official program does
        # not read): the cache keys a file argument by its content, so the same file under another name would be
        # served the run that printed the other name
        e["FS_PROBE_ARGS"] = " ".join(case.args)
        if side == "official":
            given = sorted(p for p in d.rglob("*") if p.is_file())
            given += [Path(a) for a in case.args if a.startswith("/") and Path(a).is_file()]
            done = oracle_cache.run(["mri_ca_normalize", *case.args], env=e, cwd=d, outputs=[d], policy=POLICY,
                                    timeout=1800, runner=runner, inputs=given)  # fmt: skip
            out = (status(done.returncode), done.stdout, done.stderr)
        else:
            p = subprocess.run([*(w.replace("{mode}", side) for w in candidate), *case.args], env=e, cwd=d,
                               capture_output=True, text=True, errors="surrogateescape", timeout=1800,
                               stdin=subprocess.DEVNULL)  # fmt: skip
            out = (p.returncode, p.stdout, p.stderr)
        sides[side] = (*out, d, before)
        if KEEP:
            (d.parent / f"{side}.out").write_text(
                out[1], encoding="utf-8", errors="surrogateescape"
            )
            (d.parent / f"{side}.err").write_text(
                out[2], encoding="utf-8", errors="surrogateescape"
            )
    oc, oo, oe, od, ob = sides["official"]
    row: dict = {"case": i, "args": case.args, "folder": case.folder, "official_exit": oc}
    fo = written(od, ob)
    for side in modes:
        pc, po, pe, pd, pb = sides[side]
        diffs = []
        if pc != oc:
            diffs.append(f"exit {pc} != {oc}")
        if mask(po, True, pd) != mask(oo, False, od):
            diffs.append("stdout")
        if mask(pe, True, pd) != mask(oe, False, od):
            diffs.append("stderr")
        fp = written(pd, pb)
        if sorted(fo) != sorted(fp):
            diffs.append(f"files {sorted(fo)} != {sorted(fp)}")
        for name in sorted(set(fo) & set(fp)):
            cmp = fsfiles.compare(fo[name], fp[name], ctx, name=Path(name).name)
            if not cmp.same:
                diffs.append(f"{name}: {cmp.verdict} {cmp.detail[:200]}")
        row[side] = {"exit": pc, "differ": diffs, "notices": notices(pe)}
        if diffs:
            row[side]["tails"] = {"official_out": oo[-300:], "candidate_out": po[-300:],
                                  "official_err": oe[-300:], "candidate_err": pe[-400:]}  # fmt: skip
    if i in (2, 3, 4):  # the help's text, recorded for the spec
        row["official_stdout"] = oo
    for side in (*modes, "official"):
        if not KEEP:
            shutil.rmtree(work / f"{i:04d}" / side, ignore_errors=True)
    return row


def verdict(row: dict, modes: tuple[str, ...], skip: frozenset[str]) -> dict[str, str]:
    out = {}
    rep_ids = row[modes[0]]["notices"]
    for side in modes:
        r = row[side]
        if row["official_exit"] is None:
            out[side] = f"{side}-official-timeout"
        elif any(x in skip for x in rep_ids):
            out[side] = f"{side}-skip"
        elif side == modes[0]:
            out[side] = "identical" if not r["differ"] else "different"
        else:
            out[side] = (
                "fix-identical"
                if not r["differ"]
                else ("fix-explained" if r["notices"] else "fix-unexplained")
            )
    return out


def run(seed: int, n: int, candidate: list[str], *, modes: tuple[str, ...] = ("reproduce", "fix"),
        only: str | None = None, jobs: int = 4, with_heads: bool = False,
        skip: frozenset[str] = NOT_COMPARABLE, tag: str = "candidate") -> dict:  # fmt: skip
    """Every case of ``seed``: the official program against ``candidate`` in each of ``modes`` (the first is the one
    that must give FreeSurfer's results); the counts and each case's row."""
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    work = ws / "oracles" / "inputs" / "fs-canorm-open" / f"work-{tag}-{seed}"
    work.mkdir(parents=True, exist_ok=True)
    env = base_env(work)
    src = inputs(ws, seed)
    todo = [(i, c, src) for i, c in enumerate(cases(seed, n))]
    if with_heads:
        hsrc, hcases = heads(ws)
        todo += [(1000 + i, c, hsrc) for i, c in enumerate(hcases)]
    keep = {int(x) for x in only.split(",")} if only else None
    todo = [t for t in todo if keep is None or t[0] in keep]
    ctx = fsfiles.Context(any_directory=True)
    verdicts: Counter = Counter()
    rows = []
    with concurrent.futures.ThreadPoolExecutor(max(1, jobs)) as pool:
        futures = {pool.submit(run_case, i, c, s, work, env, candidate, modes, ctx, "fs-canorm-open"): i
                   for i, c, s in todo}  # fmt: skip
        for fut in concurrent.futures.as_completed(futures):
            row = fut.result()
            v = verdict(row, modes, skip)
            row["verdict"] = v
            verdicts.update(v.values())
            rows.append(row)
            print(f"{row['case']:4d} exit {row['official_exit']} " + " ".join(
                f"{m} {'ok' if not row[m]['differ'] else 'DIFF ' + ','.join(row[m]['notices'])}"
                for m in modes), flush=True)  # fmt: skip
            for m in modes:
                shown = m == modes[0] or not row[m]["notices"]
                if row[m]["differ"] and shown and not v[m].endswith(("-skip", "-timeout")):
                    print(
                        f"  {m}: {row['args']} {row[m]['differ']}\n  {row[m].get('tails')}",
                        flush=True,
                    )
    rows.sort(key=lambda r: r["case"])
    return {"seed": seed, "cases": len(rows), "verdicts": dict(verdicts), "rows": rows}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--n", type=int, default=30, help="seeded combinations of options")
    ap.add_argument("--candidate", required=True, help="the command line; {mode} is replaced")
    ap.add_argument("--only", help="comma-separated case numbers (the heads' from 1000)")
    ap.add_argument("--jobs", type=int, default=4, help="cases run at once")
    ap.add_argument("--heads", action="store_true", help="add the recorded heads' cases")
    ap.add_argument("--json", type=Path)
    ap.add_argument("--keep", action="store_true", help="keep each case's folders and outputs")
    a = ap.parse_args(argv)
    global KEEP
    KEEP = a.keep
    os.environ.pop("FSLDIR", None)
    summary = run(a.seed, a.n, a.candidate.split(), only=a.only, jobs=a.jobs, with_heads=a.heads)
    print(json.dumps({k: v for k, v in summary.items() if k != "rows"}, indent=1))
    if a.json:
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    v = summary["verdicts"]
    return 1 if v.get("different", 0) + v.get("fix-unexplained", 0) else 0


if __name__ == "__main__":
    raise SystemExit(main())
