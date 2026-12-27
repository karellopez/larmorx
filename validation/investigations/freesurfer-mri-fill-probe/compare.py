# SPDX-License-Identifier: Apache-2.0
"""mri_fill as a black box: FreeSurfer 8.2.0's official program against a candidate.

An open probe (``README.md``): it writes seeded synthetic volumes into
``<workspace>/oracles/inputs/fs-fill-prog/<seed>/s/``: 32^3 coronal volumes of 2 mm: a white matter
volume (``wm.mgz``, bytes: two hemispheres joined by a thin bridge above a brainstem, with the edit
values 255 and 1, the fill labels 200 to 240, values below 5 and random voxels added and removed),
a segmentation of it (``aseg.mgz``: left and right white matter and cortex, the bridge as corpus
callosum labels, the brainstem, cerebellum, lesions and white-matter hypointensities), an intensity
volume (``norm.mgz``), the white matter as ``float`` (NaNs and infinities by their bits), with two
frames, of 1 mm voxels, of 2 x 2 x 2 and of one slice, an MNI transform (``tal.xfm``, a translation)
and its text broken (``bad.xfm``), a colour table, control points, an edited copy for
``-auto-man``, and a morph file that is not one. It runs each case's command line through the
official program (``$FREESURFER_HOME/bin/mri_fill``, found on the ``PATH`` by its name as recon-all
runs it) by the oracle-output cache at one thread, and through the candidate (``--candidate``, a
command line whose ``{mode}`` becomes ``reproduce`` and then ``fix``), each in a folder of its own
holding a copy of the case's files. Compared: the exit status, standard output and error (the case's
folder, ``--all-info``'s time, the ``filling took`` line and the candidate's ``larmorx:`` notices
aside) and every file written (FreeSurfer's provenance aside: ``larmorx_validation.freesurfer.files``).
``reproduce`` must give FreeSurfer's on every case; ``fix`` may differ only with a notice.
``--heads`` adds cases on recorded heads with options recon-all does not give (the fill without a
segmentation, ``-topofix``, seeds, ``-lhonly``, ``-rhonly``, ``-fillonly``, ``-auto-man``, ...).
``--more`` adds cases for two options whose text came later: ``-topofix`` with pockets of one side
inside the other and with odd fill values, and ``-atlas`` with a made-up atlas: the ventricles of a
recorded head's own segmentation, blurred, seen through a gently bent old-style morph.

No case gives the official program a diagnostic setting: no ``DIAG*`` variable and no option
starting ``-diag`` or ``-w`` (the licence check prints the licence file from a diagnostic level of
1). The probe refuses such a case.

    python -P validation/investigations/freesurfer-mri-fill-probe/compare.py \\
        --seed 1 --candidate '<program> --upstream-defects {mode} freesurfer mri_fill'
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import re
import shutil
import stat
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
from larmorx_validation.parity.freesurfer_words import refuse  # noqa: E402

#: The defects (``larmorx_core::defects``) whose cases are counted, not compared: FreeSurfer reads
#: or writes memory it does not own there (voxels outside the volumes and their buffers).
NOT_COMPARABLE = frozenset({"FS-52", "FS-53", "FS-1300"})
#: FreeSurfer's runs compared with their entries: ``--all-info``'s report and the fill's time.
POLICY = oracle_cache.Policy(
    threads=1,
    family="freesurfer",
    formats="freesurfer",
    volatile=(r"TimeStamp: \S+", r"filling took \S+ minutes"),
)
#: Why a case in a folder that cannot be written is never served from the cache.
LOCKED = "a folder that cannot be written: the cache's key does not hold it"
STAMP = re.compile(r"(TimeStamp|PlatformVersion): \S+")
TOOK = re.compile(r"filling took \S+ minutes")
#: Never a diagnostic setting on the official program (an option or the variables).
DIAG_ARG = re.compile(r"^(--?diag|-[wW])", re.I)
DIAG_ENV = re.compile(r"^(DIAG|diag)")
N = 32
#: The recorded heads (``oracles/freesurfer-8.2.0/runs/<run>/``) for ``--heads``.
HEAD_RUNS = ("ds000005-sub-01-classic", "ds004173-sub-603309-v8")


def lia(shape: tuple[int, ...], size: float = 1.0) -> np.ndarray:
    """A coronal (LIA) grid of ``shape`` voxels of ``size`` mm centred on the origin."""
    a, b, c = (n / 2 * size for n in shape[:3])
    return np.array([[-size, 0, 0, a], [0, 0, size, -c], [0, -size, 0, b], [0, 0, 0, 1.0]])


def save(path: Path, data: np.ndarray, affine: np.ndarray) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    nib.save(nib.MGHImage(data, affine), str(path))
    return path


def with_bits(data: np.ndarray, places: list[tuple[tuple[int, int, int], int]]) -> np.ndarray:
    """``float32`` data with the given voxels set from their bit patterns (no float conversion)."""
    bits = data.astype(np.float32).view(np.uint32).copy()
    for (x, y, z), b in places:
        bits[x, y, z] = b
    return bits.view(np.float32)


def brain(rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    """The white matter and its segmentation (x from the right to the left, y from the top down,
    z from the back to the front): two hemispheres (x 2-13 and 18-29, y 2-14, z 4-27), a bridge
    between them (x 13-18, y 6-10, z 6-25), a brainstem below (x 11-20, y 17-30, z 12-21)."""
    shape = (N, N, N)
    wm = np.zeros(shape, np.uint8)
    seg = np.zeros(shape, np.int32)
    wm[2:14, 2:15, 4:28] = 110
    wm[18:30, 2:15, 4:28] = 110
    wm[13:19, 6:11, 6:26] = 110
    wm[11:21, 17:31, 12:22] = 110
    seg[2:14, 2:15, 4:28] = 41
    seg[18:30, 2:15, 4:28] = 2
    seg[1:15, 1:16, 3:29][(seg[1:15, 1:16, 3:29] == 0)] = 42
    seg[17:31, 1:16, 3:29][(seg[17:31, 1:16, 3:29] == 0)] = 3
    seg[13:16, 6:11, 6:26] = 41
    seg[16:19, 6:11, 6:26] = 2
    seg[14:18, 7:10, 8:24] = rng.choice([251, 252, 253, 254, 255], size=(4, 3, 16))
    seg[11:21, 17:31, 12:22] = 16
    seg[3:8, 10:14, 4:8] = 8
    seg[3:8, 12:14, 4:6] = 7
    seg[24:29, 10:14, 4:8] = 47
    seg[24:29, 12:14, 4:6] = 46
    # random voxels removed and added; edits, fill labels, lesions, hypointensities
    u = rng.uniform(size=shape)
    on = wm > 0
    wm[on & (u < 0.02)] = 0
    wm[on & (u > 0.99)] = 255
    wm[(~on) & (u > 0.995)] = 110
    wm[on & (u > 0.5) & (u < 0.505)] = 250
    for k, v in enumerate((200, 210, 220, 230, 240)):
        wm[on & (u > 0.6 + k * 0.004) & (u < 0.602 + k * 0.004)] = v
    wm[on & (u > 0.7) & (u < 0.705)] = 1
    wm[on & (u > 0.8) & (u < 0.803)] = rng.integers(2, 5, size=shape)[on & (u > 0.8) & (u < 0.803)]
    seg[on & (wm < 5) & (u > 0.8) & (u < 0.802)] = 25
    seg[on & (wm < 5) & (u > 0.7) & (u < 0.702)] = 77
    return wm, seg


def small(d: Path, rng: np.random.Generator) -> None:
    """The inputs in ``s``: see the module's text."""
    shape = (N, N, N)
    aff = lia(shape, 2.0)
    s = d / "s"
    wm, seg = brain(rng)
    save(s / "wm.mgz", wm, aff)
    save(s / "aseg.mgz", seg, aff)
    save(s / "aseg_uchar.mgz", seg.astype(np.uint8), aff)
    nocc = seg.copy()
    nocc[nocc >= 251] = 2
    save(s / "aseg_nocc.mgz", nocc, aff)
    onehemi = seg.copy()
    onehemi[onehemi == 41] = 2
    save(s / "aseg_onehemi.mgz", onehemi, aff)
    save(s / "empty.mgz", np.zeros(shape, np.uint8), aff)
    norm = (rng.integers(0, 12, size=shape) * 10 + (wm > 0) * 50).astype(np.uint8)
    save(s / "norm.mgz", norm, aff)
    wf = wm.astype(np.float32)
    wf[wm == 110] = 110.4
    nan = [((x, y, z), b) for (x, y, z, b) in
           ((5, 5, 10, 0x7FC00000), (6, 5, 10, 0xFFC00000), (20, 5, 10, 0x7F800000),
            (21, 5, 10, 0xFF800000), (22, 5, 10, 0x7FA00000))]  # fmt: skip
    save(s / "wm_float.mgz", with_bits(wf, nan), aff)
    save(s / "wm_2f.mgz", np.stack([wm, wm[::-1]], axis=-1), aff)
    save(s / "wm_1mm.mgz", wm, lia(shape, 1.0))
    save(s / "aseg_1mm.mgz", seg, lia(shape, 1.0))
    save(s / "wm_2.mgz", wm[14:16, 6:8, 10:12].copy(), lia((2, 2, 2), 2.0))
    save(s / "wm_1slice.mgz", wm[:, :, 16:17].copy(), lia((N, N, 1), 2.0))
    # an edited fill for -auto-man (filled later from the official output: a copy with edits)
    auto = np.zeros(shape, np.uint8)
    auto[2:14, 2:15, 4:28] = 127
    auto[18:30, 2:15, 4:28] = 255
    man = auto.copy()
    man[5:7, 5:7, 10:12] = 0
    man[22, 8, 15] = 1
    save(s / "auto.mgz", auto, aff)
    save(s / "man.mgz", man, aff)
    save(s / "man_small.mgz", man[:16, :16, :16].copy(), lia((16, 16, 16), 2.0))
    (s / "tal.xfm").write_text(
        "MNI Transform File\n% a translation to the average 305 centre\n\n"
        "Transform_Type = Linear;\nLinear_Transform =\n"
        " 1 0 0 -0.095\n 0 1 0 -16.51\n 0 0 1 9.75;\n",
        encoding="utf-8",
    )
    (s / "bad.xfm").write_text("not a transform\n", encoding="utf-8")
    ctab = fs_home_dir() / "SubCorticalMassLUT.txt"
    shutil.copy(ctab, s / "lut.txt")
    (s / "bad_lut.txt").write_text("", encoding="utf-8")
    (s / "points.dat").write_text(
        "-8 4 -2\n-8 4 6\n-4 2 2\ninfo\nnumpoints 3\nuseRealRAS 1\n", encoding="utf-8"
    )
    tr = s / "sub" / "mri" / "transforms"
    tr.mkdir(parents=True, exist_ok=True)
    (tr / "atl.m3d").write_bytes(b"\x00\x01\x02\x03 not a morph")


