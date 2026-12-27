# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_surf2surf`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mri_surf2surf.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with three small made subjects and their values (:func:`fill`;
:mod:`~larmorx_validation.parity.freesurfer_lines`): the status, both streams and every file.
"""

from __future__ import annotations

import re
import struct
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
from larmorx_validation.parity.freesurfer_segreg import ball, geometry, label, run_lines
from larmorx_validation.parity.freesurfer_vol2surf import (
    affine,
    person,
    surface,
    transform,
    turned,
    volume_text,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-surf2surf"
PROGRAM = "mri_surf2surf"

#: The regions of the made annotations.
REGIONS = ("unknown", "front", "back", "top")
COLOURS = np.array([[25, 5, 25, 0], [220, 20, 20, 0], [20, 180, 60, 0], [60, 60, 200, 0]])


def paint(name: Path, values: np.ndarray, cut: int = 0) -> None:
    """A ``.w`` file of the values that are not 0; ``cut``: bytes missing at its end."""
    at = np.flatnonzero(values)
    three = lambda n: struct.pack(">I", n)[1:]  # noqa: E731
    body = b"".join(three(k) + struct.pack(">f", values[k]) for k in at)
    b = b"\0\0" + three(len(at)) + body
    name.write_bytes(b[: len(b) - cut])


def patch(folder: Path, name: str, unit: np.ndarray, faces: np.ndarray, keep: np.ndarray) -> None:
    """A patch of the vertices to keep, as a binary file and as text (``<name>.asc``)."""
    kept = np.flatnonzero(keep)
    border = {v for f in faces if 0 < keep[f].sum() < 3 for v in f}
    number = lambda v: -(v + 1) if v in border else v + 1  # noqa: E731
    flat = np.column_stack((unit[:, 1:] * 90, np.zeros(len(unit))))
    b = struct.pack(">ii", -1, len(kept))
    b += b"".join(struct.pack(">i3f", number(v), *flat[v]) for v in kept)
    (folder / f"{name}.patch").write_bytes(b)
    rows = [f"{number(v)} vno={v}\n{flat[v][0]:f}  {flat[v][1]:f}  {flat[v][2]:f}\n" for v in kept]
    inside = [k for k, f in enumerate(faces) if keep[f].all()]
    rows += [f"{k}\n{' '.join(map(str, faces[k]))}\n" for k in inside]
    text = f"#!ascii version of patch {name}\n{len(kept)} {len(inside)}\n{''.join(rows)}"
    (folder / f"{name}.patch.asc").write_text(text)


def more(folder: Path, level: int, r: np.random.Generator) -> None:
    """What ``mri_surf2surf`` reads of a subject beside :func:`~larmorx_validation.parity.freesurfer_vol2surf.person`'s files."""
    unit, faces = ball(level)
    n = len(unit)
    for h, side in (("lh", -1), ("rh", 1)):
        white, _ = nib.freesurfer.read_geometry(folder / f"surf/{h}.white")
        surface(folder / f"surf/{h}.orig", white + r.normal(0, 0.05, (n, 3)), faces)
        surface(folder / f"surf/{h}.pial", white * 1.1, faces)
        area = (0.5 + r.random(n)).astype(np.float32)
        nib.freesurfer.write_morph_data(folder / f"surf/{h}.area", area)
        other = "rh" if h == "lh" else "lh"
        surface(folder / f"surf/{h}.{other}.sphere.reg", 100 * unit @ turned((8, 3, -6)), faces)
        regions = np.where(unit[:, 2] > 0.4, 3, np.where(unit[:, 1] > 0.1, 1, 2))
        regions[unit[:, 0] * side < -0.8] = 0
        nib.freesurfer.write_annot(
            folder / f"label/{h}.regions.annot", regions, COLOURS, list(REGIONS), fill_ctab=True
        )
        # (the same without its colour table)
        whole = (folder / f"label/{h}.regions.annot").read_bytes()
        (folder / f"label/{h}.plain.annot").write_bytes(whole[: 4 + 8 * n])
        label(folder / f"label/{h}.part.label", np.flatnonzero(unit[:, 1] > 0.2), white)
        patch(folder / "surf", f"{h}.cut", unit, faces, unit[:, 0] * side > 0.1)
    rows = "1.05 0.02 -0.01 2\n-0.03 0.98 0.04 -5\n0.01 -0.02 1.1 3.5"
    (folder / "mri/transforms").mkdir(exist_ok=True)
    (folder / "mri/transforms/talairach.xfm").write_text(
        f"MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows};\n"
    )
    nib.save(nib.MGHImage(np.zeros((32, 32, 32), np.uint8), geometry(32)), folder / "mri/brain.mgz")


