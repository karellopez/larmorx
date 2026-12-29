# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_register`` (the clean room of crate larmorx-fs-surfaces, written from ``specs/freesurfer-mris-register.md`` and
``specs/mris_register.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

The program has two ways. With ``reproduce``, and for every option recon-all does not give, it works operation by operation and gives
FreeSurfer's own sphere, bit for bit: those lines are compared whole, each run in a folder of small spheres and a small map made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`), most with every energy the program computes (``FREESURFER_logSSE``). By default
recon-all's call takes a faster way, whose registered spheres lie as near to FreeSurfer's as FreeSurfer's own do to each other when a last
bit of the input changes: judged by the 84 runs of ``validation/investigations/freesurfer-mris-register-compare``; here on the recorded
heads, against the spheres recon-all kept. No option that sets a diagnostic level (``-v``, ``-w``): FreeSurfer's licence check could then
print the licence file.
"""

from __future__ import annotations

import os
import re
import shutil
import struct
from pathlib import Path

import nibabel as nib
import nibabel.freesurfer as nf
import numpy as np
from nibabel.gifti import GiftiDataArray, GiftiImage

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_inflate import sphere, surface, told
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_paint import tiff
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-register"
PROGRAM = "mris_register"
MEMORY = ("FS-121", "FS-167", "FS-1615", "FS-2342")


def mask(text: str) -> str:
    """The times, the memory, the folder and the time stamps hidden."""
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    text = re.sub(r"(?m)^cwd .*$", "cwd *", text)
    text = re.sub(r"took [\d.]+ hours|VmPeak +\d+|starting= *[\d.]+ min|done +[\d.]+ min", "*", text)  # fmt: skip
    text = re.sub(r"(?m)^\S+( supposed to be reproducible)", r"*\1", text)
    return re.sub(r"(FSRUNTIME@ mris_register) +\S+", r"\1 *", text)


# ---------------------------------------------------------------- spheres and maps made for the lines


def values(v: np.ndarray, faces: int) -> bytes:
    """A number a vertex as FreeSurfer's binary file."""
    head = np.array([len(v), faces, 1], ">i4").tobytes()
    return b"\xff\xff\xff" + head + np.asarray(v, ">f4").tobytes()


def subject(rng: np.random.Generator, where: Path, times: int, noise: float, side: str = "lh", turned: bool = False) -> None:  # fmt: skip
    """A folded surface, its sphere with the vertices ``noise`` mm from their places (above 6 some faces are turned over), its depth."""
    where.mkdir(exist_ok=True)
    p, f = sphere(times)
    folds = np.sin(p @ rng.normal(size=(3, 3)) * 3).sum(1) / 3
    white = p * (40 * (1 + 0.35 * folds))[:, None] + rng.normal(size=p.shape) * 0.2
    s = p * 100 + rng.normal(size=p.shape) * noise
    s *= 100 / np.linalg.norm(s, axis=1, keepdims=True)
    if turned:
        s, white = s * [-1, 1, 1], white * [-1, 1, 1]
    for name, at in (("smoothwm", white), ("sphere", s), ("white", white * 0.98)):
        (where / f"{side}.{name}").write_bytes(surface(at, f))
    depth = folds * 5 + rng.normal(size=len(p))
    (where / f"{side}.sulc").write_bytes(values(depth, len(f)))
    (where / f"{side}.inflated.H").write_bytes(values(np.cos(folds * 4) * 0.1, len(f)))


def atlas(rng: np.random.Generator, cols: int, features: int = 3, subjects: float = 40) -> bytes:
    """Some features' maps (three) as a volume: the mean, the variance and the count of each."""
    v, u = np.meshgrid(
        np.arange(2 * cols) * np.pi / cols, np.arange(cols) * np.pi / cols, indexing="ij"
    )
    maps = []
    for _ in range(features):
        a, b, c = rng.normal(size=3)
        maps.append(a * np.cos(u) + b * np.sin(u) * np.cos(v) + c * np.sin(u) ** 2 * np.sin(2 * v))
        maps += [0.4 + 0.3 * np.cos(u) ** 2, np.full_like(u, subjects)]
    return mgh.mgh(np.stack(maps, 0).transpose(2, 1, 0).astype(np.float32), kind=mgh.FLOAT)


def more(rng: np.random.Generator, where: Path) -> None:
    """More numbers of a subject's vertices: files that several fields name, and overlays in the folder beside the surfaces'."""
    q = nf.read_geometry(where / "a" / "lh.sphere")[0] / 100 @ rng.normal(size=(3, 3)) * 2
    faces = len(nf.read_geometry(where / "a" / "lh.sphere")[1])
    (where / "label").mkdir(exist_ok=True)
    for name, v in (
        ("a/lh.graymid", 100 + 20 * np.sin(q[:, 0])),
        ("a/lh.T1mid", 9 * np.cos(q[:, 1] * 2)),
        ("a/lh.hippocampus_dist", 30 * np.abs(np.sin(q[:, 2]))),
        ("label/lh.ov", 3 * np.sin(q[:, 1] + 1)),
        ("label/lh.di", 7 * np.abs(np.cos(q[:, 0]))),
    ):
        (where / name).write_bytes(values(v, faces))