#: The atlas cases' volumes: 2 mm voxels, wide enough that the ventricles' start (what lies more
#: than 10 voxels inside its box) is not empty.
A = (88, 56, 60)


def morph(path: Path, nodes: np.ndarray, spacing: float, cut: int | None = None) -> None:
    """An old 3D morph file: big-endian magic number, version, extents, spacing, 256 unused bytes,
    then each node's x, y, z in mm (the first axis outermost); ``cut``: only that many bytes."""
    path.parent.mkdir(parents=True, exist_ok=True)
    head = np.array([0xABCDEF42, 1, *nodes.shape[:3]], ">u4").tobytes()
    data = head + np.array([spacing], ">f4").tobytes() + bytes(256) + nodes.astype(">f4").tobytes()
    path.write_bytes(data[:cut])


def wave(shape: tuple[int, ...], spacing: float, rng: np.random.Generator, mm: float) -> np.ndarray:
    """The nodes of a morph near the identity over ``shape`` mm: each node's own place moved by
    a smooth wave of at most ``mm``."""
    n = [int(np.ceil(s / spacing)) + 1 for s in shape]
    at = np.stack(np.meshgrid(*[np.arange(k) * spacing for k in n], indexing="ij"), axis=-1)
    f = rng.uniform(0.02, 0.08, size=(3, 3))
    ph = rng.uniform(0, 6, size=3)
    return at + mm * np.sin(np.einsum("ijkl,ml->ijkm", at, f) + ph)


def nifti(path: Path, data: np.ndarray, affine: np.ndarray) -> None:
    """A NIfTI file under a name without an extension (``mri/T1``: the program reads what it is
    from its contents)."""
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".nii")
    nib.save(nib.Nifti1Image(data, affine), str(tmp))
    tmp.rename(path)


