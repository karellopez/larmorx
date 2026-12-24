# SPDX-License-Identifier: Apache-2.0
"""`mris_place_surface` on small made heads: FreeSurfer's official program beside a candidate, every line and every file.

The recorded heads meet recon-all's paths; these meet the others that the clean room has: volumes of other voxel sizes, directions and types, no
white-matter volume, no segmentation, other weights and averages, surfaces that cross themselves, faces of nearly no area, vertices of three
neighbours. Everything is made here from seeds and plain arithmetic. FreeSurfer's program runs through the oracle-output cache, one thread,
never with a diagnostic level.

    python -P cases.py --candidate '<command line>' [--only <part of a name>] [--show] [--keep]
"""

from __future__ import annotations

import argparse
import difflib
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import nibabel.freesurfer as nf
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-place-surface-compare"))

import placement as pl  # noqa: E402
from compare import official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer import files as fsfiles  # noqa: E402

HOME = ws() / "oracles" / "inputs" / "fs-place-cleanroom"
STATS = """hemicode           1
white_border_hi    {0:f}
white_border_low   {1:f}
white_outside_low  {2:f}
white_inside_hi    120.000000
white_outside_hi   {0:f}
pial_border_hi    {2:f}
pial_border_low   26.530113
pial_outside_low  10.000000
pial_inside_hi    95.553856
pial_outside_hi   44.265057
use_mode 1
variablesigma 3.000000
std_scale 1.000000
adWHITE_MATTER_MEAN 110.000000
MAX_WHITE 120.000000
MIN_BORDER_WHITE 85.000000
MAX_BORDER_WHITE 105.000000
MAX_GRAY 95.000000
MID_GRAY {3:f}
MIN_GRAY_AT_CSF_BORDER 40.000000
MAX_GRAY_AT_CSF_BORDER 75.000000
MIN_CSF 10.000000
adMAX_CSF 40.000000
white_mean 105.000000
white_mode 105.000000
white_std 9.446143
gray_mean {1:f}
gray_mode {1:f}
gray_std 11.823296
min_border_white {1:f}
max_border_white {0:f}
min_gray_at_white_border {2:f}
max_gray 95.553856
min_gray_at_csf_border 26.530113
max_gray_at_csf_border {2:f}
min_csf 10.000000
max_csf 38.353409
max_gray_scale 0.000000
max_scale_down 0.200000
"""


def ball(steps: int) -> tuple[np.ndarray, np.ndarray]:
    """An octahedron cut `steps` times: unit vectors and faces (six vertices have four neighbours)."""
    v = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    f = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
    v = [np.array(p, float) for p in v]
    for _ in range(steps):
        middle: dict[tuple[int, int], int] = {}

        def half(a: int, b: int, middle: dict[tuple[int, int], int] = middle) -> int:
            key = (min(a, b), max(a, b))
            if key not in middle:
                p = v[a] + v[b]
                v.append(p / np.sqrt((p * p).sum()))
                middle[key] = len(v) - 1
            return middle[key]

        cut = []
        for a, b, c in f:
            d, e, g = half(a, b), half(b, c), half(c, a)
            cut += [(a, d, g), (d, b, e), (g, e, c), (d, e, g)]
        f = cut
    return np.array(v), np.array(f)


def radius(u: np.ndarray, base: float, folds: float) -> np.ndarray:
    """A folded ball: the distance of its surface in the directions `u`."""
    x, y, z = u.T
    return base * (
        1 + folds * (4 * x * y * (3 * z * z - 1) + 6 * x * z * (x * x - 3 * y * y) + y * z)
    )


CONFORMED = np.array([[-1.0, 0, 0], [0, 0, 1], [0, -1, 0]])


