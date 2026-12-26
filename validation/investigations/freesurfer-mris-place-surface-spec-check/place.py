# SPDX-License-Identifier: Apache-2.0
"""The folder ``place.cpp`` reads, one of recon-all's placements of a hemisphere, and the comparison with the recorded surface.

Closed to the clean room (README.md). ``--subject`` is a copy of a recorded subject (its ``mri``, ``surf`` and ``label``): nothing is written there.

    place.py prep --subject <folder> --hemi lh --which white.preaparc|white|pial.T1|pial.T2|pial.FLAIR --out <folder>
    place.py compare --subject <folder> --hemi lh --which white --out <folder>
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import volumes

F = np.float32
#: the segmentation's putamen, caudate, claustrum and accumbens
BASAL = (12, 51, 11, 50, 138, 139, 26, 58)


def surface(path: Path) -> tuple[np.ndarray, np.ndarray, list[float]]:
    b = path.read_bytes()
    at = b.index(b"\n\n") + 2
    nv, nf = np.frombuffer(b, ">i4", 2, at)
    points = np.frombuffer(b, ">f4", 3 * nv, at + 8).reshape(-1, 3).astype(F)
    faces = np.frombuffer(b, ">i4", 3 * nf, at + 8 + 12 * nv).reshape(-1, 3).astype(int)
    text = b[at + 8 + 12 * nv + 12 * nf :].decode("latin-1")
    grid = []
    for name in ("volume", "voxelsize", "xras", "yras", "zras", "cras"):
        grid += [float(v) for v in re.search(rf"{name}\s*=\s*(\S+)\s+(\S+)\s+(\S+)", text).groups()]  # type: ignore[union-attr]  # fmt: skip
    return points, faces, grid


def unit(v: np.ndarray) -> np.ndarray:
    size = np.sqrt((v[:, 0] * v[:, 0] + v[:, 1] * v[:, 1]) + v[:, 2] * v[:, 2])
    return v / np.where(size > 0, size, F(1))[:, None]


def normals(p: np.ndarray, faces: np.ndarray) -> np.ndarray:
    corner = []
    for c in range(3):
        a, b = unit(p[faces[:, c]] - p[faces[:, c - 1]]), unit(p[faces[:, (c + 1) % 3]] - p[faces[:, c]])  # fmt: skip
        corner.append(unit(np.stack([a[:, 1] * b[:, 2] - b[:, 1] * a[:, 2], b[:, 0] * a[:, 2] - a[:, 0] * b[:, 2], a[:, 0] * b[:, 1] - b[:, 0] * a[:, 1]], -1)))  # fmt: skip
    total = np.zeros_like(p)
    np.add.at(total, faces.ravel(), np.stack(corner, 1).reshape(-1, 3))  # face by face, in order
    assert total.dtype == F
    return unit(total)


def frozen(p: np.ndarray, faces: np.ndarray, seg: np.ndarray, to_voxel, names: list[bytes], annot: np.ndarray, still: np.ndarray, basal: bool, more: dict) -> tuple[int, int]:  # type: ignore[no-untyped-def]  # fmt: skip
    """The basal ganglia's vertices, then those at a voxel of 247 (options spec §4)."""
    n, (d, last, step) = normals(p, faces), more.get("along", (-2, 2, 0.5))
    along = []
    while d <= last:
        along.append(d)
        d += step
    near = np.stack([seg[tuple(to_voxel(p.astype(float) + d * n.astype(float)).T)] for d in along])  # fmt: skip
    first = np.zeros(len(p), bool)
    if basal:
        regions = [names.index(r) for r in (b"medialorbitofrontal", b"rostralanteriorcingulate", b"insula")]  # fmt: skip
        if more.get("lof"):
            regions.append(names.index(b"lateralorbitofrontal"))
        first = np.isin(annot, regions) & np.isin(near, BASAL).any(0) & ~still
    second = np.isin(near, more.get("numbers", (247,))).any(0) & ~still & ~first
    still |= first | second
    return int(first.sum()), int(second.sum())