def ventricles(d: Path, rng: np.random.Generator) -> None:
    """The inputs in ``a``: a brain of ``A`` voxels (``wm.mgz``, ``aseg.mgz``, ``tal.xfm``), a subject
    (``sub/mri/T1``, its morphs ``sub/mri/transforms/<atlas>.m3d``) and a folder that stands for
    ``$FREESURFER_HOME`` with atlases of the two ventricles (``home/average/<atlas>_<side>_ventricle
    .mgz``: five frames of bytes: the prior, the mean and deviation inside, those outside)."""
    a = d / "a"
    if (a / ".complete-v1").exists():
        return
    if a.exists():
        shutil.rmtree(a)
    aff = lia(A, 2.0)
    x, y, z = np.meshgrid(*[np.arange(n) for n in A], indexing="ij")
    wm = np.zeros(A, np.uint8)
    seg = np.zeros(A, np.int32)
    right, left = (x >= 4) & (x < 40), (x >= 48) & (x < 84)
    body = (y >= 4) & (y < 40) & (z >= 6) & (z < 54)
    bridge = (x >= 38) & (x < 50) & (y >= 16) & (y < 26) & (z >= 12) & (z < 48)
    stem = (x >= 34) & (x < 54) & (y >= 40) & (y < 54) & (z >= 22) & (z < 40)
    wm[(right | left) & body | bridge | stem] = 110
    seg[right & body] = 41
    seg[left & body] = 2
    seg[bridge] = np.where(x[bridge] < 44, 41, 2)
    core = (abs(x - 43.5) < 3) & bridge
    seg[core] = rng.choice([251, 252, 253, 254, 255], size=int(core.sum()))
    seg[stem] = 16
    # the ventricles: two bent tubes; some of the fill missing in and around them
    vent = {}
    for side, cx, lab in (("right", 24.0, 43), ("left", 64.0, 4)):
        c = cx + 2 * np.sin(z / 8.0 + rng.uniform(0, 6))
        vent[side] = ((x - c) / 11) ** 2 + ((y - 22) / 13) ** 2 + ((z - 30) / 20) ** 2 < 1
        seg[vent[side]] = lab
        wm[vent[side] & (rng.uniform(size=A) < 0.7)] = 0
    wm[(wm > 0) & (rng.uniform(size=A) < 0.02)] = 0
    save(a / "wm.mgz", wm, aff)
    save(a / "aseg.mgz", seg, aff)
    shutil.copy(d / "s" / "tal.xfm", a / "tal.xfm")
    both = vent["right"] | vent["left"]
    t1 = np.where(both, 30, 105) + rng.normal(0, 12, size=A)
    t1 = np.clip(np.rint(t1), 0, 255).astype(np.uint8)
    nifti(a / "sub" / "mri" / "T1", t1, aff)
    nifti(a / "fsub" / "mri" / "T1", t1.astype(np.float32) + 0.25, aff)
    nifti(a / "ssub" / "mri" / "T1", t1[:60, :50, :40].copy(), aff)
    nifti(a / "bsub" / "mri" / "T1", np.pad(t1, ((0, 4), (0, 2), (0, 3))), aff)
    avg = a / "home" / "average"

    def atlas(name: str, prior: dict[str, np.ndarray], stats: tuple[int, int, int, int]) -> None:
        for side in ("left", "right"):
            f = np.zeros((*A, 5), np.uint8)
            f[..., 0] = prior[side]
            for k, v in enumerate(stats):
                f[..., k + 1] = np.clip(v + rng.integers(-2, 3, size=A) * (v > 4), 0, 255)
            save(avg / f"{name}_{side}_ventricle.mgz", f, aff)

    def blur(m: np.ndarray, n: int, top: float) -> np.ndarray:
        f = m.astype(np.float64)
        for _ in range(n):
            for ax in range(3):
                f = (np.roll(f, 1, ax) + 2 * f + np.roll(f, -1, ax)) / 4
        return np.rint(f * top).astype(np.uint8)

    atlas("atl", {s: blur(m, 3, 100) for s, m in vent.items()}, (30, 12, 105, 14))
    # a prior everywhere, small deviations (0: taken as 1), percentages above 100
    atlas("wide", {s: np.maximum(blur(m, 6, 140), 20) for s, m in vent.items()}, (40, 0, 90, 3))
    atlas("low", {s: blur(m, 3, 60) for s, m in vent.items()}, (30, 40, 60, 40))
    for side in ("left", "right"):
        one = nib.load(str(avg / f"atl_{side}_ventricle.mgz"))
        data = np.asarray(one.dataobj)
        save(avg / f"flt_{side}_ventricle.mgz", data.astype(np.float32), aff)
        save(avg / f"int_{side}_ventricle.mgz", data.astype(np.int32), aff)
        save(avg / f"small_{side}_ventricle.mgz", data[:60, :40, :44].copy(), aff)
        save(avg / f"four_{side}_ventricle.mgz", data[..., :4].copy(), aff)
    mm = tuple(2.0 * n for n in A)
    for sub in ("sub", "fsub", "ssub", "bsub"):
        t = a / sub / "mri" / "transforms"
        for k, name in enumerate(("atl", "wide", "low", "flt", "int", "small", "four", "noatlas")):
            morph(
                t / f"{name}.m3d",
                wave(mm, (8.0, 5.0, 16.0)[k % 3], rng, 2.5),
                (8.0, 5.0, 16.0)[k % 3],
            )
    t = a / "sub" / "mri" / "transforms"
    odd = wave(mm, 8.0, rng, 30.0)
    odd[2, 3, 1] = (np.nan, 10, 10)
    odd[3, 3, 3] = (np.inf, 10, 10)
    odd[5, 2, 4] = (10, -np.inf, 10)
    odd[6, 2, 4] = (1e30, -1e30, 7)
    near = wave(mm, 8.0, rng, 1.0)
    for name, nodes, sp, cut in (
        ("odd", odd, 8.0, None),
        ("coarse", near[:4, :3, :2], 8.0, None),
        ("one", near[2:3, 2:3, 2:3], 8.0, None),
        ("still", near, 0.0, None),
        ("back", near, -8.0, None),
        ("short", near[:3, :3, :3], 8.0, 280 + 12 * 20 + 6),
        ("headonly", near[:2, :2, :2], 8.0, 280),
        ("nonodes", near[:0], 8.0, None),
    ):
        morph(t / f"{name}.m3d", nodes, sp, cut)
        for side in ("left", "right"):
            shutil.copy(avg / f"atl_{side}_ventricle.mgz", avg / f"{name}_{side}_ventricle.mgz")
    neg = (t / "coarse.m3d").read_bytes()
    (t / "minus.m3d").write_bytes(neg[:8] + (-4 & 0xFFFFFFFF).to_bytes(4, "big") + neg[12:])
    (a / ".complete-v1").write_text("complete\n", encoding="utf-8")


