# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mrisp_paint`` (the clean room of crate larmorx-fs-measures, written from ``specs/mrisp_paint.md``) with FreeSurfer
8.2.0's program, which is run, never opened.

Each line runs in a folder with spheres and maps made for it: maps of 8 columns and 16 rows as TIFF files of every kind of number, as volumes and as
other images, with a value that is no number, with variances of 0; a sphere beside the origin, at one point, of coordinates whose squares overflow; a
subject with a file for each field. recon-all's own calls are run again on the recorded heads
(:mod:`~larmorx_validation.parity.freesurfer_recorded_calls`). ``-v`` and ``-w`` are never given (FreeSurfer's licence check takes them
for a level of debugging).
"""

from __future__ import annotations

import re
import shlex
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import folded, sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-paint"
PROGRAM = "mrisp_paint"


def tiff(pages: list[np.ndarray], *, orientation: int = 4, bits: int = 32, samples: int = 1, tile: int = 0, extra: tuple = ()) -> bytes:  # fmt: skip
    """A TIFF file of uncompressed pages (rows, columns), in strips of a row each or in tiles (``tile``: their width and length)."""
    kinds = {8: "B", 16: "<i2", 32: "<f4", 64: "<f8"}
    out = bytearray(b"II*\0" + struct.pack("<I", 0))
    link = 4
    for page in pages:
        rows, cols = page.shape[:2]
        if tile:
            down, across = -(-rows // tile), -(-cols // tile)
            cells = np.zeros((down * tile, across * tile, *page.shape[2:]), page.dtype)
            cells[:rows, :cols] = page
            pieces = [cells[y * tile :][:tile, x * tile :][:, :tile].astype(kinds[bits]).tobytes() for y in range(down) for x in range(across)]  # fmt: skip
        else:
            pieces = [r.astype(kinds[bits]).tobytes() for r in page]
        at = []
        for piece in pieces:
            at.append(len(out))
            out += piece + b"\0" * (-len(piece) % 4)
        n = len(pieces)
        lists = len(out)
        out += struct.pack(f"<{n}I", *at) + struct.pack(f"<{n}I", *map(len, pieces))
        depth = len(out)
        out += struct.pack(f"<{samples}H", *[bits] * samples) + b"\0" * (samples * 2 % 4)
        where, sizes = (324, 325) if tile else (273, 279)
        tags = [(256, 4, 1, cols), (257, 4, 1, rows), (258, 3, samples, depth if samples > 2 else bits), (259, 3, 1, 1), (262, 3, 1, 2 if samples > 2 else 1),
                (where, 4, n, lists if n > 1 else at[0]), (274, 3, 1, orientation), (277, 3, 1, samples), (sizes, 4, n, lists + 4 * n if n > 1 else len(pieces[0])), (284, 3, 1, 1),
                *([(322, 4, 1, tile), (323, 4, 1, tile)] if tile else [(278, 4, 1, 1)]), *([(339, 3, 1, 3 if bits >= 32 else 1)] if samples == 1 else []), *extra]  # fmt: skip
        out[link : link + 4] = struct.pack("<I", len(out))
        out += struct.pack("<H", len(tags))
        for k, kind, count, value in sorted(tags):
            out += struct.pack("<HHI", k, kind, count) + (struct.pack("<HH", value, 0) if kind == 3 and count == 1 else struct.pack("<I", value))  # fmt: skip
        link = len(out)
        out += struct.pack("<I", 0)
    return bytes(out)


def curvature(values: np.ndarray, faces: int) -> bytes:
    """A curvature file."""
    return (
        b"\xff\xff\xff"
        + struct.pack(">iii", len(values), faces, 1)
        + values.astype(">f4").tobytes()
    )


def mask(text: str) -> str:
    """The environment's first variable hidden, which FreeSurfer takes for a hemisphere that was not given."""
    return re.sub(r"(?m)(field 0 \(\(null\)/surf/).*(\.\(null\)\) )$", r"\1*\2", text)


