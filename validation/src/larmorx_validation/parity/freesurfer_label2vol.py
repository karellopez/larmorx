# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_label2vol`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mri_label2vol.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with two small made subjects, volumes, labels and segmentations (:func:`fill`;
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
from larmorx_validation.parity.freesurfer_segreg import ball, geometry, run_lines
from larmorx_validation.parity.freesurfer_surf2surf import more as annotated
from larmorx_validation.parity.freesurfer_vol2surf import affine, transform, volume_text
from larmorx_validation.parity.freesurfer_vol2surf import fill as volumes
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-label2vol"
PROGRAM = "mri_label2vol"

#: The parts of the made segmentations and their colours in a table.
PARTS = {0: "Unknown", 2: "Left-WM", 3: "Left-Cortex", 4: "Left-Ventricle", 10: "Left-Thalamus", 17: "Left-Hippocampus",
         41: "Right-WM", 42: "Right-Cortex", 49: "Right-Thalamus", 53: "Right-Hippocampus", 77: "WM-hypo"}  # fmt: skip


def points(
    name: Path, vertex: np.ndarray, at: np.ndarray, stat: np.ndarray, space: str = "TkReg"
) -> None:
    """A label file: a vertex' number, a place and a number a line."""
    rows = [
        f"{v}  {x[0]:.3f}  {x[1]:.3f}  {x[2]:.3f} {s:.10g}\n"
        for v, x, s in zip(vertex, at, stat, strict=True)
    ]
    head = f"#!ascii label  , from subject s1 vox2ras={space}\n{len(rows)}\n"
    name.write_text(head + "".join(rows))


def labels(folder: Path, r: np.random.Generator, n: int = 900, wide: float = 14) -> None:
    """Labels of a surface's vertices, of a volume's places, in other coordinates, with vertices that are not there."""
    unit, _ = ball(3)
    white, _ = nib.freesurfer.read_geometry(folder / "s1/surf/lh.white")
    for name, keep in (
        ("front", unit[:, 1] > 0.3),
        ("top", unit[:, 2] > 0.2),
        ("one", unit[:, 0] > 0.97),
    ):
        v = np.flatnonzero(keep)
        points(folder / f"{name}.label", v, white[v], r.normal(1, 1, len(v)))
    v = np.flatnonzero(unit[:, 1] > 0.3)
    odd = r.normal(1, 1, len(v))
    odd[:4] = np.nan, np.inf, -np.inf, -0.0
    points(folder / "odd.label", v, white[v], odd)
    place = r.normal((3, -4, 5), wide, (n, 3))
    points(folder / "volume.label", np.full(n, -1), place, r.normal(0, 1, n))
    points(folder / "scanner.label", v, white[v] + (3, -4, 5), r.random(len(v)), "scanner")
    points(folder / "voxel.label", v, 32 + white[v] / 2, r.random(len(v)), "voxel")
    points(folder / "beyond.label", np.r_[v[:9], 642, 700, v[9:20]], np.zeros((22, 3)), np.ones(22))
    points(folder / "minus.label", np.r_[v[:9], -1, v[9:20]], np.zeros((21, 3)), np.ones(21))
    points(folder / "less.label", np.r_[v[:9], -7, v[9:20]], np.zeros((21, 3)), np.ones(21))
    points(folder / "empty.label", v[:0], white[:0], unit[:0, 0])
    many = np.full((33000, 3), 2.0)
    points(folder / "many.label", np.full(33000, -1), many, np.ones(33000))
    (folder / "short.label").write_text("#!ascii label\n5\n1 0 0 0 0\n2 1 1 1 1\n")
    (folder / "bad.label").write_text("no label\n")


def annotations(folder: Path, r: np.random.Generator | None = None) -> None:
    """Beside ``more``'s annotations one with regions that no vertex has, and one of the smallest kind."""
    unit, _ = ball(3)
    names = ["none", "a", "gap", "b", "gap2", "c", "gap3"]
    colours = np.array([[20 * k, 9, 200 - k, 0] for k in range(7)])
    regions = np.where(unit[:, 2] > 0.3, 5, np.where(unit[:, 1] > 0, 1, 3))
    if r is not None:
        regions = (unit @ r.normal(0, 1, (3, int(r.integers(2, 7))))).argmax(1)
    for h in ("lh", "rh"):
        file = folder / f"s1/label/{h}.gaps.annot"
        nib.freesurfer.write_annot(file, regions, colours, names, fill_ctab=True)
        regions = regions.copy()
        regions[::9] = 0
    regions[:] = 0
    nib.freesurfer.write_annot(
        folder / "s1/label/lh.zero.annot", regions, colours, names, fill_ctab=True
    )


def parts(shape: tuple[int, int, int], r: np.random.Generator) -> np.ndarray:
    """A made head's segmentation: shells of cortex and white matter, some smaller parts, noise at the borders."""
    x = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in shape], indexing="ij"), -1)
    x = x + r.normal(0, 0.03, x.shape)
    d = np.sqrt((x**2).sum(-1))
    left = x[..., 0] > 0
    v = np.where(d < 0.62, np.where(left, 2, 41), np.where(d < 0.8, np.where(left, 3, 42), 0))
    for part, (centre, size) in {
        4: ((0.1, 0.1, 0), 0.2), 10: ((0.3, 0, 0), 0.15), 49: ((-0.3, 0, 0), 0.15),
        17: ((0.35, -0.3, -0.2), 0.13), 53: ((-0.35, -0.3, -0.2), 0.13), 77: ((0.2, 0.35, 0.2), 0.1),
    }.items():  # fmt: skip
        v[np.sqrt(((x - centre) ** 2).sum(-1)) < size] = part
    return v.astype(np.int32)