def fs_home_dir() -> Path:
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    return ws / FS_HOME


def official() -> Path:
    return fs_home_dir() / "bin" / "mri_fill"


def base_env(home: Path) -> dict[str, str]:
    exe = official()
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "HOME": str(home), "USER": "probe",
           "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    return env


def inputs(ws: Path, seed: int) -> Path:
    """The inputs of ``seed`` (written once: a marker file says they are complete)."""
    d = ws / "oracles" / "inputs" / "fs-fill-prog" / str(seed)
    done = d / ".complete-v1"
    if not done.exists():
        if d.exists():
            shutil.rmtree(d)
        small(d, np.random.default_rng(seed))
        done.write_text("complete\n", encoding="utf-8")
    ventricles(d, np.random.default_rng(seed + 1000))
    return d


@dataclass
class Case:
    """A command line, the input folder whose files the case's folder holds, the variables it
    adds, whether that folder is made read-only."""

    args: list[str]
    folder: str = "s"
    env: dict[str, str] = field(default_factory=dict)
    readonly: bool = False


SEG = ["-segmentation", "aseg.mgz"]
IO = ["wm.mgz", "out.mgz"]


def cases() -> list[Case]:
    c: list[Case] = [
        # the command line
        Case([]),
        Case(["wm.mgz"]),
        Case([*IO, "extra.mgz"]),
        Case(["--help"]),
        Case(["--usage"]),
        Case(["-help"]),
        Case(["-u"]),
        Case(["-?"]),
        Case(["-h"]),
        Case(["--version"]),
        Case(["-version"]),
        Case(["--all-info"]),
        Case(["--version", *IO]),
        Case(["-zzz", *IO]),
        Case(["-", *IO]),
        Case(["missing.mgz", "out.mgz"]),
        Case([*SEG[:1], "missing.mgz", *IO]),
        Case(["-xform", "missing.xfm", *IO]),
        Case(["-xform", "bad.xfm", *IO]),
        Case(["-ctab", "missing.txt", *IO]),
        Case(["-ctab", "bad_lut.txt", *IO]),
        Case([*SEG, "wm.mgz", "nodir/out.mgz"]),
        Case([*SEG, *IO], readonly=True),
        Case(["-a", "nodir/log.txt", *IO]),
        Case(["-T", "x", *IO]),
        # options without their values (each as the last argument)
        *(
            Case([o])
            for o in (
                "-rval",
                "-lval",
                "-fillven",
                "-segmentation",
                "-topofix",
                "-xform",
                "-ctab",
                "-T",
                "-F",
                "-a",
                "-L",
                "-atlas",
            )
        ),
        Case(["-lh", "1", "2"]),
        Case(["-CV", "1"]),
        Case(["-P", "1", "2"]),
        Case(["-atlas", "atl"]),
        Case(["-auto-man", "auto.mgz", "man.mgz"]),
        Case(["-auto-man", "auto.mgz"]),
        Case(["-pointset", "wm.mgz"]),
        # the segmentation's path
        Case([*SEG, *IO]),
        Case(["-segmentation", "aseg_uchar.mgz", *IO]),
        Case(["-segmentation", "aseg_nocc.mgz", *IO]),
        Case(["-segmentation", "aseg_onehemi.mgz", *IO]),
        Case(["-segmentation", "empty.mgz", *IO]),
        Case([*SEG, "-ctab", "lut.txt", *IO]),
        Case([*SEG, "-a", "cut.log", "-L", "cc.txt", *IO]),
        Case([*SEG, "-xform", "tal.xfm", *IO]),
        Case([*SEG, "-xform", "tal.xfm", *IO], env={"NO_AVERAGE305": "1"}),
        Case([*SEG, "-lhonly", *IO]),
        Case([*SEG, "-rhonly", *IO]),
        Case([*SEG, "-lhonly", "-rhonly", *IO]),
        Case([*SEG, "-rval", "100", "-lval", "200", *IO]),
        Case([*SEG, "-rval", "300", *IO]),
        Case([*SEG, "-topofix", "norm.mgz", *IO]),
        Case([*SEG, "-topofix", "missing.mgz", *IO]),
        Case([*SEG, "-auto-man", "auto.mgz", "man.mgz", "edits.txt", *IO]),
        Case([*SEG, "-auto-man", "auto.mgz", "man.mgz", "nofile", *IO]),
        Case([*SEG, "-auto-man", "auto.mgz", "man.mgz", "edits.txt", "-no-auto-man", *IO]),
        Case([*SEG, "-auto-man", "auto.mgz", "man_small.mgz", "edits.txt", *IO]),
        Case([*SEG, "-auto-man", "auto.mgz", "man.mgz", "nodir/e.txt", *IO]),
        Case([*SEG, "-F", "3", *IO]),
        Case([*SEG, "-D", *IO]),
        Case([*SEG, "-ccmask", *IO]),
        Case([*SEG, "-fillven", "1", *IO]),
        Case([*SEG, "-T", "3", *IO]),
        Case([*SEG, "-C", "0", "10", "6", *IO]),
        Case([*SEG, "-C", "0", "10", "600", *IO]),
        Case([*SEG, "-CV", "14", "8", "16", *IO]),
        Case([*SEG, "-CV", "14", "8", "40", *IO]),
        Case([*SEG, "-lh", "-18", "10", "6", "-rh", "18", "10", "6", *IO]),
        Case([*SEG, "-lhv", "23", "8", "16", "-rhv", "6", "8", "16", *IO]),
        Case([*SEG, "-lhv", "40", "8", "16", *IO]),
        Case([*SEG, "-atlas", "atl", "sub", *IO], env={"SUBJECTS_DIR": "."}),
        Case([*SEG, "-atlas", "missing", "sub", *IO], env={"SUBJECTS_DIR": "."}),
        Case(["-segmentation", "aseg_1mm.mgz", "wm_1mm.mgz", "out.mgz"]),
        Case([*SEG, "wm_float.mgz", "out.mgz"]),
        Case([*SEG, "wm_float.mgz", "out.mgz"], env={"FS_LEAVE_NANS": "1"}),
        Case([*SEG, "wm_2f.mgz", "out.mgz"]),
        Case([*SEG, "wm.mgz", "out.nii.gz"]),
        # without a segmentation
        Case(IO),
        Case(["-xform", "tal.xfm", *IO]),
        Case(["-ccmask", *IO]),
        Case(["-C", "0", "10", "6", "-P", "0", "40", "0", *IO]),
        Case(["-CV", "14", "8", "16", "-PV", "15", "20", "17", *IO]),
        Case(["-PV", "15", "60", "17", *IO]),
        Case(["-P", "0", "-500", "0", *IO]),
        Case(["-lhonly", *IO]),
        Case(["-rhonly", *IO]),
        Case(["-T", "0", *IO]),
        Case(["-D", "-a", "cut.log", "-L", "cc.txt", *IO]),
        Case(["-F", "5", *IO]),
        Case(["wm_1mm.mgz", "out.mgz"]),
        Case(["empty.mgz", "out.mgz"]),
        Case(["wm_2.mgz", "out.mgz"]),
        # -fillonly, -findrhv, -pointset
        Case(["-fillonly", *IO]),
        Case(["-fillonly", "-rhv", "6", "8", "16", *IO]),
        Case(["-fillonly", "-lhv", "23", "8", "16", "-lval", "300", *IO]),
        Case(["-fillonly", "-rhv", "6", "8", "16", "wm_1slice.mgz", "out.mgz"]),
        Case(["-findrhv", "-fillonly", *IO]),
        Case(["-findlhv", "-fillonly", "empty.mgz", "out.mgz"]),
        Case(["-pointset", "wm.mgz", "pts.mgz"]),
        Case(["-pointset", "wm.mgz", "pts.mgz", "points.dat"]),
        Case(["-pointset", "wm.mgz", "pts.mgz", "missing.dat"]),
        Case(["-pointset", "missing.mgz", "pts.mgz", "points.dat"]),
    ]
    # -atlas: the ventricles filled from an atlas
    env = {"SUBJECTS_DIR": ".", "FREESURFER_HOME": "home"}
    at = [*SEG, "-xform", "tal.xfm"]
    c += [
        Case([*at, "-atlas", name, sub, *more, *IO], folder="a", env={**env, **extra})
        for name, sub, more, extra in (
            ("atl", "sub", [], {}),
            ("wide", "sub", [], {}),
            ("low", "sub", [], {}),
            ("odd", "sub", [], {}),
            ("coarse", "sub", [], {}),
            ("one", "sub", [], {}),
            ("still", "sub", [], {}),
            ("back", "sub", [], {}),
            ("atl", "sub", ["-lval", "300"], {}),
            ("atl", "sub", ["-lval", "7", "-rval", "7"], {}),
            ("atl", "sub", ["-lval", "3", "-rval", "4"], {}),
            ("atl", "sub", ["-lhonly"], {}),
            ("atl", "sub", ["-rhonly"], {}),
            ("atl", "sub", ["-CV", "30", "20", "30"], {}),
            ("atl", "sub", ["-a", "cut.log", "-ccmask"], {}),
            # what cannot be read, or does not fit
            ("missing", "sub", [], {}),
            ("noatlas", "sub", [], {}),
            ("atl", "nosub", [], {}),
            ("short", "sub", [], {}),
            ("headonly", "sub", [], {}),
            ("nonodes", "sub", [], {}),
            ("minus", "sub", [], {}),
            ("flt", "sub", [], {}),
            ("int", "sub", [], {}),
            ("small", "sub", [], {}),
            ("four", "sub", [], {}),
            ("atl", "fsub", [], {}),
            ("atl", "ssub", [], {}),
            ("atl", "bsub", [], {}),
            ("x" * 1100, "sub", [], {}),
            ("atl", "y" * 1100, [], {}),
            ("atl", "sub", [], {"FREESURFER_HOME": "home/" * 300}),
            ("atl", "sub", [], {"FREESURFER_HOME": "home/../" * 124 + "home"}),
        )
    ]
    c += [
        Case(
            [
                "-xform",
                "tal.xfm",
                "-CV",
                "44",
                "20",
                "30",
                "-PV",
                "44",
                "46",
                "31",
                "-atlas",
                name,
                "sub",
                *more,
                *IO,
            ],
            folder="a",
            env=env,
        )
        for name, more in (("atl", []), ("wide", ["-T", "3"]))
    ]
    c += [
        Case([*at, "-atlas", "atl", "sub", *IO], folder="a", env=env, readonly=True),
        Case(["-atlas", "atl", "sub", *at, *IO], folder="a", env={"SUBJECTS_DIR": "."}),
    ]
    # the hole filling with a threshold no window reaches (27 and more): it ends once the box is full; fill values
    # that a byte does not keep, and values below 5 (what never ends, FS-1296, is not run)
    c += [
        Case([*more, *IO])
        for more in (
            ["-T", "26"],
            ["-T", "27"],
            ["-T", "100", "-xform", "tal.xfm", "-ccmask"],
            ["-T", "40", "-fillonly", "-rhv", "6", "8", "16"],
            ["-T", "27", "-lval", "0"],
            ["-T", "27", "-lval", "256", "-rval", "512"],
            ["-lval", "0", "-rval", "0"],
            ["-lval", "3", "-rval", "4"],
            ["-lval", "258", "-rval", "260"],
            ["-lval", "-252", "-rval", "-253"],
            ["-lval", "256"],
        )
    ]
    return c