def pictures(rng: np.random.Generator, where: Path) -> None:
    """Overlays as GIFTI files and as volumes, some that do not fit; and a sphere so dented that folds are left beside a label's border."""
    v = nf.read_morph_data(where / "a" / "lh.sulc").astype(np.float32)
    one = lambda v, kind: GiftiDataArray(v, intent=f"NIFTI_INTENT_{kind}")  # noqa: E731
    for name, arrays in (
        ("ov", [one(v, "SHAPE")]),
        ("two", [one(v, "TIME_SERIES"), one(v * 2, "TIME_SERIES")]),
        ("long", [one(np.tile(v, 2), "SHAPE")]),
        ("bad", [one(v, "SHAPE"), one(v[:9], "SHAPE")]),
        ("vec", [one(np.zeros((len(v), 3), np.float32), "VECTOR")]),
        # (the vertices of the numbers, last to first; the same after the numbers)
        ("node", [one(np.arange(len(v), dtype=np.int32)[::-1], "NODE_INDEX"), one(v, "SHAPE")]),
        ("late", [one(v, "SHAPE"), one(np.arange(len(v), dtype=np.int32), "NODE_INDEX")]),
    ):
        nib.save(GiftiImage(darrays=arrays), where / "label" / f"lh.{name}.gii")
    for name in ("ov", "node", "late"):
        shutil.copyfile(where / "label" / f"lh.{name}.gii", where / "a" / f"lh.{name}.gii")
    for name, k in (("ov", 1), ("big", 4)):
        mgh.write(where / "label" / f"lh.{name}.mgh", mgh.mgh(np.tile(v, k).reshape(-1, 1, 1), kind=mgh.FLOAT))  # fmt: skip
    subject(rng, where / "d", 3, 9.0)
    keep(np.random.default_rng(1), where, "d", 60)


def maps(where: Path) -> None:
    """The average brain's map as pictures of several kinds: pages of floats in strips and in tiles, two pages before it, bytes, and no picture at all."""
    pages = np.moveaxis(np.asarray(nib.load(where / "m.mgh").dataobj), (0, 1, 2), (2, 1, 0)).astype("<f4")  # fmt: skip
    for name, what in (("m.tif", tiff(list(pages))), ("two.tiff", tiff([*pages[:2], *pages])), ("tiles.tif", tiff(list(pages), tile=16)), ("top.SVS", tiff(list(pages), orientation=1)), ("bytes.tif", tiff(list(pages), bits=8))):  # fmt: skip
        (where / name).write_bytes(what)
    for name in ("m.xyz", "plain", "m.rgb"):
        (where / name).write_bytes((where / "m.tif").read_bytes())


def transform(kind: int, source: tuple[float, ...], destination: tuple[float, ...]) -> str:
    """A linear transform with a turn, a shift, a scale and a shear between two volumes of these centres."""
    m = [[1.08, -0.2, 0.05, 4], [0.18, 1.02, -0.1, -3], [0.02, 0.11, 0.97, 2], [0, 0, 0, 1]]
    end = lambda what, c: f"{what} volume info\nvalid = 1  # volume info valid\nfilename = {what}.mgz\nvolume = 256 256 256\nvoxelsize = 1 1 1\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = {c[0]} {c[1]} {c[2]}\n"  # noqa: E731  # fmt: skip
    rows = "".join(" ".join(f"{x:.6f}" for x in r) + "\n" for r in m)
    return f"type      = {kind}\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 10000.0\n1 4 4\n{rows}{end('src', source)}{end('dst', destination)}subject none\n"  # fmt: skip


#: The regions of the annotations and the classifier made here: their names and colours.
REGIONS = {"unknown": (25, 5, 25), "one": (10, 200, 30), "Medial_Wall": (1, 2, 3), "two": (200, 20, 60)}  # fmt: skip


def number(name: str) -> int:
    """A region's number in a file: its colour."""
    r, g, b = REGIONS[name]
    return r | g << 8 | b << 16


def colours(names: list[str]) -> bytes:
    """A colour table as it stands in an annotation or a classifier."""
    word = lambda t: struct.pack(">i", len(t) + 1) + t.encode() + b"\0"  # noqa: E731
    out = struct.pack(">3i", 1, -2, len(names)) + word("made.ctab") + struct.pack(">i", len(names))
    for i, name in enumerate(names):
        out += struct.pack(">i", i) + word(name) + struct.pack(">4i", *REGIONS[name], 0)
    return out