def fill(folder: Path) -> None:
    """The subjects ``s1`` and ``s3`` (642 vertices a hemisphere, their spheres turned) and ``s2`` (162, a group's), and values, from
    seeded numbers."""
    r = np.random.default_rng(31)
    for name, level, tilt in (("s1", 3, (0, 0, 0)), ("s2", 2, (3, -4, 5)), ("s3", 3, (-6, 2, 9))):
        person(folder / name, r, level, tilt)
        more(folder / name, level, r)
    # (a group's average area: of the whole surface, in the surface's file; of each vertex, in a volume beside it)
    with open(folder / "s2/surf/lh.white", "ab") as f:
        f.write(struct.pack(">iqf", 32, 4, 9000.0))
    (folder / "s3/mri/transforms/talairach.xfm").unlink()
    own = (3 + r.random(642)).astype(np.float32)
    nib.save(nib.MGHImage(own[:, None, None], np.eye(4)), folder / "s3/surf/lh.white.avg.area.mgh")

    def save(name: str, v: np.ndarray, shape: tuple[int, int, int] | None = None) -> None:
        shape = shape or (len(v), 1, 1)
        v = v.reshape((*shape, -1) if v.ndim > 1 else shape, order="F")
        make = nib.Nifti1Image if ".nii" in name else nib.MGHImage
        nib.save(make(v, np.eye(4)), folder / name)

    v1 = r.normal(2, 1, (642, 3)).astype(np.float32)
    v1[r.random(642) < 0.2] = 0
    v1[7, 1:] = 0
    save("v1.mgh", v1)
    save("one.mgh", v1[:, 0])
    save("v1.mgz", v1, (107, 1, 6))
    save("v1.nii.gz", np.round(20 * v1[:, :2]).astype(np.int16), (107, 6, 1))
    save("v2.mgh", r.normal(-1, 2, (162, 2)).astype(np.float32))
    save("bad.mgh", v1[:600])
    odd = v1.copy()
    odd[[3, 90, 200], [0, 1, 2]] = np.nan, np.inf, -np.inf
    odd[::7, 1] = -0.0
    save("odd.mgh", odd)
    save("zero.mgh", np.zeros(642, np.float32))
    save("some.mgh", (v1[:, 0] > 2).astype(np.float32))
    save("few.mgh", np.ones(162, np.float32))
    paint(folder / "v1.w", v1[:, 0])
    paint(folder / "v2.w", r.normal(-1, 2, 162).astype(np.float32))
    paint(folder / "short.w", v1[:, 0], 5)
    paint(folder / "zero.w", v1[:, 0] * 0)
    paint(folder / "tk.w", v1[:, 1])
    (folder / "empty.w").write_bytes(b"")
    nib.freesurfer.write_morph_data(folder / "v1.curv", v1[:, 0])
    tagged = np.arange(642 * 2, dtype=np.float32).reshape(642, 1, 1, 2, order="F")
    scan = (2000.0, 1.2, 30.0, 900.0, 0.0)
    mgh.write(folder / "tagged.mgz", mgh.mgh(tagged, scan=scan, dof=7, tags=header_tags()))
    selective(folder, r)
    (folder / "empty.asc").write_text("#!ascii version of patch\n")
    points = (folder / "s2/label/lh.part.label").read_text().splitlines()
    points = [points[0], str(int(points[1]) + 1), *points[2:9], "700 0 0 0 0", *points[9:], ""]
    (folder / "over.label").write_text("\n".join(points))
    registrations(folder)
    # (FreeSurfer's folder by a short name: its icosahedra are read there)
    if home := freesurfer_env().get("FREESURFER_HOME"):
        (folder / "home").symlink_to(home)


def selective(folder: Path, r: np.random.Generator) -> None:
    """Values that are a selective average (a header of its own beside them): two conditions, one of them nothing, of one estimate."""
    v = np.abs(r.normal(2, 1, (642, 1, 1, 4))).astype(np.float32)
    rows = [("TR", 2), ("TimeWindow", 20), ("TPreStim", 4), ("nCond", 2), ("Nh", 1), ("version", 2), ("TER", 2), ("DOF", 100), ("NPerCond", "10 12"), ("nruns", 1), ("ntp", 90),
            ("nrows", 1), ("ncols", 642), ("nskip", 0), ("DTOrder", 0), ("RescaleFactor", 1), ("HanningRadius", 0), ("nNoiseAC", 0), ("BrainAirSeg", 0), ("GammaFit", 0), ("NullCondId", 0),
            ("SumXtX", 5), ("hCovMtx", 0.2), ("CondIdMap", "0 1")]  # fmt: skip
    header = "".join(f"{k} {x}\n" for k, x in rows)
    for name, frames, text in (
        ("sxa", 4, header),
        ("sxb", 3, header),
        ("sxc", 2, "nothing of it\n"),
    ):
        nib.save(nib.MGHImage(v[..., :frames], np.eye(4)), folder / f"{name}.mgh")
        (folder / f"{name}.dat").write_text(text)


def registrations(folder: Path) -> None:
    """Registrations of a volume to the subjects' surfaces, as files of several kinds; one that mirrors."""
    rows = "0.99501 0.09980 0.001 0.5\n0.002 0.003 1.0 -0.7\n0.0998 -0.99501 0.004 0.3\n0 0 0 1\n"
    (folder / "tk.dat").write_text(f"s1\n5.0\n6.0\n0.15\n{rows}round\n")
    (folder / "tk2.dat").write_text(f"s1\n5.0\n6.0\n0.15\n{rows.replace('0.5', '0.9')}round\n")
    (folder / "cut.dat").write_text(f"s1\n5.0\n6.0\n0.15\n{rows[:40]}\n")
    shape = (18, 16, 14)
    bold = nib.MGHImage(np.zeros(shape, np.float32), affine(shape))
    nib.save(bold, folder / "bold.mgz")
    orig = nib.load(folder / "s1/mri/orig.mgz")
    texts = [volume_text(v, k) for v, k in ((bold, "bold.mgz"), (orig, "orig.mgz"))]
    said = "subject s1\nfscale 0.100000\n"
    move = np.eye(4)
    move[:3, :3], move[:3, 3] = turned((1, 2, -3)), (0.5, -1, 1.5)
    transform(folder / "to-orig.lta", move, 1, *texts, said)
    transform(folder / "to-bold.lta", np.linalg.inv(move), 1, *texts[::-1], said)
    mirrored = move @ np.diag((-1.0, 1, 1, 1))
    transform(folder / "mirror.lta", mirrored, 1, *texts, said)
    transform(folder / "nobody.lta", move, 1, *texts)
    none = "valid = 0  # volume info invalid\n"
    transform(folder / "none.lta", move, 1, none, none, said)


def mask(text: str) -> str:
    """What differs from run to run hidden: clocks, the folder, the machine and the user."""
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    text = re.sub(r"(?m)^(cd |sysname  |hostname |machine  |user     ).*$", r"\1*", text)
    return re.sub(r"seed = \d{5,}", "seed = *", text)