def heads(ws: Path) -> tuple[Path, list[Case]]:
    """The recorded heads: for each run a folder with its ``wm.mgz``, ``aseg.presurf.mgz``,
    ``norm.mgz``, ``filled.mgz`` (and an edited copy), ``transforms/talairach.lta`` and the colour
    table; options recon-all does not give."""
    root = ws / "oracles" / "inputs" / "fs-fill-prog" / "heads"
    out: list[Case] = []
    for run in HEAD_RUNS:
        subjects = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects"
        rec = next(p for p in sorted(subjects.iterdir()) if p.name != "fsaverage") / "mri"
        m = root / run
        done = m / ".complete-v1"
        if not done.exists():
            if m.exists():
                shutil.rmtree(m)
            (m / "transforms").mkdir(parents=True)
            for f in ("wm.mgz", "aseg.presurf.mgz", "norm.mgz", "filled.mgz"):
                shutil.copy(rec / f, m)
            shutil.copy(rec / "transforms" / "talairach.lta", m / "transforms")
            shutil.copy(fs_home_dir() / "SubCorticalMassLUT.txt", m / "lut.txt")
            img = nib.load(str(m / "filled.mgz"))
            data = np.asarray(img.dataobj).copy()
            data[120:124, 100:104, 120:124] = 0
            data[60, 110, 128] = 255
            nib.save(nib.MGHImage(data, img.affine, img.header), str(m / "filled_edit.mgz"))
            done.write_text("complete\n", encoding="utf-8")
        x = ["-xform", "transforms/talairach.lta"]
        sg = ["-segmentation", "aseg.presurf.mgz"]
        io = ["wm.mgz", "out.mgz"]
        out += [
            Case([*x, *io], folder=run),
            Case([*x, "-ccmask", "-T", "3", *io], folder=run),
            Case([*x, *sg, "-topofix", "norm.mgz", *io], folder=run),
            Case([*x, *sg, "-lhonly", *io], folder=run),
            Case([*x, *sg, "-rhonly", "-rval", "120", *io], folder=run),
            Case(
                [
                    *x,
                    "-C",
                    "0",
                    "-20",
                    "18",
                    "-P",
                    "-2",
                    "-15",
                    "-17",
                    "-a",
                    "cut.log",
                    "-L",
                    "cc.txt",
                    "-D",
                    *io,
                ],
                folder=run,
            ),
            Case([*x, "-CV", "128", "110", "128", *io], folder=run),
            Case([*x, "-fillonly", "-rhv", "100", "120", "128", *io], folder=run),
            Case(
                [
                    *x,
                    *sg,
                    "-auto-man",
                    "filled.mgz",
                    "filled_edit.mgz",
                    "edits.txt",
                    "-ctab",
                    "lut.txt",
                    *io,
                ],
                folder=run,
            ),
        ]
    env = {"SUBJECTS_DIR": ".", "FREESURFER_HOME": "home"}
    for run in HEAD_RUNS:
        name = head_atlas(ws, root, run)
        x = ["-xform", "transforms/talairach.lta", "-atlas", "own", "sub"]
        out += [
            Case([*x, "-segmentation", "aseg.presurf.mgz", *io], folder=name, env=env),
            Case([*x, *io], folder=name, env=env),
        ]
    for run in HEAD_RUNS:  # the hole filling's threshold beyond what a window holds
        x = ["-xform", "transforms/talairach.lta"]
        out += [
            Case([*x, "-fillven", "1", "-T", "100", *io], folder=run),
            Case([*x, "-T", "27", "-lval", "258", "-rval", "0", *io], folder=run),
        ]
    return root, out


