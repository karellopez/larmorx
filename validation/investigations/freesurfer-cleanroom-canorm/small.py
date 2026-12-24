# SPDX-License-Identifier: Apache-2.0
"""More of `mri_ca_normalize`'s small cases, beside the open probe's (README.md): FreeSurfer's program and the candidate.

    python -P small.py --candidate '<program> --upstream-defects {mode}' [--only <names>] [--jobs 3] [--keep]

The probe's small atlas (32 voxels a side) with inputs it does not have: heads with much noise, whose samples lie at every
distance from their classes; every type of volume; odd extents; masks of other types and on another grid; a segmentation of
16-bit numbers. All made by seeded random numbers and plain arithmetic.
"""

from __future__ import annotations

import argparse
import shutil
import struct
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from heads import probe

REST = "atlas.gca init.lta out.mgz"
MASK = "-mask mask.mgz"
#: Atlases of other grids: how many voxels lie between two prior points, and between two nodes.
GRIDS = ((1, 2), (2, 2), (4, 4), (4, 8))
CASES = {
    **{f"noise-{k}": f"-fsamples fs.mgz -n 2 -c c.mgz {MASK} noise{k}.mgz {REST}" for k in range(6)},
    **{f"noise-real-{k}": f"-fsamples fs.mgz -n 3 -prior 0.3 -c c.mgz {MASK} real{k}.mgz {REST}" for k in range(4)},
    **{f"far-{k}": f"-fsamples fs.mgz -n {n} -c c.mgz {MASK} far{k}.mgz {REST}" for k, n in enumerate((1, 1, 1, 2, 2))},
    **{f"grid-{p}-{n}": f"-fsamples fs.mgz -c c.mgz -n {1 if p == 4 else 2} {MASK} noise0.mgz grid{p}{n}.gca init.lta out.mgz" for p, n in GRIDS},
    "short": f"-c c.mgz {MASK} short.mgz {REST}",
    "negative": f"-c c.mgz -W negative.mgz {REST}",
    "ushort": f"-c c.mgz {MASK} ushort.mgz {REST}",
    "int": f"-c c.mgz {MASK} int.mgz {REST}",
    "seg-short": f"-seg aseg.mgz {MASK} short.mgz {REST}",
    "seg-ushort": f"-seg asegshort.mgz {MASK} ushort.mgz {REST}",
    "seg-int": f"-seg aseg.mgz {MASK} int.mgz {REST}",
    "aseg-real": f"-aseg asegshort.mgz 0.25 {MASK} real0.mgz {REST}",
    "aseg-int": f"-aseg aseg.mgz 0.25 {MASK} int.mgz {REST}",
    "odd": f"-c c.mgz -mask oddmask.mgz odd.mgz {REST}",
    "odd-real": f"-c c.mgz -mask oddmask.mgz oddreal.mgz {REST}",
    "odd-file": f"-f control.dat -mask oddmask.mgz odd.mgz {REST}",
    "odd-seg": f"-seg oddseg.mgz -mask oddmask.mgz odd.mgz {REST}",
    "mask-real": f"-dilate 1 -mask maskreal.mgz in.mgz {REST}",
    "mask-moved": f"-mask maskmoved.mgz in.mgz {REST}",
    "mask-moved-w": f"-W -mask maskmoved.mgz in.mgz {REST}",
    "frames": f"{MASK} frames.mgz {REST}",
    "t2": f"-amask aseg.mgz t2.mgz 100 {MASK} in.mgz {REST}",
    "t2-w": f"-W -amask aseg.mgz t2.mgz 100 {MASK} in.mgz {REST}",
    "several-types": "-mask mask.mgz -c c.mgz flash20.mgz flashreal.mgz atlas_flash2.gca init.lta a.mgz b.mgz",
    "several-control": "-n 2 -r c4.mgz flash20.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz",
    "several-real": f"-n 2 -fsamples fs.mgz -W {MASK} flashreal.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz",
    "several-seg": f"-seg aseg.mgz {MASK} flash20.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz",
    "several-file": f"-fonly control.dat {MASK} flash20.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz",
    "flash-novar": f"-novar -c c.mgz {MASK} flash25.mgz atlas_flash.gca init.lta out.mgz",
    "flash-tr": f"-tr 24 -alpha 28 -te 3 -c c.mgz {MASK} flash20.mgz atlas_flash.gca init.lta out.mgz",
    "flash-example": f"-example in.mgz aseg.mgz {MASK} flash20.mgz atlas_flash.gca init.lta out.mgz",
    "tissues": f"-flash tissue.txt -c c.mgz {MASK} flash20.mgz {REST}",
    "read-w": f"-r ctrl_in.mgz -W -nsamples ns.mgz {MASK} in.mgz {REST}",
    "read-passes": f"-r ctrl_in.mgz -n 4 {MASK} in.mgz {REST}",
    "long-sides": f"-long aseg.mgz -lh -c c.mgz -nsamples ns.mgz -n 2 {MASK} in.mgz {REST}",
    "long-aseg": f"-long asegshort.mgz -aseg aseg.mgz 0.5 -novar {MASK} in.mgz {REST}",
    "both-files": f"-f control.dat -fonly control.dat -sigma 1.5 {MASK} in.mgz {REST}",
    # (found by random testing)
    "long-w": f"-long aseg.mgz -W -n 1 {MASK} in.mgz {REST}",
    "aseg-and-seg": f"-aseg aseg.mgz 0.5 -seg nothere.mgz {MASK} in.mgz {REST}",
    "broad": f"-c c.mgz broad.mgz {REST}",
    "dark-bytes": f"-c c.mgz darkbytes.mgz {REST}",
    "broad-bytes": f"-c c.mgz broadbytes.mgz {REST}",
    "passes-6": f"-n 6 -c c.mgz {MASK} noise1.mgz {REST}",
    "wide": f"-extra_norm -0.2 -prior 0.9 -c c.mgz {MASK} noise2.mgz {REST}",
    "odd-seg-width": f"-seg segw.mgz inw.mgz {REST}",
    "odd-seg-height": f"-seg segh.mgz inh.mgz {REST}",
    "odd-seg-depth": f"-seg segd.mgz ind.mgz {REST}",
    "seg-real": f"-seg aseg_float.mgz {MASK} real1.mgz {REST}",
    "outside-voxel": f"-debug_voxel 40 3 3 {MASK} in.mgz {REST}",
}  # fmt: skip


