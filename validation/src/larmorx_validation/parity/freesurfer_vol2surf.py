# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_vol2surf`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mri_vol2surf.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with two small made subjects and volumes (:func:`fill`;
:mod:`~larmorx_validation.parity.freesurfer_lines`): the status, both streams and every file.
"""

from __future__ import annotations

import re
from collections import Counter
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines, compare_lines, folder
from larmorx_validation.parity.freesurfer_mri_info import header_tags
from larmorx_validation.parity.freesurfer_segreg import ball, geometry, label, lines, run_lines
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-vol2surf"
PROGRAM = "mri_vol2surf"


def turned(degrees: tuple[float, float, float]) -> np.ndarray:
    """A rotation about the three axes, one after the other."""
    m = np.eye(3)
    for k, d in enumerate(degrees):
        c, s = np.cos(np.radians(d)), np.sin(np.radians(d))
        i, j = (k + 1) % 3, (k + 2) % 3
        t = np.eye(3)
        t[i, i], t[i, j], t[j, i], t[j, j] = c, -s, s, c
        m = t @ m
    return m


def surface(name: Path, at: np.ndarray, faces: np.ndarray) -> None:
    """A surface file with the geometry of :func:`~larmorx_validation.parity.freesurfer_segreg.geometry`."""
    info = {
        "head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "orig.mgz", "volume": [64, 64, 64],
        "voxelsize": [2.0, 2.0, 2.0], "xras": [-1.0, 0.0, 0.0], "yras": [0.0, 0.0, -1.0], "zras": [0.0, 1.0, 0.0], "cras": [3.0, -4.0, 5.0],
    }  # fmt: skip
    nib.freesurfer.write_geometry(name, at, faces, "made by larmorx", volume_info=info)


def person(
    folder: Path, r: np.random.Generator, level: int, tilt: tuple[float, float, float]
) -> None:
    """A subject: its two hemispheres' white surface, thickness, registered sphere and cortex label."""
    for d in ("surf", "label", "mri"):
        (folder / d).mkdir(parents=True, exist_ok=True)
    nib.save(nib.MGHImage(np.zeros((64, 64, 64), np.uint8), geometry()), folder / "mri/orig.mgz")
    unit, faces = ball(level)
    n = len(unit)
    for h, x in (("lh", -14.0), ("rh", 14.0)):
        bump = 1 + 0.12 * unit[:, 0] * unit[:, 1] + 0.1 * np.sign(unit[:, 2]) * unit[:, 2] ** 2
        at = unit * (13 + (h == "rh")) * bump[:, None] * (1.0, 1.4, 1.1) + (x, 0, 0)
        surface(folder / f"surf/{h}.white", at, faces)
        surface(folder / f"surf/{h}.inflated", at * 1.3, faces)
        surface(folder / f"surf/{h}.sphere.reg", 100 * unit @ turned(tilt), faces)
        thick = (2.5 + r.normal(0, 0.5, n)).astype(np.float32)
        thick[5] = 0
        nib.freesurfer.write_morph_data(folder / f"surf/{h}.thickness", thick)
        nib.freesurfer.write_morph_data(folder / f"surf/{h}.depth", 0.5 * thick)
        cortex = np.flatnonzero(unit[:, 0] * (1 if h == "rh" else -1) > -0.7)
        label(folder / f"label/{h}.cortex.label", cortex, at)


def fill(folder: Path) -> None:
    """The subjects ``s1`` (642 vertices a hemisphere) and ``s2`` (162) and the volumes, from seeded numbers."""
    r = np.random.default_rng(23)
    person(folder / "s1", r, 3, (0, 0, 0))
    person(folder / "s2", r, 2, (3, -4, 5))
    # a volume that holds a part of the surfaces, and one that holds them whole
    volumes(folder, r, (18, 16, 14), "-all")
    shape = (8, 7, 5)
    volumes(folder, r, shape, "")
    a = affine(shape)
    v = np.asarray(nib.load(folder / "g.mgz").dataobj).copy()
    # (three voxels that vertices of either hemisphere fall in)
    for (i, j, k, f), x in {
        (4, 3, 1, 0): np.nan,
        (5, 3, 2, 1): np.inf,
        (2, 3, 2, 1): -np.inf,
        (3, 4, 2, 2): np.nan,
    }.items():
        v[i, j, k, f] = x
    # (zeros below 0)
    v[::3, ::2, 1:3, 2] = -0.0
    nib.save(nib.MGHImage(v, a), folder / "f.mgz")
    whole = np.round(np.nan_to_num(v, posinf=0, neginf=0))
    nib.save(nib.Nifti1Image(whole.astype(np.int16), a), folder / "f.nii.gz")
    nib.save(nib.MGHImage(whole.astype(np.uint8), a), folder / "u.mgz")
    nib.save(nib.MGHImage((whole * 1e6 + 1).astype(np.int32), a), folder / "i.mgz")
    h = nib.load(folder / "g.mgz").header
    scan = (2000.0, 1.2, 30.0, 900.0, 0.0)
    content = mgh.mgh(
        v[..., :2],
        voxel=h["delta"],
        axes=h["Mdc"],
        centre=h["Pxyz_c"],
        scan=scan,
        dof=7,
        tags=header_tags(),
    )
    mgh.write(folder / "tagged.mgz", content)
    shift = r.normal(0.4, 0.4, shape).astype(np.float32)
    shift[:2] = 0
    nib.save(nib.MGHImage(shift, a), folder / "vsm.mgz")
    nib.save(nib.MGHImage(shift[1:], a), folder / "vsm-other.mgz")
    registrations(folder)
    segments = r.integers(0, 6, (18, 16, 14))
    segments[segments < 3] = 0
    nib.save(
        nib.MGHImage((7 * segments).astype(np.int32), affine((18, 16, 14))), folder / "seg.mgz"
    )
    # (FreeSurfer's folder by a short name: larmorx reads its icosahedra there)
    if home := freesurfer_env().get("FREESURFER_HOME"):
        (folder / "home").symlink_to(home)
    points = (folder / "s2/label/lh.cortex.label").read_text().splitlines()
    points = [points[0], str(int(points[1]) + 1), *points[2:9], "162 0 0 0 0", *points[9:], ""]
    (folder / "over.label").write_text("\n".join(points))