def pockets(s: Path, d: Path) -> None:
    """``p``: ``s``'s white matter made whole, and a segmentation in which single voxels of one side
    lie inside the other, joined to their own side at an edge only; a morph that reads."""
    d.mkdir(parents=True)
    shutil.copy(s / "norm.mgz", d)
    img = nib.load(str(s / "wm.mgz"))
    wm = np.asarray(img.dataobj).copy()
    for x, y, z in ((13, 6, 6), (2, 2, 4), (18, 2, 4)):
        wm[x : x + (6 if x == 13 else 12), y : y + (5 if x == 13 else 13), z : 32 - z] = 110
    save(d / "wm.mgz", wm, img.affine)
    seg = np.asarray(nib.load(str(s / "aseg_nocc.mgz")).dataobj).copy()
    on = wm[:, 2:15, 4:28] > 5
    seg[2:16, 2:15, 4:28] = np.where(on[2:16], 41, 0)
    seg[16:30, 2:15, 4:28] = np.where(on[16:30], 2, 0)
    for z in (9, 12, 20):
        seg[15, 9, z] = seg[14, 8, z] = 2
    seg[14, 8, 20:22] = seg[13, 7, 20] = 2
    seg[16, 8, 15] = seg[17, 7, 15] = 41
    save(d / "aseg.mgz", seg, img.affine)
    old_morph(d / "sub" / "mri" / "transforms" / "atl.m3d", 8)


def old_morph(path: Path, nodes: int) -> None:
    """An old-style 3D morph: nodes every 10 mm, each up to 1.3 mm from where it was."""
    path.parent.mkdir(parents=True, exist_ok=True)
    i, j, k = np.meshgrid(*[np.arange(nodes)] * 3, indexing="ij")
    at = np.stack([i, j, k], -1) * 10.0
    # polynomials, no sines: the same file on every machine
    bend = lambda t: (t % 7 - 3.0) / 3  # noqa: E731
    at += np.stack([1.3 * bend(j), 1.1 * bend(k), 0.9 * bend(i)], -1)
    head = struct.pack(">I4if", 0xABCDEF42, 1, nodes, nodes, nodes, 10.0)
    path.write_bytes(head + bytes(256) + at.astype(">f4").tobytes())


def cor_folder(d: Path, data: np.ndarray, like: str) -> None:
    """A volume of 256^3 bytes as a folder of COR files (``-atlas`` reads the subject's ``mri/T1``)."""
    d.mkdir(parents=True)
    for z in range(256):
        (d / f"COR-{z + 1:03d}").write_bytes(data[:, :, z].astype(np.uint8).tobytes(order="F"))
    (d / "COR-.info").write_text(like, encoding="utf-8")


def cor_info(affine: np.ndarray) -> str:
    c = affine @ np.array([128, 128, 128, 1.0])
    axis = [affine[:3, k] / np.linalg.norm(affine[:3, k]) for k in range(3)]
    return (
        "imnr0 1\nimnr1 256\nptype 2\nx 256\ny 256\nfov 0.256000\nthick 0.001000\npsiz 0.001000\n"
        "locatn 0.000000\nstrtx -0.128000\nendx 0.128000\nstrty -0.128000\nendy 0.128000\n"
        "strtz -0.128000\nendz 0.128000\ntr 0.000000\nte 0.000000\nti 0.000000\nflip angle 0.000000\n"
        "ras_good_flag 1\n"
        + "".join(f"{n}_ras {v[0]:f} {v[1]:f} {v[2]:f}\n" for n, v in zip("xyzc", [*axis, c[:3]], strict=True))
    )  # fmt: skip


