# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_register` on a small atlas and small heads, FreeSurfer's official program beside a candidate: the options
recon-all does not use, a few seconds a run (README.md).

    python -P small.py --candidate '<command line>' [--only <names>] [--show] [--threads 2] [--jobs 1] [--mode reproduce]

The atlas (64^3 voxels, a node of the morph every 2, the classes every 4), the heads and the transforms are those of
mri_ca_label's small cases (``../freesurfer-cleanroom-calabel/small.py``). FreeSurfer runs through the oracle-output cache.
Compared: the exit status, the lines (times, memory and call counts masked), every file written byte for byte. Since
relay 50 the morphs too, searched steps included; :data:`LAST` names the cases where a node may lie a last place or two
of single precision from FreeSurfer's.
"""

from __future__ import annotations

import argparse
import difflib
import fcntl
import gzip
import importlib.util
import os
import re
import shlex
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent


def _module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


label_small = _module(
    "careg_label_small", HERE.parent / "freesurfer-cleanroom-calabel" / "small.py"
)
compare = _module(
    "careg_compare", HERE.parent / "freesurfer-mri-ca-register-compare" / "compare.py"
)
made = _module("careg_made", HERE / "made.py")
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.parity import freesurfer_words  # noqa: E402

#: How far a node may lie from FreeSurfer's, in voxels, where :data:`LAST` does not name the case: nowhere.
NEAR = 0.0

#: Files of this module's own, beside those of ``label_small``: control points in the temporal lobes, one a line.
POINTS = "8 2 2\n-8 2 2\n6 6 -8\ninfo\nnumpoints 3\nuseRealRAS 0\n"
OWN = {
    "points.dat": lambda: POINTS.encode(),
    "q.m3z": lambda: made.squeezed(label_small),
    "turned.m3z": lambda: made.squeezed(label_small, share=1.3),
    "w.gca": made.atlas,
    "p.gca": lambda: made.atlas(True),
    "w.mgh": lambda: made.head(label_small, 5.0, True),
    "wf.mgh": lambda: made.head(label_small, 6.0, False),
}

#: A registration of two fixed steps; the same with the nodes' displacements and class means written as text.
F = "-levels 1 -N 2 -FIXED"
V = f"{F} -VF v.txt"
END = "-T h.lta h.mgh a.gca o.m3z"
TWO = "-T h.lta h.mgh h2.mgh two.gca o.m3z"
GIVEN = "h.mgh a.gca o.m3z"
#: The ventricles' registration alone.
ALONE = "-levels 1 -N 0 -VF v.txt -bigventricles"
#: Each case's arguments.
CASES = {
    "plain": f"{V} {END}",
    # the input
    "without-transform": f"{V} {GIVEN}",
    "float-input": f"{V} -T h.lta f.mgh a.gca o.m3z",
    "short-input": f"{V} -T h.lta s.mgh a.gca o.m3z",
    "small-input": f"{V} -T h.lta small.mgh a.gca o.m3z",
    "another-head": f"{V} -T h.lta g.mgh a.gca o.m3z",
    "mask": f"{V} -mask m.mgh {END}",
    "blur": f"{V} -B 1 {END}",
    "t2-mask": f"{V} -T2MASK h2.mgh 100 {END}",
    "aseg-mask": f"{V} -AMASK k.mgh h2.mgh 100 {END}",
    "t2-mask-missing": f"{F} -T2MASK none.mgh 100 {END}",
    "ras-transform": f"{F} -T ras.lta {GIVEN}",
    "missing-atlas": f"{F} -T h.lta h.mgh none.gca o.m3z",
    # the start
    "earlier-morph": f"{V} -X h.m3z {GIVEN}",
    "longitudinal": f"{V} -L h.m3z identity.nofile {GIVEN}",
    "longitudinal-moved": f"{V} -L h.m3z h.lta {GIVEN}",
    "longitudinal-ras": f"{V} -L h.m3z ras.lta {GIVEN}",
    "longitudinal-aligned": f"{V} -levels 2 -align-after -L h.m3z h.lta {GIVEN}",
    "longitudinal-missing": f"{F} -L none.m3z h.lta {GIVEN}",
    "longitudinal-missing-transform": f"{F} -L h.m3z none.lta {GIVEN}",
    "white-matter-first": f"{V} -WM {END}",
    "temporal-lobe": f"{V} -TL a.gca {END}",
    "temporal-lobe-earlier": f"{V} -TL a.gca -L h.m3z identity.nofile {GIVEN}",
    "temporal-lobe-map": f"{V} -MAP .5 -TL a.gca {END}",
    "temporal-lobe-earlier-map": f"{F} -MAP .5 -TL a.gca -L h.m3z h.lta {GIVEN}",
    "temporal-lobe-earlier-two": f"{F} -TL two.gca -X h.m3z h.mgh h2.mgh two.gca o.m3z",
    "temporal-lobe-barrier": f"{F} -LL 0 -LABEL 0 -TL a.gca -X h.m3z {GIVEN}",
    # the atlas
    "smooth-atlas": f"{V} -GSMOOTH 4 {END}",
    "left-smooth": f"{V} -LH -NOCEREBELLUM -GSMOOTH 3 {END}",
    "right": f"{V} -RH {END}",
    "right-given": f"{V} -RH -INSERT 17 100 20 30 30 2 -X h.m3z {GIVEN}",
    "own-variances": f"{V} -USEVAR {END}",
    "regular": f"{V} -REGULARIZE .3 -REGULARIZE_MEAN .4 {END}",
    "intensities": f"{V} -RENORM r.txt {END}",
    "example": f"{V} -EXAMPLE h.mgh seg.mgh {END}",
    "flash-parameters": f"{V} -FLASH_PARMS fp.txt -TR 20 -TE 3 -ALPHA 30 {END}",
    "flash": f"{V} -FLASH -T h.lta t.mgh pd.gca o.m3z",
    "insert": f"{V} -INSERT 17 100 20 30 30 2 {END}",
    "subjects-histograms": f"{V} -histo-norm {END}",
    "subjects-histograms-dark": f"{F} -histo-norm -mask m.mgh {END}",
    "scales": f"{V} -ri i.txt -ri j.txt {END}",
    "sequence": f"{V} -cross-sequence {END}",
    "sequence-new": f"{V} -cross-sequence-new {END}",
    "sequence-new-given": f"{V} -cross-sequence-new -L h.m3z identity.nofile {GIVEN}",
    "map-means": f"{V} -RENORM_MAP {END}",
    "map-means-given": f"{V} -RENORM_MAP -align-after -L h.m3z identity.nofile {GIVEN}",
    "no-bright": f"{F} -NOBRIGHT {END}",
    # the renormalisation by structure alignment
    "aligned-after": f"{V} -align-after -write_gca q.gca {END}",
    "aligned": f"{V} -align -no-re-init -write_gca q.gca {END}",
    "aligned-float": f"{V} -align -no-re-init -T h.lta f.mgh a.gca o.m3z",
    "aligned-twice": f"{V} -align -no-re-init -secondpassrenorm -write_gca q.gca {END}",
    "aligned-given": f"{V} -align -secondpassrenorm -L h.m3z identity.nofile {GIVEN}",
    "aligned-missing-array": f"{V} -align -no-re-init -read_lta {END}",
    "aligned-ends": f"EXIT_AFTER_INT=1 {F} -align -secondpassrenorm -no-re-init {END}",
    "aligned-after-ends": f"EXIT_AFTER_INT=1 {F} -align-after {END}",
    # the new linear start of the nodes
    "aligned-start": f"{V} -align -T h.lta g.mgh a.gca o.m3z",
    "aligned-start-float": "-levels 2 -N 1 -FIXED -A 16 -VF v.txt -align -T h.lta f.mgh a.gca o.m3z",
    "aligned-start-loose": "-levels 2 -N 1 -FIXED -tol 1 -align -write_gca q.gca -T h.lta g.mgh a.gca o.m3z",
    "aligned-start-terms": f"{V} -align -DIST 1 -area 1 -T h.lta g.mgh a.gca o.m3z",
    "aligned-asked-again": "-levels 1 -N 1 -FIXED -no-re-init -align -T h.lta g.mgh a.gca o.m3z",
    # squeezed nodes relieved
    "uncompress": f"{V} -uncompress -X q.m3z {GIVEN}",
    "uncompress-searched": f"-levels 2 -N 40 -uncompress -VF v.txt -X q.m3z {GIVEN}",
    "uncompress-nothing": f"{V} -uncompress -rthresh .7 {END}",
    # the ventricles first
    "ventricles": f"{ALONE} w.mgh w.gca o.m3z",
    "ventricles-first-level": f"{ALONE} -MIN_AVGS 16384 wf.mgh w.gca o.m3z",
    "ventricles-then-all": "-levels 1 -N 2 -FIXED -VF v.txt -bigventricles -MIN_AVGS 16384 wf.mgh w.gca o.m3z",
    "ventricles-none": f"{ALONE} {END}",
    "ventricles-placed": f"{ALONE} -MIN_AVGS 4096 -T h.lta w.mgh p.gca o.m3z",
    "ventricles-placed-float": f"{ALONE} -MIN_AVGS 4096 -T h.lta wf.mgh p.gca o.m3z",
    "ventricles-given": f"{ALONE} -MIN_AVGS 4096 -L h.m3z h.lta w.mgh p.gca o.m3z",
    "ventricles-likelihood": f"{ALONE} -MIN_AVGS 16384 -LIKELIHOOD .5 wf.mgh w.gca o.m3z",
    # the terms
    "map": f"{V} -MAP .5 {END}",
    "distance": f"{V} -DIST 1 {END}",
    "area": f"{V} -area 1 {END}",
    "area-given": f"{V} -area 1 -L h.m3z identity.nofile {GIVEN}",
    "distance-given": f"{V} -DIST 1 -L h.m3z identity.nofile {GIVEN}",
    "terms-together": f"{V} -MAP .5 -DIST 1 -area 1 -LIKELIHOOD .2 -L h.m3z identity.nofile {GIVEN}",
    "three-levels": "-levels 3 -N 5 -FIXED -VF v.txt -T h.lta g.mgh a.gca o.m3z",
    "likelihood": f"{V} -LIKELIHOOD .5 {END}",
    "likelihood-alone": f"-levels 2 -N 2 -FIXED -VF v.txt -LL 0 -LIKELIHOOD .5 {END}",
    "two-likelihoods": f"{F} -LIKELIHOOD .5 {TWO}",
    "two-likelihoods-control-points": f"{F} -LIKELIHOOD .5 -TWM points.dat {TWO}",
    "control-points": f"{V} -TWM points.dat {END}",
    "control-points-blurred": f"{V} -B 1 -TWM points.dat -T h.lta dim.mgh a.gca o.m3z",
    "control-points-tissue": f"{V} -FLASH_PARMS fp.txt -TR 20 -TE 3 -ALPHA 30 -TWM points.dat {END}",
    "relabelled": f"-levels 2 -N 2 -FIXED -RELABEL 1 -VF v.txt {END}",
    "relabelled-later": f"-levels 2 -N 2 -FIXED -RELABEL_AVGS 64 -VF v.txt {END}",
    # the schedule
    "reset": f"-levels 2 -N 1 -FIXED -RESET -RESET_AVGS 64 -VF v.txt {END}",
    "two-passes": f"-levels 2 -N 1 -FIXED -scale_smoothness 1 -VF v.txt {END}",
    "two-passes-ended": f"-levels 2 -N 1 -FIXED -scale_smoothness 1 -MIN_AVGS 100 -VF v.txt {END}",
    "levels-ended": f"-levels 4 -N 1 -FIXED -MIN_AVGS 16 -VF v.txt {END}",
    "unscaled": f"-levels 2 -N 1 -FIXED -scale_smoothness 0 -VF v.txt {END}",
    "folds-allowed": f"{V} -NEG 1 {END}",
    "folds-given": f"{V} -NEG 1 -X turned.m3z {GIVEN}",
    "zero-nodes": f"{V} -Z 0 {END}",
    "no-blur": f"{V} -S 0 {END}",
    # several images
    "two": f"{V} {TWO}",
    "three": f"{V} -T h.lta h.mgh h2.mgh h3.mgh three.gca o.m3z",
    "two-own-variances": f"{V} -USEVAR {TWO}",
    "two-float": f"{V} -T h.lta h.mgh h2f.mgh two.gca o.m3z",
    "two-map": f"{V} -MAP .5 {TWO}",
    "two-relabelled": f"-levels 2 -N 2 -FIXED -RELABEL 1 -VF v.txt {TWO}",
    "two-aligned": f"{V} -align-after -write_gca q.gca {TWO}",
    "two-aligned-before": f"{V} -align -secondpassrenorm {TWO}",
    "two-sequence-new": f"{V} -cross-sequence-new {TWO}",
    "derivative": f"{V} -T h.lta h.mgh x.gca o.m3z",
    "derivatives": f"{V} -T h.lta h.mgh xyz.gca o.m3z",
    "derivative-aligned": f"{F} -align-after -T h.lta h.mgh x.gca o.m3z",
    "derivatives-of-two": f"{F} -T h.lta h.mgh h2.mgh pairs.gca o.m3z",
    "two-flash": f"{V} -FLASH -T h.lta t.mgh t.mgh pd.gca o.m3z",
    "two-for-one": f"{F} -T h.lta h.mgh h2.mgh a.gca o.m3z",
    "two-inserted": f"{F} -INSERT 17 100 20 30 30 2 {TWO}",
    "two-inserted-aligned": f"{F} -align -INSERT 17 100 20 30 30 2 -write_gca q.gca {TWO}",
    "two-intensities": f"{F} -RENORM r.txt {TWO}",
    "one-of-two": f"{F} -T h.lta h.mgh two.gca o.m3z",
    # what is written
    "plain-file": f"{F} -T h.lta h.mgh a.gca o.m3d",
    "volume-mgz": f"{F} -T h.lta h.mgh a.gca o.mgz",
    "volume-nifti": f"{F} -T h.lta h.mgh a.gca o.nii.gz",
    "volume-given": f"{F} -L h.m3z identity.nofile h.mgh a.gca o.mgz",
    "another-ending": f"{F} -T h.lta h.mgh a.gca o.xyz",
    "no-folder": f"{F} -T h.lta h.mgh a.gca none/o.m3z",
    "no-folder-volume": f"{F} -T h.lta h.mgh a.gca none/o.mgz",
    "inverse": "-invert-and-save h.m3z o.m3z",
    "inverse-volume": "-invert-and-save h.m3z o.mgz",
    "inverse-nifti": "-invert-and-save h.m3z o.nii.gz",
    "inverse-another-ending": "-invert-and-save h.m3z o.xyz",
    "inverse-of-a-volume": "-invert-and-save h.mgh o.m3z",
    "inverse-of-a-transform": "-invert-and-save h.lta o.m3z",
    "inverse-missing": "-invert-and-save none.m3z o.m3z",
    "inverse-no-folder": "-invert-and-save h.m3z none/o.m3z",
}

#: The cases that are not FreeSurfer's to the last bit yet: how far a node may lie from FreeSurfer's there, and how far a
#: line's numbers, as a share. ``-align``'s new start with a loose tolerance goes round its two kinds of steps until one moves
#: nodes by a millionth of a voxel; ``-LIKELIHOOD``'s window gives another last place in one node of three hundred; the
#: ventricles' descents hang on such a place from their second level on.
LAST = {
    "aligned-start-loose": (1e-5, 0.0),
    "likelihood": (1e-5, 0.0),
    "likelihood-alone": (1e-5, 0.0),
    "terms-together": (1e-5, 0.0),
    "ventricles": (1e-2, 1e-3),
    "ventricles-first-level": (1e-8, 0.0),
    "ventricles-then-all": (1e-8, 0.0),
    "ventricles-placed": (1e-5, 0.0),
    "ventricles-given": (1e-5, 0.0),
    "ventricles-likelihood": (1e-8, 0.0),
}


#: How far the quick way's nodes may lie, by default, in the cases whose options are all recon-all's (the others' numbers are
#: made as FreeSurfer makes them): a last place or two of single precision.
QUICK = (2e-5, 0.0)
AS_RECON_ALL = ("plain-file", "volume-mgz", "volume-nifti")


def call(name: str) -> tuple[dict[str, str], list[str]]:
    words = CASES[name].split() if name in CASES else shlex.split(name)
    n = next((i for i, w in enumerate(words) if not re.fullmatch(r"[A-Z_]+=.*", w)), len(words))
    return dict(w.split("=", 1) for w in words[:n]), words[n:]


def names(argv: list[str]) -> list[str]:
    """The made files a run may depend on: those its arguments name."""
    known = {*label_small.COMMON, *label_small.RARE, *OWN}
    return sorted({n for n in argv if n in known})


def data_of(name: str) -> bytes:
    return OWN[name]() if name in OWN else label_small.data_of(name)


def inputs(d: Path, argv: list[str]) -> None:
    d.mkdir(parents=True, exist_ok=True)
    for name in names(argv):
        (d / name).write_bytes(data_of(name))


TIMER = r"\S+:\d+ interval took \d+ msec"
MASKS = (
    (r"tsec [0-9.e+-]+", "tsec"),
    (r"(GCAMregister done in|GCAmapRenormalizeWithAlignment\(\) took) [0-9.e+-]+ min", r"\1"),
    (r"took \d+ hours, \d+ minutes and \d+ seconds", "took"),
    (r"(FSRUNTIME@ \S+) +[0-9.]+ hours \d+ threads", r"\1"),
    (r"(#VMPC# \S+ VmPeak) +-?\d+", r"\1"),
    (r"(Calls to \w+) +\d+ tmin = [0-9.e+-]+", r"\1"),
    (r"OpenMP = \d+", "OpenMP"),
)


def masked(text: str, d: Path) -> str:
    # (FreeSurfer writes a NUL byte after an error's text: FS-01)
    # (a run given its folder, as the suite's in this process, tells some names whole)
    text = freesurfer_words.untold(text).replace(f"{d}/", "").replace("\0", "")
    # (one a voxel, which larmorx tells once: FS-2321)
    text = text.replace(
        "error: No such file or directory\nerror: TransformSample: gcam has not been inverted!\n",
        "",
    )
    # (a developer's timer, which larmorx has not)
    text = re.sub(rf"(?m)^{TIMER}\n", "", text)
    for a, b in MASKS:
        text = re.sub(a, b, text)
    return text


def read(d: Path, argv: list[str], p) -> dict[str, str | bytes]:
    code = 139 if p.returncode == -11 else p.returncode
    out: dict[str, str | bytes] = {"status": str(code), "output": masked(p.stdout, d), "errors": masked(p.stderr, d)}  # fmt: skip
    given = names(argv)
    for f in sorted(d.rglob("*")):
        if f.is_file() and f.name not in given:
            data = f.read_bytes()
            data = gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data
            if f.name.endswith(".label_intensities.txt"):
                # (FS-1354: with -histo-norm the labels that label_scales.dat does not list are memory)
                data = b"\n".join(v for v in data.splitlines() if int(v.split()[0]) < 64)
            if f.name.endswith(".lta"):
                data = re.sub(rb"(?m)^# created by .*$", b"# created", data)
            out[f.name] = data.replace(f"{d}/".encode(), b"")
    return out


RMS = re.compile(r"(rms=? ?)([0-9.e+-]+)", re.I)


NUMBER = re.compile(r"(?<![\w.])-?\d+\.\d+(?:e[+-]?\d+)?")


def same_lines(a: str, b: str, share: float = 0.0) -> bool:
    """Equal lines, the energies to five digits; with a ``share`` every number that is not whole within it, or within
    one of its last digit."""
    x, y = a.splitlines(), b.splitlines()
    if share:
        # (whether a fixed step's rise of 1e-8 is one: the last bits again)
        x, y = ([v for v in w if not v.startswith("rms increased (dt=")] for w in (x, y))
    if len(x) != len(y):
        return False
    if share:
        for s, t in zip(x, y, strict=True):
            if NUMBER.sub("#", s) != NUMBER.sub("#", t):
                return False
            for u, v in zip(NUMBER.findall(s), NUMBER.findall(t), strict=True):
                last = 10.0 ** -len(u.split("e")[0].split(".")[1])
                if "e" not in u and abs(float(u) - float(v)) > max(
                    share * abs(float(u)), 1.01 * last
                ):
                    return False
        return True
    for s, t in zip(x, y, strict=True):
        if s != t:
            u, v = RMS.search(s), RMS.search(t)
            if not u or not v or RMS.sub(r"\1", s) != RMS.sub(r"\1", t):
                return False
            if abs(float(u[2]) - float(v[2])) > 1e-5 * abs(float(u[2])):
                return False
    return True


def morph(data: bytes) -> dict | None:
    n = struct.unpack(">3i", data[4:16])
    if struct.unpack(">f", data[:4])[0] != 1.0:
        return None
    count = n[0] * n[1] * n[2]
    rec = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
    nodes = np.frombuffer(data, dtype=rec, count=count, offset=24)
    return {"head": data[:24], "orig": nodes["orig"].astype(float), "pos": nodes["pos"].astype(float),
            "node": nodes["node"], "rest": data[24 + 36 * count :], "n": n}  # fmt: skip


def volume_of(name: str, data: bytes) -> tuple[int, str, int] | None:
    """Where the numbers of a warp volume start, their kind and their count."""
    if name.endswith((".mgz", ".mgh")):
        w, h, d, frames, kind = struct.unpack(">5i", data[4:24])
        return (284, ">f4", w * h * d * frames) if kind == 3 and frames == 3 else None
    if name.endswith((".nii", ".nii.gz")):
        return int(struct.unpack("<f", data[108:112])[0]), "<f4", int(np.prod(struct.unpack("<8h", data[40:56])[1:6]))  # fmt: skip
    return None


def without_affine(rest: bytes) -> tuple[bytes, np.ndarray]:
    """What stands behind a morph's nodes without the numbers of its affine, and those."""
    at = rest.find(b"Matrix")
    if at < 0:
        return rest, np.zeros(0)
    end = rest.find(b"\0", at)
    end = len(rest) if end < 0 else end
    return rest[:at] + rest[end:], np.array([float(v) for v in rest[at + 6 : end].split()])