def affine(shape: tuple[int, int, int]) -> np.ndarray:
    """A volume's place: turned, between the hemispheres, its voxels 5 by 5.5 by 6 mm."""
    a = np.eye(4)
    a[:3, :3] = turned((4, -3, 6)) @ np.diag((-5.0, 5.5, 6.0))
    a[:3, 3] = -a[:3, :3] @ (np.array(shape) / 2) + (3, -4, 5)
    return a


def volumes(folder: Path, r: np.random.Generator, shape: tuple[int, int, int], end: str) -> None:
    """Three frames of numbers, one frame, and the parts of grey matter, white matter and fluid of a volume."""
    a = affine(shape)
    v = r.normal(100, 30, (*shape, 3)).astype(np.float32)
    nib.save(nib.MGHImage(v, a), folder / f"g{end}.mgz")
    nib.save(nib.MGHImage(v[..., 0], a), folder / f"one{end}.mgz")
    parts = r.random((*shape, 3)).astype(np.float32)
    parts[parts < 0.25] = 0
    parts /= np.maximum(parts.sum(-1, keepdims=True), 1e-3)
    for k, name in enumerate(("gm", "wm", "csf")):
        nib.save(nib.MGHImage(parts[..., k], a), folder / f"pv{end}.{name}.mgz")
    # (little grey matter, no fluid; nothing but white matter)
    few = np.where(r.random(shape) < 0.05, parts[..., 0], 0).astype(np.float32)
    for name, bare in (("few", few), ("bare", 0 * few)):
        for k, v in (("gm", bare), ("wm", 1 - bare), ("csf", 0 * bare)):
            nib.save(nib.MGHImage(v, a), folder / f"{name}{end}.{k}.mgz")


def volume_text(image: nib.MGHImage, name: str) -> str:
    """A volume's geometry as a transform file holds it."""
    h = image.header
    cosines = h["Mdc"]
    axes = "".join(
        f"{a}ras   = {' '.join(f'{x:.15e}' for x in c)}\n"
        for a, c in zip("xyz", cosines, strict=True)
    )
    size, extent = (" ".join(map(str, x)) for x in (h["delta"], image.shape[:3]))
    centre = " ".join(f"{x:.15e}" for x in h["Pxyz_c"])
    return f"valid = 1  # volume info valid\nfilename = {name}\nvolume = {extent}\nvoxelsize = {size}\n{axes}cras   = {centre}\n"


def transform(name: Path, m: np.ndarray, kind: int, src: str, dst: str, more: str = "") -> None:
    """A transform array of one matrix."""
    rows = "".join(" ".join(f"{x:.15e}" for x in r) + "\n" for r in m)
    name.write_text(
        f"type      = {kind}\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n{rows}src volume info\n{src}dst volume info\n{dst}{more}"
    )