def atlas_folder(rec: Path, d: Path) -> None:
    """A recorded head with an atlas of its own ventricles: per side five frames of bytes (the
    prior in percent; the mean and spread of the intensities inside and outside), and ``one``, an
    atlas of a single frame."""
    from scipy import ndimage

    (d / "transforms").mkdir(parents=True)
    for f in ("wm.mgz", "aseg.presurf.mgz"):
        shutil.copy(rec / f, d)
    shutil.copy(rec / "transforms" / "talairach.lta", d / "transforms")
    seg = nib.load(str(d / "aseg.presurf.mgz"))
    labels = np.asarray(seg.dataobj)
    g = np.indices(labels.shape).astype(np.float32)
    for side, own in (("left", (4, 5)), ("right", (43, 44))):
        inside = np.isin(labels, own).astype(np.float32)
        prior = np.clip(np.rint(ndimage.uniform_filter(inside, 5) * 130), 0, 99)
        frames = [prior, 30 + g[0] / 16, np.full(labels.shape, 12.0), 95 + g[1] / 32, 18 + g[2] / 64]  # fmt: skip
        save(d / f"atl_{side}_ventricle.mgz", np.stack(frames, -1).astype(np.uint8), seg.affine)
    save(d / "one_left_ventricle.mgz", frames[0].astype(np.uint8), seg.affine)
    norm = np.asarray(nib.load(str(rec / "norm.mgz")).dataobj)
    cor_folder(d / "sub" / "mri" / "T1", norm, cor_info(seg.affine))
    # the morph's name goes up from this folder, so it must be there; a file in it, so that the cache's key sees it
    (d / "sub" / "mri" / "transforms").mkdir()
    (d / "sub" / "mri" / "transforms" / "note.txt").write_text("the morph lies elsewhere\n")
    for name in ("atl", "one"):
        old_morph(d / f"{name}.m3d", 29)


def more(ws: Path, seed: int) -> list[tuple[Path, Case]]:
    """The cases of ``--more``: a seed's pockets, and the atlas on one recorded head."""
    root = ws / "oracles" / "inputs" / "fs-fill-prog" / "more"
    here = root / str(seed)
    if not (here / ".complete-v1").exists():
        shutil.rmtree(here, ignore_errors=True)
        pockets(inputs(ws, seed) / "s", here / "p")
        (here / ".complete-v1").write_text("complete\n", encoding="utf-8")
    run = HEAD_RUNS[0]
    head = root / run
    if not (head / ".complete-v1").exists():
        shutil.rmtree(head, ignore_errors=True)
        subjects = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects"
        rec = next(p for p in sorted(subjects.iterdir()) if p.name != "fsaverage") / "mri"
        atlas_folder(rec, head / "a")
        (head / ".complete-v1").write_text("complete\n", encoding="utf-8")
    # one name for the morph (below the subject) and the volumes (below $FREESURFER_HOME/average): up to the root, then down
    up = "/".join([".."] * 24)
    atl, one = (f"{up}{head / 'a' / n}" for n in ("atl", "one"))
    x = ["-xform", "transforms/talairach.lta"]
    sg = ["-segmentation", "aseg.presurf.mgz"]
    sub = {"SUBJECTS_DIR": "."}
    small = [
        Case([*SEG, "-topofix", "norm.mgz", *IO], folder="p"),
        Case([*SEG, "-rval", "100", "-lval", "100", "-topofix", "norm.mgz", *IO], folder="p"),
        Case([*SEG, "-rval", "300", "-topofix", "norm.mgz", *IO], folder="p"),
        Case(["-topofix", "norm.mgz", *IO], folder="p"),
        Case([*SEG, "-atlas", "atl", "sub", *IO], folder="p", env=sub),
    ]
    large = [
        Case([*x, *sg, "-atlas", atl, "sub", *IO], folder="a", env=sub),
        Case([*x, *sg, "-atlas", atl, "sub", "-lval", "120", "-rval", "130", *IO], folder="a", env=sub),
        Case([*x, *sg, "-atlas", atl, "sub", "-topofix", "sub/mri/T1", *IO], folder="a", env=sub),
        Case([*x, "-atlas", atl, "sub", *IO], folder="a", env=sub),
        Case([*x, *sg, "-atlas", one, "sub", *IO], folder="a", env=sub),
        Case([*x, *sg, "-lhonly", "-atlas", atl, "sub", *IO], folder="a", env=sub),
    ]  # fmt: skip
    return [(here, c) for c in small] + [(head, c) for c in large]


def head_atlas(ws: Path, root: Path, run: str) -> str:
    """A head with an atlas of its ventricles made from its own segmentation (blurred, moved by a
    morph's inverse only as far as the morph is near the identity) and its T1 as a COR folder."""
    name = f"{run}-atlas"
    m = root / name
    if (m / ".complete-v1").exists():
        return name
    if m.exists():
        shutil.rmtree(m)
    shutil.copytree(root / run, m, ignore=shutil.ignore_patterns(".complete*", "filled*"))
    subjects = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects"
    rec = next(p for p in sorted(subjects.iterdir()) if p.name != "fsaverage") / "mri"
    t1 = m / "sub" / "mri" / "T1"
    t1.mkdir(parents=True)
    env = base_env(m)
    subprocess.run(
        ["mri_convert", "--out_type", "cor", str(rec / "T1.mgz"), str(t1)],
        env=env, cwd=m, check=True, capture_output=True,
    )  # fmt: skip
    rng = np.random.default_rng(8)
    seg = nib.load(str(m / "aseg.presurf.mgz"))
    lab = np.asarray(seg.dataobj)
    for side, labels in (("left", (4, 5)), ("right", (43, 44))):
        f = np.isin(lab, labels).astype(np.float32)
        for _ in range(4):
            for ax in range(3):
                f = (np.roll(f, 1, ax) + 2 * f + np.roll(f, -1, ax)) / 4
        out = np.zeros((*lab.shape, 5), np.uint8)
        out[..., 0] = np.rint(f * 100)
        for k, v in enumerate((30, 15, 95, 25)):
            out[..., k + 1] = v + rng.integers(-3, 4, size=lab.shape, dtype=np.int16)
        save(m / "home" / "average" / f"own_{side}_ventricle.mgz", out, seg.affine)
    morph(t1.parent / "transforms" / "own.m3d", wave(lab.shape, 8.0, rng, 1.5), 8.0)
    (m / ".complete-v1").write_text("complete\n", encoding="utf-8")
    return name