def segmentations(folder: Path, r: np.random.Generator, by: float = 1) -> None:
    """Segmentations: with a colour table and without, of voxels of 2.5, 1, 0.5 and 0.4 mm (times ``by``), of every type, with odd labels."""
    table = mgh.colour_table([(k, n, 5 * i, 200 - i, 7, 0) for i, (k, n) in enumerate(PARTS.items())])  # fmt: skip
    v = parts((26, 24, 22), r)
    axes = ((-0.98, 0.17, 0.05), (-0.03, 0.1, -0.99), (0.17, 0.98, 0.1))
    axes = np.linalg.qr(np.array(axes).T)[0].T
    axes *= np.sign((axes * np.array([(-1, 0, 0), (0, 0, -1), (0, 1, 0)])).sum(1))[:, None]

    def save(
        name: str, x: np.ndarray, size: float | tuple = 2.5, kind: int = mgh.INT, tags=()
    ) -> None:
        size = tuple(by * x for x in (size if isinstance(size, tuple) else (size,) * 3))
        scan = (2300.0, 0.157, 2.9, 900.0, 256.0)
        content = mgh.mgh(x, kind=kind, voxel=size, axes=axes, centre=(3.0, -4.0, 5.0), scan=scan, tags=tags)  # fmt: skip
        mgh.write(folder / name, content)

    save("aseg.mgz", v, tags=[table, mgh.tag(3, b"mri_ca_label x\0")])
    save("plain.mgz", v)
    save("bytes.mgz", v, kind=mgh.UCHAR)
    save("shorts.mgz", v, kind=mgh.SHORT)
    save("floats.mgz", v + 0.7 * (v > 0), kind=mgh.FLOAT)
    odd = v.astype(float)
    odd[3, 4, 5:9] = np.nan
    odd[12, 11, 4:9] = 3e9
    odd[13, 11, 4:9] = -0.5
    save("odd.mgz", odd, kind=mgh.FLOAT)
    save("negative.mgz", np.where(v == 4, -5, v))
    save("large.mgz", np.where(v == 4, 1_000_035, np.where(v == 10, 251_000, v)))
    save("unknown.mgz", np.where(v == 4, 99_999, np.where(v == 2, 3, np.where(v == 41, 42, v))))
    # (labels of the table without a kind of tissue: 1, 86, 1050)
    save("no-tissue.mgz", np.where(v == 4, 1, np.where(v == 10, 86, v)))
    save("zero.mgz", v * 0)
    save("frames.mgz", np.stack((v, v[::-1]), -1))
    save("fine.mgz", parts((34, 32, 30), r), 0.4, tags=[table])
    save("half.mgz", parts((34, 32, 30), r), (0.5, 0.6, 0.7))
    save("unit.mgz", parts((40, 38, 36), r), 1.0)
    save("flat.mgz", v[:, :, :1])
    wide = np.zeros((1, 1, 1500), np.int32)
    wide[0, 0] = np.arange(1500)
    save("numbers.mgz", wide, (30.0, 30.0, 0.01))
    nib.save(
        nib.Nifti1Image(v.astype(np.int16), nib.load(folder / "aseg.mgz").affine),
        folder / "aseg.nii.gz",
    )


def templates(folder: Path, r: np.random.Generator) -> None:
    """Grids to put things on: of several types, frames and headers."""
    shape = (18, 16, 14)
    a = affine(shape)
    v = r.integers(0, 200, shape)
    nib.save(nib.MGHImage(v.astype(np.uint8), a), folder / "t.mgz")
    nib.save(nib.MGHImage(v.astype(np.float32), a), folder / "t-float.mgz")
    nib.save(nib.MGHImage(v.astype(np.int16), a), folder / "t-short.mgz")
    nib.save(nib.MGHImage(v.astype(np.int32), a), folder / "t-int.mgz")
    nib.save(nib.Nifti1Image(v.astype(np.int16), a), folder / "t.nii.gz")
    nib.save(
        nib.MGHImage(r.integers(0, 9, (*shape, 3)).astype(np.int32), a), folder / "t-frames.mgz"
    )
    fine = a @ np.diag((0.5, 0.45, 0.4, 1))
    nib.save(nib.MGHImage(np.zeros((36, 34, 33), np.uint8), fine), folder / "t-fine.mgz")
    nib.save(nib.MGHImage(np.zeros((9, 1, 7), np.uint8), a), folder / "t-thin.mgz")
    nib.save(nib.MGHImage(np.zeros((64, 64, 64), np.uint8), geometry()), folder / "t-own.mgz")
    scan = (2000.0, 1.2, 30.0, 900.0, 0.0)
    h = nib.load(folder / "t.mgz").header
    where = {"voxel": h["delta"], "axes": h["Mdc"], "centre": h["Pxyz_c"]}
    mgh.write(
        folder / "t-tagged.mgz",
        mgh.mgh(v.astype(np.float32), scan=scan, dof=7, tags=header_tags(), **where),
    )
    for name, size in (("nan", np.nan), ("zero", 0.0)):
        where["voxel"] = (size, 5.0, 5.0)
        mgh.write(folder / f"t-{name}.mgz", mgh.mgh(v.astype(np.float32), **where))