def regions(where: Path) -> None:
    """Annotations of a subject's sphere, two labels, and a classifier of 162 places that has seen each region somewhere."""
    at = nf.read_geometry(where / "a" / "lh.sphere")[0]
    u = at / np.linalg.norm(at, axis=1, keepdims=True)
    of = np.where(u[:, 1] > 0, number("one"), number("two"))
    of = np.where(u[:, 2] < -0.8, number("unknown"), of)
    of = np.where(u[:, 0] > 0.6, number("Medial_Wall"), of)
    body = np.stack([np.arange(len(of)), of], 1).astype(">i4").tobytes()
    body = struct.pack(">i", len(of)) + body
    every = list(REGIONS)
    for name, tail in (("wall", colours(every)), ("half", colours(["one", "unknown", "two"]))):  # fmt: skip
        (where / "a" / f"{name}.annot").write_bytes(body + tail)
    for name, kept in (("top", u[:, 1] > 0.7), ("end", u[:, 2] > 0.8)):
        vs = np.flatnonzero(kept)
        head = f"#!ascii label  , from subject x vox2ras=TkReg\n{len(vs)}\n"
        (where / f"{name}.label").write_text(head + "".join(f"{v}  0.000  0.000  0.000 0.0000000000\n" for v in vs))  # fmt: skip
    home = workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
    # (the classifier's sphere is FreeSurfer's file: a line that needs it names this folder)
    if not (where / "home").is_symlink():
        (where / "home").symlink_to(home)
    words = (home / "lib/bem/ic2.tri").read_text().split()
    places = np.array(words[1 : 1 + 4 * int(words[0])], float).reshape(-1, 4)[:, 1:]
    out = struct.pack(">I3i2i", 0xABABCDCD, 1, 0, 2, 0, 5) + b"sulc\0" + struct.pack(">2i", 0, 0)
    one = struct.pack(">4i", 1, 40, number("one"), 40) + b"1 1 1\n0.000000 \n1 1 1\n1.000000 \n"
    out += 12 * one
    for x, y, z in places / np.linalg.norm(places, axis=1, keepdims=True):
        seen = ["one"] * bool(y > 0.55) + ["two"] * bool(z > 0.6 or x > 0.5) or ["unknown"]
        out += struct.pack(">2i", len(seen), 40)
        out += b"".join(struct.pack(">if", number(s), 1 / len(seen)) + bytes(32) for s in seen)
    (where / "c.gcs").write_bytes(out + colours(every))
    (where / "bare.gcs").write_bytes(out)


def fill(where: Path) -> None:
    rng = np.random.default_rng(5)
    for name, times, noise in (("a", 2, 1.5), ("f", 2, 9.0), ("b", 3, 1.0)):
        subject(rng, where / name, times, noise)
    subject(rng, where / "r", 2, 1.5, "rh")
    subject(rng, where / "e", 2, 1.5, turned=True)
    shutil.copytree(where / "a", where / "n")
    (where / "n" / "lh.sulc").unlink()
    kept = [v for v, z in enumerate(sphere(2)[0][:, 2]) if z > -0.6]
    head = f"#!ascii label  , from subject x vox2ras=TkReg\n{len(kept)}\n"
    (where / "a" / "lh.keep.label").write_text(head + "".join(f"{v}  0.000  0.000  0.000 0.0000000000\n" for v in kept))  # fmt: skip
    (where / "a" / "lh.odd.label").write_text(head.replace(str(len(kept)), "1") + "9999  0.000  0.000  0.000 0.0000000000\n")  # fmt: skip
    # (none of these is another's neighbour; then two that are)
    for name, few in (("apart", [0, 1, 2, 3]), ("two", [0, 1, 2, 3, int(nf.read_geometry(where / "a" / "lh.sphere")[1][0, 1])])):  # fmt: skip
        text = f"#!ascii label  , from subject x vox2ras=TkReg\n{len(few)}\n" + "".join(f"{v}  0  0  0 0\n" for v in few)  # fmt: skip
        (where / "a" / f"lh.{name}.label").write_text(text)
    mgh.write(where / "m.mgh", atlas(rng, 32))
    mgh.write(where / "m.mgz", atlas(rng, 48))
    more(rng, where)
    regions(where)
    pictures(np.random.default_rng(6), where)
    for name, features, subjects in (("m1.mgh", 1, 40), ("m2.mgh", 2, 40), ("m4.mgh", 4, 40), ("one.mgh", 1, 1)):  # fmt: skip
        mgh.write(where / name, atlas(rng, 32, features, subjects))
    maps(where)
    own, other = (1, 2, 3), (5, 6, 7)  # (the surfaces' own volume, another one)
    for name, kind, ends in (("ras", 1, (own, other)), ("back", 1, (other, own)), ("same", 1, (own, own)), ("none", 1, (other, (9, 9, 9))), ("vox", 0, (own, other)), ("reg", 14, (own, other))):  # fmt: skip
        (where / f"{name}.lta").write_text(transform(kind, *ends))


