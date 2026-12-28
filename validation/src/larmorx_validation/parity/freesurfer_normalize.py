# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_normalize`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_normalize.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`):
heads of white matter, grey matter and fluid under a slow change of brightness, of every type and several
voxel sizes, tall enough for the one-dimensional normalisation or not, with segmentations, masks and
control points. The minutes of ``3D bias adjustment took`` and the time stamps are masked, and so is the
number that FreeSurfer reads from outside its histogram (FS-597: a negative bin). No run is stored in the
oracle-output cache: the key does not hold the folder's files.
"""

from __future__ import annotations

import re
import struct
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_gca import gca
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    compare_lines,
    compare_recorded,
    folder,
    logged_calls,
    times_on_threads,
    written_by_options,
)
from larmorx_validation.parity.freesurfer_mask import lta
from larmorx_validation.parity.freesurfer_morph import morph
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-normalize"
PROGRAM = "mri_normalize"
#: The defects by which FreeSurfer answers from memory that is not the file's (or crashes on it).
MEMORY = ("FS-52", "FS-53", "FS-54", "FS-167", "FS-540", "FS-588", "FS-589", "FS-591", "FS-593", "FS-597", "FS-600",
          "FS-601", "FS-940", "FS-1014", "FS-1016", "FS-1017")  # fmt: skip


def mask(text: str) -> str:
    """The time taken, the time stamp of ``--all-info``, the count of FS-595's message and the value of a
    bin before the histogram's first (FS-597) hidden."""
    text = re.sub(r"(VmPeak +)\d+", r"\1*", text)
    text = re.sub(r"adjustment took \d+ minutes and \d+ seconds", "adjustment took *", text)
    text = re.sub(r"!!!!! -?\d+ control points rejected", "!!!!! * control points rejected", text)
    text = re.sub(r"(peak|valley) at +[^ ]+ \((-\d+)\)", r"\1 at * (\2)", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def radius(shape: tuple[int, ...], rng: np.random.Generator) -> np.ndarray:
    """How far each voxel lies from the head's middle (1: the volume's sides), with bumps."""
    at = [np.linspace(-1, 1, n) if n > 1 else np.zeros(1) for n in shape]
    x, y, z = np.meshgrid(*at, indexing="ij")
    bumps = sum(
        rng.uniform(0, 0.08) * np.sin(rng.uniform(2, 9) * a + rng.uniform(0, 6)) for a in (x, y, z)
    )
    return np.sqrt(x * x + y * y + z * z) + bumps


def head(rng: np.random.Generator, shape: tuple[int, ...]) -> tuple[np.ndarray, np.ndarray]:
    """A head's intensities and its labels: white matter (2 and 41) inside grey matter (3, 42) inside
    fluid (24), a dark rim, brighter or darker towards one side, noise, some blocks of other brightness."""
    r = radius(shape, rng)
    white, grey = rng.uniform(0.35, 0.62), rng.uniform(0.62, 0.8)
    labels = np.where(r < white, 2, np.where(r < grey, 3, np.where(r < 0.92, 24, 0)))
    right = np.zeros(shape, bool)
    right[: shape[0] // 2] = True
    labels = np.where(right & (labels == 2), 41, np.where(right & (labels == 3), 42, labels))
    level = rng.choice([110, 110, 95, 125, 60])
    v = np.select([r < white, r < grey, r < 0.92], [level, 0.65 * level, 0.3 * level], 3.0)
    for a, n in enumerate(shape):
        slope = np.linspace(-1, 1, n) if n > 1 else np.zeros(1)
        v = v * (
            1 + rng.uniform(-0.25, 0.25) * slope.reshape([-1 if k == a else 1 for k in range(3)])
        )
    v = v + rng.normal(size=shape) * rng.choice([1, 3, 6, 10])
    for _ in range(int(rng.integers(0, 4))):  # (vessels, lesions)
        size = [int(rng.integers(1, max(2, n // 5))) for n in shape]
        at = [int(rng.integers(0, n - s + 1)) for n, s in zip(shape, size, strict=True)]
        v[tuple(slice(a, a + s) for a, s in zip(at, size, strict=True))] = rng.uniform(0, 255)
    return np.clip(v, 0, None), labels


def rooms(rng: np.random.Generator, labels: np.ndarray) -> np.ndarray:
    """The labels with ventricles, a thalamus and lesions put into them: points on them and beside them."""
    labels = labels.copy()
    for label in (4, 43, 10, 77, 63, 31):
        size = [int(rng.integers(1, max(2, n // 6))) for n in labels.shape]
        at = [int(n * rng.uniform(0.3, 0.6)) for n in labels.shape]
        labels[tuple(slice(a, a + s) for a, s in zip(at, size, strict=True))] = label
    return labels


def points(rng: np.random.Generator, n: int, spread: float, real: int = 0) -> str:
    rows = "".join(f"{x:.2f} {y:.2f} {z:.2f}\n" for x, y, z in rng.uniform(-spread, spread, (n, 3)))
    return f"{rows}info\nnumpoints {n}\nuseRealRAS {real}\n"


def label(rng: np.random.Generator, n: int, spread: float) -> str:
    rows = "".join(f"{k} {x:.3f} {y:.3f} {z:.3f} 0.0\n" for k, (x, y, z) in enumerate(rng.uniform(-spread, spread, (n, 3))))  # fmt: skip
    return f"#!ascii label  , from subject  vox2ras=TkReg\n{n}\n{rows}"


BYTE, SHORT, WHOLE = {"kind": mgh.UCHAR}, {"kind": mgh.SHORT}, {"kind": mgh.INT}
SHAPE = (40, 44, 36)


def atlases(where: Path) -> None:
    """An atlas over the head, its transforms (between voxels, as it must be, or not; and morphs) and
    what cannot be read."""
    size, coronal = (48, 40, 44), mgh.CORONAL
    half = np.array(size) / 2

    def labels(at: np.ndarray) -> list[int]:
        r = (((at - half) / half) ** 2).sum()
        return [0] if r > 0.8 else ([0, 3] if r > 0.5 else [2, 3, 41])

    here = (SHAPE, (1, 1, 1), coronal, (0, 0, 0))
    there = (size, (1, 1.25, 1), coronal, (2, -3, 4))
    unit, half_voxel, turn = np.eye(4), np.eye(4), np.eye(4)
    half_voxel[:3, 3] = 0.5
    c, s = np.cos(np.deg2rad(9)), np.sin(np.deg2rad(9))
    turn[:3] = [[c, -s, 0, 1.3], [s, c, 0, -0.7], [0, 0, 1, 2.1]]
    for name, m, kind in (("unit", unit, 0), ("half", half_voxel, 0), ("turn", turn, 0), ("ras", turn, 1)):  # fmt: skip
        (where / f"{name}.lta").write_text(lta(kind, [m], [(here, there)]))

    def bent(at: np.ndarray) -> np.ndarray:
        return at * [0.7, 0.8, 0.75] + np.round(np.sin(at[:, [1, 2, 0]] / 5) * 96) / 64 + 3

    atlas = gca(labels, size=size, axes=coronal, voxel=there[1], centre=there[3])
    files = {
        "b.gca": atlas, "four.gca": gca(labels, size=size, version=4.0), "bcut.gca": atlas[:2000], "small.gca": gca(labels, size=(16, 16, 16)),
        "even.m3z": morph(here, there, 2), "bent.m3z": morph(here, there, 2, moved=bent), "bare.m3z": morph(None, None, size=(24, 20, 22)),
    }  # fmt: skip
    for name, b in files.items():
        (where / name).write_bytes(b)


def ball(rng: np.random.Generator, r: float, at: tuple[float, float, float], times: int = 3) -> tuple[np.ndarray, np.ndarray]:  # fmt: skip
    """A closed surface about ``r`` mm around a point of the surfaces' coordinates, with folds."""
    p, f = sphere(times)
    q = p @ rng.normal(size=(3, 3)) * 2
    return (p * (r * (1 + 0.12 * np.sin(q).sum(1) / 3))[:, None] + np.array(at)).astype(">f4"), f


def geometry(shape: tuple[int, ...], voxel: tuple[float, ...] = (1, 1, 1), centre: tuple[float, ...] = (0, 0, 0), valid: int = 1) -> bytes:  # fmt: skip
    """The tag of a surface file that says which volume it was made from (coronal)."""
    lines = [f"valid = {valid}  # volume info valid", "filename = orig.mgz", "volume = {} {} {}".format(*shape), "voxelsize = {:.6e} {:.6e} {:.6e}".format(*voxel),
             "xras   = -1.0 0.0 0.0", "yras   = 0.0 0.0 -1.0", "zras   = 0.0 1.0 0.0", "cras   = {} {} {}".format(*centre)]  # fmt: skip
    return struct.pack(">iii", 2, 0, 20) + "".join(f"{x}\n" for x in lines).encode()


def surfaces(where: Path) -> None:
    """Surfaces of the two sides (apart, or one in the other), with a volume's geometry or without, partly or
    wholly outside, with faces of no area; transforms and a morph that move them; volumes they are drawn in."""
    rng = np.random.default_rng(21)
    left, f = ball(rng, 9, (-9, 1, 0))
    right, _ = ball(rng, 8.5, (9, -1, 1))
    over, _ = ball(rng, 10, (-2, 0, 2))
    flat = left.copy()
    flat[f[5]] = flat[f[5, 0]]
    odd = left.copy()
    odd[7, 1] = np.nan
    here = geometry(SHAPE)
    files = {
        "lh.w": surface(left, f), "rh.w": surface(right, f), "lh.over": surface(over, f), "lh.geom": surface(left, f) + here, "rh.geom": surface(right, f) + here, "lh.usual": surface(left, f) + geometry((256, 256, 256), centre=(1, -2, 0.5)), "lh.notvalid": surface(left, f) + geometry(SHAPE, valid=0),
        "lh.part": surface(left + np.array([-12, 0, 3]), f), "lh.gone": surface(left + 200, f), "lh.double": surface(flat, f), "lh.nan": surface(odd, f), "lh.open": surface(left, f[9:]), "lh.coarse": surface(*ball(rng, 9, (-8, 0, 0), 1)), "lh.inout": surface(left, f[:, ::-1]), "lh.small": surface(*ball(rng, 1.2, (-8, 0, 0), 1)),
    }  # fmt: skip
    for name, b in files.items():
        (where / name).write_bytes(b)
    coronal = mgh.CORONAL
    one, two = (SHAPE, (1, 1, 1), coronal, (0, 0, 0)), (SHAPE, (1, 1, 1), coronal, (2, -1, 1.5))
    turn = np.eye(4)
    c, s = np.cos(np.deg2rad(6)), np.sin(np.deg2rad(6))
    turn[:3] = [[c, -s, 0, 1.5], [s, c, 0, -1], [0, 0, 1, 0.5]]
    texts = {
        "move.lta": lta(1, [turn], [(one, two)]), "vox.lta": lta(0, [turn], [(one, one)]), "bigger.lta": lta(0, [turn], [(one, ((44, 48, 40), (1, 1, 1), coronal, (0, 0, 0)))]), "nogeo.lta": lta(1, [turn], [(None, None)]), "nodst.lta": lta(1, [turn], [(one, None)]), "voxnogeo.lta": lta(0, [turn], [(None, None)]),
        "twice.lta": lta(1, [turn, np.eye(4)], [(one, one), (one, one)]), "phys.lta": lta(2, [turn], [(one, one)]), "move.xfm": "MNI Transform File\n% x\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.02 0.03 0 0.5\n -0.03 0.98 0.04 -1\n 0 -0.04 1.01 0.7;\n",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text, encoding="utf-8")

    def bent(at: np.ndarray) -> np.ndarray:
        return at + np.round(np.sin(at[:, [1, 2, 0]] / 6) * 64) / 64

    (where / "bend.m3z").write_bytes(morph(one, one, 2, moved=bent))
    # (its positions in scanner coordinates; and one whose grid ends inside the surface)
    to_ras = np.array(
        [[-1, 0, 0, SHAPE[0] / 2], [0, 0, 1, -SHAPE[2] / 2], [0, -1, 0, SHAPE[1] / 2]]
    )
    (where / "ras.m3z").write_bytes(
        morph(one, one, 2, moved=lambda at: bent(at) @ to_ras[:, :3].T + to_ras[:, 3], kind=1)
    )
    (where / "short.m3z").write_bytes(morph(one, one, 2, size=(16, 22, 18)))
    (where / "low.m3z").write_bytes(morph(one, one, 2, size=(20, 13, 18)))


def fill(where: Path) -> None:
    rng = np.random.default_rng(5)
    atlases(where)
    surfaces(where)
    (where / "dir").mkdir()
    v, labels = head(rng, SHAPE)
    v = np.where(labels == 0, v, v * 110 / max(np.median(v[np.isin(labels, (2, 41))]), 1))
    b = np.clip(np.round(v), 0, 255)
    tall, tall_labels = head(np.random.default_rng(8), (44, 170, 48))
    mm, _ = head(rng, (30, 36, 28))
    big, _ = head(rng, (52, 40, 44))
    brain = np.where(np.isin(labels, (0, 24)), 0, 1)
    control = np.where(np.isin(labels, (2, 41)) & (rng.random(SHAPE) < 0.2), 1, 0)
    bias = 1 + 0.2 * np.linspace(-1, 1, SHAPE[1])[None, :, None] * np.ones(SHAPE)
    renorm = np.where((labels == 2) & (rng.random(SHAPE) < 0.4), 110, b)
    odd = v.copy()
    odd[rng.random(SHAPE) < 0.02] = np.nan
    sizes = {"voxel": (1.2, 0.9, 1.1)}
    files = {
        "u8.mgz": mgh.mgh(b, **BYTE), "f32.mgz": mgh.mgh(v), "s16.mgz": mgh.mgh(np.round(v * 4), **SHORT), "i32.mgz": mgh.mgh(np.round(v), **WHOLE), "neg.mgz": mgh.mgh(v - 40), "dim.mgz": mgh.mgh(v * 0.3), "odd.mgz": mgh.mgh(odd),
        "tall.mgz": mgh.mgh(np.clip(np.round(tall), 0, 255), **BYTE), "tallf.mgz": mgh.mgh(tall), "tallseg.mgz": mgh.mgh(tall_labels, **WHOLE), "mm.mgz": mgh.mgh(np.clip(np.round(mm), 0, 255), **sizes, **BYTE), "half.mgz": mgh.mgh(big, voxel=(0.5, 0.5, 0.5)),
        "thick.mgz": mgh.mgh(v[:, :, ::4], voxel=(1, 1, 4)), "seg.mgz": mgh.mgh(labels, **WHOLE), "rooms.mgz": mgh.mgh(rooms(np.random.default_rng(3), labels), **WHOLE), "roomsf.mgz": mgh.mgh(rooms(np.random.default_rng(3), labels)), "seg8.mgz": mgh.mgh(labels, **BYTE), "segf.mgz": mgh.mgh(labels), "segs.mgz": mgh.mgh(labels, **SHORT), "small.mgz": mgh.mgh(labels[::2, ::2, ::2], voxel=(2, 2, 2), **WHOLE),
        "moved.mgz": mgh.mgh(labels, centre=(1.0, 0.0, 0.5), **WHOLE), "mask.mgz": mgh.mgh(brain, **BYTE), "maskf.mgz": mgh.mgh(brain * 0.6), "ctrl.mgz": mgh.mgh(control, **BYTE), "ctrlf.mgz": mgh.mgh(control * 3.0), "bias.mgz": mgh.mgh(bias),
        "renorm.mgz": mgh.mgh(renorm, **BYTE), "renormf.mgz": mgh.mgh(renorm), "renorms.mgz": mgh.mgh(renorm[::2, ::2, ::2], voxel=(2, 2, 2), **BYTE), "none.mgz": mgh.mgh(b * 0, **BYTE), "noseg.mgz": mgh.mgh(labels * 0, **WHOLE), "flat.mgz": mgh.mgh(b[:, :, :1], **BYTE),
        "thin.mgz": mgh.mgh(b[12:14], **BYTE), "frames.mgz": mgh.mgh(np.stack([b, 255 - b], -1), **BYTE), "even.mgz": mgh.mgh(b * 0 + 110, **BYTE), "cut.mgz": mgh.mgh(v)[:900], "text.mgz": b"hello\n",
    }  # fmt: skip
    for name, content in files.items():
        mgh.write(where / name, content)
    texts = {
        "cp.dat": points(rng, 5, 7), "real.dat": points(rng, 6, 7, 1), "out.dat": points(rng, 9, 40), "far.dat": points(rng, 3, 400), "one.dat": points(rng, 1, 1), "bad.dat": "a b c\n", "zero.dat": "info\nnumpoints 0\nuseRealRAS 0\n",
        "wm.label": label(rng, 6, 7), "out.label": label(rng, 8, 40), "bad.label": "hello\n",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text, encoding="utf-8")


ONE = "OMP_NUM_THREADS=1"
W, RW, BOTH = (
    "-surface lh.w identity.nofile",
    "-surface rh.w identity.nofile",
    "-interior lh.w rh.w",
)
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options and missing names", [
        "", "u8.mgz", "--help", "-help", "--usage", "-u", "-U", "-usage", "-h", "-Hello", "-?", "-", "--", "-zzz", "--x", "-cfoo", "-t2x", "-mx", "-1", "-xyz u8.mgz out.mgz", "--version", "-version", "--all-info", "--version u8.mgz out.mgz", "u8.mgz --version",
        "--all-info -n 0 u8.mgz out.mgz", "-n 0 -no1d u8.mgz out.mgz more", "-noskull -T1 -PD -T2", "-seed 12abc", "-seed abc", "-g 2 -a 3 -b 4.55 -sigma 3 -n 7", "-erode 2 -erode x", "-nonmax_suppress 0 -min_dist 1 -nonmax_suppress 1 -min_dist 3",
        "-mask_sigma 1 2 -mask_orig q 3 -grad 3 -checknorm f 1 2", "-w a b -l a b -r a b -c q -f z -fonly z -file_only y -fileonly x", "-snr -nosnr -SNR -NoSnr", "-gentle -no-gentle-cp -gentle-cp", "-p 3 -p 0 -p -2 -prune 1", "-monkey -mprage -mgh_mprage -washu_mprage",
        "-aseg a -segmentation b -mask c -renorm d", "-conform -noconform", "-d 1 2 3 -v 4 5 6 -debug 7 8 9", "-foo x -Dx 1 2 3 -nx 4", "-label missing.label", "-lonly missing.label u8.mgz out.mgz", "-label_only bad.label u8.mgz out.mgz", "-labelonly dir u8.mgz out.mgz"]),
    "values": ("options without all their values", [
        "-n", "-a", "-b", "-g", "-p", "-d", "-d 1 2", "-v 1", "-sigma", "-seed", "-erode", "-grad", "-label", "-lonly", "-mask_sigma", "-mask_sigma 1", "-min_dist", "-nonmax_suppress", "-c", "-mask", "-aseg", "-renorm", "-f", "-fonly", "-mask_orig a", "-checknorm a 1",
        "-n x -n 1.9 -a x -b '' -sigma nan -g inf", "-no1d -n", "-w a", "-r a", "-l a"]),
    "volumes": ("every kind of volume", [
        *(f"{ONE if v == 'odd' else ''} {o} {v}.mgz out.mgz" for v in ("u8", "f32", "s16", "i32", "neg", "dim", "odd", "mm", "half", "thick", "flat", "thin", "frames", "even") for o in ("", "-no1d", "-mprage -no1d -n 1")),
        "tall.mgz out.mgz", "-g 1 -seed 1234 -mprage tall.mgz out.mgz", "-g 3 tallf.mgz out.mgz", "-g 0.05 tall.mgz out.mgz", "-washu_mprage tall.mgz out.mgz", "RAN=3 -seed 4 tall.mgz out.mgz", "FREESURFER_SEED=7 -f cp.dat tall.mgz out.mgz", "FREESURFER_SEED=x -f cp.dat tall.mgz out.mgz", "-seed 3 -f cp.dat tallf.mgz out.mgz", "FS_LEAVE_NANS=1 OMP_NUM_THREADS=1 -no1d odd.mgz out.mgz", "none.mgz out.mgz",
        "-no1d none.mgz out.mgz", "OMP_NUM_THREADS=4 -g 1 -mprage tall.mgz out.mgz"]),
    "passes": ("the passes and the limits of their searches", [
        *(f"-no1d {o} {v}.mgz out.mgz" for v in ("u8", "f32") for o in ("-n 0", "-n 1", "-n 3", "-n -1", "-gentle", "-gentle -n 1 -b 4", "-a 15 -b 5", "-a 40 -b 60", "-a 2 -b 1", "-a 0 -b 0", "-a 200 -b 90", "-a 25.7 -b 10.3", "-b -5", "-sigma 0", "-sigma 1", "-sigma 4.3", "-sigma 20",
          "-sigma -1", "-T2", "-noskull", "-monkey", "-prune 1", "-p 1 -n 1 -b 20", "-p 1 -gentle", "-grad 4", "-grad 25", "-grad 0", "-snr", "-snr -n 1 -gentle", "-snr -gentle -mprage", "-conform -noconform", "-d 20 22 18 -n 0", "-d 5 6 7 -gentle", "-d 20 22 18 -gentle", "-d 20 22 18 -n 2", "-d 12 20 16 -gentle -n 1", "-d 100 0 0")),
        *(f"{o} tall.mgz out.mgz" for o in ("-n 1 -sigma 3", "-gentle", "-snr", "-p 1 -n 1", "-grad 10 -n 1", "-monkey", "-n 1 -w c.mgz b.mgz", "-d 22 80 20 -n 0")), "-conform -n 1 -no1d u8.mgz out.mgz"]),
    "points": ("control points from files and labels", [
        *(f"{o} {f} {v}.mgz out.mgz" for v in ("u8", "f32") for o in ("-f", "-fonly", "-no1d -f", "-no1d -gentle -f", "-no-gentle-cp -f", "-no1d -no-gentle-cp -n 1 -f") for f in ("cp.dat", "real.dat", "out.dat")),
        *(f"-no1d -n 1 {o} {f} u8.mgz out.mgz" for o in ("-f", "-fonly") for f in ("far.dat", "one.dat", "bad.dat", "zero.dat", "missing.dat", "dir", "nofile")), *(f"{o} {f} u8.mgz out.mgz" for o in ("-label", "-lonly", "-no1d -label", "-no-gentle-cp -no1d -label") for f in ("wm.label", "out.label")),
        *(f"{o} -no1d -n 1 u8.mgz out.mgz" for o in ("-f cp.dat -label wm.label", "-label wm.label -f cp.dat", "-snr -f cp.dat", "-snr -fonly cp.dat", "-snr -gentle -f cp.dat", "-p 1 -f cp.dat", "-w c.mgz b.mgz -f cp.dat", "-w c.mgz b.mgz -fonly cp.dat", "-grad 5 -f cp.dat")),
        "FS_THRESH_CTRL=60 -no1d -n 1 -f cp.dat u8.mgz out.mgz", "FS_THRESH_CTRL=90 -no1d -n 1 -f out.dat u8.mgz out.mgz", "-f cp.dat tall.mgz out.mgz", "-n 1 -f cp.dat -no1d half.mgz out.mgz", "-n 1 -f real.dat -no1d mm.mgz out.mgz",
        "-no1d -n 1 -f cp.dat dim.mgz out.mgz"]),
    "segmentations": ("the first normalisation from a segmentation", [
        *(f"-seed 1234 -mprage -aseg {a}.mgz -mask mask.mgz {v}.mgz out.mgz" for a in ("seg", "seg8", "segf", "segs", "small", "moved", "noseg", "mask") for v in ("u8", "f32")), *(f"-aseg seg.mgz {o} {v}.mgz out.mgz" for v in ("u8", "f32") for o in ("", "-b 3", "-b 1.7 -a 9", "-b 40", "-sigma 0", "-sigma 3", "-n 0",
          "-gentle", "-c c.mgz -n 0", "-c c.mgz -f cp.dat -n 0", "-f cp.dat -n 1", "-label out.label -n 1", "-fonly cp.dat", "-lonly wm.label", "-w c.mgz b.mgz -n 1", "-p 1 -n 1", "-no1d -snr -n 1", "-grad 5 -n 1", "-d 20 22 18 -n 0")),
        "-aseg tallseg.mgz tall.mgz out.mgz", "-aseg seg.mgz -f out.dat -mask mask.mgz -n 1 u8.mgz out.mgz", "-aseg seg.mgz -f out.dat -mask mask.mgz -n 0 -c c.mgz u8.mgz out.mgz", "-n 1 -aseg seg.mgz neg.mgz out.mgz", "-n 1 -aseg seg.mgz s16.mgz out.mgz", "-n 1 -aseg seg.mgz dim.mgz out.mgz", "-n 1 -aseg seg.mgz mm.mgz out.mgz", "-n 1 -aseg small.mgz half.mgz out.mgz", "-n 1 -aseg flat.mgz flat.mgz out.mgz",
        "-mask maskf.mgz -n 1 -no1d f32.mgz out.mgz", "-mask small.mgz -n 1 -no1d f32.mgz out.mgz", "-conform -aseg seg.mgz u8.mgz out.mgz"]),
    "alone": ("the options that are programs of their own", [
        *(f"-r {c}.mgz bias.mgz {o} {v}.mgz out.mgz" for c in ("ctrl", "ctrlf", "none") for v in ("u8", "f32", "s16") for o in ("", "-mask mask.mgz")), *(f"-l {c}.mgz bias.mgz {o} {v}.mgz out.mgz" for c in ("ctrl", "ctrlf") for v in ("u8", "f32") for o in ("", "-n 1 -b 40", "-n 0 -snr", "-aseg seg.mgz -n 0", "-n 0 -f cp.dat")),
        *(f"-renorm {n}.mgz {o} {v}.mgz out.mgz" for n in ("renorm", "renormf", "renorms") for v in ("u8", "f32", "s16") for o in ("", "-erode 1 -sigma 2")), "-renorm renorm.mgz -f cp.dat u8.mgz out.mgz", "-renorm renorm.mgz -label wm.label f32.mgz out.mgz", "-renorm none.mgz u8.mgz out.mgz", "-renorm renorm.mgz -label wm.label none.mgz out.mgz", "-renorm renorm.mgz -label out.label u8.mgz out.mgz",
        "-renorm renorm.mgz -sigma 0 u8.mgz out.mgz", "-renorm moved.mgz u8.mgz out.mgz", "-r missing.mgz bias.mgz u8.mgz out.mgz", "-r ctrl.mgz missing.mgz u8.mgz out.mgz", "-l missing.mgz bias.mgz u8.mgz out.mgz", "-renorm missing.mgz u8.mgz out.mgz"]),
    "atlas": ("control points only where an atlas has brain", [
        *(f"{ONE} -atlas b.gca {t} {n} -no1d -n 1 u8.mgz out.mgz" for t in ("unit.lta", "half.lta", "turn.lta", "ras.lta", "even.m3z", "bent.m3z", "bare.m3z", "missing.lta") for n in (1, 3)), *(f"{ONE} -atlas {a} turn.lta 2 -no1d -n 0 u8.mgz out.mgz" for a in ("four.gca", "bcut.gca", "small.gca", "missing.gca", "dir")),
        *(f"{ONE} -atlas b.gca turn.lta 1 {o} {v}.mgz out.mgz" for v in ("u8", "f32") for o in ("-n 0 -c c.mgz", "-gentle -no1d", "-aseg seg.mgz -n 1", "-f cp.dat -n 1 -no1d", "-grad 25 -n 1 -no1d", "-p 1 -n 1 -no1d", "-no1d -w c.mgz b.mgz")), "-atlas b.gca turn.lta -2 -no1d -n 0 u8.mgz out.mgz", "-atlas b.gca unit.lta x -no1d -n 0 mm.mgz out.mgz", "-atlas b.gca", "-atlas b.gca unit.lta"]),
    "surfaces": ("a volume made even by the inside of surfaces", [
        *(f"{ONE} -seed 1234 -sigma 0.5 -nonmax_suppress 0 -min_dist 1 -aseg {a}.mgz {W} {RW} {v}.mgz out.mgz" for a in ("seg", "seg8", "small", "mask") for v in ("f32", "u8", "s16")), *(f"{ONE} {o} {W} {RW} f32.mgz out.mgz" for o in ("", "-sigma 2", "-sigma 0", "-sigma 0.5 -min_dist 1", "-sigma 1 -min_dist 0", "-sigma 1 -min_dist -2", "-sigma 1 -min_dist 30", "-nonmax_suppress 0", "-nonmax_suppress 0 -sigma 3",
          "-nonmax_suppress 0 -min_dist 1 -erode 1", "-nonmax_suppress 0 -min_dist 0.4 -sigma 1", "-nonmax_suppress 0 -min_dist 1.2 -sigma 1", "-min_dist 1 -checknorm f32.mgz 80 130", "-min_dist 1 -checknorm missing.mgz 80 130", "-min_dist 1 -mask_sigma 1 30", "-min_dist 1 -mask_orig f32.mgz 100", "-min_dist 1 -mask_orig small.mgz 1", "-min_dist 1 -mask_orig missing.mgz 1",
          "-min_dist 1 -w c.mgz b.mgz", "-min_dist 1 -w c.nii b.mgh -sigma 1", "-min_dist 1 -f cp.dat", "-min_dist 1 -f out.dat -sigma 1", "-min_dist 1 -label wm.label", "-min_dist 1 -fonly cp.dat", "-min_dist 1 -f cp.dat -no-gentle-cp", "-min_dist 1 -f cp.dat -mask_sigma 1 30 -aseg seg.mgz", "-min_dist 1 -aseg missing.mgz", "-min_dist 1 -d 20 22 18 -aseg seg.mgz", "-min_dist 1 -renorm renorm.mgz", "-min_dist 1 -conform -mask mask.mgz",
          "-min_dist 1 -r ctrl.mgz bias.mgz", "-min_dist 1 -c c.mgz", "-min_dist 1 -T2", "-min_dist 0.5 -T2 -nonmax_suppress 0 -sigma 1", "-min_dist 0.5 -T2 -nonmax_suppress 0 -sigma 1 -aseg seg.mgz -f cp.dat")),
        *(f"{ONE} -min_dist {n} -sigma 1 -nonmax_suppress {k} -aseg {a}.mgz {W} {RW} f32.mgz out.mgz" for k in (0, 1) for n in (0.5, 1, 2) for a in ("rooms", "roomsf")),
        *(f"{ONE} -min_dist 1 -sigma 1 -nonmax_suppress {k} -surface {s} identity.nofile f32.mgz out.mgz" for k in (0, 1) for s in ("lh.w", "lh.geom", "lh.usual", "lh.notvalid", "lh.part", "lh.gone", "lh.double", "lh.nan", "lh.open", "lh.coarse", "lh.inout", "lh.small", "missing", "seg.mgz", "dir")),
        *(f"{ONE} -min_dist 1 -sigma 1 -nonmax_suppress {k} -surface lh.w identity.nofile -surface lh.over identity.nofile {o} {v}.mgz out.mgz" for k in (0, 1) for v in ("f32", "u8", "neg", "odd", "mm", "half", "thick", "none") for o in ("", "-surface rh.w identity.nofile")), "OMP_NUM_THREADS=4 -sigma 0.5 -nonmax_suppress 0 -min_dist 1 -aseg seg.mgz " + f"{W} {RW} f32.mgz out.mgz", f"FS_LEAVE_NANS=1 {ONE} -min_dist 1 {W} odd.mgz out.mgz",
        "-surface lh.w", "-surface", "-surface lh.w missing.lta u8.mgz out.mgz", " ".join([W] * 11) + " u8.mgz out.mgz", f"{ONE} {W} missing.mgz out.mgz", f"{ONE} {W} u8.mgz no/out.mgz"]),
    "moved": ("surfaces moved by a transform", [
        *(f"{ONE} -min_dist 1 -sigma 1 -surface {s} {t} f32.mgz out.mgz" for s in ("lh.w", "lh.geom") for t in ("move.lta", "vox.lta", "bigger.lta", "nogeo.lta", "nodst.lta", "voxnogeo.lta", "twice.lta", "phys.lta", "move.xfm", "bend.m3z", "ras.m3z", "short.m3z", "low.m3z", "dir", "./identity.nofile"))]),
    "interior": ("the white matter of two surfaces as control points", [
        *(f"{ONE} {o} {BOTH} {v}.mgz out.mgz" for v in ("u8", "f32") for o in ("-no1d", "-no1d -n 1 -sigma 2", "-no1d -n 0 -sigma 0", "-aseg seg.mgz -n 1", "-aseg seg.mgz -n 0 -c c.mgz", "-aseg seg.mgz -n 0 -b 30 -a 40 -f cp.dat", "-snr -no1d -n 1", "-fonly cp.dat")), f"{ONE} {BOTH} u8.mgz out.mgz", f"{ONE} {BOTH} tall.mgz out.mgz", f"{ONE} -no1d -n 0 {BOTH} mm.mgz out.mgz", f"{ONE} -no1d -n 0 {BOTH} half.mgz out.mgz",
        *(f"{ONE} -no1d -n 0 -interior {a} {b} f32.mgz out.mgz" for a, b in (("lh.w", "missing"), ("missing", "rh.w"), ("lh.geom", "rh.geom"), ("lh.over", "lh.w"), ("lh.gone", "rh.w"), ("lh.small", "lh.small"))), "-interior lh.w", "-interior", f"{ONE} -no1d -n 0 {W} {BOTH} f32.mgz out.mgz"]),
    "files": ("what cannot be read or written, and in place", [
        *(f"-no1d -n 0 {v} out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "u8.nosuch", "''")), *(f"-no1d -n 0 -mask {v} u8.mgz out.mgz" for v in ("missing.mgz", "text.mgz")), *(f"-no1d -n 0 -aseg {v} u8.mgz out.mgz" for v in ("missing.mgz", "text.mgz", "dir")),
        *(f"-no1d -n 0 u8.mgz {o}" for o in ("u8.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "''")), "-n 0 -aseg seg.mgz -c no/c.mgz u8.mgz out.mgz", "-n 1 -no1d -w no/c.mgz no/b.mgz u8.mgz out.mgz", "-n 1 -no1d -w c.nii b.mgh u8.mgz out.mgz"]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (24, 1), "standard": (600, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A head with its segmentation and mask in the folder, and a line with them."""
    if rng.random() < 0.15:
        shape = (int(rng.integers(20, 70)), int(rng.integers(130, 200)), int(rng.integers(20, 60)))
    else:
        shape = tuple(int(n) for n in rng.integers(10, [90 if rng.random() < 0.3 else 48, 60, 50]))
    v, labels = head(rng, shape)
    if rng.random() < 0.5:
        v = v * 110 / max(np.median(v[np.isin(labels, (2, 41))]) if np.isin(labels, (2, 41)).any() else 110, 1)  # fmt: skip
    if rng.random() < 0.5:
        v = np.where(np.isin(labels, (0, 24)), 0, v)
    kind = int(rng.choice([mgh.UCHAR, mgh.FLOAT, mgh.SHORT], p=[0.55, 0.35, 0.1]))
    v = v if kind == mgh.FLOAT else np.clip(np.round(v), 0, 255 if kind == mgh.UCHAR else 3000)
    size = {"voxel": (1.0, 1.0, 1.0) if rng.random() < 0.7 else tuple(float(s) for s in np.round(rng.uniform(0.6, 1.6, 3), 2))}  # fmt: skip
    mgh.write(where / "r.mgz", mgh.mgh(v, kind=kind, **size))
    wrong = np.where(rng.random(shape) < 0.05, rng.choice([2, 41, 3, 0], shape), labels)
    mgh.write(
        where / "rseg.mgz", mgh.mgh(wrong, kind=int(rng.choice([mgh.UCHAR, mgh.INT])), **size)
    )
    mgh.write(where / "rmask.mgz", mgh.mgh(np.where(labels == 0, 0, 1), kind=mgh.UCHAR, **size))
    (where / "r.dat").write_text(
        points(rng, int(rng.integers(1, 6)), min(shape) / 5), encoding="utf-8"
    )
    options = {
        "-aseg rseg.mgz": 0.4, "-mask rmask.mgz": 0.4, "-no1d": 0.6, "-mprage": 0.5, "-n 1": 0.3, "-n 3": 0.1, "-gentle": 0.1, "-snr": 0.08, "-f r.dat": 0.15, "-fonly r.dat": 0.04, "-no-gentle-cp": 0.05, "-p 1": 0.05,
        f"-sigma {rng.uniform(0.5, 12):.2f}": 0.2, f"-a {rng.uniform(5, 40):.1f}": 0.15, f"-b {rng.uniform(3, 40):.1f}": 0.2, f"-g {rng.uniform(0.1, 3):.2f}": 0.1, "-w c.mgz b.mgz": 0.06, "-grad 12": 0.05,
    }  # fmt: skip
    env = f"OMP_NUM_THREADS={rng.choice([1, 1, 2, 4])}"
    return " ".join([env, "-seed 1234", *(o for o, q in options.items() if rng.random() < q), "r.mgz rout.mgz"])  # fmt: skip


def draw_inside(rng: np.random.Generator, where: Path) -> str:
    """A head with two surfaces in it, and a line that makes it even by their inside."""
    shape = tuple(int(n) for n in rng.integers(24, 60, 3))
    size = (1.0, 1.0, 1.0) if rng.random() < 0.6 else tuple(float(s) for s in np.round(rng.uniform(0.6, 1.6, 3), 2))  # fmt: skip
    centre = (0, 0, 0) if rng.random() < 0.5 else tuple(float(c) for c in np.round(rng.normal(size=3) * 5, 1))  # fmt: skip
    v, labels = head(rng, shape)
    kind = int(rng.choice([mgh.UCHAR, mgh.FLOAT, mgh.SHORT], p=[0.25, 0.65, 0.1]))
    v = v if kind == mgh.FLOAT else np.clip(np.round(v), 0, 255)
    how = {"voxel": size, "centre": centre}
    mgh.write(where / "r.mgz", mgh.mgh(v, kind=kind, **how))
    labels = rooms(rng, labels) if rng.random() < 0.6 else labels
    mgh.write(where / "rseg.mgz", mgh.mgh(labels, kind=int(rng.choice([mgh.UCHAR, mgh.INT])), **how))  # fmt: skip
    (where / "r.dat").write_text(points(rng, 4, min(shape) / 5), encoding="utf-8")
    wide = [n * s / 2 for n, s in zip(shape, size, strict=True)]
    own = geometry(shape, size, centre) if rng.random() < 0.7 else b""
    for side, name in ((-1, "lh.r"), (1, "rh.r")):
        r = min(wide) * rng.uniform(0.35, 0.8)
        at = [side * wide[0] * rng.uniform(0.1, 0.5), rng.normal() * 2, rng.normal() * 2]
        (where / name).write_bytes(surface(*ball(rng, r, at, int(rng.integers(1, 5)))) + own)
    options = {
        "-aseg rseg.mgz": 0.4, "-nonmax_suppress 0": 0.6, f"-min_dist {rng.choice([0, 0.5, 0.9, 1, 1.3, 2, 3])}": 0.8, f"-sigma {rng.uniform(0.3, 4):.2f}": 0.8, "-erode 1": 0.15, "-T2": 0.2, f"-mask_sigma {rng.uniform(0.4, 2):.2f} {rng.uniform(5, 40):.0f}": 0.1,
        "-f r.dat": 0.15, "-checknorm r.mgz 70 140": 0.1, "-mask_orig rseg.mgz 2": 0.1, "-w c.mgz b.mgz": 0.1,
    }  # fmt: skip
    chosen = [o for o, q in options.items() if rng.random() < q]
    inside = "-surface lh.r identity.nofile" + (" -surface rh.r identity.nofile" if rng.random() < 0.8 else "")  # fmt: skip
    if rng.random() < 0.2:
        few = [o for o in chosen if o.startswith(("-aseg", "-sigma", "-f", "-w"))]
        chosen, inside = [*few, "-no1d", "-n 1"], "-interior lh.r rh.r"
    env = f"OMP_NUM_THREADS={rng.choice([1, 1, 2, 4])}"
    return " ".join([env, "-seed 1234", *chosen, inside, "r.mgz rout.mgz"])


def mask_threads(text: str) -> str:
    """The voxels that FreeSurfer's threads name, one or more, when several are no numbers hidden too (FS-841)."""
    return re.sub(r"(NaN found at voxel) \(.*?\)\n(\1 \(.*?\)\n)*", r"\1 *\n", mask(text))


def run_inside(count: int, seed: int, checks: CheckList) -> None:
    """Seeded volumes with surfaces in them."""
    rng = np.random.default_rng(seed)
    how: Counter[str] = Counter()
    wrong: list[str] = []
    with folder(lambda where: None) as at:
        for _ in range(count):
            line = draw_inside(rng, at.where)
            at.freeze()
            wrong += compare_lines(PROGRAM, [line], at, how, mask=mask_threads, memory=MEMORY)
    checks(f"{count} seeded volumes with surfaces", not wrong, metric="count", value=len(wrong),
           threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    detail = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported",
           detail=detail)  # fmt: skip


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own two calls on a head, and its third one for a T2 image, against what the recording
    kept, the control points and the bias that a base's first call writes too."""
    for words in logged_calls(head, PROGRAM):
        beside = {words[i]: head / "mri" / words[i] for i in written_by_options(PROGRAM, words)}
        compare_recorded(PROGRAM, words, head, checks, mask=mask, beside=beside)


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    elif case.payload[0] == "inside":
        run_inside(*case.payload[1], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if "1thread" not in str(h)]
    heads = heads[:1] if tier == "smoke" else heads
    what = "recon-all's calls on a recorded head"
    seeded = (24, 5) if tier == "smoke" else (400, 5)
    inside = Case("random-surfaces", "random", "seeded volumes with surfaces", ("inside", seeded))
    return [*LINES_OF.cases(tier), inside] + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_normalize: the clean room",
        tool="larmorx freesurfer mri_normalize (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_normalize, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_normalize.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of volume, segmentation, control points, and the failures), seeded heads with seeded options: exit status, both streams and every file written.",
            "Recon-all's two calls on 13 recordings, and its call for a T2 image on the one that has it, against what the recordings kept: every byte of the volumes, in both modes, on one thread and on four.",
            *times_on_threads("mri_normalize T1", "white-time.json"),
            *times_on_threads("mri_normalize brain", "white-time.json"),
        ],
    )