def ribbons(folder: Path, r: np.random.Generator) -> None:
    """The cortex of either hemisphere around the made white surfaces, and one with a piece far away."""
    x = np.stack(np.meshgrid(*[np.arange(64)] * 3, indexing="ij"), -1).reshape(-1, 3)
    own = geometry()
    own[:3, 3] -= (3.0, -4.0, 5.0)
    x = x @ own[:3, :3].T + own[:3, 3]
    for s in ("s1", "s2"):
        v = np.zeros(len(x), np.int32)
        for h, grey, white in (("lh", 3, 2), ("rh", 42, 41)):
            at, _ = nib.freesurfer.read_geometry(folder / f"{s}/surf/{h}.white")
            c = at.mean(0)
            half = np.abs(at - c).max(0)
            d = np.sqrt((((x - c) / half) ** 2).sum(1))
            v[(d < 1.25) & (v == 0)] = grey
            v[d < 0.9] = white
        v = v.reshape(64, 64, 64)
        table = mgh.colour_table(
            [(0, "Unknown", 0, 0, 0, 0), (3, "L", 9, 9, 9, 0), (42, "R", 7, 7, 7, 0)]
        )
        tags = [table, mgh.tag(3, b"mris_volmask x\0")] if s == "s1" else []
        content = mgh.mgh(
            v,
            kind=mgh.UCHAR,
            voxel=(2.0, 2.0, 2.0),
            centre=(3.0, -4.0, 5.0),
            tags=tags,
            scan=(2300.0, 0.1, 2.9, 900.0, 256.0),
        )
        mgh.write(folder / s / "mri/ribbon.mgz", content)
        seg = np.where(v == 3, 1000 + r.integers(1, 9, v.shape), v)
        seg = np.where(v == 42, 2000 + r.integers(1, 9, v.shape), seg)
        mgh.write(
            folder / s / "mri/aparc+aseg.mgz",
            mgh.mgh(seg, kind=mgh.INT, voxel=(2.0, 2.0, 2.0), centre=(3.0, -4.0, 5.0), tags=tags),
        )
    # another folder of subjects: its s1 has cortex far from the surface
    (folder / "other/s1/mri").mkdir(parents=True)
    (folder / "other/s1/surf").symlink_to("../../s1/surf")
    ribbon = nib.load(folder / "s1/mri/ribbon.mgz")
    v = np.asarray(ribbon.dataobj).copy()
    v[2:4, 60:62, 1] = 3
    v[60:63, 2, 60] = 42
    nib.save(nib.MGHImage(v.astype(np.float32), ribbon.affine), folder / "other/s1/mri/ribbon.mgz")


def defects(folder: Path, r: np.random.Generator) -> None:
    """Numbers of made defects, one a vertex."""
    unit, _ = ball(3)
    v = np.zeros(642, np.float32)
    for k, c in enumerate(((0, 1, 0), (0, 0, 1), (0.7, 0.7, 0), (0, -0.6, 0.8)), 1):
        v[unit @ np.array(c) > 0.93] = k
    odd = v.copy()
    odd[[3, 90, 200, 300]] = np.nan, 2.9, -3, 1.5
    for name, x in (("d", v), ("d-odd", odd), ("d-high", 1000 * v), ("d-none", 0 * v)):
        nib.freesurfer.write_morph_data(folder / f"{name}.curv", x)
    nib.save(nib.MGHImage(v[:, None, None], np.eye(4)), folder / "d.mgh")
    nib.save(nib.MGHImage(v[:600, None, None], np.eye(4)), folder / "d-short.mgh")
    # a surface that does not say where it lies
    white, faces = nib.freesurfer.read_geometry(folder / "s1/surf/lh.white")
    nib.freesurfer.write_geometry(folder / "placeless", white, faces, "made by larmorx")
    del r


def arrays(folder: Path) -> None:
    """Transform arrays from the ribbon's grid."""
    ribbon = nib.load(folder / "s1/mri/ribbon.mgz")
    t = nib.load(folder / "t-fine.mgz")
    here, there = volume_text(ribbon, "ribbon.mgz"), volume_text(t, "t-fine.mgz")
    move = np.eye(4)
    move[:3, 3] = 2, -1, 0.5
    transform(folder / "from-ribbon.lta", move, 1, here, there, "subject s1\nfscale 0.1\n")
    transform(folder / "to-ribbon.lta", move, 1, there, here, "subject s1\nfscale 0.1\n")
    transform(folder / "no-ribbon.lta", move, 1, there, there, "subject s1\nfscale 0.1\n")


def fill(folder: Path) -> None:
    """Two subjects (642 and 162 vertices a hemisphere) and everything :data:`GROUPS` names, from seeded numbers."""
    volumes(folder)
    r = np.random.default_rng(47)
    annotated(folder / "s1", 3, r)
    annotated(folder / "s2", 2, r)
    labels(folder, r)
    annotations(folder)
    segmentations(folder, r)
    templates(folder, r)
    ribbons(folder, r)
    defects(folder, r)
    arrays(folder)


SECONDS = re.compile(r"(?m)^(MRIseg2SegPVF\(\): done t = )[-\d.e+]+")


def mask(text: str) -> str:
    """The version line's clock, the seconds a step took and the process' name before the line on the seed hidden."""
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    text = re.sub(r"(?m)^\S+( supposed to be reproducible)", r"*\1", text)
    return SECONDS.sub(r"\1*", text)


L = "--label front.label --temp t.mgz --identity --o out.mgz"
AT = "--temp t.mgz --identity --o out.mgz"
S1 = "--subject s1 --hemi lh"
FRONT, GAPS = "--label s1/label/lh.part.label", "--annot s1/label/lh.gaps.annot"
SEG = "--temp t.mgz --regheader aseg.mgz --o out.mgz"
NEWER = f"--new-aseg2vol --seg aseg.mgz {SEG}"
RIBBON = "--fill-ribbon --identity --o out.mgz"
EVERY = "--hits h.mgz --pvf p.mgz --label-stat st.mgz"
D = "--defects s1/surf/lh.white d.curv"