def told_all(words: str) -> str:
    """A line that prints every energy."""
    return f"FREESURFER_logSSE=1 {words}"


A, F, R = "a/lh.sphere m.mgh lh.o", "f/lh.sphere m.mgh lh.o", "r/rh.sphere m.mgh rh.o"
SHORT = "-n 2 -a 4"
OLDER, HOME = "FREESURFER_MRISrigidBodyAlignGlobal_useOld", "FREESURFER_HOME=home"
#: Options with a value, each on a short call.
VALUES = {
    "dist": ("3", "0", "x"), "area": ("0.5",), "parea": ("0.3", "0"), "nlarea": ("0.4", "0"), "spring": ("0.2",), "corr": ("2", "0"), "trinarize": ("0.5",), "min_degrees": ("2",), "max_degrees": ("16",), "nangles": ("4", "6"), "sigma": ("3", "2 -sigma 1"),
    "nsurfaces": ("1", "2", "3"), "curv0": ("sulc",), "curv1": ("inflated.H",), "sulc": ("inflated.H",), "curv2": ("sulc",), "surf2": ("white",), "infname": ("inflated -a 256",), "dt": ("0.2",), "dt_inc": ("1.2",), "dt_dec": ("0.4",), "error_ratio": ("1.5",),
    "remove_negative": ("0", "1"), "sreg": ("smoothwm",), "nbrs": ("2", "3"), "tol": ("0.01", "50"), "o": ("white",), "p": ("2",), "s": ("0.8",), "e": ("5",), "ocorr": ("2",), "threads": ("3",), "vnum": ("3 2",), "rusage": ("use.txt",), "jacobian": ("jac",), "rotate": ("10 -20 30",),
    "a": ("0", "17", "x"), "n": ("0", "1", "x"),
}  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing names and values", [
        "", "a/lh.sphere m.mgh", "--help", "-help", "-usage", "-h", "-u", "-?", "--version", "--all-info", "-vector", "-zzz", f"-zzz {A}", f"-tol x {A}", "-tol", "-a", "-vnum 7", "-rotate 1 2", "-sreg", f"- {A}", " ".join(["-sigma 1"] * 11) + f" {A}"]),
    "failures": ("files that are not there or are something else", [
        "a/none m.mgh lh.o", "a/lh.sulc m.mgh lh.o", "a/lh.sphere none.mgh lh.o", *(f"a/lh.sphere {name} lh.o" for name in ("none.tif", "none", "-a", "none.xyz", "none.jpg", "none.PGM", "none.mat", "none#2")), "n/lh.sphere m.mgh lh.o", f"-o none {A}", f"-curv1 none {A}", f"-curv1 smoothwm {A}", f"-sreg none {A}", f"{SHORT} -canon lh.sphere {A}"]),
    "options": ("every option with a value, every energy told", [told_all(f"{SHORT} -{o} {v} {A}") for o, given in VALUES.items() for v in given]),
    "flags": ("the options without a value, and several together", [told_all(f"{x} {A}") for x in (
        "-curv", *(f"{SHORT} {o}" for o in ("-nocurv", "-norot", "-nosulc", "-median", "-nonorm", "-reverse", "-lm", "-search", "-m 0.5", "-noinflated", "-init")), "-n 1 -a 256 -inflated", "-n 1 -a 1024 -inflated -norot",
        f"{SHORT} -spring 0.2 -parea 0.3 -nlarea 0.4 -corr 2 -dist 3 -area 0.5", f"{SHORT} -rotate 5 5 5 -reverse -median -norot", f"{SHORT} -search -sigma 1 -nocurv", f"{SHORT} -m 0.4 -dt 0.3 -spring 0.1", f"{SHORT} -lap 2 -norot", f"{SHORT} -vsmooth -norot", f"{SHORT} -vsmooth -norot -corr 3 -dist 2", f"{SHORT} -nonmax", f"{SHORT} -c sulc", f"{SHORT} -c none", "-n 1 -a 1 -multi_scale 1")] + [told_all(f"{x} {d}") for x in ("-n 1 -a 0 -nosulc -nocurv", "-n 1 -a 0 -nosulc -nocurv -corr 0", "-n 1 -a 0 -nsurfaces 1", "-n 0", "-n 0 -norot -trinarize 0.3 -nonmax", f"{SHORT} -trinarize 0.3 -nonmax") for d in (A, F)]),
    "subject": ("another subject's sphere as the target", [told_all(x) for x in (
        *(f"{SHORT} -1 {o} a/lh.sphere b/lh.sphere lh.o" for o in ("", "-s 0.25", "-surf2 white -nonmax", "-curv2 sulc", "-curv0 none", "-curv1 none", "-surf2 none")), f"{SHORT} -1 -nocurv a/lh.sphere r/rh.sphere lh.o",
        "-1 a/lh.sphere none lh.o", "-1 a/lh.sphere b/lh.none lh.o")]),
    "label": ("a label's vertices alone", [told_all(f"{x} {A}") for x in (
        *(f"{SHORT} -keep-label a/lh.keep.label {o}" for o in ("", "-median", "-nonmax -nocurv", "-lap 0.5", "-search", "-jacobian jac", "-trinarize 0.4 -nonmax")), "-keep-label a/lh.odd.label", "-keep-label none", f"{SHORT} -nocurv -nonmax -keep-label a/lh.apart.label", f"{SHORT} -nocurv -nonmax -keep-label a/lh.two.label")]
        + [told_all(f"{x} -keep-label d/lh.some.label d/lh.sphere m.mgh lh.o") for x in ("-n 1 -a 1", "-n 1 -a 1 -norot -lap 0.4", f"{SHORT} -median -nocurv")]
        + [told_all(f"-n 1 -a 1 -reverse -nosulc -nocurv {o} -keep-label a/lh.keep.label {A}") for o in ("", "-corr 0", "-m 0.7 -median")]),
    "surfaces": ("recon-all's call on every kind of sphere, and other maps", [told_all(x) for x in (
        f"-curv -threads 1 {F}", f"-curv -threads 1 {R}", f"{SHORT} e/lh.sphere m.mgh lh.o", "-n 3 -a 16 b/lh.sphere m.mgz lh.o", "-n 5 -a 64 f/lh.sphere m.mgz lh.o", f"-n 4 -a 1 {F}", f"{SHORT} -nosulc {F}", f"{SHORT} -remove_negative 0 {F}")]),
    "transform": ("the rotation of a transform first (-reg)", [
        *(f"-n 1 -a 1 -norot -reg {k}.lta {A}" for k in ("ras", "back", "same", "none", "vox", "reg", "lost")), f"{SHORT} -reg ras.lta {A}"]),
    "templates": ("the average brain's map in other files, and with too few frames (larmorx: an error, FreeSurfer: memory past the map)", [told_all(f"-n 1 -a 1 -norot {x} lh.o") for x in (
        *(f"a/lh.sphere {name}" for name in ("m.tif", "m.tif#1", "m.tif#-3", "two.tiff#2", "tiles.tif", "top.SVS", "m.tif#x", "m.tif#3", "m.tif#8", "m.tif#9", "m.tif#12", "none.tif#1", "bytes.tif", "m.xyz", "m.xyz#1", "m.xyz#-2", "plain", "plain#1.tif", "none.xyz#1", "m.rgb", "m1.mgh", "m2.mgh")),
        "-nocurv a/lh.sphere m2.mgh", "-nsurfaces 2 a/lh.sphere m2.mgh", "-nocurv a/lh.sphere m1.mgh", "-nosulc a/lh.sphere m2.mgh", "-nosulc -nocurv a/lh.sphere m1.mgh", "-multi_scale 1 a/lh.sphere m2.mgh")]),
    "fields": ("several fields: files by their numbers, overlays, distances, each with a place in the atlas and its weights", [told_all(f"-n 1 -a 1 -dist 0 {x}") for x in (
        *(f"-norot -sigma 2 {o} a/lh.sphere m4.mgh lh.o" for o in (
            "-addframe 1 1 1 0", "-addframe 1 1 1 0 -addframe 3 2 0.5 0 -addframe 8 3 2 0", "-addframe 3 0 1 0.5", "-addframe 5 1 1 0", "-addframe 15 1 1 0 -addframe 4 2 1 0", "-addframe 1 1 0 0", "-addframe 1 1 -2 -1",
            "-addframe 1 1 1 0 -addframe 1 2 1 0", "-addframe 16 1 1 0", "-addframe -1 1 1 0", "-addframe 3 1 1 0 -addframe 1 1 1 0", "-keep-label a/lh.keep.label -addframe 3 1 1 0 -addframe 8 2 1 0", "-lap 0.4 -vsmooth -addframe 3 1 1 0",
            "-topology -addframe 3 1 1 0.2", "-median -addframe 3 1 1 0", "-nonorm -addframe 4 1 0.1 0", "-multi_scale 2 -addframe 3 1 1 0", "-init -addframe 3 1 1 0 -addframe 8 2 1 0", "-init -addframe 8 0 1 0")),
        "-nangles 2 -min_degrees 8 -sigma 2 -init -addframe 3 0 1 0 -addframe 1 3 2 0 a/lh.sphere m4.mgh lh.o", "-sigma 3 -sigma 1 -min_degrees 16 -nangles 4 -addframe 1 1 1 0 a/lh.sphere m4.mgh lh.o", "-norot -sigma 2 -overlay ov 0 a/lh.sphere m1.mgh lh.o",
        "-norot -sigma 2 -overlay ov 0 a/lh.sphere one.mgh lh.o", "-norot -sigma 2 -distance di 0 -ocorr 3 -overlay ov 0 a/lh.sphere m2.mgh lh.o", "-norot -sigma 2 -overlay-dir a -overlay graymid 0 a/lh.sphere m1.mgh lh.o", *(f"-norot -sigma 2 -overlay {name} 0 a/lh.sphere m1.mgh lh.o" for name in ("lost", "ov.gii", "two.gii", "long.gii", "bad.gii", "vec.gii", "node.gii", "late.gii", "lost.gii", "ov.mgh", "big.mgh")),
        "-norot -overlay ov 0 a/lh.sphere m2.mgh lh.o", "-norot -sigma 2 -1 -s 0.25 -overlay ov 0 -distance di 0 a/lh.sphere a/lh.sphere lh.o", "-norot -1 -overlay lost 0 a/lh.sphere a/lh.sphere lh.o")] + ["-n 1 -a 1 -norot -addframe 1 1 1 0 a/lh.sphere m4.mgh lh.o"]),
    "regions": ("the medial wall left out (-annot), labels a classifier holds in place (-L, -E)", [told_all(x) for x in (
        *(f"{SHORT} -annot a/{o} {A}" for o in ("wall.annot", "half.annot", "wall.annot -keep-label a/lh.keep.label", "wall.annot -jacobian jac -nonmax", "wall.annot -multi_scale 1", "wall.annot -topology", "wall.annot -lap 1 -reverse", "none")),
        *(f"{HOME} {SHORT} {o} {A}" for o in ("-L top.label c.gcs one", "-norot -L top.label c.gcs one", "-E 100 -L top.label c.gcs one -L end.label c.gcs TWO", "-L top.label c.gcs one -annot a/wall.annot", "-multi_scale 1 -L end.label c.gcs two",
            "-L none.label c.gcs one", "-L top.label none.gcs one", "-L top.label c.gcs three", "-L top.label bare.gcs one", "-L top.label")), f"{HOME} {SHORT} -1 -L top.label c.gcs one -max_degrees 20 -nangles 6 a/lh.sphere b/lh.sphere lh.o",
        f"-n 1 -a 1 -dist 0 -norot -sigma 2 -annot a/wall.annot -addframe 1 1 1 0 -addframe 3 2 1 0 {A.replace('m.mgh', 'm4.mgh')}", f"-n 1 -a 1 -dist 0 -norot -sigma 2 -annot a/wall.annot -overlay ov 0 {A.replace('m.mgh', 'm1.mgh')}",
        f"{HOME} -n 1 -a 1 -dist 0 -sigma 2 -min_degrees 8 -nangles 4 -L top.label c.gcs one -addframe 1 1 1 0 {A.replace('m.mgh', 'm4.mgh')}")]),
    "older": ("the older search for the first rotation, which the environment asks for", [told_all(f"{OLDER}=1 {x} {A}") for x in (
        SHORT, f"{SHORT} -max_degrees 20", f"{SHORT} -nangles 6 -min_degrees 4", f"{SHORT} -max_degrees 45 -min_degrees 3 -median", f"{HOME} {SHORT} -nangles 4 -L top.label c.gcs one", f"{OLDER.replace('Old', 'New')}=1 {SHORT} -nangles 5")]),
    "unasked": ("the exact way without an energy told: it then works out only what a step needs", [
        f"{SHORT} {o} {d}" for o in ("-median", "-dist 3", "-spring 0.2", "-m 0.5", "-search", "-corr 2 -area 0.3", "-rotate 1 2 3") for d in (A, F)]),
    "files": ("names, and what cannot be written", [f"-n 0 -norot {x}" for x in (
        "a/lh.sphere m.mgh a/out", "r/rh.sphere m.mgh rh.x.y", "a/lh.sphere m.mgh no/lh.o", "a/lh.sphere m.mgh lh.o.gii", "./a/lh.sphere ./m.mgh ./lh.o", "-jacobian no/jac a/lh.sphere m.mgh lh.o", "a/lh.sphere m.mgh lh.o more")]
        + [told_all(f"-n 1 -a 1 -norot -nocurv -sulc {name}.gii {A}") for name in ("ov", "node", "late")]),
}  # fmt: skip
#: Seeded subjects of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (6, 1), "standard": (150, 2)}