#: The fields of ``-variance`` and their files.
FIELDS = {0: "inflated", 1: "sulc", 2: "smoothwm", 3: "graymid", 4: "T1mid", 5: "T2mid", 6: "PDmid", 7: "amygdala_dist", 8: "hippocampus_dist", 9: "pallidum_dist", 10: "putamen_dist", 11: "caudate_dist", 12: "latventricle_dist", 13: "inflatventricle_dist", 14: "overlay", 15: "distance_transform"}  # fmt: skip


def rgb(planes: np.ndarray, *, size: int = 1, runs: bool = False, dims: int = 3, order: str = ">", kind: int = -1) -> bytes:  # fmt: skip
    """An SGI picture (planes, rows, columns) of ``size`` bytes a value, whole or in runs, with a header of ``dims`` dimensions."""
    n, rows, cols = planes.shape
    head = struct.pack(f"{order}6H", 474, kind if kind >= 0 else 256 * runs + size, dims, cols, rows, n).ljust(512, b"\0")  # fmt: skip
    lines = planes.astype(f"{order}u{size}").reshape(-1, cols)
    if not runs:
        return head + lines.tobytes()
    packed = []
    for line in lines:
        # (the first half of a line as it is, the rest as one run of its last value)
        half = cols // 2
        units = [0x80 | half, *line[:half], cols - half, line[-1], 0]
        packed.append(np.array(units, f"{order}u{size}").tobytes())
    at = 512 + 8 * len(lines) + np.cumsum([0, *map(len, packed)])[:-1]
    table = np.concatenate([at, [len(b) for b in packed]]).astype(f"{order}u4").tobytes()
    return head + table + b"".join(packed)


