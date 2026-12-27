# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_convert`` (the clean room of crate larmorx-fs-measures, written from ``specs/mris_convert.md``) with FreeSurfer
8.2.0's program, which is run, never opened.

Each line runs in a folder with one subject made for it: a folded ball in every format of surfaces, with a volume's geometry and without, overlays, an
annotation, labels, paint files, a patch, a group's surface. What ``vertexvol`` asks of it on the recorded heads is run again too
(:mod:`~larmorx_validation.parity.freesurfer_recorded_calls`). ``-v`` is never given (FreeSurfer's licence check takes it for a level of debugging).
NOT FINISHED: the program's clean room is not whole, and the suite is in no list yet.
"""

from __future__ import annotations

import re
import shlex
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_curvature_stats import label, sheet
from larmorx_validation.parity.freesurfer_inflate import folded, gifti, sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_paint import curvature

SUITE = "freesurfer-surface-convert"
PROGRAM = "mris_convert"


def annotation(codes: np.ndarray, entries: list[tuple] | None) -> bytes:
    """An annotation file: a number per vertex and, when given, the table of the regions' colours."""
    n = len(codes)
    b = struct.pack(">i", n) + np.stack([np.arange(n), codes], 1).astype(">i4").tobytes()
    return b if entries is None else b + mgh.colour_table(entries)


def paint(v: np.ndarray) -> bytes:
    """A paint file: a time, how many, and for each vertex its number and its value."""
    rows = b"".join(struct.pack(">I", k)[1:] + struct.pack(">f", x) for k, x in enumerate(v))
    return struct.pack(">h", 0) + struct.pack(">I", len(v))[1:] + rows


def fill(where: Path) -> None:
    rng = np.random.default_rng(31)
    surf, labels = where / "sd/s/surf", where / "sd/s/label"
    for d in (surf, labels, where / "sd/s/mri/transforms", where / "out"):
        d.mkdir(parents=True)
    at, f = folded(rng, 3, 0.25, 0.1)
    n = len(at)
    for hemi in ("lh", "rh"):
        for name, size in (("white", 1.0), ("pial", 1.1), ("orig", 0.98), ("inflated", 1.4)):
            (surf / f"{hemi}.{name}").write_bytes(surface(at * size, f, 1.0))
        (labels / f"{hemi}.cortex.label").write_text(label([(int(v), *at[v], 0.5) for v in np.flatnonzero(at[:, 2] > -20)]))  # fmt: skip
        for name in ("thickness", "curv"):
            (surf / f"{hemi}.{name}").write_bytes(
                curvature(np.round(rng.normal(size=n), 3), len(f))
            )
    (surf / "lh.bare").write_bytes(surface(at, f))
    (surf / "lh.coarse").write_bytes(surface(sphere(2)[0] * 40, sphere(2)[1], 1.0))
    small, g = sphere(1)
    (surf / "lh.small").write_bytes(surface(small * 30, g, 1.0))
    flat, h = sheet(6)
    (surf / "lh.open").write_bytes(surface(flat, h, 1.0))
    (surf / "lh.g.gii").write_bytes(gifti(at, f))
    (surf / "lh.short").write_bytes(curvature(rng.normal(size=n - 5), len(f)))
    (surf / "lh.text").write_text("nothing\n")
    mgh.write(surf / "lh.stack.mgh", mgh.mgh(rng.normal(size=(n, 1, 1, 3)).astype(np.float32)))
    mgh.write(surf / "lh.one.mgz", mgh.mgh(rng.normal(size=(n, 1, 1)).astype(np.float32)))
    mgh.write(where / "sd/s/mri/T1.mgz", mgh.mgh(np.zeros((32, 30, 28), np.uint8), kind=mgh.UCHAR, voxel=(1.5, 1.25, 1), centre=(3, -4, 5)))  # fmt: skip
    colours = [(k, f"r{k}", 20 * k + 5, 250 - 30 * k, 7 * k, 0) for k in range(5)]
    codes = np.array([20 * k + 5 + 256 * (250 - 30 * k) + 65536 * 7 * k for k in range(5)])
    region = (np.arange(n) // 40) % 5
    (labels / "lh.p.annot").write_bytes(annotation(codes[region], colours))
    (labels / "lh.plain.annot").write_bytes(annotation(codes[region], None))
    (where / "p.ctab").write_text("".join(f"{k} n{k} {20 * k + 5} {250 - 30 * k} {7 * k} 0\n" for k in range(5)))  # fmt: skip
    (where / "stats.txt").write_text("r1 2.5\nr3 -1\nr9 4\n")
    part = [(int(v), *at[v], float(rng.uniform())) for v in np.flatnonzero(at[:, 0] > 9)]
    (labels / "lh.part.label").write_text(label(part))
    (labels / "lh.beyond.label").write_text(label([*part[:3], (n + 2, 0, 0, 0, 1)]))
    (where / "v.w").write_bytes(paint(np.round(rng.normal(size=20), 2)))
    (where / "v.txt").write_text("0\n5\n" + "".join(f"{k} {k / 4 - 1}\n" for k in range(4)) + "x\n")
    (where / "one.txt").write_text("0\n")
    (where / "names.txt").write_text("r1 2.5\nnothing\n\nr2\nr3 -1\n")
    # a surface in scanner coordinates (its number in the file), a group's surface, a part cut out
    whole = surface(at, f, 1.0)
    (surf / "lh.scanner").write_bytes(
        whole.replace(struct.pack(">ii", 2, 0), struct.pack(">ii", 2, 1), 1)
    )
    (surf / "lh.group").write_bytes(whole + struct.pack(">iqf", 19, 4, 5000.0))
    kept = np.flatnonzero(at[:, 1] > -10)
    inner = np.flatnonzero(at[:, 1] > -4)
    for hemi in ("lh", "rh"):
        rows = b"".join(struct.pack(">i3f", (v + 1) if v in inner else -(v + 1), *at[v, :2], 0.0) for v in kept)  # fmt: skip
        (surf / f"{hemi}.cut.patch").write_bytes(struct.pack(">ii", -1, len(kept)) + rows)
    (where / "sd/s/mri/transforms/talairach.xfm").write_text("MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n1.1 0 0.05 3\n0 0.95 0.1 -2\n-0.1 0 1.05 1.5;\n")  # fmt: skip


W = "sd/s/surf/lh.white"
IN = {"white": W, "bare": "sd/s/surf/lh.bare", "gifti": "sd/s/surf/lh.g.gii", "open": "sd/s/surf/lh.open"}  # fmt: skip
OUT = ("out/lh.o", "out/o.gii", "out/lh.o.asc", "out/o.vtk", "out/o.stl", "out/lh.o.tri", "out/o.geo", "out/o.ico", "out/o.mgz", "out/o.nii.gz", "o")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, what does not go together", [
        "", "--help", "--version", "--all-info", "-?", "-u", "-h", "-x a b", "--zz a b", "-", "a", f"{W}", f"{W} a b", f"--combinesurfs {W} a", "nosuch out/lh.o", f"{W} no/lh.o", f"{W} no/o.gii",
        *(f"--{o}" for o in ("da_num", "upsample", "to-surf", "vol-geom", "label2mask", "area", "angle", "volume", "volume2", "to-curv", "max-edge-stat", "annot", "ctab", "parcstats", "label", "labelstats", "giftioutdir")), "-c", "-f", "-o", "-s", "-t", "--upsample 1", "--volume s", "--volume s lh", "--label a",
        f"-c a b {W} o.gii", f"--mergegifti -c a {W} o.mgh", f"--splitgifti {W} o", "--splitgifti sd/s/surf/lh.g.gii o.gii", f"--combinesurfs -c a {W} {W} o", f"--to-scanner --to-tkr {W} out/lh.o", f"-t s -c a {W} o", f"--labelstats o {W} o", f"--parcstats stats.txt {W} o",
    ]),
    "surfaces": ("a surface in every format", [f"{i} {o}" for i in IN.values() for o in OUT] + [f"{W} o.gii", f"{W} rh.o", f"{W} lh.o.gii", f"sd/s/surf/lh.small {W}", "sd/s/surf/lh.pial out/lh.pial.gii"]),
    "changes": ("a surface that is changed on its way", [
        *(f"{o} {i} {to}" for o in ("--to-scanner", "--to-tkr", "--userealras", "--usesurfras", "--cras_add", "--cras_correction", "--cras_subtract", "--cras_remove") for i in (W, IN["bare"], "sd/s/surf/lh.scanner") for to in ("out/lh.o",)), *(f"{o} {W} out/o.gii" for o in ("--to-scanner", "--to-tkr", "--cras_add", "--remove-vol-geom", "--vol-geom sd/s/mri/T1.mgz", "--delete-cmds")), *(f"{o} sd/s/surf/lh.scanner out/o.gii" for o in ("--to-scanner", "--to-tkr", "--cras_subtract")),
        "--cras_add --cras_subtract " + W + " out/lh.o", "--to-scanner --cras_add " + W + " out/lh.o", "--cras_add --to-tkr sd/s/surf/lh.scanner out/lh.o", *(f"{o} {W} out/lh.o" for o in ("--center", "--left-right-rev", "--center --left-right-rev", "--delete-cmds", "--remove-vol-geom", "--vol-geom sd/s/mri/T1.mgz", "--vol-geom nosuch", "--to-surf sd/s/surf/lh.pial", "--to-surf sd/s/surf/lh.small", "--to-surf nosuch", "-s 2", "-s 0", "-s -1", "-s x", "-r", "-t s", "-t nobody", "-s 1.5 -t s --center", "--vol-geom sd/s/mri/T1.mgz --to-scanner", "--remove-vol-geom --to-scanner")),
        *(f"{o} sd/s/surf/lh.group out/lh.o" for o in ("", "-r", "-r -s 2")), *(f"--upsample {n} {k} {i} out/{o}" for n, k in ((1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (2, 1), (0, 1), (1, 9), (1, -1)) for i, o in (("sd/s/surf/lh.small", "lh.o"),)), "--upsample 1 1 sd/s/surf/lh.open out/lh.o", "--upsample 1 0 sd/s/surf/lh.small out/o.gii", "--upsample 1 3 sd/s/surf/lh.small out/lh.o.asc",
    ]),
    "overlays": ("numbers of the vertices", [
        *(f"-c sd/s/surf/lh.thickness {W} {o}" for o in ("out/lh.o", "out/o.gii", "out/o.mgh", "out/o.nii.gz", "out/lh.o.asc", "out/o.vtk", "o", "lh.x", "o.gii", "no/o.gii", "out/lh.t.thickness.gii")), *(f"-c {c} {W} out/{o}" for c in ("thickness", "lh.thickness", "sd/s/surf/lh.stack.mgh", "sd/s/surf/lh.one.mgz", "sd/s/surf/lh.short", "sd/s/surf/lh.text", "nosuch", "sd/s/label/lh.p.annot", "out.gii") for o in ("o.gii", "o.mgh")),
        f"-c lh.thickness -c lh.curv {W} out/o.gii", f"-c lh.thickness --to-scanner {W} out/o.gii", f"--mergegifti -c lh.thickness lh.curv {W} out/o.gii", f"--mergegifti -c lh.thickness {W} out/o.gii", f"--mergegifti -c lh.stack.mgh lh.curv {W} out/o.gii", f"--mergegifti -c nosuch {W} out/o.gii", f"--mergegifti --to-scanner -c lh.thickness lh.curv {W} o.gii", f"-c lh.thickness --mergegifti {W} out/o.gii",
    ]),
    "annotations": ("regions and labels", [
        *(f"--annot {a} {W} out/{o}" for a in ("sd/s/label/lh.p.annot", "sd/s/label/lh.plain.annot", "nosuch") for o in ("lh.o.annot", "o.gii", "o.mgh", "lh.o")), f"--annot sd/s/label/lh.p.annot --ctab p.ctab {W} out/o.gii", f"--annot sd/s/label/lh.p.annot --no-writect {W} out/o.gii", f"--annot sd/s/label/lh.p.annot --no-writect {W} out/lh.o.annot", f"--annot sd/s/label/lh.p.annot {W} o.annot",
        *(f"--annot sd/s/label/lh.p.annot --parcstats {t} {W} out/{o}" for t in ("stats.txt", "nosuch", "names.txt") for o in ("lh.o", "o.gii")), *(f"--label sd/s/label/lh.{q}.label {name} {W} out/{o}" for q in ("part", "beyond", "nosuch") for name in ("one",) for o in ("lh.o.annot", "o.gii", "lh.o", "o.mgh")), f"--label part V1 {W} out/o.gii", f"--label sd/s/label/lh.part.label ctx-lh-unknown {W} out/lh.o.annot", f"--label sd/s/label/lh.part.label one --labelstats out/s.gii {W} out/o.gii", f"--label sd/s/label/lh.part.label one --labelstats out/s.mgh {W} out/o.gii",
    ]),
    "texts": ("normals, neighbours, places, paint files, two surfaces as one", [
        *(f"{o} {i} {to}" for o in ("-n", "-a") for i, to in ((W, "out/lh.o"), (W, "out/o.asc"), ("sd/s/surf/lh.open", "o.asc"), (W, "out/o.gii"), (W, "no/o"), (W, "out/o.mgh"))), "v.w out/v.txt", "v.txt out/v.w", "one.txt out/v.w", "nosuch.w out/v.txt", "nosuch.txt out/v.w", "v.w no/v.txt", "v.w w.w", *(f"--combinesurfs {W} sd/s/surf/lh.small {o}" for o in ("out/lh.o", "out/o.gii", "out/o.asc")), f"--combinesurfs {W} nosuch out/lh.o", f"--combinesurfs --to-scanner {W} {W} out/lh.o",
        *(f"-f {v} {W} {o}" for v in ("sd/s/mri/T1.mgz", "nosuch", "sd/s/surf/lh.stack.mgh") for o in ("out/o.nii", "out/o.gii")),
    ]),
    "measures": ("what ends the program at once", [
        f"--area {W} out/a.mgh", f"--area {W} out/lh.a", "--area sd/s/surf/lh.group out/a.mgh", "--area nosuch a", f"--area {W} no/a.mgh", *(f"--angle {i} {o}" for i in (W, IN["bare"], "nosuch") for o in ("out/a.mgz",)), *(f"--max-edge-stat {W} {m} out/e.mgh" for m in (0, 1, 2, 3)), "--max-edge-stat nosuch 0 out/e.mgh", *(f"--label2mask {W} {q} out/m.mgh" for q in ("sd/s/label/lh.part.label", "sd/s/label/lh.beyond.label", "nosuch")), "--label2mask nosuch sd/s/label/lh.part.label m.mgh",
        *(f"--volume s {h} {o}" for h, o in (("lh", "out/v.mgh"), ("rh", "out/rh.v"), ("lh", "no/v.mgh"), ("xh", "v"), ("lh", "v.gii"))), "--volume nobody lh v", *(f"--volume2 {W} sd/s/surf/lh.pial {q} {o}" for q in ("nolabel", "sd/s/label/lh.part.label", "nosuch") for o in ("out/lh.v", "out/v.mgh")), f"--volume2 {W} sd/s/surf/lh.small nolabel v", "--volume2 nosuch a nolabel v", *(f"--to-curv {v} {W} out/{o}" for v in ("sd/s/surf/lh.stack.mgh", "sd/s/surf/lh.one.mgz", "sd/s/mri/T1.mgz", "nosuch") for o in ("lh.c", "c.mgh")),
    ]),
    "patches": ("a part of a surface cut out", [
        *(f"-p sd/s/surf/lh.cut.patch out/{o}" for o in ("lh.o", "o.gii", "o.asc", "lh.o.patch", "o.vtk")), "-p -o sd/s/surf/lh.white sd/s/surf/lh.cut.patch out/lh.o", "-p -o nosuch sd/s/surf/lh.cut.patch out/lh.o", "-p nosuch out/lh.o", "-p sd/s/surf/rh.cut.patch out/o.asc", "-p --to-scanner sd/s/surf/lh.cut.patch out/lh.o",
    ]),
    "split": ("the overlays of a GIFTI file, each in a file of its own", [
        "--splitgifti --giftioutdir out sd/s/surf/lh.g.gii out/o.gii", "--splitgifti --giftioutdir out all.gii out/lh.o", "--splitgifti --giftioutdir no all.gii out/lh.o", "--splitgifti --giftioutdir out shapes.gii out/lh.o", "all.gii out/lh.o",
    ]),
}  # fmt: skip
RANDOM: dict[str, tuple[int, int]] = {}


def mask(text: str) -> str:
    """The name of the temporary file of ``--upsample`` hidden."""
    return re.sub(r"(tmpsurf\.)\w{6}", r"\1*", text)


def _here(line: str) -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    return f"SUBJECTS_DIR=sd FREESURFER_HOME={home} {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    raise NotImplementedError


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"mask": mask, "aborts": True})