def keep(rng: np.random.Generator, where: Path, name: str = "a", most: float = 90) -> None:
    """A label of the subject's sphere without a cap and a few more vertices, as a cortex has them."""
    at = nf.read_geometry(where / name / "lh.sphere")[0]
    away = rng.normal(size=3)
    kept = at @ away / np.linalg.norm(away) > rng.uniform(-most, 60)
    kept &= rng.random(len(at)) > rng.choice([0, 0, 0.1])
    vs = np.flatnonzero(kept)
    head = f"#!ascii label  , from subject x vox2ras=TkReg\n{len(vs)}\n"
    (where / name / "lh.some.label").write_text(head + "".join(f"{v}  0  0  0 0\n" for v in vs))


def draw(rng: np.random.Generator, where: Path) -> str:
    """A subject and a map in the folder, and a line with them."""
    subject(rng, where / "a", int(rng.choice([1, 2])), float(rng.choice([0, 1, 4, 10])))
    mgh.write(where / "m.mgh", atlas(rng, int(rng.choice([16, 32, 40]))))
    words = ["-n", str(rng.integers(1, 5)), "-a", str(rng.choice([0, 1, 3, 16, 70]))]
    if rng.random() < 0.15:
        # (without the distances' weight: FreeSurfer's program ends with it, FS-1763)
        # (a sphere off its centre ends it too, FS-1764: most of them even)
        subject(rng, where / "a", int(rng.choice([1, 2])), float(rng.choice([0, 0, 0, 0, 4])))
        more(rng, where)
        mgh.write(where / "m4.mgh", atlas(rng, 32, 4))
        fields = rng.permutation([1, 3, 4, 8])[: rng.integers(1, 4)]
        places = rng.permutation(4)
        given = [f"-addframe {f} {p} {rng.uniform(0.2, 2):.2f} {rng.choice([0, 0, 0, 0.3])}" for f, p in zip(fields, places, strict=False)]  # fmt: skip
        words += ["-dist 0", "-sigma", f"{rng.uniform(0.5, 4):.2f}", *given]
        words += ["-norot"] if rng.random() < 0.7 else ["-min_degrees 8 -nangles 2"]
        words += ["-init"] if rng.random() < 0.3 else []
        return told_all(" ".join([*words, "a/lh.sphere", "m4.mgh", "lh.o"]))
    ways = {"-dist": (0, 8), "-area": (0, 1), "-parea": (0, 1), "-nlarea": (0, 2), "-spring": (0, 0.5), "-corr": (0, 3), "-trinarize": (0.1, 1), "-tol": (0.01, 5), "-sigma": (0.3, 5), "-min_degrees": (1, 3), "-m": (0, 1)}  # fmt: skip
    if rng.random() < 0.8:
        for name in rng.choice(list(ways), size=rng.integers(1, 4), replace=False):
            words += [str(name), f"{rng.uniform(*ways[name]):.3f}"]
    if rng.random() < 0.25:
        words += ["-lap", f"{rng.uniform(0, 3):.3f}"]
    if rng.random() < 0.15:
        words += ["-vsmooth", "-norot"]
    flags = (("-nonmax", 0.1), ("-norot", 0.2), ("-nocurv", 0.3), ("-median", 0.1), ("-search", 0.1), ("-reverse", 0.1), ("-nosulc", 0.1))  # fmt: skip
    words += [w for w, p in flags if rng.random() < p]
    before = [f"{OLDER}=1"] if rng.random() < 0.06 else []
    if rng.random() < 0.2:
        regions(where)
        before.append(HOME)
        words += [f"-annot a/{rng.choice(['wall', 'half'])}.annot"] if rng.random() < 0.6 else []
        for name in rng.choice(["top", "end"], size=rng.integers(0, 3), replace=False):
            words.append(f"-L {name}.label c.gcs {rng.choice(['one', 'two'])}")
        words += ["-E", str(rng.integers(1, 5000))] if rng.random() < 0.3 else []
    elif rng.random() < 0.3:
        keep(rng, where)
        words.append("-keep-label a/lh.some.label")
    return told_all(" ".join([*before, *words, "a/lh.sphere", "m.mgh", "lh.o"]))


