# SPDX-License-Identifier: Apache-2.0
"""Do the images of whole series lie where DICOM says, voxel by voxel?

    python -P validation/investigations/dcm2niix/check_series.py [--data FOLDER ...]

No comparison with a program: every slice's place comes from its own file (position, directions and
pixel spacing: DICOM PS3.3 C.7.6.2.1.1), read with the harness built from dcm2niix's reader, and
its pixels straight from the file. For every image a folder gives (``.nii``), each pixel of a slice must
be found, with its value, at the voxel its place falls on. For images set straight after a gantry's tilt
(``_Tilt``) the value at a voxel must lie between the pixels of its slice around that place.

Told for dcm2niix itself and for larmorx, defects corrected. Files of one slice, uncompressed, 16
bits; a set's folders are sampled (``--per-folder``).
"""

from __future__ import annotations

import argparse
import collections
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))


# Images made of another one.
BESIDE = re.compile(r"_(Tilt|Eq|Crop|ROI\d+)(_|$)")


def number(bits: str) -> float:
    if bits == "nan":
        return float("nan")
    if len(bits) == 8:
        return struct.unpack(">f", bytes.fromhex(bits))[0]
    return struct.unpack(">d", bytes.fromhex(bits))[0]


def slices(folder: Path, args: argparse.Namespace) -> list[dict]:
    """The slices of the folder's files: where they lie and their pixels."""
    chosen = []
    for at in [folder, *sorted(p for p in folder.rglob("*") if p.is_dir())]:
        found = sorted(p for p in at.iterdir() if p.is_file() and p.name[0] != ".")
        found = [
            p for p in found if p.suffix not in (".json", ".md", ".sh", ".py", ".bval", ".bvec")
        ]
        n = args.per_folder
        if len(found) > n:
            found = [found[round(i * (len(found) - 1) / (n - 1))] for i in range(n)]
        chosen += found
    names = "".join(f"{p}\n" for p in dict.fromkeys(chosen)).encode()
    done = subprocess.run([args.oracle / "bin/header_dump"], input=names, capture_output=True)
    out = []
    for part in re.split(rb"^=== ", done.stdout, flags=re.M)[1:]:
        name, _, rest = part.partition(b"\n")
        fields = rest.partition(b"--- fields\n")[2].decode(errors="replace").splitlines()
        f = {k: v for k, _, v in (line.partition(" ") for line in fields)}
        if f.get("isValid") != "1" or f["bitsAllocated"] != "16" or f["samplesPerPixel"] != "1":
            continue
        if f["compressionScheme"] != "0" or int(f["CSA.mosaicSlices"]) > 1:
            continue
        if int(f["xyzDim[3]"]) > 1 or int(f["xyzDim[4]"]) > 1 or f["isLittleEndian"] != "1":
            continue
        position = np.array([number(f[f"patientPosition[{i}]"]) for i in (1, 2, 3)])
        turn = np.array([number(f[f"orient[{i}]"]) for i in range(1, 7)])
        if not (np.isfinite(position).all() and np.isfinite(turn).all() and np.any(turn)):
            continue
        size = [number(f[f"xyzMM[{i}]"]) for i in (1, 2)]
        x, y = int(f["xyzDim[1]"]), int(f["xyzDim[2]"])
        kind = "<i2" if f["isSigned"] == "1" else "<u2"
        with open(name.decode(), "rb") as file:
            file.seek(int(f["imageStart"]))
            pixels = np.frombuffer(file.read(2 * x * y), kind)
        if pixels.size != x * y:
            continue
        ras = np.array([-1, -1, 1])
        out.append(
            {
                "name": name.decode(),
                "series": f["seriesNum"],
                "origin": position * ras,
                "along": turn[:3] / np.linalg.norm(turn[:3]) * size[0] * ras,
                "down": turn[3:] / np.linalg.norm(turn[3:]) * size[1] * ras,
                "pixels": pixels.reshape(y, x).astype(float)
                if f["bitsStored"] != "12" or f["isSigned"] != "1"
                else ((pixels.reshape(y, x).astype(int) + 2048) % 4096 - 2048).astype(float),
                "scale": (number(f["intenScale"]), number(f["intenIntercept"])),
                "philips": number(f["intenScalePhilips"]) if f["manufacturer"] == "3" else 0,
                "twelve": f["bitsStored"] == "12",
                "maker": f["manufacturer"],
            }
        )
    return out