S1 = "--s s1 --hemi lh"
OUT = "--tval out.mgh"
V1 = f"{S1} --sval v1.mgh"
TO2, TO3, TO1 = (
    f"--srcsubject {a} --trgsubject {b} --hemi lh --sval {v}.mgh {OUT}"
    for a, b, v in (("s1", "s2", "v1"), ("s1", "s3", "v1"), ("s2", "s1", "v2"))
)
WHITE = f"{S1} --sval-xyz white"
SURFACE = f"{WHITE} --tval-xyz bold.mgz --tval out"
ACROSS = "--srcsubject s1 --trgsubject s2 --hemi lh"
FIELDS = ("xyz", "tal-xyz", "nxyz", "area", "rip")


def lines(*texts: str) -> list[str]:
    return [f"FREESURFER_HOME=home SUBJECTS_DIR=. {t}" for t in texts]


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "", "--bogus", "FREESURFER_HOME=home --bogus", *lines(
            "", "--help", "--HELP x", "--version", f"{V1} --VERSION", f"{V1} {OUT} -version", "--all-info --bogus", "-s", "-help", "bogus", "--bogus", "--Hemi lh",
            *(f"--{o}" for o in ("srcsubject", "sval", "sfmt", "hemi", "reg", "reg-inv", "reg-diff", "reg-inv-lrrev", "rms", "rms-mask", "mul", "div", "seed", "fwhm-src", "prune_thr", "PRUNE_THR", "srcdump", "tval-xyz", "TVAL-xyz", "proj-norm", "proj-surf", "frame", "sd", "cavtx", "sval-annot", "vtxmap", "trgicoorder")),
            "--projfrac white", "--projabs white", "--patch a b", "--mul x", "--mul 0", "--div 0", "--div x", "--div -2x --mul .5 --mul +3 --bogus", "--nsmooth-in 0 --bogus", "--nsmooth-out 0 --bogus", "--nsmooth -3 --bogus", "--nsmooth-in x --bogus", "--prune_thr x --bogus", "--mapmethod foo --bogus", "--sval-annot a --bogus",
            "--split --USEDIFF --NoUseDiff --noreshape --RESHAPE3D --old --new --HASH --usehash --NOHASH --dontusehash --SYNTH --ONES --NORM-VAR --JAC --CONV --no-cortex --cortex --prune --no-prune --no-rev-face-order --bogus", "--proj-norm a", "--proj-surf a b",
            "--s s1", V1, f"{S1} --sval v1", f"{S1} --sval v1 {OUT}", f"--sval v1.mgh --hemi lh {OUT}", f"--srcsubject s1 --sval v1.mgh --hemi lh {OUT}", f"{V1} --tval out", f"{V1} --tval out --tfmt bogus", f"{V1} {OUT} --sfmt bogus", f"{V1} --tval out --tfmt mgh", f"{V1} --sval-xyz white {OUT}", f"{V1} --tval-xyz bold.mgz --tval out", f"{V1} --tval-xyz missing.mgz --tval out",
            f"{WHITE} --tval-xyz missing.mgz --tval out", "--s s1 --sval-xyz white --tval-xyz missing.mgz --tval out", f"--s s1 --sval v1.mgh {OUT}", f"--s s1 --sval v1.mgh {OUT} --trghemi lh", f"--s s1 --sval v1.mgh {OUT} --srchemi lh", f"{V1} {OUT} --fwhm 3 --nsmooth-out 2", f"{V1} {OUT} --fwhm-src 3 --nsmooth-in 2", f"{WHITE} --tval-xyz missing.mgz --tval out --fwhm 3 --nsmooth-out 3",
            f"{WHITE} --tval-xyz missing.mgz --tval out --surfreg white --norm-var", "--srcsubject s1 --trgsubject s2 --srchemi lh --trghemi rh --sval-xyz white --tval out --tfmt gii --srcfmt mgh --surfreg white --frame 3 --fwhm-src 2.5 --fwhm-trg 1e-3 --label-src a --label-trg b --no-rev-face-order --reg tk.dat --projabs white 2 --mul 4 --reshape --synth --seed 4 --srcicoorder 2 --trgicoorder 4",
            f"{V1} {OUT} --sfmt CURV", f"{V1} {OUT} --sfmt Paint", f"{V1} --tval out --tfmt CURV", f"{V1} {OUT} --cavtx 5", f"{V1} {OUT} --cavtx 5000", f"{V1} {OUT} --cavtx -1", f"{V1} {OUT} --cavtx x", f"--sd nowhere {V1} {OUT}", f"--sd s1 {V1} {OUT} --sd .")]),
    "values": ("the values: volumes, paint and curvature files, other counts, factors, noise, ones, what cannot be read", lines(
        *(f"{S1} --sval {v} {OUT}" for v in ("v1.curv", "s1/surf/lh.depth", "s2/surf/lh.depth", "s1/label/lh.regions.annot", "s2/label/lh.regions.annot", "s1/label/lh.plain.annot", "over.label", "missing.annot", "s1/surf/lh.white")), f"--srcsubject s1 --trgsubject s2 --hemi lh --sval s1/label/lh.regions.annot --mapmethod nnf {OUT}",
        *(f"{S1} --sval {v} {OUT}" for v in ("one.mgh", "v1.mgz", "v1.nii.gz", "odd.mgh", "tagged.mgz", "bad.mgh", "missing.mgh", "missing.nii", "v2.mgh", "v1.w", "sxa.mgh", "sxb.mgh", "sxc.mgh")), *(f"{TO2.replace('v1', 'sxa')} {o}" for o in ("--mul 2 --nsmooth 1", "--tfmt w", "--split --norm-var", "--reshape", "--tval nowhere/out.mgh")), f"{S1} --sval tk.w --sfmt w {OUT}", *(f"{S1} --sval {v} --sfmt w {OUT}" for v in ("v1.w", "short.w", "empty.w", "zero.w", "missing.w", "depth", "v1.curv", "v1.mgh", "v1", "bad.mgh", "missing.mgh", "s1/surf/lh.depth", "over.label")),
        f"--s s2 --hemi lh --sval v1.w --sfmt paint {OUT}", *(f"{S1} --sval {v} --sfmt curv {OUT}" for v in ("depth", "lh.depth", "v1.curv", "./v1.curv", "v1.mgh", "./v1.mgh", "missing", "nowhere/x", "./bad.mgh")), f"--s s2 --hemi lh --sval ./v1.curv --sfmt curv {OUT}", f"{S1} --sval missing.mgh --sfmt nii {OUT}",
        f"{V1} {OUT} --mul 2 --mul 3 --div 4", f"{V1} {OUT} --mul 1", f"{V1} {OUT} --mul 0", f"{V1} {OUT} --mul -1.7", f"{S1} --sval odd.mgh {OUT} --div 3", f"{V1} {OUT} --synth --seed 5", f"{V1} {OUT} --synth --seed 5 --norm-var", f"{V1} {OUT} --ones", f"{V1} {OUT} --ones --synth --seed 7 --mul 3", f"{V1} {OUT} --norm-var", f"{S1} --sval odd.mgh {OUT} --norm-var",
        f"{S1} --sval zero.mgh {OUT} --norm-var", f"{V1} {OUT} --srcdump d1 --trgdump d2 --cavtx 0", f"{V1} {OUT} --srcdump nowhere/d1", f"{V1} {OUT} --trgdump nowhere/d2", f"{S1} --sval odd.mgh {OUT} --srcdump d1 --trgdump d2 --surfreg white", f"{S1} --sval-area white --sfmt paint {OUT}", f"{S1} --sval-area white --sfmt curv {OUT}")),
    "surfaces": ("what a surface itself holds: positions, normals, areas, annotations; registrations and projections; surfaces as outputs", lines(
        *(f"--s {s} --hemi lh --sval-{f} white {OUT}" for s in ("s1", "s2", "s3") for f in FIELDS), f"{S1} --sval-xyz white --sval-nxyz white --sval-area white {OUT}", f"{S1} --sval-area white --sval-xyz white {OUT}", f"{S1} --sval-xyz missing {OUT}",
        *(f"{SURFACE} {o}" for o in ("", "--surfreg white --norm-var", "--mul 2 --cortex", *(f"--reg {r}" for r in ("to-orig.lta", "to-bold.lta", "nobody.lta", "none.lta", "tk.dat", "tk.dat s2/mri/orig.mgz", "mirror.lta", "mirror.lta --no-rev-face-order", "missing.lta", "missing.dat", "cut.dat", "to-orig.lta bold.mgz", "tk.dat missing.mgz", "tk.dat -5", "to-orig.lta -x", "tk.dat --reg-diff tk2.dat", "tk.dat --reg-diff to-orig.lta", "tk.dat --reg-inv tk2.dat", "s1/mri/orig.mgz")),
          *(f"--reg-inv {r}" for r in ("to-orig.lta", "mirror.lta", "tk.dat", "tk.dat bold.mgz", "missing.lta", "missing.dat", "to-orig.lta bold.mgz")), *(f"--reg-inv-lrrev {r}" for r in ("tk.dat", "to-orig.lta", "nobody.lta", "missing.dat", "missing.lta", "to-orig.lta bold.mgz")), "--reg-diff tk2.dat", "--reg-diff missing.dat", "--reg-diff missing.lta", "--reg-diff tk2.dat bold.mgz")),
        f"{S1} --sval-tal-xyz white --tval-xyz bold.mgz --tval out --reg tk.dat", f"{S1} --sval-tal-xyz white --tval-xyz bold.mgz --tval out --reg mirror.lta --reg-diff tk2.dat", f"{WHITE} {OUT} --reg tk.dat", f"{WHITE} {OUT} --reg mirror.lta", f"{V1} {OUT} --reg mirror.lta", f"{S1} --sval-nxyz white {OUT} --reg tk.dat", f"{ACROSS} --sval-xyz white --tval-xyz bold.mgz --tval out", f"{ACROSS} --sval-xyz white --tval-xyz bold.mgz --tval out --reg mirror.lta",
        *(f"{S1} {o} --tval out" for o in ("--projfrac white .5", "--projabs white .5", "--projabs white 0", "--projabs white -1.3 --tval-xyz bold.mgz", "--projfrac white x", "--projfrac white .5 --projabs pial 1", "--projfrac white .5 --sval v1.mgh", "--projfrac missing .5", "--projabs white 2 --reg mirror.lta", "--projabs white 2 --sval-area white", "--projabs white 2 --sval-tal-xyz white")), f"{S1} --projabs white .5 {OUT}", f"{ACROSS} --projfrac white .5 --tval out",
        *(f"{WHITE} --tval-xyz bold.mgz --tval {f}" for f in ("out.gii", "out.asc", "out.tri", "out.geo", "out.stl", "out.vtk", "nowhere/out", "nowhere/out.gii", "s1/surf/lh.new", "v1.curv")), "--s s3 --hemi rh --sval-xyz pial --tval-xyz s1/mri/orig.mgz --tval out",
        *(f"{S1} --sval-annot {a}" for a in ("regions.annot --tval out.mgh", "regions --tval out.annot", "lh.regions.annot --tval out.annot", "s1/label/lh.regions.annot --tval ./out", "regions --tval ./out.annot", "regions --tval ./out.gii", "regions --tval ./out.nii.gz", "missing --tval out.annot", "regions --tval nowhere/out.annot", "plain --tval ./out.annot", "regions --tval lh.out.annot", "regions --o out.annot --srcsurfreg white --trgsurfreg pial", "regions --o out.annot --cortex --no-cortex",
          "regions --o out.annot --label-src x --cortex --no-cortex", "regions --o out.annot --cortex --label-src x", "regions --o ./out.annot --label-src lh.part.label --mapmethod nnfr", "regions --sval-xyz white --tval out.mgh", "regions --sval v1.mgh --tval out.mgh", "regions --tval ./out --tfmt w", "regions --tval ./out --tfmt curv", "regions --tval ./out.annot --nsmooth 2", "s2/label/lh.regions.annot --tval ./out.annot")),
        *(f"{ACROSS} --sval-annot {a}" for a in ("regions --tval out.annot", "regions --tval ./out.annot --mapmethod nnfr", "regions --tval ./out.mgz", "regions --tval ./out.annot --cortex")), f"{WHITE} --sval-annot regions --o ./out.mgh")),
    "rms": ("how far a registration moves the vertices: masks, what is missing", lines(
        *(f"{S1} --rms r.dat {o}" for o in ("", "--sval-xyz white", "--sval-xyz white --tval out.mgh", "--sval-xyz white --reg tk.dat", "--sval v1.mgh --reg tk.dat", "--sval-nxyz white --reg tk.dat", "--sval v1.mgh", "--sval-tal-xyz white --tval-xyz bold.mgz --tval out", "--sval-tal-xyz white --reg tk.dat", "--sval-xyz white --reg tk.dat --reg-diff tk2.dat", "--sval-tal-xyz white --reg tk.dat --reg-diff tk2.dat --projabs white 3",
          "--sval missing --reg tk.dat", *(f"--sval-xyz white --reg tk.dat --rms-mask {m}" for m in ("some.mgh", "missing.mgh", "v1.mgz", "few.mgh", "zero.mgh", "v1.mgh", "odd.mgh")))), f"{WHITE} --reg tk.dat --rms nowhere/r.dat", f"{WHITE} --reg tk.dat --rms r.dat --surfreg missing", "--s s1 --hemi rh --sval-xyz pial --reg to-orig.lta --reg-diff to-bold.lta --rms r.dat")),
    "mapping": ("the way between two surfaces: forward, both ways, shared out, every search, icosahedra, reports", lines(
        *(f"{t} {o}" for t in (TO2, TO1, TO3) for o in ("", "--mapmethod nnf", "--jac", "--jac --mapmethod nnf", "--nohash", "--nohash --jac", "--nohash --mapmethod nnf", "--new", "--new --nohash", "--new --jac", "--new --mapmethod nnf", "--new --jac --mapmethod nnf --nohash", "--srchits h1 --srcdist h2 --trghits h3 --trgdist h4.mgh --vtxmap h5", "--mapmethod nnf --srchits h1 --srcdist h2 --trghits h3 --trgdist h4.mgh", "--nohash --srcdist h2 --trgdist h4.mgh --vtxmap h5", "--jac --srchits h1 --srcdist h2 --trghits h3 --trgdist h4.mgh --vtxmap h5")),
        f"{TO2} --new --srchits h1 --srcdist h2 --trghits h3 --trgdist h4.mgh --vtxmap h5", f"{TO2} --srchits h1.mgh --srcdist h2.mgh --trghits h3.mgh --trgdist h4", *(f"{TO2} --{o} nowhere/h" for o in ("srchits", "srcdist", "trghits", "trgdist", "vtxmap")), f"{TO2} --trgdist nowhere/h.mgh", f"{TO2} --srchits nowhere/h.mgh", f"{V1} {OUT} --srchits h1 --srcdist h2 --trghits h3 --trgdist h4.mgh --vtxmap h5", f"{TO2.replace('v1', 'odd')}", f"{TO2.replace('v1', 'odd')} --jac",
        f"{V1} {OUT} --surfreg missing", f"{V1} {OUT} --trgsurfreg inflated", f"{V1} {OUT} --srcsurfreg inflated --new", f"{V1} {OUT} --trgsurfreg missing", f"{V1} {OUT} --dual-hemi", f"--s s1 --sval v1.mgh --srchemi lh --trghemi rh {OUT} --dual-hemi", f"--s s1 --sval v1.mgh --srchemi lh --trghemi rh {OUT}", f"--s nobody --hemi lh --sval v1.mgh {OUT}", f"--srcsubject s1 --trgsubject nobody --hemi lh --sval v1.mgh {OUT}",
        *(f"--srcsubject ico --trgsubject s1 --hemi lh {o} {OUT}" for o in ("--sval v1.mgh", "--sval v1.mgz", "--sval bad.mgh", "--sval missing.mgh", "--sval v1.w --sfmt w", "--sval v1.w --sfmt curv", "--srcicoorder 3 --sval v1.w --sfmt w", "--srcicoorder 9 --sval v1.mgh", "--srcicoorder 2 --sval v2.mgh --new", "--srcicoorder 2 --sval v1.mgh", "--srcicoorder -1 --sval v1.mgh", "--sval-xyz white", "--srcicoorder 3 --sval-xyz white", "--sval empty.w --sfmt w", "--sval short.w --sfmt w", "--sval missing.w --sfmt w", "--sval zero.w --sfmt w", "--srcicoorder 3 --sval v1.mgh --cortex", "--srcicoorder 3 --sval v1.mgh --fwhm-src 4")),
        *(f"--srcsubject s1 --trgsubject ico --hemi lh --sval v1.mgh {OUT} {o}" for o in ("", "--trgicoorder 2 --reshape", "--trgicoorder 2 --reshape-factor 3", "--trgicoorder 4 --nohash", "--trgicoorder 9", "--trgicoorder 3 --nsmooth 3", "--trgicoorder 2 --fwhm 5", "--trgicoorder 2 --tfmt curv")), f"--s ico --hemi lh --sval v1.mgh {OUT}", f"--s ico --srcicoorder 3 --trgicoorder 3 --hemi lh --sval v1.mgh {OUT}", f"--s ico --trgicoorder 3 --hemi lh --sval v1.mgh {OUT}", f"--s ico --trgicoorder 2 --hemi lh --sval v1.mgh {OUT} --fwhm 9",
        f"{V1} {OUT} --cavtx 4 --surfreg missing", f"--srcsubject ico --trgsubject s1 --hemi lh --sval v1.mgh {OUT} --cavtx 4", f"--srcsubject s1 --trgsubject s3 --hemi lh --sval tagged.mgz {OUT} --trgdist h4.mgh",
        # (found by random testing: vertices far from every other, equally near in single precision; the counts that stay with the target)
        *(f"--srcsubject {a} --trgsubject {b} --hemi rh --sval one.mgh {OUT} --trgsurfreg inflated {o}" for a, b in (("s1", "s2"), ("s3", "s1")) for o in ("--new", "--vtxmap h5 --srcdist h2", "--nohash --jac --trgdist h4.mgh")), "--srcsubject s3 --trgsubject s2 --hemi rh --sval one.mgh --tval ./out --tfmt w --frame 1 --trghits h3", f"{V1} {OUT} --srcsurfreg sphere.reg", f"{V1} {OUT} --surfreg sphere.reg", f"--s ico --srcicoorder 3 --trgicoorder 3 --hemi lh --sval v1.mgh {OUT} --reshape", *(f"FS_MRISAPPLYREG_STVPAIR=pairs {TO1} --new {o}" for o in ("", "--nohash", "--jac --mapmethod nnf")))),
    "smoothing": ("averages with the neighbours', by a count and by a width, masks, pruning, the Gaussian on the sphere", lines(
        *(f"{V1} {OUT} {o}" for o in ("--nsmooth-in 2", "--nsmooth 2", "--fwhm 12", "--fwhm-src 7.3", "--fwhm-src 12 --fwhm-trg 9 --label-src lh.cortex.label --label-trg lh.part.label", "--label-src lh.cortex.label", "--label-src cortex", "--label-src s1/label/lh.part.label", "--label-src lh.cortex.label --label-invert", "--label-src lh.cortex.label --label-invert --nsmooth-in 1", "--label-trg lh.cortex.label --label-invert", "--label-trg lh.cortex.label --nsmooth-out 1", "--prune", "--prune --nsmooth-in 1",
          "--prune --nsmooth-in 1 --label-src lh.cortex.label", "--prune --nsmooth-out 1", "--prune --nsmooth-out 1 --label-trg lh.cortex.label", "--prune --prune_thr 2 --nsmooth-in 1", "--prune --prune_thr -1 --nsmooth-in 1", "--prune --nsmooth-in 2 --nsmooth-out 1", "--prune --nsmooth-in 1 --mul 0", "--label-src missing", "--label-trg missing.label", "--label-src ./over.label", "--label-src ./over.label --nsmooth-in 1", "--label-src ./over.label --label-invert", "--label-trg ./over.label", "--label-trg ./over.label --nsmooth-out 1", "--fwhm -5", "--fwhm x --fwhm-src 0", "--fwhm 2", "--cortex", "--cortex --nsmooth 1 --nsmooth-in 1",
          "--conv --fwhm 12", "--conv --fwhm-src 12", "--conv --fwhm 5 --surfreg white", "--conv --nsmooth-in 3", "--conv --nsmooth 3", "--conv", "--conv --fwhm 2", "--conv --fwhm 25 --label-trg lh.cortex.label", "--conv --fwhm-src 10 --cortex --prune")), *(f"{TO2} {o}" for o in ("--prune --nsmooth-out 1", "--fwhm-src 3 --fwhm 25 --cortex", "--conv --fwhm 25", "--prune --nsmooth-in 1 --nsmooth-out 1", "--label-trg ./over.label")), *(f"{TO3} {o}" for o in ("--prune --nsmooth-out 1", "--prune --nsmooth-in 1 --nsmooth-out 1", "--fwhm 12")),
        f"--s s2 --hemi lh --sval v2.mgh {OUT} --fwhm 40", f"--s s3 --hemi lh --sval v1.mgh {OUT} --fwhm 40", f"--s s3 --hemi lh --sval v1.mgh {OUT} --conv --fwhm 25", *(f"{S1} --sval odd.mgh {OUT} {o}" for o in ("--nsmooth 3", "--nsmooth-in 1 --cortex", "--conv --fwhm 14", "--cortex", "--prune --nsmooth 1")), f"{S1} --sval v1.w --sfmt w {OUT} --cortex", f"{S1} --sval v1.nii.gz {OUT} --cortex --nsmooth 1", f"FS_MRIMASK_ALLOW_DIFF_GEOM=1 {V1} {OUT} --cortex",
        # (found by random testing: the signs of what is no number, distances kept in single precision)
        f"--s ico --trgicoorder 2 --hemi lh --sval odd.mgh {OUT} --nsmooth-in 1 --norm-var", "--srcsubject s2 --trgsubject s1 --srchemi rh --trghemi lh --sval-annot regions --tval ./out.annot --nsmooth-in 1 --conv", f"--s s2 --srchemi rh --trghemi lh --sval v2.mgh {OUT} --conv --fwhm 9 --trgsurfreg inflated")),
    "patches": ("patches: every kind of file, the edge grown, what cannot be read or written", lines(
        *(f"{S1} --patch {o}" for o in ("lh.cut.patch white 0 --tval out.patch", "cut.patch white 0 --tval out.patch", "s1/surf/lh.cut.patch white 0 --tval ./out.patch", "missing white 0 --tval ./out.patch", "cut.patch white 0 --tval nowhere/out.patch", "cut.patch white 2 --tval ./out.patch --sval v1.mgh", "cut.patch white -1 --tval ./out.patch", "cut.patch pial 2 --tval ./out.patch", "cut.patch.asc white 1 --tval ./out.patch", "cut.patch white 1 --tval ./out.asc", "s1/label/lh.part.label white 0 --tval ./out.patch", "./some.mgh white 0 --tval ./out.patch", "./few.mgh white 0 --tval ./out.patch", "./over.label white 0 --tval ./out.patch",
          *(f"cut.patch white 0 {o}" for o in ("--sval-xyz white --tval out.mgh", "--sval-area white --tval ./out.patch", "--sval-nxyz white --tval ./out.patch", "--sval-annot regions --tval ./out.annot", "--projabs white 2 --tval out", "--sval-area white --tval ./out --tfmt w", "--sval-nxyz white --tval ./out --tfmt w", "--sval-xyz white --tval ./out --tfmt curv --frame 1")), "cut.patch white 0 --tval out --tfmt w", "cut.patch missing 0 --tval ./out.patch", "./empty.asc white 0 --tval ./out.patch", "./v1.w white 0 --tval ./out.patch", "cut.patch white 0 --tval nowhere/out.asc", "cut.patch white 0 --tval ./out.patch --surfreg white")), *(f"{ACROSS} --patch {o}" for o in ("cut.patch white 0 --tval ./out.patch", "cut.patch white 2 --tval ./out.patch", "cut.patch.asc white 1 --tval ./out.asc", "cut.patch missing 2 --tval ./out.patch", "cut.patch white 1 --tval ./out.patch --mapmethod nnf")))),
    "alone": ("a surface moved along its normals: by a distance, by values", lines(
        *(f"--proj-norm {o}" for o in (f"s1/surf/lh.white 2 {o}" for o in ("out", "out --bogus", "nowhere/out", "out.gii", ""))), "--proj-norm missing 2 out", "--proj-norm s1/surf/lh.white x out", "--proj-norm s2/surf/lh.pial -0.7 out", *(f"--proj-surf {o}" for o in ("s1/surf/lh.white one.mgh 0.5 out", "s1/surf/lh.white v1.mgh -1.3 out.gii", "s1/surf/lh.white v1.nii.gz 0.5 out", "s1/surf/lh.white bad.mgh 0.5 out", "s2/surf/lh.white v2.mgh 0.5 out --bogus", "missing one.mgh 0.5 out", "s1/surf/lh.white missing.mgh 0.5 out", "s1/surf/lh.white one.mgh x out", "s1/surf/lh.white one.mgh 0.5 nowhere/out",
          "s1/surf/lh.white one.mgh 0.5", "missing one.mgh 0.5", "s1/surf/lh.white odd.mgh 0.5 out")), "--bogus --proj-norm s1/surf/lh.white 2 out")),
    "outputs": ("the outputs: formats, frames, shapes, colour tables, what cannot be written", lines(
        *(f"{S1} --sval {v} --tval {f}" for v in ("v1.mgh", "tagged.mgz") for f in ("out.mgz", "out.nii", "out.nii.gz", "out.gii", "out.img", "out.xyz", "nowhere/out.mgh", "nowhere/out.gii", "nowhere/out.nii.gz")), *(f"{V1} --tval {o}" for o in ("out.w --tfmt w", "./out --tfmt paint", "out.w --tfmt w --frame 1", "./out.w --tfmt paint --frame 7", "./out.w --tfmt paint --frame -1", "out --tfmt curv", "./out --tfmt curv --frame 1", "./lh.out --tfmt curv --frame 8", "nowhere/out --tfmt curv", "nowhere/out --tfmt w", "out.mgh --tfmt w --reshape --split", "out.mgz --tfmt curv", "./out.gii --tfmt curv", "./out.asc --tfmt curv", "out.mgz --tfmt nii", "out.curv", "out.gii --tfmt gii")),
        f"{S1} --sval depth --sfmt curv --tval ./out --tfmt curv --frame 2", f"{S1} --sval depth --sfmt curv --tval ./out --tfmt curv", f"{S1} --sval v1.w --sfmt w --tval ./out --tfmt w --frame 2", f"{S1} --sval v1.w --sfmt paint --tval ./out --tfmt curv", f"{S1} --sval odd.mgh --tval ./out --tfmt w", *(f"{V1} {OUT} {o}" for o in ("--reshape", "--reshape --reshape-factor 4", "--reshape-factor 3", "--reshape --reshape-factor 200", "--reshape --reshape-factor 0", "--reshape --reshape-factor -3", "--reshape-factor 3 --noreshape", "--reshape3d", "--reshape --reshape3d", "--reshape3d --reshape", "--split", "--reshape --split --mul 2 --ones", "--split --norm-var")),
        f"{S1} --sval one.mgh --tval nowhere/out.nii.gz --split", f"{S1} --sval one.mgh --tval ./s1/out.nii.gz --split", f"{S1} --sval one.mgh --tval out --tfmt mgh --split", f"{S1} --sval tagged.mgz --tval out.mgz --split", f"{S1} --sval tagged.mgz --tval out.mgz --reshape", f"{TO2.replace('v1.mgh', 'tagged.mgz')} --mapmethod nnf", f"{TO2} --reshape", f"{TO2} --tfmt curv", f"{TO2} --trgdump d2")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A line of options drawn together."""
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    counts = {"s1": 642, "s2": 162, "s3": 642, "ico": 642}
    source, target = (
        one("s1", "s1", "s2", "s3", "ico"),
        one("s1", "s2", "s3", "s3", "ico --trgicoorder 2", "ico --trgicoorder 4", "same"),
    )
    who = (
        f"--s {source}"
        if target == "same" and source != "ico"
        else f"--srcsubject {source} --trgsubject {target.replace('same', 's1')}"
    )
    sides = one(
        "--hemi lh",
        "--hemi lh",
        "--hemi rh",
        "--srchemi lh --trghemi rh",
        "--srchemi rh --trghemi lh",
    )
    large = counts[source] == 642
    values = (
        one("v1.mgh", "v1.mgh", "v1.mgz", "v1.nii.gz", "odd.mgh", "one.mgh", "tagged.mgz")
        if large
        else "v2.mgh"
    )
    values = f"--sval {values}"
    out = one("out.mgh", "out.mgh", "out.nii.gz", "out.gii", "./out --tfmt w", "./out --tfmt curv")
    kind = rng.random()
    x = lambda a, b: f"{rng.uniform(a, b):.2f}"  # noqa: E731
    way = one(
        "--reg tk.dat",
        "--reg to-orig.lta",
        "--reg mirror.lta",
        "--reg-inv tk2.dat",
        "--reg-inv-lrrev tk.dat",
        "",
    )
    if source != "ico" and kind < 0.35:
        field = one("xyz", "xyz", "tal-xyz", "nxyz", "area", "annot")
        field = "xyz" if source == "s3" and field == "tal-xyz" else field
        surface = one("white", "pial", "inflated")
        values = f"--sval-{field} {'regions' if field == 'annot' else surface} {way}"
        if field == "annot":
            out = one("./out.annot", "out.annot", "./out.mgz")
        elif "xyz" in field and field != "nxyz" and kind < 0.2:
            moved = one(
                "", "", f"--projabs {surface} {x(-2, 2)}", f"--projfrac {surface} {x(-1, 1)}"
            )
            if field == "tal-xyz" and moved:
                moved = f"{moved} --sval-tal-xyz {surface}"
            values, out = (
                f"{values} {moved} --tval-xyz bold.mgz",
                one("./out", "./out.gii", "./out.asc"),
            )
    near = large or "s2" in target
    more = [
        *[f"--{one('fwhm-src', 'nsmooth-in')} {rng.integers(1, 9)}", f"--{one('fwhm', 'nsmooth-out')} {rng.integers(1, 12)}"] * 2, "--label-src lh.cortex.label", "--label-trg lh.part.label", "--label-invert", "--cortex", "--prune", f"--prune_thr {x(0, 2)}", *[f"--mapmethod {one('nnf', 'nnfr')}", "--jac", "--new", "--nohash", "--hash"] * 2, "--conv",
        f"--mul {x(-3, 3)}", f"--div {x(1, 3)}", f"--synth --seed {rng.integers(1, 999)}", "--ones", "--norm-var", "--srchits h1", "--srcdist h2", "--trghits h3", "--trgdist h4.mgh", "--vtxmap h5", "--srcdump d1", "--trgdump d2", f"--frame {rng.integers(0, 2)}", f"--cavtx {rng.integers(0, 162)}",
        "--reshape", f"--reshape-factor {rng.integers(1, 12)}", "--split", "--srcsurfreg white", "--trgsurfreg inflated", "--surfreg pial", "--no-rev-face-order", "--reg-diff tk2.dat", "--dual-hemi",
    ]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 8), replace=False)
    picked = [more[k] for k in chosen if near or "fwhm" not in more[k]]
    return lines(" ".join([who, sides, values, f"--tval {out}", *picked]))[0]


LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (40, 1), "standard": (600, 2)},
    draw,
    {"mask": mask, "memory": ("FS-2368", "FS-2369"), "before": True},
)

# ---------------------------------------------------------------- the calls of recon-all's chain and of people's scripts on real heads

#: The heads and their registrations (``validation/investigations/freesurfer-cleanroom-cortex/heads.py make``, ``samples.py make``).
HEADS = ("sub-01", "sub-02", "sub-16")
ROOT = workspace() / "oracles" / "inputs" / "fs-cortex"


def real_lines(head: str) -> list[str]:
    """The thickness on fsaverage as `mris_preproc` asks for it, the areas shared out, fsaverage's parcellation on the head, the white
    surface in a functional image's space; for ``fsaverage``, `recon-all -qcache`'s smoothing."""
    env = f"SUBJECTS_DIR={ROOT}/heads FREESURFER_HOME=/nowhere"
    if head == "fsaverage":
        same = f"{env} --s fsaverage --hemi rh --sval thickness --sfmt curv --tval out.mgh"
        return [f"{same} --prune --cortex --fwhm {w}" for w in (0, 5, 25)]
    return [
        f"{env} --srcsubject {head} --trgsubject fsaverage --hemi lh --sval thickness --sfmt curv --tval out.mgh",
        f"{env} --srcsubject {head} --trgsubject fsaverage --hemi rh --sval-area white --jac --tval out.mgh --srchits h.w --srcdist d.w",
        f"{env} --srcsubject fsaverage --trgsubject {head} --hemi lh --sval-annot aparc.annot --tval ./out.annot",
        f"{env} --s {head} --hemi rh --sval-xyz white --reg {ROOT}/bbr/{head}/bbr.lta --tval-xyz {ROOT}/heads/{head}/mov.nii.gz --tval out",
    ]


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    if (ROOT / "heads/fsaverage").exists():
        there = [h for h in HEADS if (ROOT / "bbr" / h / "bbr.lta").exists()]
        chosen = there[:1] if tier == "smoke" else [*there, "fsaverage"]
        what = "the calls of FreeSurfer's group analysis on a real head"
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
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on three small made subjects; on real heads the "
        "thickness and the areas on `fsaverage`, its parcellation on a head, a surface in a functional image's space, `recon-all -qcache`'s smoothing: every file and every line.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_surf2surf: the clean room",
        tool="larmorx freesurfer mri_surf2surf (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's mri_surf2surf, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_surf2surf.md` and runs of FreeSurfer's program.",
        highlights=highlights,
    )  # fmt: skip


if __name__ == "__main__":
    import sys

    fill(Path(sys.argv[1]))