def atlas(prior: int, node: int) -> bytes:
    """The probe's atlas on other grids: each prior point's labels by their share of its cube of voxels, each node's
    classes the labels of its cube."""
    n = probe.N
    label, _, _ = probe.tissue(n)

    def cubes(size: int) -> list[tuple[np.ndarray, np.ndarray]]:
        return [
            np.unique(label[x : x + size, y : y + size, z : z + size], return_counts=True)
            for x in range(0, n, size)
            for y in range(0, n, size)
            for z in range(0, n, size)
        ]

    out = [struct.pack(">3f8i", 5, prior, node, *(n // prior,) * 3, *(n // node,) * 3, 1, 1)]
    for k, (labels, _) in enumerate(cubes(node)):
        out.append(struct.pack(">2i", len(labels), 40))
        for one in labels.tolist():
            mean = probe.BASE.get(one, 95) + k % 5 - 2
            out.append(struct.pack(">i2f", one, mean, 25 + one % 7 + k % 3))
    for labels, count in cubes(prior):
        out.append(struct.pack(">2i", len(labels), 20))
        for one, c in zip(labels.tolist(), count.tolist(), strict=True):
            out.append(struct.pack(">if", one, c / prior**3))
    geometry = [v for row in probe.MDC for v in row] + list(probe.CENTRE)
    out.append(struct.pack(">2i12f3i3f", 0xAB2C, 3, *geometry, n, n, n, 1, 1, 1))
    return b"".join(out)


def inputs(d: Path) -> None:
    """The probe's files and those of this script."""
    done = d / ".complete-v7"
    if done.exists():
        return
    shutil.rmtree(d, ignore_errors=True)
    probe.small(d, np.random.default_rng(77))
    s = d / "s"
    rng = np.random.default_rng(4242)
    lab, _, _ = probe.tissue(probe.N, (2, -1, 1))
    base = np.asarray(nib.load(s / "in.mgz").dataobj).astype(float)
    base = np.where(base == 175, 110, base)
    save = probe.save
    for k in range(6):
        v = base * (1 + 0.004 * k * (np.arange(32)[:, None, None] - 16)) + rng.normal(
            0, 3 + k, base.shape
        )
        save(s / f"noise{k}.mgz", np.clip(np.rint(v), 0, 255).astype(np.uint8))
    for k in range(4):
        save(
            s / f"real{k}.mgz",
            np.maximum(base + rng.normal(0, 3 + 2 * k, base.shape), 0).astype(np.float32),
        )
    # parts of the white matter as far from the rest as a control point may be, or a little nearer or further
    x, y, z = np.meshgrid(*(np.arange(32),) * 3, indexing="ij")
    for k, (size, below) in enumerate(((5, 15.4), (6, 15.0), (5, 15.6), (6, 15.45), (7, 15.3))):
        apart = (x // size + y // size + z // size) % 3 == 0
        far = np.where(np.isin(lab, (2, 41, 7, 46, 16)), 110.0 - below * apart, base)
        save(s / f"far{k}.mgz", far.astype(np.float32))
    # a head too dark and too noisy for one scale
    v = np.maximum(base * 0.8 + rng.normal(0, 9, base.shape), 0)
    save(s / "broad.mgz", v.astype(np.float32))
    save(s / "broadbytes.mgz", np.minimum(v, 90).astype(np.uint8))
    x, y, z = np.meshgrid(*(np.arange(32) // 8,) * 3, indexing="ij")
    dark = np.where(np.isin(lab, (2, 41)) & ((x + y + z) % 3 == 0), base - 9, base)
    dark = np.rint(dark * 0.8 + rng.normal(0, 4, base.shape))
    save(s / "darkbytes.mgz", np.clip(dark, 0, 103).astype(np.uint8))
    v = base + rng.integers(0, 5, base.shape)
    save(s / "short.mgz", v.astype(np.int16))
    save(s / "negative.mgz", (v - 7).astype(np.int16))
    save(s / "ushort.mgz", v.astype(np.uint16))
    save(s / "int.mgz", v.astype(np.int32))
    save(s / "asegshort.mgz", lab.astype(np.int16))
    for grid in GRIDS:
        (s / "grid{}{}.gca".format(*grid)).write_bytes(atlas(*grid))
    mask = np.asarray(nib.load(s / "mask.mgz").dataobj)
    save(s / "maskreal.mgz", np.where(mask == 1, 1.5, mask / 200).astype(np.float32))
    save(s / "frames.mgz", np.stack([v, v * 0.5], -1).astype(np.uint8))
    save(s / "flashreal.mgz", (v * 0.9 + 0.25).astype(np.float32), (25.0, 0.3490659, 3.0))
    c = np.asarray(nib.load(s / "ctrl_in.mgz").dataobj)
    save(s / "c4.mgz", c[..., [0, 1, 3, 4]])
    for name, of in (
        ("odd", v.astype(np.uint8)),
        ("oddreal", (v + 0.5).astype(np.float32)),
        ("oddmask", mask),
        ("oddseg", lab.astype(np.uint8)),
    ):
        save(s / f"{name}.mgz", of[:31, :, :29])
    for name, part in (("w", np.s_[:31]), ("h", np.s_[:, :31]), ("d", np.s_[:, :, :31])):
        save(s / f"in{name}.mgz", v.astype(np.uint8)[part])
        save(s / f"seg{name}.mgz", lab.astype(np.uint8)[part])
    # the T2's outermost voxels are dark: FreeSurfer reads past the volume beside a bright one there
    t2 = np.where(lab == 0, 4, 150) + rng.integers(0, 3, lab.shape)
    t2[[0, 1, -2, -1]], t2[:, [0, 1, -2, -1]], t2[:, :, [0, 1, -2, -1]] = 4, 4, 4
    save(s / "t2.mgz", t2.astype(np.uint8))
    moved = nib.MGHImage(mask, nib.load(s / "mask.mgz").affine @ np.diag([1, 1, 1.01, 1]))
    nib.save(moved, s / "maskmoved.mgz")
    done.write_text("complete\n", encoding="utf-8")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--tag", default="candidate")
    ap.add_argument("--keep", action="store_true")
    args = ap.parse_args()
    root = probe.workspace() / "oracles" / "inputs" / "fs-canorm-small"
    inputs(root)
    probe.KEEP = args.keep
    work, env = root / f"work-{args.tag}", probe.base_env(root)
    ctx = probe.fsfiles.Context(any_directory=True)
    modes = ("reproduce", "fix")
    names = [n for n in CASES if not args.only or n in args.only.split(",")]

    def one(name: str) -> tuple[bool, str]:
        case = probe.Case(CASES[name].split(), folder="s")
        number = list(CASES).index(name)
        row = probe.run_case(number, case, root, work, env, args.candidate.split(), modes, ctx, "fs-canorm-small")  # fmt: skip
        got = probe.verdict(row, modes, probe.NOT_COMPARABLE)
        bad = got["reproduce"] == "different" or got["fix"] == "fix-unexplained"
        text = (
            f"{number:3d} {name}: status {row['official_exit']}, {got['reproduce']}, {got['fix']}"
        )
        if got["reproduce"] != "identical":
            text += f"\n    {row['reproduce']['differ']} {row['reproduce']['notices']}"
        if got["fix"] == "fix-unexplained":
            text += f"\n    fix: {row['fix']['differ']}"
        return not bad, text

    differ = 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for same, text in pool.map(one, names):
            differ += not same
            print(text, flush=True)
    print(f"SMALLDONE {differ} of {len(names)} differ")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