def image(path: Path) -> dict | None:
    b = path.read_bytes()
    dim = struct.unpack("<8h", b[40:56])
    kind = {4: "<i2", 512: "<u2", 16: "<f4", 2: "u1", 8: "<i4"}.get(
        struct.unpack("<h", b[70:72])[0]
    )
    if kind is None:
        return None
    n = [max(d, 1) for d in dim[1:6]]
    voxels = np.frombuffer(b, kind, int(np.prod(n)), 352).reshape(n[::-1])
    voxels = voxels.reshape(-1, *voxels.shape[-3:])
    rows = [struct.unpack("<4f", b[280 + 16 * r : 296 + 16 * r]) for r in range(3)]
    slope, inter = struct.unpack("<2f", b[112:120])
    return {"m": np.array([*rows, (0, 0, 0, 1)], float), "voxels": voxels, "scale": (slope, inter)}


def places(s: dict, rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    """Some pixels of a slice: where they lie and their values."""
    y, x = s["pixels"].shape
    r = np.r_[0, 0, y - 1, y - 1, rng.integers(0, y, 60)]
    c = np.r_[0, x - 1, 0, x - 1, rng.integers(0, x, 60)]
    at = s["origin"][:, None] + s["along"][:, None] * c + s["down"][:, None] * r
    return at, s["pixels"][r, c]


def holds(im: dict, s: dict, at: np.ndarray, values: np.ndarray) -> str:
    """Whether the image has the slice where it belongs, with its values as the file scales them:
    "yes", "other values", "elsewhere" or "no"."""
    inverse = np.linalg.pinv(im["m"])
    v = (inverse @ np.vstack([at, np.ones(at.shape[1])]))[:3]
    near = np.rint(v)
    size = np.array(im["voxels"].shape[:0:-1])[:, None]
    exact = np.abs(v - near).max() < 0.02 and (near >= 0).all() and (near < size).all()
    slope, inter = im["scale"]
    wanted = [values]
    if s["twelve"]:
        wanted.append(values.astype(int) & 4095)
    scaled = [w * s["scale"][0] + s["scale"][1] for w in wanted]
    if s["philips"]:  # its precise values: those shown by the two slopes (PMC3998685)
        scaled = [w / (s["scale"][0] * s["philips"]) for w in scaled]
    there = ""
    if exact:
        i, j, k = near.astype(int)
        for volume in im["voxels"]:
            found = volume[k, j, i].astype(float)
            shown = found * (slope or 1) + inter
            tolerance = 3e-4 * np.abs(scaled[0]).max() + 1e-6  # Philips slopes: a float difference
            if any(np.abs(shown - w).max() < tolerance for w in scaled):
                return "yes"
            if any(np.array_equal(found, w) for w in wanted):
                there = "other values"
    if there:
        return there
    # Is it there at all, slice by slice, in any turn of its rows?
    pixels = s["pixels"]
    for volume in im["voxels"]:
        for found in volume if volume.shape[1:] == pixels.shape else ():
            for turned in (found, found[::-1]):
                if np.array_equal(turned, pixels):
                    return "elsewhere"
    return "no"


def straight(im: dict, near: list[dict], rng: np.random.Generator) -> tuple[int, int]:
    """Voxels of an image set straight whose value lies between those of its slice at that place."""
    good = bad = 0
    volume = im["voxels"][0]
    z, y, x = volume.shape
    for k in range(z):
        j, i = rng.integers(0, y, 200), rng.integers(0, x, 200)
        at = (im["m"] @ np.vstack([i, j, np.full(200, k), np.ones(200)]))[:3]
        best = None
        for s in near:
            normal = np.cross(s["along"], s["down"])
            normal /= np.linalg.norm(normal)
            away = np.abs(normal @ (at - s["origin"][:, None])).max()
            if best is None or away < best[0]:
                best = (away, s)
        if best is None or best[0] > 0.05:
            continue
        s = best[1]
        inverse = np.linalg.pinv(np.c_[s["along"], s["down"]])
        c, r = inverse @ (at - s["origin"][:, None])
        h, w = s["pixels"].shape
        inside = (r > 0.01) & (r < h - 1.01) & (c > -0.01) & (c < w - 0.99)
        c = np.clip(np.rint(c[inside]).astype(int), 0, w - 1)
        r = r[inside]
        low = np.floor(r).astype(int)
        pair = np.stack([s["pixels"][low, c], s["pixels"][low + 1, c]])
        slope, inter = im["scale"]
        found = volume[k][j[inside], i[inside]].astype(float) * (slope or 1) + inter
        by = s["scale"][0] * s["philips"] if s["philips"] else 1
        whole = 1.0 * abs(s["scale"][0] / by) + 1e-3  # a rounded voxel
        pair = (pair * s["scale"][0] + s["scale"][1]) / by
        expected = pair[0] * (1 - (r - low)) + pair[1] * (r - low)
        ok = np.abs(found - expected) <= whole + 0.02 * np.ptp(pair, axis=0)
        good += int(ok.sum())
        bad += int((~ok).sum())
    return good, bad


def check(folder: Path, program: list[str], known: list[dict], args: argparse.Namespace) -> dict:
    rng = np.random.default_rng(9)
    told = collections.Counter()
    with tempfile.TemporaryDirectory(dir=args.scratch) as out:
        options = ["-b", "n", "-z", "n", "-f", "%s_%r", "-o", out, str(folder)]
        subprocess.run([*program, *options], capture_output=True, timeout=1800)
        images = collections.defaultdict(list)
        for path in sorted(Path(out).glob("*.nii")):
            series = path.name.split("_")[0]
            images[series].append((path, image(path)))
        for s in known:
            at, values = places(s, rng)
            its = images.get(s["series"]) or [i for some in images.values() for i in some]
            whole = [im for p, im in its if im and not BESIDE.search(p.stem)]
            answers = {holds(im, s, at, values) for im in whole}
            best = next(
                (a for a in ("yes", "other values", "elsewhere", "no") if a in answers), "no image"
            )
            told[best] += 1
            if best not in ("yes", "no image") and args.verbose:
                print("   ", best, s["name"])
        for series, its in images.items():
            near = [s for s in known if s["series"] == series]
            for path, im in its:
                if "_Tilt" in path.stem and "_Eq" not in path.stem and im:
                    good, bad = straight(im, near, rng)
                    told["straight"] += good
                    told["straight, wrong"] += bad
                    if bad and args.verbose:
                        print("   ", path.name, good, bad)
    return told


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--data", nargs="+", type=Path)
    ap.add_argument(
        "--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs"
    )
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--per-folder", type=int, default=24)
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--verbose", action="store_true")
    args = ap.parse_args()
    qa = WORKSPACE / "oracles/inputs/dcm2niix/qa"
    data = args.data or sorted(p for p in qa.iterdir() if p.is_dir())
    totals = {"dcm2niix": collections.Counter(), "larmorx": collections.Counter()}
    programs = {"dcm2niix": [str(args.oracle / "bin/dcm2niix")], "larmorx": [str(args.port)]}
    for folder in data:
        known = slices(folder, args)
        if not known:
            continue
        line = [f"{folder.name}: {len(known)} slices"]
        for name, program in programs.items():
            told = check(folder, program, known, args)
            totals[name] += told
            line.append(f"{name} {dict(told)}")
        print("; ".join(line), flush=True)
    for name, told in totals.items():
        print(name, dict(told))
    wrong = totals["larmorx"]
    return int(any(wrong[k] for k in ("elsewhere", "straight, wrong")))


if __name__ == "__main__":
    sys.exit(main())