# ---------------------------------------------------------------- recon-all's call

#: How far a registered sphere may lie from FreeSurfer's (mm on average over the vertices): twice the farthest of FreeSurfer's own runs with a
#: last bit of the sphere changed; 5 mm where it ends in one of two places (the specification's §6.3, items 4 and 5).
FAR, FAR_TWO = 2.89, 5.0
TWO = "ds005454-sub-16-classic/rh"


def folding_atlas(side: str) -> Path:
    home = workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
    return home / f"average/{side}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"


def head_call(
    head: Path, side: str, threads: int, where: Path, mode: str
) -> tuple[Path, list[str]]:
    """larmorx's registered sphere of a recorded head, in a folder of its own, and what went wrong."""
    for d in ("surf", "scripts"):
        (where / d).mkdir(exist_ok=True)
    for name in ("sphere", "smoothwm", "sulc"):
        shutil.copyfile(head / "surf" / f"{side}.{name}", where / "surf" / f"{side}.{name}")
    words = ["-curv", "-threads", str(threads), f"../surf/{side}.sphere", str(folding_atlas(side)), f"../surf/{side}.sphere.reg"]  # fmt: skip
    env = {"OMP_NUM_THREADS": str(threads)}
    (code, _, err), _ = larmorx(PROGRAM, words, where / "scripts", env, mode)
    return where / "surf" / f"{side}.sphere.reg", [] if code == 0 else [f"status {code}: {err[-300:]}"]  # fmt: skip


