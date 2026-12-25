# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_inflate`` (the clean room of crate larmorx-fs-surfaces, written from
``specs/freesurfer-mris-inflate.md`` and ``specs/mris_inflate.md``) with FreeSurfer 8.2.0's program,
which is run, never opened.

Each line runs in a folder of small closed surfaces made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`); recon-all's own calls run on the recorded heads'
surfaces and are compared with the files recon-all kept. No option that sets a diagnostic level (``-v``,
``-w``, ``DIAG``): FreeSurfer's licence check would then print the licence file.
"""

from __future__ import annotations

import base64
import os
import re
import shutil
import struct
import zlib
from pathlib import Path
from typing import Any

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-inflate"
PROGRAM = "mris_inflate"
#: The defect by which FreeSurfer answers from memory that is not the file's: numbers a file ends before.
MEMORY = ("FS-167",)


def mask(text: str) -> str:
    """The time stamps, the resource usage's values and the minutes hidden."""
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    text = re.sub(r"(?m)^(mris_inflate \w+ ).*$", r"\1*", text)
    return re.sub(r"took [\d.]+ minutes", "took * minutes", text)


# ---------------------------------------------------------------- surfaces made for the lines


def sphere(times: int) -> tuple[np.ndarray, np.ndarray]:
    """An icosahedron, each face cut in four ``times`` times: 12, 42, 162, 642 vertices on a unit sphere."""
    g = (1 + 5**0.5) / 2
    v = [(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g), (0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)]  # fmt: skip
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]  # fmt: skip
    at = [np.array(p, float) for p in v]
    for _ in range(times):
        middle: dict[tuple[int, int], int] = {}

        def half(a: int, b: int, seen: dict[tuple[int, int], int] = middle) -> int:
            key = (min(a, b), max(a, b))
            if key not in seen:
                seen[key] = len(at)
                at.append((at[a] + at[b]) / 2)
            return seen[key]

        f = [t for a, b, c in f for x, y, z in [(half(a, b), half(b, c), half(c, a))]
             for t in ((a, x, z), (b, y, x), (c, z, y), (x, y, z))]  # fmt: skip
    p = np.array(at)
    return p / np.linalg.norm(p, axis=1, keepdims=True), np.array(f)


def surface(at: np.ndarray, faces: np.ndarray, size: float | None = None) -> bytes:
    """A surface file of triangles; ``size``: with the geometry of a volume of such voxels, mm."""
    head = b"\xff\xff\xfecreated by larmorx on a day\n\n" + struct.pack(">ii", len(at), len(faces))
    b = head + at.astype(">f4").tobytes() + faces.astype(">i4").tobytes()
    if size is None:
        return b
    lines = [
        "valid = 1  # volume info valid", "filename = orig.mgz", "volume = 256 256 256", f"voxelsize = {size:.15e} {size:.15e} {size:.15e}",
        "xras   = -1.0 0.0 0.0", "yras   = 0.0 0.0 -1.0", "zras   = 0.0 1.0 0.0", "cras   = 1.0 2.0 3.0",
    ]  # fmt: skip
    text = "".join(f"{x}\n" for x in lines).encode()
    return b + struct.pack(">ii", 2, 0) + struct.pack(">i", 20) + text


def quadrangles(at: np.ndarray, quads: np.ndarray) -> bytes:
    """A surface file of quadrangles, floats for the positions."""
    three = lambda v: b"".join(int(x).to_bytes(3, "big") for x in np.ravel(v))  # noqa: E731
    return (
        b"\xff\xff\xfd" + three([len(at), len(quads)]) + at.astype(">f4").tobytes() + three(quads)
    )


def box(rng: np.random.Generator, n: int) -> tuple[np.ndarray, np.ndarray]:
    """A cube's six sides of ``n`` x ``n`` squares, with folds: a closed surface of quadrangles, their numbers in any order."""
    place: dict[tuple[int, ...], int] = {}
    quads = []
    for axis in range(3):
        for side in (0, n):
            for i in range(n):
                for j in range(n):
                    corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                    corners = corners if side else corners[::-1]
                    around = [tuple(np.roll([side, a, b], axis)) for a, b in corners]
                    quads.append([place.setdefault(p, len(place)) for p in around])
    at = np.array(list(place), float) - n / 2
    at *= (30 + 6 * np.sin(at @ rng.normal(size=(3, 3))).sum(1) / 3)[:, None] / np.linalg.norm(
        at, axis=1, keepdims=True
    )
    order = rng.permutation(len(at))
    return at[np.argsort(order)], order[np.array(quads)]


def gifti(at: np.ndarray, faces: np.ndarray, more: str = "") -> bytes:
    """A GIFTI surface of a left hemisphere, ``more`` among its positions' metadata."""
    data = lambda a: base64.b64encode(zlib.compress(a.tobytes())).decode()  # noqa: E731
    array = lambda intent, kind, a, meta: (  # noqa: E731
        f'<DataArray Intent="NIFTI_INTENT_{intent}" DataType="NIFTI_TYPE_{kind}" ArrayIndexingOrder="RowMajorOrder" Dimensionality="2" Dim0="{len(a)}" Dim1="3" '
        f'Encoding="GZipBase64Binary" Endian="LittleEndian" ExternalFileName="" ExternalFileOffset=""><MetaData>{meta}</MetaData>'
        f"<Data>{data(a)}</Data></DataArray>"
    )
    side = "<MD><Name>AnatomicalStructurePrimary</Name><Value>CortexLeft</Value></MD>"
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE GIFTI SYSTEM "http://www.nitrc.org/frs/download.php/115/gifti.dtd">\n<GIFTI Version="1.0" NumberOfDataArrays="2">'
        + array("POINTSET", "FLOAT32", at.astype("<f4"), side + more) + array("TRIANGLE", "INT32", faces.astype("<i4"), "") + "</GIFTI>"
    ).encode()  # fmt: skip


def texts(at: np.ndarray, faces: np.ndarray) -> dict[str, bytes]:
    """The surface in the text forms and STL."""
    n, m = len(at), len(faces)
    rows = lambda a, form: "".join(form.format(*r) + "\n" for r in a)  # noqa: E731
    ends = lambda k: " " if k % 2 == 0 and k < n - 1 else "\n"  # noqa: E731
    geo = f"1 {n} {m} {3 * m}\n1 {m}\n" + "".join(
        "{:.6e} {:.6e} {:.6e}".format(*p) + ends(k) for k, p in enumerate(at)
    )
    corner = lambda v: "vertex {:.6f} {:.6f} {:.6f}\n".format(*at[v])  # noqa: E731
    numbered = lambda a: np.column_stack([np.arange(1, len(a) + 1), a])  # noqa: E731
    return {
        "asc": f"#!ascii\n{n} {m}\n" + rows(at, "{:.6f}  {:.6f}  {:.6f}  0") + rows(faces, "{} {} {} 0"),
        "vtk": f"# vtk DataFile Version 1.0\nvtk output\nASCII\nDATASET POLYDATA\nPOINTS {n} float\n" + rows(at, "{:.9f} {:.9f} {:.9f}") + f"POLYGONS {m} {4 * m}\n" + rows(faces, "3 {} {} {} "),
        "geo": geo + rows(faces + 1, "{} {} -{}"),
        "tri": f"{n}\n" + rows(at, "{:.4f} {:.4f} {:.4f} 0 0 1") + f"{m}\n" + rows(numbered(faces + 1), "{} {} {} {}"),
        "stl": "solid x\n" + "".join("facet normal 0 0 1\nouter loop\n" + "".join(map(corner, t)) + "endloop\nendfacet\n" for t in faces) + "endsolid x\n",
    }  # fmt: skip


def folded(rng: np.random.Generator, times: int, fold: float, noise: float) -> tuple[Any, Any]:
    """A sphere of about 40 mm with folds and noise."""
    p, f = sphere(times)
    q = p @ rng.normal(size=(3, 3)) * 3
    r = 40 * (1 + fold * np.sin(q).sum(1) / 3)
    return p * r[:, None] + rng.normal(size=p.shape) * noise + rng.normal(size=3) * 5, f


def fill(where: Path) -> None:
    rng = np.random.default_rng(8)
    (where / "sub").mkdir()
    a, f = folded(rng, 3, 0.25, 0.3)
    b, g = folded(rng, 2, 0.4, 0.5)
    double, flat = b.copy(), a.copy()
    double[5] = double[g[g[:, 0] == 5][0, 1]]
    near = g[(g == 9).any(1)]
    double[np.unique(near)] = double[9]
    flat[:, 2] = 0
    odd = b.copy()
    odd[7, 1] = np.nan
    far = b.copy()
    far[3] = 1e30
    files = {
        "lh.a": surface(a, f), "rh.b": surface(b, g), "lh.b": surface(b, g), "plain": surface(b, g), "lh.fine": surface(b, g, 0.7), "lh.usual": surface(b, g, 1.0), "lh.less": surface(b, g, 0.3),
        "lh.double": surface(double, g), "lh.flat": surface(flat, f), "lh.nan": surface(odd, g), "lh.far": surface(far, g), "lh.tiny": surface(*[x if k else x * 1e-3 for k, x in enumerate(sphere(1))]),
        "lh.round": surface(sphere(2)[0] * 100, g), "lh.big": surface(b * 50, g), "lh.apart": surface(np.vstack([b, b + 200]), np.vstack([g, g + len(b)])),
        "lh.open": surface(b, g[3:]), "lh.lone": surface(np.vstack([b, [[1, 2, 3]]]), g), "lh.cut": surface(b, g)[:900], "lh.text": b"hello\n",
    }  # fmt: skip
    for form, text in texts(b, g).items():
        files[f"lh.b.{form}"] = text.encode()
    # the same with vertices and faces taken out
    cut = [r.rsplit(" ", 1) for r in files["lh.b.asc"].decode().splitlines()[2:]]
    for name, gone in (("taken", {5, 6, 40}), ("torn", {len(b) + 7, len(b) + 90})):
        files[f"lh.{name}.asc"] = (
            f"{len(b)} {len(g)}\n"
            + "".join(f"{r} {int(k in gone)}\n" for k, (r, _) in enumerate(cut))
        ).encode()
    files["lh.g.gii"] = gifti(b, g)
    files["rh.group.gii"] = gifti(
        b, g, "<MD><Name>TAG_GROUP_AVG_SURFACE_AREA</Name><Value>82000</Value></MD>"
    )
    c, q = box(rng, 9)
    files["lh.quads"], files["rh.few"] = quadrangles(c, q), quadrangles(*box(rng, 3))
    for name, content in files.items():
        (where / name).write_bytes(content)


A, B = "lh.a lh.out", "rh.b rh.out"
VALUES = {
    "f": ("0.1", "x", "0", "10"), "dist": ("0.5", "x", "0", "-1"), "spring": ("0.3", "-0.2"), "s": ("0.3",), "nspring": ("0.4",), "tspring": ("0.55",), "spring_norm": ("0.7", "0", "2"), "dt": ("0.5", "3"), "m": ("0.5", "0", "1.5"),
    "momentum": ("0.3",), "b": ("2",), "e": ("0.1",), "tol": ("0.5",), "error_ratio": ("1.5",), "dt_inc": ("1.2",), "dt_dec": ("0.4",), "angle": ("0.5", "x"), "area": ("0.5",), "avgs": ("3", "-1"), "curv": ("0.5", "-2"), "seed": ("7", "x"),
    "threads": ("3", "1"), "name": ("abc", "a.b"), "sulc": ("depth", "d.mgz"), "a": ("0", "-1", "1", "3", "40", "x"), "n": ("0", "1", "7", "-3", "x"), "nbrs": ("1", "2", "3"), "scale": ("0", "1", "x"), "scale_brain": ("0",),
}  # fmt: skip
SURFACES = ("a", "fine", "usual", "less", "double", "flat", "nan", "far", "tiny", "round", "big", "apart", "open", "lone")  # fmt: skip
FORMS = ("asc", "vtk", "geo", "tri", "stl")
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing names and values", [
        "", "--help", "-help", "--usage", "-h", "-u", "-U", "-?", "-", "--", "-zzz", "--x", "lh.a", f"- {A}", f"-zzz {A}", "--version", "-version", "--all-info", f"--version {A}", f"-n 1 {A} --version", "-n", "-f", "-dist", "-sulc", "-scale",
        f"-rusage /dev/null -n 1 {A}", "-n 1 lh.a lh.out -rusage", "-rusage", f"-n 1 {A} more words", f"-n 1 {A} -mm", "-n 1 -name", f"-N 2 -A 1 {A}"]),
    "options": ("every option with a value", [f"-{o} {v} {'-n 2' if o != 'n' else ''} {B}" for o, values in VALUES.items() for v in values]),
    "flags": ("the options without a value, and several together", [
        *(f"-{o} -n 2 {A}" for o in ("hvariable", "mm", "save-sulc", "no-save-sulc", "lh", "rh", "T", "lm", "MM", "Save-Sulc", "mmm", "target", "sulcus")), f"-lm -dt 0.5 -n 2 {B}", f"-lm -m 0.5 -n 1 {B}", f"-dt 0.5 -lm -n 2 {B}", f"-lm -spring 0.3 -curv 0.2 -n 2 {B}",
        f"-lm -tspring 0.4 -area 0.2 -n 2 {B}", f"-spring 0.2 -nspring 0.1 -tspring 0.3 -curv 0.1 -n 2 {B}", f"FREESURFER_logSSE=1 -n 2 -a 1 {B}", f"FREESURFER_logSSE=1 -spring 0.2 -tspring 0.1 -area 0.5 -curv 0.5 -n 1 -a 0 {B}",
        f"-spring_norm 0 -dist 0 -n 2 {B}", f"-avgs 2 -nbrs 3 -n 3 {B}", f"-no-save-sulc -scale 0 -n 2 {A}"]),
    "sphere": ("the inflation to a sphere", [f"-sphere {v} {o} {B}" for v in ("0.5", "-0.1") for o in ("-n 2", "-n 5 -a 4", "-lm -n 1", "-tol 70", "-a 0", "-a -1", "-spring 0.1 -tspring 0.2 -n 1", "-dt 0.3 -m 0.2 -n 2")]
        + [f"FREESURFER_logSSE=1 -sphere 0.5 -n 1 -a 1 {B}", "-sphere 0.5 -n 2 lh.round lh.out"]),
    "explode": ("the exploding form, which stops at its first step", [f"-explode {v} {o} {B}" for v in ("5", "8", "12", "0", "-1", "1000") for o in ("", "-n 0", "-a -1 -sphere 0.5", "-n 0 -mm -scale 0")]),
    "surfaces": ("recon-all's calls on every kind of surface", [f"{o} lh.{s} {t}" for s in SURFACES for o, t in (("", "lh.out"), ("-no-save-sulc -n 3", "lh.out"), ("-n 2 -a 2 -spring 0.1", "sub/lh.out"))]),
    "files": ("names, and what cannot be read or written", [
        "-n 1 plain out", "-n 1 rh.b out", "-n 1 lh.a sub/x.y.z", "-n 1 ./lh.a ./out.lh", "-n 1 missing lh.out", "-n 1 lh.cut lh.out", "-n 1 lh.text lh.out", "-n 1 sub lh.out", "-n 1 lh.a no/lh.out", "-n 1 lh.a sub", "-n 1 lh.a lh.a", "-n 1 -sulc a/b lh.a lh.out",
        "-n 1 -sulc x.mgz lh.a sub/lh.out", "-n 1 '' lh.out", "-n 1 lh.a ''", "-n 1 -rusage no/use.txt lh.a lh.out"]),
    "forms": ("surfaces of quadrangles, in GIFTI and in text, read and written", [
        *(f"-n 2 lh.b.{e} lh.out" for e in FORMS), "-n 2 lh.g.gii lh.out", "-n 2 rh.group.gii lh.out.gii", *(f"-n 1 lh.b lh.out.{e}" for e in ("gii", *FORMS)), *(f"-n 1 -scale 0 rh.b x.out.{e}" for e in ("gii", "stl")),
        *(f"-n 1 -sulc d.{e} lh.fine lh.out" for e in ("gii", "asc", "vtk", "nii", "mgz")), "FS_GII=.gii -n 1 lh.fine lh.out", "lh.quads lh.out", "-n 3 rh.few lh.out", "-n 3 -a 2 rh.few lh.out.gii",
        *(f"-n 2 {o} lh.quads lh.out" for o in ("-a 0", "-nbrs 1", "-nbrs 3", "-spring 0.2 -curv 0.3", "-sphere 0.5", "-lm", "-avgs 2", "-tspring 0.3 -nspring 0.2")),
        "-n 2 lh.taken.asc lh.out", "-n 2 lh.taken.asc lh.out.gii", *(f"{o} lh.torn.asc lh.out.asc" for o in ("-n 1", "-n 3 -a 2", "-n 0", "-sphere 0.5 -n 1", "-lm -n 1", "-n 1 -scale 0")), "-n 2 lh.torn.asc lh.out"]),
}  # fmt: skip
#: Seeded surfaces of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (40, 1), "standard": (600, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A surface in the folder, and a line with it."""
    at, faces = folded(rng, int(rng.choice([1, 2, 3], p=[0.2, 0.5, 0.3])), float(rng.uniform(0, 0.6)), float(rng.choice([0, 0.1, 1, 4])))  # fmt: skip
    if rng.random() < 0.15:
        k = rng.integers(len(at), size=2)
        at[k[0]] = at[k[1]]
    size = float(rng.choice([0.5, 0.7, 0.8, 1.0])) if rng.random() < 0.3 else None
    order = rng.permutation(len(faces))
    (where / "lh.r").write_bytes(surface(at * float(rng.choice([0.2, 1, 3])), faces[order], size))
    words = ["-n", str(rng.integers(1, 6)), "-a", str(rng.choice([0, 1, 2, 5, 16]))]
    ways = {"-dist": (0, 2), "-spring_norm": (0.1, 2), "-spring": (-0.1, 0.5), "-nspring": (0, 1), "-tspring": (0, 1), "-dt": (0.1, 1.2), "-m": (0, 1), "-curv": (-0.5, 1), "-sphere": (0, 0.5), "-f": (0, 0.3)}  # fmt: skip
    if rng.random() < 0.6:
        for name in rng.choice(list(ways), size=rng.integers(1, 4), replace=False):
            words += [str(name), f"{rng.uniform(*ways[name]):.3f}"]
        words += [w for w, p in (("-lm", 0.15), ("-mm", 0.2), ("-no-save-sulc", 0.1), ("-rh", 0.1)) if rng.random() < p]  # fmt: skip
        words += ["-nbrs", str(rng.integers(1, 4))] if rng.random() < 0.3 else []
        words += ["-avgs", str(rng.integers(0, 4))] if rng.random() < 0.2 else []
    return " ".join([*words, "lh.r", "lh.out"])


# ---------------------------------------------------------------- recon-all's calls

#: recon-all's two calls: the words, the surface read, the files left.
CALLS = {
    "nofix": (["-no-save-sulc", "../surf/{h}.smoothwm.nofix", "../surf/{h}.inflated.nofix"], "{h}.smoothwm.nofix", ["{h}.inflated.nofix"]),
    "final": (["../surf/{h}.smoothwm", "../surf/{h}.inflated"], "{h}.smoothwm", ["{h}.inflated", "{h}.sulc"]),
}  # fmt: skip


def told(b: bytes) -> tuple[bytes, list[bytes]]:
    """A surface file without its creator's line and its last command line's stamps, and its command lines."""
    if b[:3] != b"\xff\xff\xfe":
        return b, []
    b = b[b.index(b"\n\n") + 2 :]
    lines = re.findall(rb"ProgramName: [^\0]*", b)
    return re.sub(rb"\0\0\0\x03.{8}ProgramName: [^\0]*\0", b"", b, flags=re.DOTALL), lines[:-1]


def run_head(head: Path, threads: str, checks: CheckList) -> None:
    """recon-all's own four calls on a head: the files it kept."""
    for call, (words, given, left) in CALLS.items():
        for h in ("lh", "rh"):
            for mode in ("fix", "reproduce"):
                with folder(lambda where: None) as at:
                    for d in ("surf", "scripts"):
                        (at.where / d).mkdir()
                    name = given.replace("{h}", h)
                    shutil.copyfile(head / "surf" / name, at.where / "surf" / name)
                    words_h = [w.replace("{h}", h) for w in words]
                    env = {"OMP_NUM_THREADS": threads}
                    (code, _, err), _ = larmorx(PROGRAM, words_h, at.where / "scripts", env, mode)
                    wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
                    for f in (n.replace("{h}", h) for n in left):
                        mine = at.where / "surf" / f
                        if not mine.is_file():
                            wrong.append(f"{f} not written")
                        elif told(mine.read_bytes()) != told((head / "surf" / f).read_bytes()):
                            wrong.append(f"{f} differs")
                checks(f"{h} {call}, {mode}", not wrong, detail="; ".join(wrong)[:900])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), case.payload[2], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "surf" / "lh.smoothwm.nofix").is_file()]
    heads = heads[:1] if tier == "smoke" else heads
    what = "recon-all's four calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h), t))
        for h, t in zip(heads, ["2", "1", "4", "3", "8"] * len(heads), strict=False)
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_inflate: the clean room",
        tool="larmorx freesurfer mris_inflate (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_inflate, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
            (
                "recon-all's calls",
                "every coordinate, face, tag and sulcal depth of the files it kept, in both modes",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/freesurfer-mris-inflate.md`, `specs/mris_inflate.md` and runs of FreeSurfer's program. "
        "Never run here: `-v` and `-w` (FreeSurfer's licence check would print the licence file). They are compared with a prebuilt program that makes the same calls of "
        "FreeSurfer's library: 17 calls in `validation/investigations/freesurfer-mris-inflate-compare` and the cases of `crates/larmorx-fs-surfaces/tests/inflate_told.rs`, all the same.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of surface and failure), seeded surfaces with seeded options, "
            "and recon-all's four calls on the recorded heads, on 1 to 8 threads: exit status, both streams and every file written.",
        ],
    )