def make(home: Path, seed: int, size: int = 48, voxel: float = 1.0, axes: np.ndarray = CONFORMED, kind: type = np.uint8, steps: int = 4,
         noise: float = 0.15, folds: float = 0.12, crush: bool = False) -> None:  # fmt: skip
    """A subject of one left hemisphere in `home`."""
    r = np.random.default_rng(seed)
    for d in ("mri", "surf", "label"):
        (home / d).mkdir(parents=True)
    side = size * voxel
    base = 0.3 * side
    affine = np.eye(4)
    affine[:3, :3] = axes * voxel
    affine[:3, 3] = np.array([3.0, -7.0, 11.0]) - affine[:3, :3] @ np.full(3, size / 2)
    # where each voxel lies from the middle, in the surface's own axes (its coordinates run along the conformed directions)
    grid = np.stack(np.meshgrid(*[np.arange(size)] * 3, indexing="ij"), -1).astype(float) - size / 2
    p = grid @ (CONFORMED.T * voxel)
    far = np.sqrt((p * p).sum(-1))
    u = p / np.maximum(far, 1e-9)[..., None]
    white = radius(u.reshape(-1, 3), base, folds).reshape(far.shape)
    pial = white + 2.6
    t1 = np.full(far.shape, 4.0)
    t1[far < pial + 2] = 24
    t1[far < pial] = 66
    t1[far < white] = 104
    # softened borders, noise, some bright spots outside
    for axis in range(3):
        t1 = 0.25 * np.roll(t1, 1, axis) + 0.5 * t1 + 0.25 * np.roll(t1, -1, axis)
    t1 += 5 * (r.random(t1.shape) - 0.5) * 2
    for _ in range(12):
        c = r.integers(4, size - 5, 3)
        t1[tuple(slice(i, i + 3) for i in c)] = 180 + 70 * r.random()
    wm = np.where(far < white - 0.3, 110, 0)
    seg = np.zeros(far.shape, np.int32)
    seg[far < pial] = 3
    seg[far < white] = 2
    x, y, z = np.moveaxis(p, -1, 0)
    # beside the midline: ventricle, thalamus, the other hemisphere; the putamen's side; frozen voxels; a lesion
    seg[(x > 0.62 * base) & (far < pial)] = 4
    seg[(x > 0.8 * base) & (far < pial + 1)] = 10
    seg[x > 1.02 * base] = 42
    seg[(y > 0.75 * base) & (far < white) & (np.abs(z) < 0.4 * base)] = 12
    seg[(y < -0.8 * base) & (far < white) & (z > 0)] = 26
    seg[(z > 0.9 * base) & (np.abs(x) < 3 * voxel)] = 247
    seg[(z < -0.75 * base) & (far < white) & (np.abs(y) < 3 * voxel)] = 77
    if kind is np.uint8:
        t1 = np.clip(np.round(t1), 0, 255)
    t1 = t1.astype(kind)
    for name, data in (
        ("brain.finalsurfs", t1),
        ("wm", wm.astype(np.uint8)),
        ("aseg.presurf", seg),
    ):
        nib.save(nib.MGHImage(data, affine), home / "mri" / f"{name}.mgz")
    # the surface: near the white one, a little rough
    v, f = ball(steps)
    at = v * (radius(v, base, folds) + 0.4)[:, None] + noise * (r.random(v.shape) - 0.5) * 2
    if crush:
        # vertices on top of each other, faces of nearly no area, folds through the sheet
        pick = r.integers(6, len(v), 25)
        at[pick] = at[pick - 1] + 1e-3 * (r.random((25, 3)) - 0.5)
        pick = r.integers(6, len(v), 25)
        at[pick] += 1.6 * (r.random((25, 3)) - 0.5)
    m = nib.load(home / "mri" / "brain.finalsurfs.mgz").header
    info = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "../mri/filled.mgz", "volume": m["dims"][:3],
            "voxelsize": m["delta"], "xras": m["Mdc"][0], "yras": m["Mdc"][1], "zras": m["Mdc"][2], "cras": m["Pxyz_c"]}  # fmt: skip
    stamp = "made by cases.py"
    nf.write_geometry(home / "surf" / "lh.orig", at, f, create_stamp=stamp, volume_info=info)
    outer = v * (radius(v, base, folds) + 1.0)[:, None]
    nf.write_geometry(home / "surf" / "lh.white0", outer, f, create_stamp=stamp, volume_info=info)
    (home / "surf" / "autodet.gw.stats.lh.dat").write_text(STATS.format(114.4, 62.0, 50.2, 61.7))
    inside = np.where(v[:, 0] < 0.55)[0]
    lines = [f"{i}  {at[i, 0]:.3f}  {at[i, 1]:.3f}  {at[i, 2]:.3f} 0.0000000000" for i in inside]
    text = (
        "\n".join(["#!ascii label  , from subject  vox2ras=TkReg", str(len(inside)), *lines]) + "\n"
    )
    (home / "label" / "lh.cortex.label").write_text(text)
    names = ["unknown", "insula", "medialorbitofrontal", "rostralanteriorcingulate", "precentral"]
    colours = np.array(
        [[25, 5, 25, 0], [255, 192, 32, 0], [35, 75, 50, 0], [80, 20, 140, 0], [60, 20, 220, 0]]
    )
    of = np.where(v[:, 1] > 0.3, 1, np.where(v[:, 1] < -0.5, 2, 4))
    nf.write_annot(str(home / "label" / "lh.aparc.annot"), of, np.c_[colours, colours @ [1, 256, 65536, 0]], names, fill_ctab=False)  # fmt: skip