def prep(args: argparse.Namespace) -> int:
    """``args.more``, recon-all's optional calls: ``restore`` (``--restore-255``), ``lof`` (``--rip-bg-lof``), ``numbers`` (the segmentation
    numbers held still), ``blend`` (weight, surface), ``stop`` (``--stopmask``'s file), ``low`` (``--alt-border-low``'s label and factor),
    ``raw`` (``--cbv-zero``: the volume as it was read), ``along`` (``--rip-projection``'s three numbers), ``given`` (the input surface's name)."""
    more = getattr(args, "more", {})
    s, h, out = Path(args.subject), args.hemi, Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    pial = args.which.startswith("pial.")
    second = {"pial.T2": 1, "pial.FLAIR": 2}.get(args.which, 0)
    given = {"white.preaparc": "orig", "white": "white.preaparc", "pial.T1": "white"}.get(
        args.which, "pial.T1"
    )
    given = more.get("given", given)
    stats = dict(x.split()[:2] for x in (s / "surf" / f"autodet.gw.stats.{h}.dat").read_text().splitlines())  # fmt: skip
    img = nib.load(str(s / "mri" / "brain.finalsurfs.mgz"))
    t1, wm = (np.asarray(nib.load(str(s / "mri" / f)).dataobj) for f in ("brain.finalsurfs.mgz", "wm.mgz"))  # fmt: skip
    seg = np.asarray(nib.load(str(s / "mri" / "aseg.presurf.mgz")).dataobj).astype(np.int32)
    v = volumes.prepared(
        t1, wm, "pial" if pial else "white", float(stats["MID_GRAY"]), more.get("restore", False)
    )
    if more.get("raw"):
        v = {"out": t1, "targets": t1.astype(np.uint8), "moves": t1.astype(np.uint8)}
    for name in ("targets", "moves"):
        v[name].ravel(order="F").tofile(out / f"{name}.u8")
    seg.ravel(order="F").astype("<i4").tofile(out / "seg.i32")
    p, faces, grid = surface(s / "surf" / f"{h}.{given}")
    whole = (s / "surf" / f"{h}.{given}").read_bytes()
    if "blend" in more:
        w, other = F(more["blend"][0]), surface(Path(more["blend"][1]))[0]
        p = w * other + F(1.0 - more["blend"][0]) * p
        at = whole.index(b"\n\n") + 10
        whole = whole[:at] + p.astype(">f4").tobytes() + whole[at + p.nbytes :]
    (out / "surf").write_bytes(whole)
    head = img.header
    own = [*t1.shape, *head["delta"], *head["Mdc"].ravel(), *head["Pxyz_c"]]
    (out / "geometry.txt").write_text(" ".join(f"{float(x):.9g}" for x in [*own, *grid]) + "\n")
    white = surface(s / "surf" / f"{h}.white")[0] if pial else p
    white.astype("<f4").tofile(out / "white.f32")
    white.astype("<f4").tofile(out / "other.f32")
    if second:
        v["out"].ravel(order="F").tofile(out / "first.u8")
        t1.astype(np.uint8).ravel(order="F").tofile(out / "raw.u8")
        (out / "second.mgz").write_bytes((s / "mri" / f"{args.which[5:]}.mgz").read_bytes())
    (out / "first.mgz").write_bytes((s / "mri" / "brain.finalsurfs.mgz").read_bytes())
    still = np.zeros(len(p), bool)
    said = []

    def to_voxel(x: np.ndarray) -> np.ndarray:
        # a conformed volume and a surface of the same grid: the voxel is (128 - x, 128 - z, y + 128)
        half = np.array(t1.shape) / 2
        q = np.stack([half[0] - x[:, 0], half[1] - x[:, 2], half[2] + x[:, 1]], -1)
        return np.clip(np.floor(q + 0.5), 0, np.array(t1.shape) - 1).astype(int)

    if args.which != "white.preaparc":
        label = "cortex+hipamyg" if pial else "cortex"
        inside = [int(x.split()[0]) for x in (s / "label" / f"{h}.{label}.label").read_text().splitlines()[2:]]  # fmt: skip
        still[:] = True
        still[inside] = False
        said.append(f"MRISripNotLabel() ripped {int(still.sum())}/{len(p)} vertices")
        annot, _, names = nib.freesurfer.read_annot(str(s / "label" / f"{h}.aparc.annot"))
        a, b = frozen(p, faces, seg, to_voxel, names, annot, still, basal=not pial, more=more)
        said += [f"basal ganglia {a}", f"247 {b}"]
    still.astype(np.uint8).tofile(out / "still.u8")
    if "stop" in more:
        np.asarray(nib.load(str(more["stop"])).dataobj).astype(np.uint8).ravel(order="F").tofile(out / "stop.u8")  # fmt: skip
    pin = np.ones(len(p), np.uint8)
    if pial:
        pin[:] = 0
        pin[[int(x.split()[0]) for x in (s / "label" / f"{h}.cortex.label").read_text().splitlines()[2:]]] = 1  # fmt: skip
    pin.tofile(out / "pin.u8")
    kind = "pial" if pial else "white"
    values = {k: float(stats[f"{kind}_{k}"]) for k in ("inside_hi", "border_hi", "outside_low", "outside_hi")}  # fmt: skip
    values["border_low"] = float(stats["pial_border_low" if pial else "gray_mean"])
    values |= {"pial": pial, "left": h == "lh", "vavgs": 5, "averages": 16 if pial else 4, "last_averages": 2 if pial else 0,
               "intensity": F(0.2), "curv": 1, "nspring": F(0.3), "tspring": F(0.3), "repulse": 0 if pial else 5, "surf_repulse": 5 if pial else 0,
               "smooth": 5 if args.which == "white.preaparc" else 0, "midline": args.which == "white.preaparc",
               "close": F(max(0.01, 0.01 * float(F(F(F(grid[3]) + F(grid[4])) + F(grid[5]))) / 3)), "pin": pial,
               "width": t1.shape[0], "height": t1.shape[1], "depth": t1.shape[2], "xsize": F(head["delta"][0]), "vsize": float(min(head["delta"]))}  # fmt: skip
    if second:  # the weights and scales of a second contrast, and its limits (options spec §10.4)
        values |= {"mm": second, "averages": 4, "last_averages": 2, "intensity": 0, "location": 0.5, "repulse": F(0.025), "nspring": 1, "curv": 0.5}  # fmt: skip
        limits = (110, 300, 130, 300) if second == 1 else (50, 200, 10, 50)
        values |= {f"mm_{k}": x for k, x in zip(("min_inside", "max_inside", "min_outside", "max_outside"), limits, strict=True)}  # fmt: skip
    if "stop" in more:
        values["stop"] = 1
    if "low" in more:
        special = np.zeros(len(p), np.uint8)
        special[[int(x.split()[0]) for x in Path(more["low"][0]).read_text().splitlines()[2:]]] = 1
        special.tofile(out / "special.u8")
        f = more["low"][1]
        values["alt_low"] = f * float(F(stats["gray_mean"])) + (1 - f) * float(F(stats["white_mean"]))  # fmt: skip
    single = (
        "location",
        "tps",
        "hinge",
        "nzr",
        "repulse",
        "spring",
        "intensity",
    )  # weights FreeSurfer keeps in single precision
    values |= {
        k: float(F(x)) if k in single else float(x) for k, x in (a.split("=") for a in args.set)
    }
    (out / "param.txt").write_text("".join(f"{k} {float(x):.17g}\n" for k, x in values.items()))
    print("; ".join(said))
    return 0


def compare(args: argparse.Namespace) -> int:
    p, _faces, _ = surface(Path(args.subject) / "surf" / f"{args.hemi}.{args.which}")
    q = np.fromfile(Path(args.out) / "out.f32", "<f4").reshape(-1, 3)
    d = np.sqrt(((p.astype(float) - q) ** 2).sum(1))
    print(f"{args.which} {args.hemi}: {int((p != q).any(1).sum())} of {len(p)} vertices differ, mean {d.mean():.3g}, largest {d.max():.3g} mm")  # fmt: skip
    return int((p != q).any())


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("what", choices=("prep", "compare"))
    ap.add_argument("--subject", required=True)
    ap.add_argument("--hemi", default="lh")
    ap.add_argument(
        "--which",
        required=True,
        choices=("white.preaparc", "white", "pial.T1", "pial.T2", "pial.FLAIR"),
    )
    ap.add_argument("--out", required=True)
    ap.add_argument("--set", nargs="*", default=[], help="a parameter changed: name=value")
    args = ap.parse_args()
    return {"prep": prep, "compare": compare}[args.what](args)


if __name__ == "__main__":
    sys.exit(main())