def difference(name: str, a: str | bytes | None, b: str | bytes | None, near: float = NEAR, share: float = 0.0) -> str:  # fmt: skip
    """What differs, an empty text where nothing does; ``near``: how far a node may lie, ``share``: :func:`same_lines`."""
    if a is None or b is None:
        return "FreeSurfer has none" if a is None else "missing"
    if name in ("output", "errors", "status"):
        if a == b or (name == "output" and same_lines(a, b, share)):
            return ""
        lines = difflib.unified_diff(a.splitlines(), b.splitlines(), "FreeSurfer", "ours", lineterm="", n=0)  # fmt: skip
        return "\n" + "\n".join("      " + s[:190] for s in list(lines)[2:14])
    if a == b:
        return ""
    if name.endswith((".m3z", ".m3d")) and (x := morph(a)) and (y := morph(b)):
        if x["n"] != y["n"]:
            return f"{x['n']} nodes, ours {y['n']}"
        said = []
        for key, what in (("pos", "positions"), ("orig", "original positions")):
            e = np.abs(x[key] - y[key])
            if e.max() > near or not np.isfinite(e).all():
                said.append(f"{what}: {(e.max(1) > near).sum()} nodes, up to {e.max():.3g}, mean {e.mean():.2g}; FreeSurfer's moved {np.abs(x['pos'] - x['orig']).max():.3g}")  # fmt: skip
        (x["rest"], u), (y["rest"], v) = (without_affine(m["rest"]) for m in (x, y))
        if len(u) != len(v) or (np.abs(u - v) > 2e-5).any():
            said.append(f"the affine: {u} against {v}")
        for key in ("head", "rest"):
            if x[key] != y[key]:
                u, v = (np.frombuffer(m[key][: len(m[key]) // 4 * 4], ">i4") for m in (x, y))
                said.append(f"{key}: {(u != v).sum() if len(u) == len(v) else (len(u), len(v))} numbers of {len(u)}")  # fmt: skip
        if (x["node"] != y["node"]).any():
            said.append("node numbers")
        return "; ".join(said)
    if name == "v.txt":
        x, y = (np.array([s.split() for s in t.decode().splitlines()], dtype=float) for t in (a, b))
        if x.shape != y.shape:
            return f"{x.shape} against {y.shape}"
        e = np.abs(x[:, :3] - y[:, :3]).max()
        # (a class's mean to the last of single precision's digits)
        means = (np.abs(x[:, 3] - y[:, 3]) > 2e-7 * np.abs(x[:, 3]) + 1e-6).sum()
        return "" if e <= max(near, 1e-6 if near else 0) and not means else f"displacements up to {e:.3g}, {means} means (up to {np.abs(x[:, 3] - y[:, 3]).max():.3g})"  # fmt: skip
    if len(a) == len(b) and (at := volume_of(name, a)):
        # the places of the nodes as a volume's voxels, whatever stands before and after them
        first, kind, n = at
        u, v = (np.frombuffer(t, kind, count=n, offset=first).astype(float) for t in (a, b))
        rest = a[:first] == b[:first] and a[first + 4 * n :] == b[first + 4 * n :]
        e = np.abs(u - v).max()
        return "" if rest and e <= near else f"places up to {e:.3g}, the rest {'the same' if rest else 'not'}"  # fmt: skip
    if len(a) == len(b):
        u, v = (np.frombuffer(t[: len(t) // 4 * 4], ">f4") for t in (a, b))
        off = np.flatnonzero(u.view(">u4") != v.view(">u4"))
        return f"{len(off)} of {len(u)} numbers, the first at {off[:3]}: {u[off[:3]]} against {v[off[:3]]}"
    return f"{len(a)} bytes against {len(b)}"


def policy() -> oracle_cache.Policy:
    return oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", volatile=(*compare.VOLATILE, TIMER))  # fmt: skip


def root() -> Path:
    return label_small.calabel.ws() / "oracles" / "inputs" / "fs-ca-register-small"


def official(d: Path, name: str) -> dict:
    given, argv = call(name)
    clean(d)
    inputs(d, argv)
    env = compare.official_env(1, d) | given
    freesurfer_words.refuse(argv, env)
    p = oracle_cache.run(["mri_ca_register", *argv], env=env, cwd=d, outputs=[d], policy=policy(),
                         timeout=7200, runner="fs-ca-register-small", inputs=[d / n for n in names(argv)])  # fmt: skip
    return read(d, argv, p)


def clean(d: Path) -> None:
    for f in d.rglob("*") if d.is_dir() else ():
        if f.is_file():
            f.unlink()


def differences(a: dict, b: dict, case: str = "", *, quick: bool = False) -> dict[str, str]:
    """What differs between FreeSurfer's run and another, by file or stream; ``quick``: larmorx's by default."""
    near = QUICK if quick and case in AS_RECON_ALL else LAST.get(case, (NEAR, 0.0))
    if a["status"] == b["status"] == "139":
        # where both crash, FreeSurfer's last lines were still in its buffer
        lines = str(a["output"]).splitlines()[:-1]
        a = a | {"output": "\n".join(lines)}
        b = b | {"output": "\n".join(str(b["output"]).splitlines()[: len(lines)])}
    return {k: t for k in {**a, **b} if (t := difference(k, a.get(k), b.get(k), *near))}


def one(d: Path, name: str, args: argparse.Namespace) -> tuple[bool, str]:
    """A case run by both, in one folder (the morph names its input whole)."""
    a = official(d, name)
    given, argv = call(name)
    clean(d)
    inputs(d, argv)
    env = compare.official_env(args.threads, d) | given
    env["PATH"] = "/usr/bin:/bin"
    env |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_CAREG_")}
    p = subprocess.run([*shlex.split(args.candidate), "--upstream-defects", args.mode, *argv], cwd=d, env=env, capture_output=True, text=True)  # fmt: skip
    off = differences(a, read(d, argv, p), name, quick=args.mode == "fix")
    text = f"{name}: status {a['status']}, {'same' if not off else 'DIFFERENT: ' + ', '.join(off)}"
    if ids := freesurfer_words.told(p.stderr):
        text += f" (told: {', '.join(ids)})"
    for k, t in off.items() if args.show else ():
        text += f"\n    {k}: {t}"
    return not off, text


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--show", action="store_true")
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--mode", default="fix", choices=("fix", "reproduce"))
    ap.add_argument("--jobs", type=int, default=1, help="cases at once")
    args = ap.parse_args()
    root().mkdir(parents=True, exist_ok=True)
    chosen = [n for n in CASES if not args.only or any(re.fullmatch(w, n) for w in args.only.split(","))]  # fmt: skip
    differ = 0

    def locked(name: str) -> tuple[bool, str]:
        with (root() / f"LOCK-{name}").open("w") as lock:  # one at a time in a case's folder
            fcntl.flock(lock, fcntl.LOCK_EX)
            return one(root() / name, name, args)

    with ThreadPoolExecutor(args.jobs) as pool:
        for same, text in pool.map(locked, chosen):
            differ += not same
            print(text, flush=True)
    print(f"{differ} of {len(chosen)} cases differ")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