def run_exact(head: Path, side: str, threads: int, checks: CheckList) -> None:
    """recon-all's call with ``reproduce``: the file it kept, every coordinate and face."""
    with folder(lambda where: None) as at:
        mine, wrong = head_call(head, side, threads, at.where, "reproduce")
        if not wrong and told(mine.read_bytes()) != told((head / "surf" / mine.name).read_bytes()):
            wrong = [f"{mine.name} differs"]
    checks(f"{side}, bit for bit", not wrong, detail="; ".join(wrong)[:900])


def run_near(head: Path, side: str, threads: int, checks: CheckList) -> None:
    """recon-all's call as larmorx makes it by default: how far from the sphere it kept."""
    with folder(lambda where: None) as at:
        mine, wrong = head_call(head, side, threads, at.where, "fix")
        checks(f"{side} ends", not wrong, detail="; ".join(wrong)[:900])
        if wrong:
            return
        (x, f), (y, g) = nf.read_geometry(mine), nf.read_geometry(head / "surf" / mine.name)
    checks(f"{side}: the same faces", bool((f == g).all()))
    u, v = (a / np.linalg.norm(a, axis=1, keepdims=True) for a in (x, y))
    far = float(np.arccos(np.clip((u * v).sum(1), -1, 1)).mean() * 100)
    most = FAR_TWO if f"{head.parent.parent.name}/{side}" == TWO else FAR
    checks(f"{side}: mean distance along the sphere", far <= most, metric="mm", value=far, threshold=most)  # fmt: skip
    turned = [int(((np.cross(p[:, 0], p[:, 1]) * p[:, 2]).sum(1) < 0).sum()) for p in (x[f], y[f])]
    checks(f"{side}: folded faces left", turned[0] <= turned[1], metric="faces", value=turned[0], threshold=turned[1])  # fmt: skip


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] in ("exact", "near"):
        what, head, *more = case.payload
        (run_exact if what == "exact" else run_near)(Path(head), *more, checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "surf" / "rh.sphere.reg").is_file()]
    heads = [h for h in heads if folding_atlas("rh").is_file()]
    # (the smallest first)
    heads.sort(key=lambda h: (h / "surf" / "rh.sphere").stat().st_size)
    out, seen = LINES_OF.cases(tier), set()
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        name = h.parent.parent.name
        for side in ("lh",) if tier == "smoke" else ("lh", "rh"):
            what = "recon-all's call on a recorded head"
            out.append(Case(f"near-{name}-{side}", "recorded", what, ("near", os.fspath(h), side, 4)))  # fmt: skip
        # (operation by operation, minutes a hemisphere: one run of each subject)
        subject = "-".join(name.split("-")[:3])
        if tier != "smoke" and subject not in seen:
            seen.add(subject)
            what, side = "recon-all's call on a recorded head, with reproduce", ("rh", "lh")[k % 2]
            out.append(Case(f"exact-{name}", "recorded", what, ("exact", os.fspath(h), side, 4)))
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_register: the clean room",
        tool="larmorx freesurfer mris_register (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_register, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            (
                "every option, on the exact way: exit status, standard output (every energy), standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
            (
                "recon-all's call with `reproduce`",
                "every coordinate and face of the spheres it kept",
            ),
            (
                "recon-all's call by default",
                "the same faces; on average no farther from FreeSurfer's sphere than twice the farthest of its own runs with a last bit of the input changed "
                "(2.89 mm; 5 mm on the one hemisphere where FreeSurfer's runs end in two places); no more folded faces. The judgement of the whole is the 84-run "
                "trial of `validation/investigations/freesurfer-mris-register-compare`",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/freesurfer-mris-register.md`, `specs/mris_register.md` and runs of FreeSurfer's program. Never run here: `-v` and `-w` "
        "(FreeSurfer's licence check could print the licence file), and `-inflated` or `-infname` with averages that are no power of four times 256 (FreeSurfer's never ends).",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option the clean room has, kinds of sphere and failures), seeded subjects, maps and options, "
            "every energy the program computes among them, and recon-all's call on the recorded heads.",
        ],
    )