def _pictures(where: Path, maps: np.ndarray) -> None:
    """Maps in the other kinds of pictures that FreeSurfer reads, whole and damaged."""
    from PIL import Image
    from scipy.io import savemat

    m = maps[0]
    savemat(where / "four.mat", {"a": m.astype(float)}, format="4")
    savemat(where / "five.mat", {"a": m.astype(float), "b": m[:3]}, format="5")
    savemat(where / "single.mat", {"a": m}, format="4")
    savemat(where / "complex.mat", {"a": m.astype(float) + 1j}, format="4")
    planes = np.abs(maps[:3] * 60).astype(np.uint8)
    Image.fromarray(planes.transpose(1, 2, 0), "RGB").save(where / "colour.jpg", quality=95)
    Image.fromarray(planes[0]).save(where / "grey.jpeg")
    (where / "cut.jpg").write_bytes((where / "colour.jpg").read_bytes()[:-150])
    (where / "empty.jpg").write_bytes(b"")
    (where / "plain.rgb").write_bytes(rgb(planes))
    for name, more in {"small": {"order": "<"}, "wide": {"size": 2}, "runs": {"runs": True}, "flat": {"dims": 2}, "line": {"dims": 1}, "dims": {"dims": 4}, "kind": {"kind": 0x201}, "three": {"kind": 3}}.items():  # fmt: skip
        (where / f"{name}.rgb").write_bytes(rgb(planes, **more))
    (where / "two.rgb").write_bytes(rgb(planes[:2]))
    (where / "four.rgb").write_bytes(rgb(np.concatenate([planes, planes[:1]])))
    (where / "cut.rgb").write_bytes(rgb(planes)[:700])
    (where / "table.rgb").write_bytes(rgb(planes, runs=True)[:600])
    (where / "head.rgb").write_bytes(rgb(planes)[:100])
    # (TIFF files of bits, of four colours, of planes of their own)
    bits = np.packbits(planes[0] > 60, axis=1)
    one = tiff([bits], bits=8)
    (where / "bits.tif").write_bytes(one.replace(struct.pack("<HHIHH", 258, 3, 1, 8, 0), struct.pack("<HHIHH", 258, 3, 1, 1, 0)).replace(struct.pack("<HHII", 256, 4, 1, 1), struct.pack("<HHII", 256, 4, 1, 8)))  # fmt: skip
    (where / "nibbles.tif").write_bytes(tiff([planes[0]], bits=8).replace(struct.pack("<HHIHH", 258, 3, 1, 8, 0), struct.pack("<HHIHH", 258, 3, 1, 4, 0)))  # fmt: skip
    four = np.stack([*planes, planes[0]], 2)
    (where / "alpha.tif").write_bytes(tiff([four, four // 2], bits=8, samples=4))
    (where / "planes.tif").write_bytes(tiff([four[..., :3]], bits=8, samples=3).replace(struct.pack("<HHIHH", 284, 3, 1, 1, 0), struct.pack("<HHIHH", 284, 3, 1, 2, 0)))  # fmt: skip
    (where / "couple.tif").write_bytes(tiff([four[..., :2]], bits=8, samples=2))


def fill(where: Path) -> None:
    rng = np.random.default_rng(16)
    u, f = sphere(3)
    n, rows, cols = len(u), 16, 8
    for d in ("sd/s/surf", "sd/few/surf", "sub", "sub.jpg"):
        (where / d).mkdir(parents=True)
    spheres = {"sphere": u * 100, "quarter": np.round(u * 20) / 4, "aside": u * 100 + [3, 0, 0], "near": u * 50 + [0, 0.05, 0], "point": u * 0, "huge": u * 1e20, "shape": u * (90 + 9 * rng.normal(size=(n, 1)))}  # fmt: skip
    for name, at in spheres.items():
        (where / f"lh.{name}").write_bytes(surface(at, f, 1.0))
    (where / "rh.sphere").write_bytes(surface(u * 100, f, 1.0))
    bad = u * 100
    bad[5, 2] = np.nan
    (where / "lh.nan").write_bytes(surface(bad, f, 1.0))
    # maps: a mean, a variance, and so on
    maps = rng.normal(size=(7, rows, cols)).astype(np.float32)
    maps[1::2] = np.abs(maps[1::2])
    maps[1, 3:6, :2] = 0
    maps[3, 8:, 5:] = 1e-9
    (where / "m.tif").write_bytes(tiff(list(maps)))
    (where / "map.tiff").write_bytes(tiff(list(maps)))
    (where / "top.tif").write_bytes(tiff(list(maps), orientation=1))
    (where / "right.tif").write_bytes(tiff(list(maps), orientation=2))
    (where / "one.tif").write_bytes(tiff([maps[0]]))
    (where / "sizes.tif").write_bytes(tiff([maps[0], maps[1], maps[2, :12]]))
    (where / "tiles.tif").write_bytes(tiff(list(maps[:3]), tile=16))
    wide = rng.normal(size=(3, 40, 40)).astype(np.float32)
    (where / "wide.tif").write_bytes(tiff(list(wide), tile=16))
    (where / "even.tif").write_bytes(tiff(list(wide[:, :32, :32]), tile=16, orientation=1))
    (where / "colours.tif").write_bytes(tiff([np.abs(np.repeat(m[..., None], 3, 2) * 50) for m in wide], bits=8, samples=3, tile=16))  # fmt: skip
    (where / "pair.tif").write_bytes(tiff([maps[0], maps[1, :12]]))
    # (a field that the library does not know: a warning at every look at a page)
    (where / "odd.tif").write_bytes(tiff(list(maps[:3]), extra=((40000, 4, 1, 7),)))
    (where / "bytes.tif").write_bytes(tiff([np.abs(m * 50) for m in maps[:4]], bits=8))
    (where / "shorts.tif").write_bytes(tiff([m * 900 for m in maps[:4]], bits=16))
    (where / "doubles.tif").write_bytes(tiff(list(maps[:4]), bits=64))
    (where / "colour.tif").write_bytes(tiff([np.abs(np.repeat(m[..., None], 3, 2) * 50) for m in maps[:4]], bits=8, samples=3))  # fmt: skip
    (where / "cut.tif").write_bytes(tiff(list(maps))[:900])
    (where / "text.tif").write_text("no picture\n")
    for name in ("noname", "x.dat", "x.pgm", "x.rgb", "x.jpg", "x.mat"):
        (where / name).write_bytes(tiff(list(maps)))
    _pictures(where, maps)
    volume = maps.transpose(2, 1, 0)
    mgh.write(where / "m.mgh", mgh.mgh(volume))
    mgh.write(where / "m.mgz", mgh.mgh(volume))
    mgh.write(where / "short.mgz", mgh.mgh(np.round(volume * 900).astype(np.int16), kind=mgh.SHORT))
    mgh.write(where / "frames.mgz", mgh.mgh(np.stack([volume, volume * 2], 3)))
    odd = volume.copy()
    odd[2, 3, 0], odd[3, 7, 1], odd[4, 4, 2] = np.nan, np.inf, -np.nan
    mgh.write(where / "nan.mgh", mgh.mgh(odd))
    (where / "nan.tif").write_bytes(tiff([x.T for x in odd.transpose(2, 0, 1)]))
    # a map of positions
    (where / "white.tif").write_bytes(tiff([m * 40 for m in maps[:3]]))
    (where / "two.tif").write_bytes(tiff(list(maps[:2])))
    # the subject
    folds, _ = folded(rng, 3, 0.2, 0.1)
    for hemi in ("lh", "rh"):
        for k, name in FIELDS.items():
            to = where / f"sd/s/surf/{hemi}.{name}"
            if k in (0, 2):
                to.write_bytes(surface(folds * (1 if k else 1.5), f, 1.0))
            else:
                to.write_bytes(curvature(rng.normal(size=n) if k < 7 else rng.uniform(0, 40, n), len(f)))  # fmt: skip
    (where / "sd/few/surf/lh.sulc").write_bytes(curvature(rng.normal(size=n - 40), len(f)))
    (where / "sd/few/surf/lh.graymid").write_text("x")


M, S, OUT = "m.tif", "lh.sphere", "lh.out"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, what is lacking", [
        "", "-help", "--help", "-usage", "--usage", "-?", "-h", "-u", "-U", "-HELLO", "-version", "--version", "---version", "--all-info", f"--version {M} {S} {OUT}", f"-version {M} {S} {OUT}", "-x", f"-x {M} {S} {OUT}", "-", "--", "-NFRAMES 3", f"-nframes x {M} {S} {OUT}", M, f"{M} {S}", f"-a 3 {M} {S}",
        "-a", "-f", "-sdir", "-coords", "-nframes", "-variance", "-variance s", "-variance s lh", "-variance s lh x", "-variance s lh 1", "-variance s lh -1", f"-variance s lh -1 {M} {S} {OUT}", f"-variance s lh 16 {M} {S} {OUT}", *(f"-variance s lh {k}" for k in FIELDS), f"-coords up {M} {S} {OUT}", f"-coords {M} {S} {OUT}", f"nosuch.tif {S} {OUT}", f"{M} nosuch {OUT}", f"nosuch.mgh {S} {OUT}",
        f"{M}#1 {S} {OUT} more", "-Average 2", "-frame 2",
    ]),
    "maps": ("the map: its frame, its format, the sphere it is seen from", [
        *(f"{M}{k} {S} {OUT}" for k in ("", "#0", "#1", "#6", "#3#1", "#x", "# 2")), *(f"-f {k} {M} {S} {OUT}" for k in ("0", "4", "x")), f"-f 2 {M}#5 {S} {OUT}", *(f"{m} {S} {OUT}" for m in ("map.tiff", "top.tif", "right.tif", "one.tif", "sizes.tif", "pair.tif", "odd.tif", "m.mgh#2", "m.mgz#1", "short.mgz#3", "frames.mgz#1", "nan.mgh", "nan.mgh#1", "nan.mgh#2", "nan.tif", "nan.tif#1", "nan.tif#2", "text.tif", "cut.tif")),
        *(f"{M}#2 lh.{s} {OUT}" for s in ("quarter", "aside", "near", "point", "huge", "shape", "nan")), f"{M}#2 rh.sphere rh.out", f"{M} {S} out", f"{M} {S} out.mgh", f"{M} {S} sub/lh.out", f"{M} {S} ./out", f"{M} {S} out.gii", f"{M} {S} out.asc", f"{M} {S} no/lh.out",
    ]),
    "images": ("maps in files that hold no floats, or are no TIFF files", [
        f"{m}{k} {S} {OUT}" for m in ("tiles.tif", "wide.tif", "even.tif", "colours.tif", "bytes.tif", "shorts.tif", "doubles.tif", "colour.tif") for k in ("", "#1", "#3")] + [f"{m} {S} {OUT}" for m in ("noname", "x.dat", "x.pgm", "x.rgb", "x.jpg", "x.mat")]),
    "pictures": ("maps in MATLAB's, JPEG's and SGI's files, and in TIFF files of bits and colours", [
        f"{m} {S} {OUT}" for m in ("four.mat", "five.mat", "single.mat", "complex.mat", "nosuch.mat", "four.mat#1", "colour.jpg", "grey.jpeg", "cut.jpg", "empty.jpg", "nosuch.jpg", "sub.jpg", *(f"{k}.rgb" for k in ("plain", "small", "wide", "runs", "flat", "line", "dims", "kind", "three", "two", "four", "cut", "table", "head", "nosuch")), "bits.tif", "nibbles.tif", "alpha.tif", "planes.tif", "couple.tif", "nosuch", "nosuch.pgm", "nosuch.mgz", "sd")]),
    "frames": ("a frame that the map does not have", [
        *(f"{m}#{k} {S} {OUT}" for m in (M, "m.mgh") for k in (7, 8, -1)), f"-n {M}#6 {S} {OUT}", f"-n one.tif {S} {OUT}", f"-f -1 {M} {S} {OUT}",
    ]),
    "options": ("averages, normalization, square roots", [
        *(f"-a {k} {M}#6 {S} {OUT}" for k in ("0", "1", "5", "25", "-2", "x")), *(f"-n {M}#{k} {S} {OUT}" for k in (0, 2, 4)), *(f"-s {M}#{k} {S} {OUT}" for k in (0, 1)), f"-n -a 3 -s {M} {S} {OUT}", f"-N -A 2 {M}#2 {S} {OUT}", f"-S -F 1 {M} {S} {OUT}", f"-n nan.mgh#1 {S} {OUT}", f"-a 2 nan.tif {S} {OUT}", f"-n -a 1 {M} lh.aside {OUT}", f"-a 4 {M} lh.shape {OUT}", f"-square {M} {S} {OUT}",
    ]),
    "coords": ("the map as positions", [
        *(f"-coords {w} white.tif {S} {OUT}" for w in ("white", "pial", "WHITE", "Pial")), f"-coords white {M} lh.aside {OUT}", f"-coords white {M}#2 lh.shape {OUT}", f"-coords white -a 3 -n {M} {S} {OUT}", f"-coords white m.mgh {S} out", f"-coords white m.mgh {S} out.gii", f"-coords white two.tif {S} {OUT}", f"-coords white {M} lh.point {OUT}", f"-coords white {M} {S} no/lh.out", f"-coords white -variance s lh 1 {M} {S} {OUT}",
    ]),
    "variance": ("the map beside a subject's own field", [
        *(f"-variance s lh {k} {M} {S} {OUT}" for k in FIELDS), *(f"-variance s {h} 1 {M}#{k} {S} {OUT}" for h in ("lh", "rh") for k in (0, 2, 4)), f"-a 5 -variance s lh 1 {M} {S} {OUT}", f"-n -variance s lh 1 {M} {S} {OUT}", f"-n -a 2 -s -variance s lh 9 {M}#2 {S} {OUT}", f"-variance nobody lh 1 {M} {S} {OUT}", f"-variance few lh 1 {M} {S} {OUT}", f"-variance few lh 3 {M} {S} {OUT}", f"-variance few lh 0 {M} {S} {OUT}",
        f"-variance s lh 1 {M}#6 {S} {OUT}", f"-variance s lh 1 one.tif {S} {OUT}", f"-variance s lh 1 {M} lh.aside {OUT}", f"-variance s lh 8 {M} lh.shape {OUT}", f"-variance s lh 1 nan.tif {S} {OUT}", f"-SDIR nosuch -variance s lh 1 {M} {S} {OUT}", f"-variance s lh 1 -sdir ./sd {M} {S} {OUT}", f"-sdir {'d/' * 520}x -variance s lh 1 {M} {S} {OUT}", f"-variance {'n' * 1010} lh 1 {M} {S} {OUT}",
    ]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (20, 1), "standard": (200, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A sphere, a map and a call on them."""
    u, f = sphere(int(rng.integers(1, 5)))
    at = u * rng.uniform(1, 200) * (1 + rng.choice([0, 0.1]) * rng.normal(size=(len(u), 1)))
    at += rng.choice([0, 0, 0.04, 5]) * rng.normal(size=3)
    (where / "lh.r").write_bytes(surface(at, f, 1.0))
    cols = int(rng.choice([4, 8, 32]))
    maps = np.abs(rng.normal(size=(4, 2 * cols, cols))) * rng.choice([1, -1], (4, 1, 1))
    name = str(rng.choice(["r.tif", "r.mgh"]))
    if name == "r.tif":
        (where / name).write_bytes(tiff(list(maps.astype(np.float32))))
    else:
        mgh.write(where / name, mgh.mgh(maps.transpose(2, 1, 0).astype(np.float32)))
    (where / "sd/r/surf").mkdir(parents=True, exist_ok=True)
    field = int(rng.choice([k for k in FIELDS if k not in (0, 2)]))
    values = rng.normal(size=len(u)) * rng.uniform(0.1, 30)
    (where / f"sd/r/surf/lh.{FIELDS[field]}").write_bytes(curvature(values, len(f)))
    words = [w for w, p in ((f"-a {rng.integers(0, 9)}", 0.4), ("-n", 0.3), ("-s", 0.2), (f"-variance r lh {field}", 0.4), ("-coords white", 0.1)) if rng.random() < p]  # fmt: skip
    return " ".join([*words, f"{name}#{rng.integers(0, 3)}", "lh.r", "lh.out"])


def _here(line: str) -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    return f"SUBJECTS_DIR=sd FREESURFER_HOME={home} {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
CALLED["variance"][1].append(f"-variance s lh 1 {M} {S} {OUT}")
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"mask": mask, "memory": ("FS-868", "FS-869", "FS-1614", "FS-1615"), "aborts": True})  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        freesurfer_recorded_calls.run(
            PROGRAM, case, checks, near=(freesurfer_recorded_calls.DIFFERENCE, 1e-5)
        )
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return LINES_OF.cases(tier) + freesurfer_recorded_calls.cases(tier)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mrisp_paint: the clean room",
        tool="larmorx freesurfer mrisp_paint (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mrisp_paint, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the file written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0 and the last bits that correctly rounded angles give, or the spec's answer with the defect named"),
            ("recon-all's calls", "every file it left with `reproduce`, by default no value farther than 0.00001; every line it said"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mrisp_paint.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, format and failure) and seeded maps with seeded calls: exit status, both streams and the file written.",
        ],
    )  # fmt: skip