def with_home(texts: list[str]) -> list[str]:
    """The lines that need FreeSurfer's folder, with it, and those that draw colours for a file, with a seed."""
    needs = ("--ttype", "--fill-ribbon", "--defects")
    texts = [f"FREESURFER_HOME=home {t}" if any(n in t for n in needs) else t for t in texts]
    return [f"FREESURFER_SEED=1234 {t}" if "--defects" in t else t for t in texts]


def lines(*texts: str) -> list[str]:
    """The lines in the folder's own subjects."""
    return with_home([f"SUBJECTS_DIR=. {t}" for t in texts])


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "", "--bogus", L, f"{L} --subject s1 --proj abs 0 1 1", *lines(
            "--help", "--HELP x", "--version", "--VERSION", f"{L} --version", f"{L} --VERSION", "--all-info --bogus", "-label", "-l", "-", "--", "label", "--Label x", "--label", f"{L} --hits", "--proj abs 0 1", "--proj", "--defects a b c d e", "--defects", "--o", "--temp t.mgz", "--reg", "--sd",
            f"{L} --hemi xh", f"{L} --hemi LH", f"{L} --proj all 0 1 1", f"{L} --proj abs 2 1 1", f"{L} --proj abs 0 1 0", f"{L} --proj abs 0 1 -1", f"{L} --proj abs 1 1 -1", f"{L} --proj abs x y z", f"{L} --proj nan 0 0 0", f"{L} --regheader", "--regheader --seg aseg.mgz", f"{L} --tkr-template missing.mgz", f"{L} --lta missing.lta", f"{L} --lta to-orig.lta --subject x",
            AT, "--label front.label --temp t.mgz --identity", "--label front.label --identity --o out.mgz", "--label front.label --temp t.mgz --o out.mgz", f"{L} {GAPS} {S1}", f"{L} --seg aseg.mgz", f"{GAPS} {S1} --seg aseg.mgz {AT}", f"{GAPS} {S1} --aparc+aseg {AT}", f"--aparc+aseg {AT}", f"--aparc+aseg {AT} --hemi lh", f"{GAPS} {AT}", f"{GAPS} {AT} --subject s1", f"{GAPS} {AT} --hemi lh", f"{L} --proj abs 0 1 1", f"{L} --proj abs 0 1 1 --subject s1",
            f"{L} --fill-ribbon", f"{L} --fill-ribbon --subject s1", f"{L} --subject s1", f"{L} --hemi rh", f"{L} --subject s1 --hemi rh --surf pial", f"--seg aseg.mgz {SEG} --label-stat st.mgz", f"{GAPS} {S1} {AT} --label-stat st.mgz", f"{L} --regheader t.mgz", f"{L} --reg tk.dat", "--label front.label --temp t.mgz --o out.mgz --reg tk.dat --regheader t.mgz", f"{L} --reg tk.dat --regheader t.mgz",
            f"--sd nowhere {L}", f"{L} --sd nowhere --proj frac 0 1 1 {S1}", f"{L} --fillthresh x --labvoxvol y --offset z --upsample u --resmm r --stat-thresh s", f"{L} --NEW-ASEG2VOL --NO-NEW-ASEG2VOL --INVERTMTX --Native-Vox2ras", f"{L} --new-aseg2vol", f"{L} --offset 2147483647", f"{L} --offset 2147483646", f"{L} --offset -2147483648", f"{L} --ttype", f"{L} --ttype+head", f"{L} --pvf p.mgz --bogus")]),
    "labels": ("labels: thresholds, counts, other coordinates, files that are none", lines(
        *(f"--label {n}.label {AT} {EVERY}" for n in ("front", "volume", "odd", "scanner", "voxel", "beyond", "minus", "empty", "many", "short", "bad", "missing")), f"--label front {AT}", f"--label front.label --label top.label --label one.label {AT} {EVERY}", f"--label top.label --label front.label --label top.label {AT} --offset 7", f"--label front.label --label missing.label {AT}", f"--label s1/label/lh.part.label {AT}",
        *(f"--label front.label --label top.label {AT} --hits h.mgz --fillthresh {t}" for t in ("0.01", "0.02 --labvoxvol 2", "0.5", "-1", "-1 --labvoxvol -1", "0.1 --labvoxvol 0", "nan", "inf", "0 --labvoxvol 0", "1e-9")), *(f"--label odd.label {AT} {EVERY} --stat-thresh {t}" for t in ("1", "nan", "-inf", "inf", "x")), f"--label front.label --label one.label {AT} --stat-thresh 0 --offset -1",
        *(f"--label {n}.label {AT} --tkr-template {t}" for n in ("scanner", "voxel", "front") for t in ("s1/mri/orig.mgz", "t.mgz", "t-nan.mgz")), f"--label many.label {AT} {EVERY} --pvf p.mgz", *(f"--label front.label --temp t-own.mgz --identity --o out.mgz --label-stat st.mgz --hits h.mgz --offset {k}" for k in (0, 5)))),
    "template": ("the template: types, frames, tags, grids, headers that say nothing", lines(
        *(f"--label front.label --label volume.label --temp {t} --identity --o out.mgz {EVERY}" for t in ("t.nii.gz", "t-float.mgz", "t-short.mgz", "t-int.mgz", "t-frames.mgz", "t-fine.mgz", "t-thin.mgz", "t-own.mgz", "t-tagged.mgz", "t-nan.mgz", "t-zero.mgz", "missing.mgz", "tk.dat")), *(f"--label front.label --temp {t} --identity --o out.mgz --native-vox2ras --hits h.mgz" for t in ("t.mgz", "t-tagged.mgz", "t.nii.gz")), "--label front.label --temp t-tagged.mgz --identity --o out.mgz")),
    "registration": ("the registration: files of every kind, the headers, the inverse", lines(
        *(f"--label front.label --temp t.mgz --o out.mgz --reg {r}" for r in ("tk.dat", "round.dat", "bare.dat", "floor.dat", "word.dat", "other.dat", "short.dat", "missing.dat", "to-orig.lta", "to-f.lta", "voxels.lta", "nobody.lta", "away.lta", "none.lta", "half.lta", "missing.lta", "to-orig.xfm", "t.mgz")), *(f"--label front.label --temp t.mgz --o out.mgz --invertmtx {r}" for r in ("--reg tk.dat", "--identity", "--regheader t-own.mgz", "--reg to-orig.lta --native-vox2ras")),
        *(f"--label front.label --temp t.mgz --o out.mgz --regheader {r}" for r in ("t-own.mgz", "s1/mri/orig.mgz", "t.nii.gz", "missing.mgz", "t-zero.mgz", "t-nan.mgz", "t-own.mgz --native-vox2ras", "-x")))),
    "projection": ("points along the normals of a label's vertices", lines(
        *(f"{FRONT} {AT} {S1} --proj {j} --hits h.mgz" for j in ("frac 0 1 0.1", "frac 0.5 0.5 0", "frac 0 1 0.5", "frac -0.5 1.5 0.3", "abs 0 2 0.25", "abs -1 1 1", "abs 1 1 0.1", "abs 0 0 0", "abs nan 1 1", "abs 0 nan 1", "abs 0 1 nan", "frac 0 1 1e300", "abs x 0 0")), f"--label front.label --label top.label {AT} {S1} --proj frac 0 1 0.2 {EVERY} --fillthresh 0.1", f"--label odd.label {AT} {S1} --proj abs 0 2 1 {EVERY} --stat-thresh 0.5",
        *(f"--label {n}.label {AT} {S1} --proj frac 0 1 0.5" for n in ("volume", "minus", "beyond", "less", "scanner", "voxel", "empty", "many")), f"--label scanner.label {AT} {S1} --proj frac 0 1 0.5 --tkr-template s1/mri/orig.mgz", f"{FRONT} {AT} --subject s1 --hemi rh --proj frac 0 1 0.5", f"{FRONT} {AT} --subject s2 --hemi lh --proj frac 0 1 0.5", *(f"{FRONT} {AT} {S1} --proj abs 0 3 1 --surf {s}" for s in ("pial", "inflated", "missing", "sphere.reg")), f"{FRONT} {AT} --subject missing --hemi lh --proj frac 0 1 0.5",
        f"{FRONT} {AT} {S1} --proj none 0 1 0.5", f"--label top.label --temp t-fine.mgz --regheader s1/mri/orig.mgz --o out.nii.gz {S1} --proj frac 0 1 0.1 {EVERY}")),
    "annotation": ("the regions of an annotation", lines(
        *(f"--annot {a} {AT} {S1} {o}" for a in ("s1/label/lh.regions.annot", "s1/label/lh.gaps.annot") for o in ("", "--proj frac 0 1 0.2 --hits h.mgz --pvf p.mgz", "--offset 1000 --fillthresh 0.02", "--proj abs 0 2 1 --stat-thresh 0.5", "--stat-thresh -1", "--stat-thresh 0.5 --hits h.mgz")), *(f"--annot {a} {AT} {S1}" for a in ("lh.gaps.annot", "lh.gaps", "gaps", "missing.annot", "s1/label/rh.regions.annot", "s2/label/lh.regions.annot", "s1/label/lh.zero.annot", "front.label", "t.mgz")), f"{GAPS} {AT} --subject s1 --hemi rh --proj frac 0 1 1", f"{GAPS} {AT} {S1} --debug-not",
        "FREESURFER_HOME=home --annot s1/label/lh.plain.annot --temp t-thin.mgz --identity --o out.mgz --subject s1 --hemi lh", f"{GAPS} {AT} {S1} --offset 2147483645", f"{GAPS} {AT} {S1} --surf missing", f"{GAPS} --temp t-own.mgz --identity --o out.mgz {S1} --proj frac 0 1 0.1")),
    "segmentation": ("a segmentation by the most voxels: thresholds, finer steps, kinds of tissue", lines(
        *(f"--seg {v}.mgz --temp t.mgz --regheader --o out.mgz --hits h.mgz --pvf p.mgz" for v in ("aseg", "plain", "bytes", "shorts", "floats", "odd", "negative", "large", "zero", "frames", "fine", "half", "unit", "flat", "missing")), "--seg aseg.nii.gz --temp t.nii.gz --regheader --o out.nii.gz --hits h.nii.gz", *(f"--seg aseg.mgz --temp {t} --regheader --o out.mgz --hits h.mgz" for t in ("t-own.mgz", "t-fine.mgz", "t-thin.mgz", "t-tagged.mgz", "t-frames.mgz", "t-nan.mgz", "t-zero.mgz", "aseg.mgz")),
        *(f"--seg aseg.mgz --temp t.mgz --o out.mgz --hits h.mgz {r}" for r in ("--identity", "--reg tk.dat", "--reg to-orig.lta", "--reg tk.dat --invertmtx", "--regheader t-own.mgz", "--regheader aseg.mgz --native-vox2ras")), *(f"--seg unit.mgz --temp t.mgz --regheader --o out.mgz --hits h.mgz --fillthresh {t}" for t in ("0.3", "0.6", "1", "1.1", "-1", "nan")), *(f"--seg {v}.mgz --temp t.mgz --regheader --o out.mgz --hits h.mgz --upsample {u}" for v in ("aseg", "zero", "bytes") for u in (1, 2, 3, 0, -2)),
        *(f"--seg {v}.mgz --temp t.mgz --regheader --o out.mgz --hits h.mgz {o}" for v in ("aseg", "unit", "no-tissue", "unknown", "negative", "large", "fine") for o in ("--ttype", "--ttype+head --upsample 2")), "--seg unit.mgz --temp t.mgz --regheader --o out.mgz --ttype --fillthresh 0.7", "--seg numbers.mgz --temp t.mgz --regheader --o out.mgz --hits h.mgz", "--seg numbers.mgz --temp t.mgz --regheader --o out.mgz --hits h.mgz --ttype", *(f"--aparc+aseg --temp t.mgz --o out.mgz {o}" for o in ("--identity --subject s1", "--reg tk.dat", "--regheader s1/mri/aparc+aseg.mgz --subject s2 --hemi lh", "--identity --subject missing", "--reg bare.dat --subject s2", "--identity --subject s1 --seg aseg.mgz", "--identity --subject s1 --sd other", "--identity --lta from-ribbon.lta")),
        f"--seg aseg.mgz {SEG} --offset 5 --stat-thresh 3 --subject s1 --hemi lh", f"--seg aseg.mgz {SEG} --subject s1 --hemi lh --proj frac 0 1 0.5", f"--seg aseg.mgz {SEG} --fill-ribbon --subject s1 --hemi lh", f"--seg aseg.mgz --identity --o out.mgz --fill-ribbon {S1}")),
    "parts": ("the parts of a voxel that a segmentation's labels fill", lines(
        *(f"--new-aseg2vol --seg {v}.mgz --temp t.mgz --regheader --o out.mgz" for v in ("aseg", "plain", "bytes", "shorts", "floats", "odd", "large", "zero", "frames", "fine", "half", "unit", "flat")), *(f"--new-aseg2vol --seg {v}.mgz --temp t.mgz --regheader --o out.mgz --resmm {k} {t}" for v in ("aseg", "unit") for k in ("1", "0.7", "3.1", "100") for t in ("", "--ttype")), *(f"{NEWER} --resmm {k}" for k in ("-1", "-2", "-0.4", "-1.5", "nan", "0", "x")), *(f"{NEWER} --resmm {k} --ttype" for k in ("-0.4", "nan", "-3")), *(f"{NEWER} --upsample {k}" for k in (0, 1, 2, 3, -2, -4)), f"{NEWER} --upsample 2 --resmm 2",
        *(f"--new-aseg2vol --seg {v}.mgz --temp t.mgz --regheader --o out.mgz --resmm 1.5 {t}" for v in ("no-tissue", "unknown", "large", "zero") for t in ("--ttype", "--ttype+head")), f"--new-aseg2vol --seg fine.mgz {SEG} --ttype", *(f"--new-aseg2vol --seg aseg.mgz --temp {t} --regheader --o out.mgz --resmm 2" for t in ("t-own.mgz", "t-fine.mgz", "t-thin.mgz", "t-tagged.mgz", "t-nan.mgz", "t-zero.mgz")), *(f"--new-aseg2vol --seg aseg.mgz --temp t.mgz --o out.mgz --resmm 2 {r}" for r in ("--identity", "--reg tk.dat", "--reg tk.dat --invertmtx", "--reg to-orig.lta")),
        f"{NEWER} --hits h.mgz --pvf p.mgz --fillthresh 0.9 --offset 3", "--new-aseg2vol --aparc+aseg --subject s1 --temp t.mgz --identity --o out.mgz --ttype", f"{NEWER} --resmm 1e-300", f"{NEWER} --resmm -inf", f"{NEWER} --resmm -inf --ttype", f"{NEWER} --resmm -3e9", "--new-aseg2vol --seg negative.mgz --temp t.mgz --regheader --o out.mgz --ttype --resmm 2")),
    "ribbon": ("labels, their numbers and annotations filled into the ribbon", [*lines(*(f"--label {n}.label {RIBBON} {S1} --label-stat st.mgz" for n in ("front", "odd", "top", "beyond", "minus", "volume", "empty", "missing", "scanner")), f"--label front.label --label top.label {RIBBON} {S1} --label-stat st.mgz --stat-thresh 1", f"--label odd.label {RIBBON} {S1} --stat-thresh nan --label-stat st.mgz", f"--label front.label {RIBBON} --subject s1 --hemi rh", f"--label s2/label/lh.part.label {RIBBON} --subject s2 --hemi lh", f"--label front.label {RIBBON} {S1} --surf inflated", f"--label front.label {RIBBON} {S1} --surf sphere.reg", *(f"--label front.label {RIBBON} --hemi lh --lta {t} --label-stat st.mgz" for t in ("from-ribbon.lta", "to-ribbon.lta", "no-ribbon.lta", "none.lta")), f"--label front.label {RIBBON} {S1} --temp t.mgz", f"--label front.label {RIBBON} {S1} --temp missing.mgz", f"--label front.label --fill-ribbon --reg tk.dat --o out.mgz {S1}", f"--label front.label --fill-ribbon --regheader t.mgz --o out.nii.gz {S1} --hits h.mgz --pvf p.mgz --offset 9 --fillthresh 0.9", f"--label scanner.label {RIBBON} {S1} --tkr-template s1/mri/orig.mgz", *(f"--annot s1/label/lh.{a}.annot {RIBBON} {S1} {o}" for a in ("regions", "gaps", "zero") for o in ("", "--label-stat st.mgz", "--stat-thresh 0.5")), f"--label front.label {RIBBON} {S1} --sd other", f"--label front.label {RIBBON} {S1} --sd nowhere", f"--label front.label --fill-ribbon --identity --o nowhere/out.mgz {S1}", f"--label front.label {RIBBON} {S1} --label-stat nowhere/st.mgz", f"--label front.label --fill-ribbon --identity --o out.xyz {S1}"), f"SUBJECTS_DIR=other FREESURFER_HOME=home --label front.label {RIBBON} {S1}", f"SUBJECTS_DIR=. FREESURFER_HOME=nowhere --label front.label {RIBBON} {S1}", f"FREESURFER_HOME=home --label front.label {RIBBON} {S1} --sd ."]),
    "defects": ("a surface's defects painted into a volume", lines(
        *(f"--defects s1/surf/lh.white {d} s1/mri/orig.mgz 1000 0 out.mgz" for d in ("d.curv", "d.mgh", "d-odd.curv", "d-high.curv", "d-none.curv", "d-short.mgh", "missing.mgh")), *(f"{D} {t} 1000 {m} out.mgz" for t in ("aseg.mgz", "bytes.mgz", "t.mgz", "t-float.mgz", "t-frames.mgz", "t-tagged.mgz", "u.mgz", "missing.mgz") for m in (0, 1)), *(f"{D} s1/mri/orig.mgz {o} 1 out.mgz" for o in (0, 1, 250, -1, 2147483640, "x")), f"{D} s1/mri/orig.mgz 7 x out.mgz", f"{D} s1/mri/orig.mgz 7 -1 out.mgz",
        f"{D} s1/mri/orig.mgz 1000 0 out.mgz front.label", f"{D} aseg.mgz 1000 1 out.mgz front.label more words", f"{D} s1/mri/orig.mgz 1000 0 out.mgz missing.label", f"{D} s1/mri/orig.mgz 1000 0 out.mgz beyond.label", f"{D} s1/mri/orig.mgz 1000 0 out.mgz empty.label", f"{D} s1/mri/orig.mgz 1000 0 out.mgz --bogus", f"{D} s1/mri/orig.mgz 1000 0 nowhere/out.mgz", f"{D} s1/mri/orig.mgz 1000 0 out.nii.gz", "--defects placeless d.curv t.mgz 5 0 out.mgz", "--defects missing d.curv t.mgz 5 0 out.mgz", f"--bogus {D} t.mgz 1 0 out.mgz", f"--o x {D} t.mgz 1 0 out.mgz")),
    "outputs": ("the outputs: formats, folders that are not there", lines(
        *(f"--label front.label --label top.label --temp t.mgz --identity --o {o}" for o in ("out.mgh", "out.nii", "out.nii.gz", "out.img", "out.xyz", "out", "nowhere/out.mgz")), *(f"{L} --hits {o}" for o in ("h.nii.gz", "h.xyz", "nowhere/h.mgz")), *(f"{L} --label-stat {o}" for o in ("st.nii.gz", "st.xyz", "nowhere/st.mgz")), *(f"{L} --pvf {o}" for o in ("p.nii.gz", "p.xyz", "nowhere/p.mgz")), *(f"--seg aseg.mgz --temp t.mgz --regheader --o {o}" for o in ("nowhere/out.mgz", "out.nii.gz", "out.mgz --hits nowhere/h.mgz", "out.mgz --pvf nowhere/p.mgz", "out.mgz --hits h.nii.gz --pvf p.nii.gz")), "--new-aseg2vol --seg aseg.mgz --temp t.mgz --regheader --o nowhere/out.mgz", "--new-aseg2vol --seg aseg.mgz --temp t.mgz --regheader --o out.nii.gz")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A line of options drawn together."""
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731

    def some(more: list[str], n: int) -> str:
        """Fewer than ``n`` of them."""
        return " ".join(more[k] for k in rng.choice(len(more), rng.integers(0, n), replace=False))

    u = lambda a, b: f"{rng.uniform(a, b):.3g}"  # noqa: E731
    way = one("--identity", "--identity", "--reg tk.dat", "--reg to-orig.lta", "--reg to-f.lta", "--reg voxels.lta", "--regheader t-own.mgz", "--regheader s1/mri/orig.mgz", "--regheader aseg.mgz")  # fmt: skip
    to = f"--temp {one('t.mgz', 't.mgz', 't-fine.mgz', 't-own.mgz', 't.nii.gz', 't-float.mgz', 't-frames.mgz', 't-tagged.mgz', 't-thin.mgz')} {way} --o {one('out.mgz', 'out.nii.gz')}"
    odds = ["--invertmtx", "--native-vox2ras", "--subject s1", "--hemi lh"]
    kind = one("label", "label", "label", "annotation", "segmentation", "segmentation", "parts", "parts", "ribbon", "defects")  # fmt: skip
    if kind in ("label", "annotation"):
        names = ["front", "top", "one", "odd", "volume", "s1/label/lh.part", "s1/label/lh.cortex", "empty", "scanner"]  # fmt: skip
        what = " ".join(f"--label {n}.label" for n in rng.choice(names, rng.integers(1, 4)))
        if kind == "annotation":
            what = f"--annot s1/label/{one('lh.regions', 'lh.gaps', 'rh.gaps')}.annot --subject s1 --hemi {one('lh', 'rh')}"  # fmt: skip
        a, b = rng.uniform(-1, 1), rng.uniform(0, 2)
        more = [
            f"--fillthresh {u(-0.01, 0.2)}", f"--labvoxvol {u(0.5, 4)}", f"--offset {rng.integers(-9, 99)}", f"--stat-thresh {u(-1, 2)}", "--label-stat st.mgz", "--hits h.mgz", "--pvf p.nii.gz", "--tkr-template s1/mri/orig.mgz",
            *[f"--proj {one('frac', 'abs')} {a:.3g} {a + b:.3g} {one(0.1, 0.25, 0.3, 1)} --subject s1 --hemi lh"] * 4, *odds[:2],
        ]  # fmt: skip
        return lines(f"{what} {to} {some(more, 7)}")[0]
    if kind in ("segmentation", "parts"):
        v = one("aseg", "plain", "bytes", "shorts", "floats", "odd", "frames", "fine", "half", "unit", "flat", "no-tissue", "large")  # fmt: skip
        more = [f"--upsample {rng.integers(-3, 4)}", "--ttype", "--ttype+head", f"--fillthresh {u(-0.1, 1)}", "--hits h.mgz", "--pvf p.mgz", *odds]  # fmt: skip
        if kind == "parts":
            more = ["--ttype", "--ttype+head", *[f"--resmm {u(0.8, 6)}"] * 3, f"--resmm {u(-3, 0)}", f"--upsample {rng.integers(-3, 4)}", *odds]  # fmt: skip
            to = f"--new-aseg2vol {to}"
        return lines(f"--seg {v}.mgz {to} {some(more, 6)}")[0]
    if kind == "ribbon":
        what = one("--label front.label", "--label odd.label --label top.label", "--annot s1/label/lh.regions.annot", "--label s1/label/lh.cortex.label")  # fmt: skip
        more = ["--label-stat st.mgz", f"--stat-thresh {u(-1, 2)}", "--lta from-ribbon.lta", "--lta to-ribbon.lta", f"--surf {one('white', 'pial', 'inflated')}", *odds[:2]]  # fmt: skip
        return lines(f"{what} {RIBBON} --subject s1 --hemi {one('lh', 'lh', 'rh')} {some(more, 5)}")[0]  # fmt: skip
    v = one("s1/mri/orig.mgz", "aseg.mgz", "t.mgz", "t-float.mgz", "t-frames.mgz", "bytes.mgz")
    return lines(f"--defects s1/surf/lh.{one('white', 'pial', 'inflated')} {one('d.curv', 'd-odd.curv', 'd-high.curv')} {v} {rng.integers(0, 3000)} {rng.integers(0, 2)} out.mgz {one('', 'front.label', 'top.label')}")[0]  # fmt: skip


#: The defects by which FreeSurfer answers from memory that is not the file's: a point at a vertex that is not there, points never
#: set, words that are no numbers, a volume without frames, labels below 0 or without a kind of tissue.
MEMORY = ("FS-441", "FS-1252", "FS-1256", "FS-1258", "FS-1263", "FS-1265", "FS-1269")

LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (40, 1), "standard": (600, 2)},
    draw,
    {
        "mask": mask,
        "memory": MEMORY,
        "crashes": ("FS-420", "FS-509"),
        "kept": ("FS-04",),
        "before": True,
    },
)

# ---------------------------------------------------------------- the calls of recon-all and of people's scripts on real heads

#: The heads and their registrations (``validation/investigations/freesurfer-cleanroom-cortex/heads.py make``, ``samples.py make``).
HEADS = ("sub-01", "sub-02", "sub-16")
ROOT = workspace() / "oracles" / "inputs" / "fs-cortex"


def real_lines(head: str) -> list[str]:
    """The parcellated segmentation on a functional image's grid by both ways and on the anatomical one, a parcellation along the normals,
    the ribbon filled, and recon-all's own calls: the defects of both surfaces (FreeSurfer's lines name its threads and seconds: one
    thread, the seconds hidden)."""
    h = ROOT / "heads" / head
    env = (
        f"SUBJECTS_DIR={ROOT}/heads FREESURFER_HOME={{home}} FREESURFER_SEED=1234 OMP_NUM_THREADS=1"
    )
    seg = f"--seg {h}/mri/aparc+aseg.mgz"
    bold = f"--temp {h}/mov.nii.gz --reg {ROOT}/bbr/{head}/bbr.lta --o out.mgz"
    texts = [
        f"{seg} {bold} --hits h.mgz --pvf p.mgz", f"{seg} --temp {h}/mri/orig.mgz --regheader --o out.mgz", f"--new-aseg2vol {seg} {bold} --ttype --resmm 0.5",
        f"--annot {h}/label/lh.aparc.annot {bold} --proj frac 0 1 0.1 --fillthresh 0.3 --subject {head} --hemi lh", f"--label {h}/label/lh.cortex.label --fill-ribbon --identity --o out.mgz --subject {head} --hemi lh --label-stat st.mgz",
        *(f"--defects {h}/surf/{s}.orig.nofix {h}/surf/{s}.defect_labels {h}/mri/orig.mgz {k} out.mgz {h}/label/{s}.nofix.cortex.label" for s, k in (("lh", "1000 0"), ("rh", "2000 1"))),
    ]  # fmt: skip
    home = freesurfer_env().get("FREESURFER_HOME", "home")
    return [f"{env.format(home=home)} {t}" for t in texts]


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    there = [h for h in HEADS if (ROOT / "heads" / h / "surf/lh.orig.nofix").exists()]
    what = "recon-all's calls and those of people's scripts on a real head"
    out += [
        Case(f"calls-{h}", "recorded", what, ("real", h))
        for h in (there[:1] if tier == "smoke" else there)
    ]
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
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on two small made subjects; on real heads the "
        "parcellated segmentation on a functional image's grid and on the anatomical one, a parcellation along the normals, the ribbon filled, and `recon-all`'s "
        "own calls (the surfaces' defects as a volume): every file and every line.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_label2vol: the clean room",
        tool="larmorx freesurfer mri_label2vol (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's mri_label2vol, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_label2vol.md` and runs of FreeSurfer's program.",
        highlights=highlights,
    )  # fmt: skip


if __name__ == "__main__":
    import sys

    fill(Path(sys.argv[1]))