def registrations(folder: Path) -> None:
    """The same registration as files of several kinds."""
    rows = "0.99501 0.09980 0.001 0.5\n0.002 0.003 1.0 -0.7\n0.0998 -0.99501 0.004 0.3\n0 0 0 1\n"
    for name, end in (
        ("tk", "tkregister\n"), ("round", "round\n"), ("bare", ""), ("floor", "floor\n"), ("word", "nearly\n")
    ):  # fmt: skip
        (folder / f"{name}.dat").write_text(f"s1\n5.0\n6.0\n0.15\n{rows}{end}")
    (folder / "other.dat").write_text(f"s1\n4.0\n6.0\n0.15\n{rows}round\n")
    (folder / "short.dat").write_text(f"s1\n5.0\n6.0\n0.15\n{rows[:40]}\n")
    move = np.eye(4)
    move[:3, :3], move[:3, 3] = turned((1, 2, -3)), (0.5, -1, 1.5)
    f = nib.load(folder / "f.mgz")
    orig = nib.load(folder / "s1/mri/orig.mgz")
    images = {"f.mgz": f, "orig.mgz": orig}
    texts = {k: volume_text(v, k) for k, v in images.items()}
    said = "subject s1\nfscale 0.100000\n"
    transform(folder / "to-orig.lta", move, 1, texts["f.mgz"], texts["orig.mgz"], said)
    transform(folder / "to-f.lta", np.linalg.inv(move), 1, texts["orig.mgz"], texts["f.mgz"], said)
    voxels = np.linalg.inv(orig.affine) @ move @ f.affine
    transform(folder / "voxels.lta", voxels, 0, texts["f.mgz"], texts["orig.mgz"], said)
    transform(folder / "nobody.lta", move, 1, texts["f.mgz"], texts["orig.mgz"])
    away = volume_text(nib.MGHImage(np.zeros((9, 9, 9), np.uint8), 2 * np.eye(4)), "away.mgz")
    transform(folder / "away.lta", move, 1, away, texts["orig.mgz"], said)
    none = "valid = 0  # volume info invalid\n"
    transform(folder / "none.lta", move, 1, none, none, said)
    transform(folder / "half.lta", move, 1, texts["f.mgz"], none, said)
    transform(
        folder / "vsm.lta",
        voxels @ np.diag((1.02, 1, 0.98, 1)) @ np.linalg.inv(voxels),
        0,
        texts["f.mgz"],
        texts["f.mgz"],
        said,
    )
    (folder / "to-orig.xfm").write_text(
        "MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n"
        + "\n".join(" ".join(f"{x:.6f}" for x in r) for r in move[:3])
        + ";\n"
    )


# ---------------------------------------------------------------- the lines

OUT = "--o out.mgh"
F, G = (f"--mov {v}.mgz --regheader s1 --hemi lh {OUT}" for v in "fg")
S2 = f"--mov g.mgz --regheader s2 --hemi rh {OUT}"
AVG, MAX = "--projfrac-avg 0 1 0.2", "--projfrac-max 0 1 0.2"
W, T = "s1/surf/lh.white", "s1/surf/lh.thickness"
WAYS = ("nearest", "trilinear", "sinc", "cubic")


def mask(text: str) -> str:
    """The version line's clock hidden, and a seed taken from the clock."""
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    return re.sub(r"seed = \d{6,}", "seed = *", text)