BASE = "--adgws-in ../surf/autodet.gw.stats.lh.dat --threads 1 --invol brain.finalsurfs.mgz --lh"
FULL = f"{BASE} --seg aseg.presurf.mgz --wm wm.mgz"
FIRST = f"{FULL} --i ../surf/lh.orig --o ../surf/lh.out --white --nsmooth 5"
SECOND = f"{FULL} --i ../surf/lh.orig --o ../surf/lh.out --white --nsmooth 0 --rip-label ../label/lh.cortex.label --rip-bg --rip-surf ../surf/lh.white0 --aparc ../label/lh.aparc.annot"  # fmt: skip
PIAL = f"{FULL} --i ../surf/lh.white0 --o ../surf/lh.out --pial --nsmooth 0 --rip-label ../label/lh.cortex.label --pin-medial-wall ../label/lh.cortex.label --aparc ../label/lh.aparc.annot --repulse-surf ../surf/lh.white0 --white-surf ../surf/lh.white0"  # fmt: skip
OUTS = " --ripflag-out ../surf/lh.rip.mgz"
OTHER = np.array([[0.0, 0.8, -0.6], [0, 0.6, 0.8], [1, 0, 0]])

#: name: (what the subject is made with, the call's arguments)
CASES: dict[str, tuple[dict, str]] = {
    "first": ({}, FIRST + OUTS),
    "first-rough": ({"noise": 0.5, "folds": 0.18}, FIRST + OUTS),
    "first-crushed": ({"crush": True}, FIRST + OUTS),
    "first-coarse": ({"steps": 3}, FIRST),
    "first-few": ({"steps": 1, "size": 24}, FIRST),
    "first-eight": ({"steps": 0, "size": 24}, FIRST),
    "first-eight-even": ({"steps": 0, "size": 24, "noise": 0.0}, FIRST),
    "first-eight-large": ({"steps": 0, "size": 40, "noise": 0.0}, FIRST.replace("--nsmooth 5", "--nsmooth 0")),
    "first-32": ({"steps": 1, "size": 40, "noise": 0.0}, FIRST.replace("--nsmooth 5", "--nsmooth 0")),
    "outvol-only-no-wm": ({}, FIRST.replace("--white", "--white --outvol-only ../mri/out.mgh").replace(" --wm wm.mgz", "")),
    "first-no-wm-outvol": ({}, FIRST.replace(" --wm wm.mgz", "") + " --outvol ../mri/out.mgh"),
    "first-small-voxels": ({"voxel": 0.8, "size": 56}, FIRST + OUTS),
    "first-large-voxels": ({"voxel": 1.5, "size": 40}, FIRST + OUTS),
    "first-oblique": ({"axes": OTHER}, FIRST + OUTS),
    "first-float": ({"kind": np.float32}, FIRST + OUTS),
    "first-short": ({"kind": np.int16}, FIRST),
    "first-no-wm": ({}, FIRST.replace(" --wm wm.mgz", "")),
    "first-float-no-wm": ({"kind": np.float32}, FIRST.replace(" --wm wm.mgz", "")),
    "first-no-seg": ({}, FIRST.replace(" --seg aseg.presurf.mgz", "")),
    "first-no-midline": ({}, FIRST + " --no-rip-midline"),
    "first-no-rip": ({}, FIRST + " --no-rip"),
    "first-not-smoothed": ({"noise": 0.3}, FIRST.replace("--nsmooth 5", "--nsmooth 0")),
    "first-averages": ({}, FIRST + " --n_averages 9"),
    "first-weights": ({}, FIRST + " --intensity 0.35 --tspring 0.5 --nspring 0.1 --curv 0.6"),
    "first-no-repulsion": ({}, FIRST + " --repulse 0"),
    "first-outvol": ({}, FIRST + " --outvol ../mri/out.mgh"),
    "outvol-only": ({}, FIRST.replace("--white", "--white --outvol-only ../mri/out.mgh")),
    "second": ({}, SECOND + OUTS),
    "second-crushed": ({"crush": True, "noise": 0.3}, SECOND + OUTS),
    "second-oblique": ({"axes": OTHER, "voxel": 0.9}, SECOND + OUTS),
    "pial": ({}, PIAL + OUTS),
    "pial-folded": ({"folds": 0.2}, PIAL),
    "pial-small-voxels": ({"voxel": 0.8, "size": 56}, PIAL),
    "pial-float": ({"kind": np.float32}, PIAL),
    "pial-outvol": ({}, PIAL + " --outvol ../mri/out.mgh"),
    "pial-averages": ({}, PIAL + " --n_averages 5"),
    "pial-one-average": ({}, PIAL + " --n_averages 1"),
    "pial-no-other-repulsion": ({}, PIAL + " --surf-repulse 0"),
    "pial-own-repulsion": ({}, PIAL + " --repulse 3"),
    "pial-weights": ({}, PIAL + " --surf-repulse 2 --intensity 0.3"),
    "curv": ({}, "--curv-map ../surf/lh.orig 2 3 ../surf/lh.map"),
    "curv-one-ring": ({"noise": 0.4}, "--curv-map ../surf/lh.orig 1 0 ../surf/lh.map"),
    "curv-three-rings": ({}, "--curv-map ../surf/lh.orig 3 1 ../surf/lh.map"),
    "curv-eight": ({"steps": 0, "size": 24}, "--curv-map ../surf/lh.orig 2 2 ../surf/lh.map"),
    "area": ({}, "--area-map ../surf/lh.orig ../surf/lh.map"),
    "thickness": ({"noise": 0.4}, "--thickness ../surf/lh.orig ../surf/lh.white0 20 5 ../surf/lh.map"),
    "thickness-near": ({"noise": 0.8}, "--thickness ../surf/lh.orig ../surf/lh.white0 2 0.6 ../surf/lh.map"),
    "checkopts": ({}, FIRST + " --checkopts"),
    "no-kind": ({}, FIRST.replace("--white", "")),
    "no-output": ({}, f"{BASE} --white --i ../surf/lh.orig"),
    "no-value": ({}, f"{FIRST} --nsmooth"),
    "unknown": ({}, f"{FIRST} --nothing"),
    "one-dash": ({}, f"{FIRST} -white"),
    "pial-no-other": ({}, FIRST.replace("--white", "--pial")),
    "no-surface": ({}, FIRST.replace("lh.orig", "lh.none")),
    "no-stats": ({}, FIRST.replace("autodet.gw", "none.gw")),
    "help": ({}, "--help"),
    "nothing": ({}, ""),
}  # fmt: skip