def mask(text: str, port: bool, folder: Path) -> str:
    """The messages without what differs between the sides: the time and the kernel (``--all-info``'s
    report), the fill's time, the case's folder, the candidate's notices."""
    text = STAMP.sub(r"\1: <now>", text)
    text = TOOK.sub("filling took <t> minutes", text)
    text = text.replace(str(folder), "<folder>")
    if port:
        # the notices follow at the end, also after a line cut short by a crash
        text = re.sub(r"larmorx: upstream defect [^\n]*\n", "", text)
    return text


def status(code: int | None) -> int | None:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``;
    ``None`` for a run stopped at its time limit."""
    if code is None:
        return None
    return 128 - code if code < 0 else code


def notices(text: str) -> list[str]:
    return sorted({m.group(1) for m in re.finditer(r"larmorx: upstream defect (\S+) ", text)})


def listing(folder: Path) -> dict[str, tuple[int, int]]:
    return {
        str(p.relative_to(folder)): (p.stat().st_size, p.stat().st_mtime_ns)
        for p in sorted(folder.rglob("*"))
        if p.is_file()
    }


def written(folder: Path, before: dict[str, tuple[int, int]]) -> dict[str, Path]:
    """The files the run made or changed."""
    return {k: folder / k for k, v in listing(folder).items() if before.get(k) != v}


def prepare(src: Path, d: Path, case: Case) -> dict[str, tuple[int, int]]:
    if d.exists():
        unlock(d)
        shutil.rmtree(d)
    shutil.copytree(src / case.folder, d)
    for p in d.glob(".complete*"):
        p.unlink()
    before = listing(d)
    if case.readonly:
        d.chmod(stat.S_IRUSR | stat.S_IXUSR | stat.S_IRGRP | stat.S_IXGRP)
    return before


def unlock(d: Path) -> None:
    d.chmod(0o755)
    for p in d.rglob("*"):
        if p.is_dir():
            p.chmod(0o755)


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
        if "SUBJECTS_DIR" in case.env:
            e["SUBJECTS_DIR"] = str(d) if case.folder == "s" else "."
        if side == "official":
            given = sorted(p for p in d.rglob("*") if p.is_file())
            refuse(case.args, e)
            done = oracle_cache.run(
                ["mri_fill", *case.args],
                env=e,
                cwd=d,
                outputs=[d],
                policy=POLICY.but_never(LOCKED if case.readonly else ""),
                timeout=900,
                runner=runner,
                inputs=given,
            )
            out = (status(done.returncode), done.stdout, done.stderr)
        else:
            p = subprocess.run(
                [*(w.replace("{mode}", side) for w in candidate), *case.args],
                env=e,
                cwd=d,
                capture_output=True,
                text=True,
                errors="surrogateescape",
                timeout=900,
            )
            out = (p.returncode, p.stdout, p.stderr)
        unlock(d)
        sides[side] = (*out, d, before)
    oc, oo, oe, od, ob = sides["official"]
    row: dict = {"case": i, "args": case.args, "folder": case.folder, "env": case.env,
                 "official_exit": oc}  # fmt: skip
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
    for side in (*modes, "official"):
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
            out[side] = ("fix-identical" if not r["differ"] else
                         ("fix-explained" if r["notices"] else "fix-unexplained"))  # fmt: skip
    return out


def run(
    seed: int,
    candidate: list[str],
    *,
    modes: tuple[str, ...] = ("reproduce", "fix"),
    only: str | None = None,
    jobs: int = 4,
    with_heads: bool = False,
    with_more: bool = False,
    skip: frozenset[str] = NOT_COMPARABLE,
    tag: str = "candidate",
) -> dict:
    """Every case of ``seed``: the official program against ``candidate`` in each of ``modes``
    (the first is the one that must give FreeSurfer's results); the counts and each case's row."""
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    work = ws / "oracles" / "inputs" / "fs-fill-prog" / f"work-{tag}-{seed}"
    work.mkdir(parents=True, exist_ok=True)
    env = base_env(work)
    src = inputs(ws, seed)
    todo = [(i, c, src) for i, c in enumerate(cases())]
    if with_heads:
        hsrc, hcases = heads(ws)
        todo += [(1000 + i, c, hsrc) for i, c in enumerate(hcases)]
    if with_more:
        todo += [(2000 + i, c, s) for i, (s, c) in enumerate(more(ws, seed))]
    keep = {int(x) for x in only.split(",")} if only else None
    todo = [t for t in todo if keep is None or t[0] in keep]
    ctx = fsfiles.Context(any_directory=True)
    verdicts: Counter = Counter()
    rows = []
    with concurrent.futures.ThreadPoolExecutor(max(1, jobs)) as pool:
        futures = {
            pool.submit(run_case, i, c, s, work, env, candidate, modes, ctx, "fs-fill-prog"): i
            for i, c, s in todo
        }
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
                    print(f"  {m}: {row['args']} {row[m]['differ']}\n  "
                              f"{row[m].get('tails')}", flush=True)  # fmt: skip
    rows.sort(key=lambda r: r["case"])
    return {"seed": seed, "cases": len(rows), "verdicts": dict(verdicts), "rows": rows}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--candidate", required=True, help="the command line; {mode} is replaced")
    ap.add_argument(
        "--only", help="comma-separated case numbers (the heads' from 1000, --more's from 2000)"
    )
    ap.add_argument("--jobs", type=int, default=4, help="cases run at once")
    ap.add_argument("--heads", action="store_true", help="add the recorded heads' cases")
    ap.add_argument(
        "--more", action="store_true", help="add -topofix's and -atlas's cases (from 2000)"
    )
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    os.environ.pop("FSLDIR", None)
    summary = run(
        a.seed, a.candidate.split(), only=a.only, jobs=a.jobs, with_heads=a.heads, with_more=a.more
    )
    print(json.dumps({k: v for k, v in summary.items() if k != "rows"}, indent=1))
    if a.json:
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    v = summary["verdicts"]
    return 1 if v.get("different", 0) + v.get("fix-unexplained", 0) else 0


if __name__ == "__main__":
    raise SystemExit(main())