def with_home(texts: list[str]) -> list[str]:
    """The lines that need FreeSurfer's folder, with it."""
    needs = ("--trgsubject ico", "--mni152reg")
    return [f"FREESURFER_HOME=home {t}" if any(n in t for n in needs) else t for t in texts]


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "", "--bogus", F, *lines(
            "--help", "--HELP x", "--version", f"{G} --VERSION", f"{G} -version", "--all-info --bogus", "-mov", "-mov x", "mov", "--bogus", "--MOV g.mgz", "--mov", "--rot 1 2", "--projfrac-avg 1", "--mov g.mgz", "--mov g", "--hemi lh", "--mov g.mgz --regheader s1", "--mov g --regheader s1",
            f"--mov g.mgz --regheader s1 {OUT}", "--mov g.mgz --regheader s1 --hemi lh --o out", "--mov g.mgz --regheader s1 --hemi lh --o out.xyz", f"--mov g --regheader s1 --hemi lh {OUT}", f"{G} --icoorder 3", f"{G} --trgsubject ico", f"{G} --trgsubject s2 --icoorder 3", f"{G} --icoorder 9", f"{G} --icoorder 9 --trgsubject ico", "--icoorder x",
            f"{G} --surf inflated", f"{G} --inflated", f"{G} --interp foo", f"{G} --interp tr", f"{G} --interp NEArest", f"{G} --interp tli", f"{G} --float2int foo", f"{G} --mapmethod foo", f"{G} --scale 0", f"{G} --scale x", f"{G} --scale 2 --scale x", f"{G} --src_type mgz", f"{G} --src_type bogus", f"{G} --srcfmt nii", f"--mov g --src_type bogus --regheader s1 --hemi lh {OUT}",
            "--mov g.mgz --regheader s1 --hemi lh --o out --out_type mgh", "--mov g.mgz --regheader s1 --hemi lh --o out --default_type mgh", f"{G} --out_type bogus", f"{G} --srchit h", f"{G} --srchit h --srchit_type mgh", f"{G} --srchit h --srchit_type bogus", f"{G} --srchit h.mgh --srchitfmt mgh", f"{G} --srcoldreg --srcwarp w", f"{G} --srcwarp w", f"{G} --use-new x",
            f"{G} --HASH --USEHASH --NOHASH --DONTUSEHASH --FIXTKREG --NOFIXTKREG --INFLATED --RESHAPE --NORESHAPE --NO-RESHAPE --VG-THRESH 1 --REF orig.mgz", f"{G} --RF 3", f"{G} --sd nowhere", f"--sd s1 {G} --sd .", f"{G} --vsm-reg missing.lta", f"{G} --mask missing.label --bogus")]),
    "registration": ("the registration: every kind of file, the headers, turns and shifts, tkregister's voxels", lines(
        *(f"--mov g.mgz --reg {r} --hemi lh {OUT}" for r in ("tk.dat", "round.dat", "bare.dat", "floor.dat", "word.dat", "other.dat", "other.dat --fixtkreg", "short.dat", "missing.dat", "to-orig.lta", "to-f.lta", "voxels.lta", "nobody.lta", "away.lta", "missing.lta", "to-orig.lta --srcsubject s2", "nobody.lta --srcsubject s2", "tk.dat --srcsubject s2", "tk.dat --fixtkreg", "tk.dat --float2int tkreg", "tk.dat --float2int floor",
          "tk.dat --float2int tkreg --fixtkreg", "round.dat --regheader s2", "to-orig.lta --vg-thresh 1e-9", "away.lta --vg-thresh 100", "to-orig.lta --rot 1 2 3 --trans 1 -2 0.5", "to-orig.lta --srcsubject missing", "none.lta --srcsubject s1", "half.lta --srcsubject s1", "to-orig.xfm --srcsubject s1")),
        f"{G} --rot 1 2 3", f"{G} --trans 1 2 3", f"{G} --rot x 2 3 --trans 1 x 1", f"{G} --fixtkreg", f"{G} --float2int tkreg --fixtkreg", f"{G} --float2int tkreg --fixtkreg --nofixtkreg", f"{G} --ref missing.mgz", f"{G} --srcsubject s2", f"--mov g.mgz --regheader missing --hemi lh {OUT}", f"--mov g.mgz --mni152reg --hemi lh {OUT} --srcsubject s1", f"{G} --mni152reg --srcsubject s1",
        f"--mov f.nii.gz --reg to-orig.lta --hemi rh {OUT} --interp trilinear {AVG}")),
    "volume": ("the volume: its types and tags, frames, smoothing, noise, what cannot be read", lines(
        *(f"--mov {v} --regheader s1 --hemi rh {OUT} --interp trilinear {o}" for v in ("f.mgz", "g.mgz", "one.mgz", "f.nii.gz", "u.mgz", "i.mgz", "tagged.mgz", "g-all.mgz") for o in ("", f"{AVG}")), f"--mov missing.mgz --regheader s1 --hemi lh {OUT}", f"--mov missing.nii --regheader s1 --hemi lh {OUT}", f"--mov tk.dat --src_type nii --regheader s1 --hemi lh {OUT}",
        *(f"{F} --frame {k}" for k in (0, 1, 2, 3, -1, -2, "x")), f"--mov one.mgz --regheader s1 --hemi lh {OUT} --frame 0", f"--mov tagged.mgz --regheader s1 --hemi lh {OUT} --copy-ctab", f"--mov tagged.mgz --regheader s1 --hemi lh {OUT} --frame 1", "--mov tagged.mgz --regheader s1 --hemi lh --o out.nii.gz --reshape", "--mov tagged.mgz --regheader s1 --hemi lh --o out.gii --trgsubject s2",
        f"{G} --fwhm 6", f"{F} --fwhm 6 --interp trilinear", f"{G} --fwhm 0", f"{G} --fwhm -3", f"{G} --fwhm x", f"{G} --srcsynth 5", f"{G} --srcsynth 5 --fwhm 5 --interp trilinear", f"--mov tagged.mgz --regheader s1 --hemi lh {OUT} --srcsynth 12", f"{G} --srcsynth-index", f"--mov tagged.mgz --regheader s1 --hemi lh {OUT} --srcsynth-index", f"{G} --srcsynth-index --frame 1", f"{G} --srcsynth 5 --srcsynth-index", f"{G} --srcsynth 5 --seedfile seed",
        f"{G} --seedfile nowhere/seed", f"--mov missing.mgz --regheader s1 --hemi lh {OUT} --srcsynth 5")),
    "points": ("the points along the normals, every way of reading, the shift map", lines(
        *(f"{F} --interp {w} {o}" for w in WAYS for o in ("", AVG, MAX, "--projfrac 0.5", "--projdist 1")), *(f"{F} --interp {w} --use-new {o}" for w in WAYS for o in ("", AVG, "--projdist-max -1 1 1")), *(f"{F} --projdist-{k} -1 2 0.5" for k in ("avg", "int", "max")),
        *(f"{F} --float2int {w} --interp trilinear --projdist -0.7 --hemi rh" for w in ("round", "floor", "tkreg")), *(f"{F} --float2int {w} --use-new --hemi rh" for w in ("floor", "tkreg")), f"{F} --projfrac 0", f"{F} --projfrac x", f"{F} --projfrac -0.5", f"{F} --projfrac-avg 0 1 0.1", f"{F} --projfrac-avg 0 1 0.3", f"{F} --projfrac-avg 0 0 1", f"{F} --projfrac-avg 1 0 0.5", f"{F} --projfrac-int 0 1 0.25 --thickness depth", f"{F} --projfrac 1 --thickness missing",
        f"{F} --projdist 2 --projfrac 0.3", f"{F} --projfrac 0.3 --projdist 2", f"{F} --projdist-max 0 2 1 --projfrac-avg 0 1 0.5", f"{F} --projfrac-max 0 1 0.5 --projfrac 0.5", f"{F} --projdist-avg 0 2 1 --projfrac 0", f"{F} --projfrac 0.5 --use-new", f"{F} {AVG} --use-new --interp trilinear",
        *(f"{F} --vsm vsm.mgz {o}" for o in ("", "1", "-1", "2", "-2", "3", "-3", "0", "4", "x", "--vsm-pedir 1", "--vsm-pedir x", "--interp trilinear", "--interp cubic", f"--interp trilinear {AVG}", "--vsm-reg vsm.lta", "--vsm-reg vsm.lta --interp trilinear 3", "--vsm-reg none.lta", "--vsm-reg away.lta", "--float2int floor")), f"{F} --vsm vsm-other.mgz", f"{F} --vsm missing.mgz", f"{F} --vsm-reg vsm.lta")),
    "vertices": ("the surfaces, other subjects and icosahedra, smoothing on a surface, masks", lines(
        f"{G} --surf missing", f"{G} --hemi xh", f"{F} --trgsubject s1", *(f"{F} --trgsubject {t}" for t in ("s2", "missing", "s2 --surfreg missing", "s2 --surfreg inflated", "s2 --surfreg white --nohash", "s2 --mapmethod nnf", "s2 --nohash", "s2 --mapmethod nnf --nohash", "ico --icoorder 0", "ico --icoorder 1 --nohash", "ico --icoorder 2 --mapmethod nnf", "ico --icoorder 3 --mapmethod nnf", "ico --icoorder 3", "ico --icoorder 4", "ico --icoorder 5 --nohash")), *(f"{S2} --trgsubject {t}" for t in ("s1", "s1 --nohash", "s1 --mapmethod nnf", "ico --icoorder 1 --nohash", "ico --icoorder 4")),
        f"{F} --trgsubject s2 --srchits hits", f"{F} --trgsubject s2 --srchits hits.mgh", f"{F} --trgsubject ico --icoorder 3 --mapmethod nnf --srchits hits.w", f"{F} --srchits hits", f"{F} --trgsubject s2 --srchits nowhere/hits", f"{F} --trgsubject s2 --trghits hits", f"{F} --trghits hits",
        *(f"{o} --surf-fwhm {k}" for o in (F, G, S2, f"{F} --trgsubject s2", f"{G} --interp trilinear {AVG}") for k in (4, 9.5)), f"{G} --surf-fwhm 1", f"{G} --surf-fwhm 0", f"{G} --surf-fwhm -4", f"{G} --surf-fwhm x", f"{G} --surf-fwhm 8 --inflated", f"{G} --surf-fwhm 8 --trgsubject ico --icoorder 3", f"{G} --surf-fwhm 8 --cortex",
        f"{F} --cortex", f"{F} --mask s1/label/lh.cortex.label", f"{F} --mask s1/label/lh.cortex", f"{F} --trgsubject s2 --cortex", f"{F} --trgsubject ico --icoorder 3 --cortex", f"{F} --trgsubject s2 --mask s2/label/lh.cortex.label --scale 0.3", f"{F} --mask missing.label", f"{F} --cortex --mask missing.label", f"{S2} --mask over.label", f"{F} --mask over.label", f"{F} --cortex --trgsubject missing", f"{S2} --trgsubject s1 --cortex --out_type w", f"{S2} --mask over.label --out_type w", f"{F} --trgsubject s2 --mask over.label --out_type w", f"{G} --scale -1.7 --frame 1")),
    "optimal": ("the grey matter by least squares: every subject, options that go with it, volumes that lack something", lines(
        *(f"--mov {v}-all.mgz --regheader {s} --hemi {h} {OUT} --projopt pv-all" for v in ("g", "one") for s in ("s1", "s2") for h in ("lh", "rh")), *(f"--mov g-all.mgz --regheader {s} --hemi lh {OUT} --projopt {w}-all" for s in ("s1", "s2") for w in ("few", "bare")), f"{G} --projopt pv", f"--mov g-all.mgz --regheader s1 --hemi lh {OUT} --projopt missing", f"--mov g-all.mgz --regheader s2 --hemi lh {OUT} --projopt pv", f"--mov g-all.mgz --regheader s2 --hemi lh {OUT} --projopt pv-all --thickness depth --frame 2 --nvox n --srchit h.mgh",
        "--mov g-all.mgz --regheader s2 --hemi lh --o out.nii.gz --projopt pv-all --projfrac-avg 0 1 0.5 --interp trilinear --trgsubject s1 --scale 0.5 --surf-fwhm 5 --cortex", f"--mov g-all.mgz --regheader s2 --hemi lh {OUT} --projopt pv-all --thickness missing")),
    "alone": ("the programs of their own: --closest-vertex, --norm-pointset, --profile, --vol2surf, --v2slabel", lines(
        *(f"--closest-vertex {c}" for c in (f"1 2 3 1 nofile {W} nofile", f"1 2 3 2 nofile {W} out.cv", f"1 2 3 1 to-orig.lta {W} out.cv", f"1 2 3 2 to-orig.lta {W} out.cv", f"1 2 3 1 to-f.lta {W} out.cv", f"1 2 3 2 to-f.lta {W} out.cv", f"1 2 3 2 voxels.lta {W} out.cv", f"1 2 3 2 away.lta {W} out.cv", f"1 2 3 1 round.dat {W} nofile", f"1 2 3 3 nofile {W} out.cv", "1 2 3 1 missing.lta missing nofile", "1 2 3 1 nofile missing nofile",
          f"1 2 3 1 nofile {W} nowhere/out.cv", f"1 2 3 1 nofile {W} nofile more words", "5000 -3000 1000 2 nofile s1/surf/lh.sphere.reg nofile", f"50000 -30000 10000 2 nofile {W} out.cv", "0 0 0 2 nofile s1/surf/lh.sphere.reg out.cv", f"a b c d nofile {W} nofile", "1", "", "1 2 3 1 nofile x")),
        *(f"--norm-pointset {c}" for c in (f"{W} 5 2 0.5 out.set", f"{W} 5 1 0.3 out.set", "s2/surf/rh.sphere.reg 141 150 100.5 out.set", f"{W} 5 1 1 nowhere/out.set", "missing 5 1 1 out.set", f"{W} 5 -1 1 out.set", f"{W} 5000 1 1 out.set", f"{W} -1 1 1 out.set", f"{W} 5 0 1 out.set", f"{W} x 1 1 out.set", f"{W}", "")),
        *(f"--profile {c}" for c in (f"{W} f.mgz 2 1 -1 nearest out.mgh", f"{W} g.mgz 2 0.3 -1 trilinear out.mgh", f"{W} g-all.mgz 2 1 1 trilinear out.mgh", f"{W} g-all.mgz 2 1 0 nearest out.mgh", f"{W} g.mgz 2 0.5 2.5 cubic out.mgh", f"{W} g.mgz 2 1 -1 cubic out.mgh", f"{W} g.mgz 2 1 -1 sinc out.mgh", f"{W} g.mgz 2 0 -1 tli out.nii.gz", f"{W} g.mgz 0.7 0.1 -1 nearest out.gii", f"{W} g.mgz 0 1 -1 nearest out.mgh", f"{W} g.mgz -1 1 -1 nearest out.mgh",
          f"{W} g.mgz 2 1 1 foo out.mgh", "missing g.mgz 2 1 1 nearest out.mgh", f"{W} missing.mgz 2 1 1 nearest out.mgh", f"{W} g.mgz 2 1 1 nearest nowhere/out.mgh", f"{W} tagged.mgz 1 0.5 -1 trilinear out.mgh", f"{W} g.mgz x 1 1 nearest out.mgh", f"{W}")),
        *(f"--vol2surf {c}" for c in (f"g.mgz {W} 0 1 ignore regheader novsm 1 out.mgh", f"f.mgz {W} 1 0.5 {T} to-orig.lta vsm.mgz 0 out.mgh", f"g.mgz {W} 1 0.5 thickness to-f.lta novsm 5 out.mgh", f"g.mgz {W} 1 0.5 missing regheader novsm 5 out.mgh", f"g.mgz {W} 0 0 x away.lta novsm 1 out.mgh", f"g.mgz {W} 0 0 x missing.lta novsm 1 out.mgh", f"missing.mgz {W} 0 0 x regheader novsm 1 out.mgh", "g.mgz missing 0 0 x regheader novsm 1 out.mgh",
          f"g.mgz {W} 0 0 x regheader missing.mgz 1 out.mgh", f"g.mgz {W} 0 0 x regheader novsm 7 out.mgh", f"g.mgz {W} 2 1 x regheader novsm 1 out.mgh", f"g.mgz {W} 0 0 x regheader novsm 1 nowhere/out.mgh", f"g.mgz {W} 0 0 x round.dat novsm 2 out.mgh", f"g.mgz {W} 0 0 x regheader novsm 2 out.mgh", f"one.mgz {W} 0 -1 x regheader novsm 2 out.nii.gz", f"tagged.mgz {W} 0 -1 x regheader novsm 1 out.mgh", f"i.mgz {W} 0 -1 x regheader novsm 1 out.mgh", f"u.mgz {W} 0 -1 x voxels.lta novsm 0 out.gii",
          f"g.mgz {W} 0 0 x regheader vsm-other.mgz 1 out.mgh", f"g.mgz {W} 0 x x regheader novsm 1 out.mgh", f"g.mgz {W} 0 0 x")), f"--vsm-pedir 1 --vsm-reg vsm.lta --vol2surf g.mgz {W} 0 0.5 x regheader vsm.mgz 1 out.mgh", f"--vsm-pedir -3 --vol2surf g.mgz {W} 0 0.5 x regheader vsm.mgz 5 out.mgh", f"--vsm-pedir 7 --vol2surf g.mgz {W} 0 0 x regheader vsm.mgz 1 out.mgh", f"--mov x --bogus --vol2surf g.mgz {W} 0 0 x regheader novsm 1 out.mgh",
        *(f"--v2slabel {c}" for c in (f"seg.mgz {W} 1 2 0.5 ignore out.mgh ignore", f"seg.mgz {W} 1 2 0.5 {T} out.mgh out.p.mgh", f"seg.mgz {W} 1 2 0.5 ignore out.label ignore", f"seg.mgz {W} 1 2 0.5 ignore out.nii.gz ignore", f"missing.mgz {W} 1 2 0.5 ignore out.mgh ignore", "seg.mgz missing 1 2 0.5 ignore out.mgh ignore", f"seg.mgz {W} 1 2 0.5 missing.mgh out.mgh ignore", f"seg.mgz {W} 1 2 0.5 ignore nowhere/out.mgh ignore", f"seg.mgz {W} 1 2 0.5 ignore out.mgh nowhere/x.mgh",
          f"seg.mgz {W} -1 2 0.5 ignore out.mgh out.p.mgh", f"seg.mgz {W} 1 -2 0.5 ignore out.mgh ignore", f"seg.mgz {W} 3 1 0.1 ignore out.mgh ignore", f"u.mgz {W} 1 1 0.1 ignore out.mgh ignore", f"seg.mgz {W} x 1 0.1 ignore out.mgh ignore", "1 2", "")))),
    "outputs": ("the outputs: formats, paint files, shapes, the voxels hit, what cannot be written", lines(
        *(f"--mov {v} --regheader s1 --hemi lh --o {o}" for v in ("f.mgz", "one.mgz") for o in ("out.mgz", "out.nii", "out.nii.gz", "out.gii", "out.img", "out --out_type paint", "out --out_type w", "out.mgh --out_type paint", "lh.out --ofmt w --frame 1", "out.curv", "out.w", "out --out_type gii", "out.mgz --out_type nii", "nowhere/out.mgh", "nowhere/out.gii", "nowhere/out.w --out_type w")), f"{F} --out_type w --scale 0.001 --frame 2", "--mov f.mgz --regheader s1 --hemi lh --o out.w --out_type w --float2int floor --trans 500 0 0", f"{G} --trans 500 0 0 --interp trilinear {AVG}",
        *(f"{G} {o}" for o in ("--reshape", "--rf 3", "--rf 6", "--rf 4", "--rf 0", "--rf -1", "--rf 100", "--rf 642", "--rf 3 --noreshape", "--rft 3 --reshape", "--rft 1 --reshape", "--rft 300 --reshape", "--rft 0 --reshape", "--rft 7", "--reshape --trgsubject s2", "--reshape --trgsubject ico --icoorder 2", "--reshape --trgsubject ico --icoorder 2 --rf 9", "--reshape --trgsubject ico --icoorder 0", "--reshape3d", "--reshape3d --trgsubject s2", "--rf 2 --out_type w")), "--mov g.mgz --regheader s1 --hemi lh --o out.nii.gz --reshape", "--mov g.mgz --regheader s1 --hemi lh --o out.gii --reshape",
        *(f"{o} --nvox n --srchit h.mgh" for o in (G, f"{G} --interp trilinear {AVG}", f"{G} {MAX} --use-new", f"{F} --projfrac 0.5", "--mov tagged.mgz --regheader s1 --hemi lh --o out.mgh")), f"{G} --srchit h.nii.gz", f"{G} --srchit h.xyz", f"{G} --srchit nowhere/h.mgh", f"{G} --nvox nowhere/n", f"{G} --srchit h.mgh --srchitvol_type nii")),
}  # fmt: skip
GROUPS = {k: (what, with_home(texts)) for k, (what, texts) in GROUPS.items()}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A line of options drawn together."""
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    parts = [f"--mov {one('f.mgz', 'g.mgz', 'one.mgz', 'f.nii.gz', 'i.mgz', 'tagged.mgz', 'g-all.mgz')}",
             one("--regheader s1", "--reg tk.dat", "--reg to-orig.lta", "--reg to-f.lta", "--reg voxels.lta", "--regheader s2"), f"--hemi {one('lh', 'rh')}",
             f"--o {one('out.mgh', 'out.mgh', 'out.nii.gz', 'out.gii')}"]  # fmt: skip
    if "all" in parts[0]:
        parts[1] = one("--regheader s1", "--regheader s2")
    a, b, c = (round(rng.uniform(-1, 1), 2), round(rng.uniform(0, 2), 2), one(0.25, 0.3, 0.5, 1))
    more = [
        *[f"--interp {one(*WAYS, 'trilinear', 'trilinear')}"] * 3, *[f"--{one('projfrac', 'projdist')}-{one('avg', 'max', 'int')} {a} {a + b:.2f} {c}"] * 2, f"--projfrac {a}", f"--projdist {b}",
        f"--rot {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f}", f"--trans {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f}", f"--float2int {one('round', 'floor', 'tkreg')}", "--fixtkreg", "--use-new",
        f"--vsm vsm.mgz {one(1, -1, 2, -2, 3, -3)}", "--vsm-reg vsm.lta", f"--fwhm {rng.uniform(1, 9):.2f}", f"--surf-fwhm {rng.uniform(1, 12):.2f}", *[f"--trgsubject {one('s1', 's2', 'ico --icoorder 1', 'ico --icoorder 3', 'ico --icoorder 4')}"] * 2,
        f"--mapmethod {one('nnf', 'nnfr')}", one("--nohash", "--hash"), "--cortex", f"--frame {rng.integers(0, 4)}", f"--scale {rng.uniform(-2, 2):.3f}", one("--reshape", f"--rf {rng.integers(1, 8)}", f"--reshape --rft {rng.integers(1, 30)}"), "--srchit h.mgh", "--nvox n", "--srchits hits",
        f"--srcsynth {rng.integers(1, 1000)}", "--srcsynth-index", "--thickness depth", "--inflated", "--out_type w", "--copy-ctab", "--noreshape",
    ]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 9), replace=False)
    return with_home(["SUBJECTS_DIR=. " + " ".join([*parts, *(more[k] for k in chosen)])])[0]


LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (40, 1), "standard": (600, 2)},
    draw,
    {"mask": mask, "memory": ("FS-1992", "FS-2358", "FS-1989", "FS-441"), "before": True},
)

# ---------------------------------------------------------------- fMRIPrep's and recon-all's calls on real heads

#: The heads and their registrations (``validation/investigations/freesurfer-cleanroom-cortex/heads.py make``, ``samples.py make``).
HEADS = ("sub-01", "sub-02", "sub-16")
SERIES = "oracles/fmriprep-25.2.6/ds000005-sub-01-noreconall/out/sub-01/func/sub-01_task-mixedgamblestask_run-01_desc-preproc_bold.nii.gz"
ROOT = workspace() / "oracles" / "inputs" / "fs-cortex"


def real_lines(head: str) -> list[str]:
    """fMRIPrep's call of the functional reference image on the subject's vertices and on fsaverage5's, `pctsurfcon`'s two; and fMRIPrep's
    of a whole series on fsaverage's (``series``)."""
    env = f"SUBJECTS_DIR={ROOT}/heads"
    prep = "--interp trilinear --projfrac-avg 0 1 0.2 --out_type gii --o out.gii"
    if head == "series":
        return [
            f"{env} --mov {workspace()}/{SERIES} --reg {ROOT}/bbr/sub-01/bbr.lta --hemi rh {prep} --srcsubject sub-01 --trgsubject fsaverage"
        ]
    still = f"{env} --mov {ROOT}/heads/{head}/mov.nii.gz --reg {ROOT}/bbr/{head}/bbr.lta --srcsubject {head}"
    return [
        *(f"{still} --hemi {h} {prep} --trgsubject {t}" for h, t in (("lh", head), ("rh", "fsaverage5"))),
        *(f"{env} --mov {ROOT}/heads/{head}/mri/orig.mgz --hemi {h} --noreshape --interp trilinear {far} --o out.mgh --regheader {head} --cortex"
          for h, far in (("lh", "--projdist -1"), ("rh", "--projfrac 0.3"))),
    ]  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    if (ROOT / "heads/fsaverage5").exists():
        there = [h for h in HEADS if (ROOT / "bbr" / h / "bbr.lta").exists()]
        what = "fMRIPrep's and recon-all's calls on a real head"
        chosen = there[:1] if tier == "smoke" else [*there, "series"]
        out += [Case(f"calls-{h}", "recorded", what, ("real", h)) for h in chosen]
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] != "real":
        run_lines(case, checks, LINES, folder)
        return
    how: Counter[str] = Counter()
    chosen = real_lines(case.payload[1])
    with folder(lambda where: None) as at:
        wrong = compare_lines(PROGRAM, chosen, at, how, **LINES.more)
    checks(f"{len(chosen)} calls: every file and line", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong)[:2000])  # fmt: skip
    checks("how they compare", True, metric="calls", value=how["the same"], threshold="reported", detail=", ".join(f"{k} {v}" for k, v in how.items()))  # fmt: skip


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification, the programs of their own among them) and drawn ones on two small "
        "made subjects; fMRIPrep's calls (a functional reference image, a whole series) and recon-all's (inside `pctsurfcon`) on real heads: every file and every line.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_vol2surf: the clean room",
        tool="larmorx freesurfer mri_vol2surf (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's mri_vol2surf, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_vol2surf.md` and runs of FreeSurfer's program.",
        highlights=highlights,
    )


if __name__ == "__main__":
    import sys

    fill(Path(sys.argv[1]))