def run(name: str, args: argparse.Namespace) -> bool:
    how, call = CASES[name]
    top = HOME / name
    shutil.rmtree(top, ignore_errors=True)
    for who in ("fs", "mine"):
        make(top / who / "head", seed=sum(name.encode()), **how)
    argv = shlex.split(call)
    fs = top / "fs"
    env = {**official_env(1, fs), "SUBJECTS_DIR": str(fs)}
    given = [p for p in sorted((fs / "head").rglob("*")) if p.is_file()]
    a = oracle_cache.run(["mris_place_surface", *argv], env=env, cwd=fs / "head" / "mri", outputs=[fs], policy=pl.sp.policy(1), timeout=3600, runner="fs-place-cleanroom", inputs=given)  # fmt: skip
    mine = top / "mine"
    env = {
        **official_env(1, mine),
        "SUBJECTS_DIR": str(mine),
        "LARMORX_UPSTREAM_DEFECTS": args.mode,
    }
    b = subprocess.run([*shlex.split(args.candidate), *argv], cwd=mine / "head" / "mri", env=env, capture_output=True, text=True, errors="replace", timeout=3600)  # fmt: skip
    out = [pl.plain(x.stdout, d / "head")[0] for x, d in ((a, fs), (b, mine))]
    err = [pl.plain(x.stderr, d / "head") for x, d in ((a, fs), (b, mine))]
    said = []
    if a.returncode != b.returncode:
        said.append(f"status {a.returncode} and {b.returncode}")
    if out[0] != out[1]:
        said.append("standard output")
    if [x for x in err[0] if x] != [x for x in err[1] if x]:
        said.append("standard error")
    names = [{str(p.relative_to(d)) for p in d.rglob("*") if p.is_file()} for d in (fs, mine)]
    if names[0] != names[1]:
        said.append(f"files {sorted(names[0] ^ names[1])}")
    for file in sorted(names[0] & names[1]):
        same = fsfiles.compare(
            fs / file, mine / file, fsfiles.Context(any_directory=True), name=Path(file).name
        )
        if not same.same:
            said.append(f"{file}: {same.verdict} {same.detail[:160]}")
    print(f"{name}: {'equal' if not said else '; '.join(said)}", flush=True)
    if said and args.show:
        for x, y in ((out[0], out[1]), ([*err[0][0], *err[0][1]], [*err[1][0], *err[1][1]])):
            print(
                "\n".join(
                    list(difflib.unified_diff(x, y, "FreeSurfer", "candidate", lineterm="", n=0))[
                        2 : 2 + args.lines
                    ]
                )
            )
    if not said and not args.keep:
        shutil.rmtree(top)
    return not said


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only", default="")
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--show", action="store_true")
    ap.add_argument("--lines", type=int, default=12)
    ap.add_argument("--keep", action="store_true")
    args = ap.parse_args()
    os.environ.pop("DIAG", None)
    names = [n for n in CASES if args.only in n]
    good = sum(run(n, args) for n in names)
    print(f"{good} of {len(names)} equal")
    return 0 if good == len(names) else 1


if __name__ == "__main__":
    sys.exit(main())
