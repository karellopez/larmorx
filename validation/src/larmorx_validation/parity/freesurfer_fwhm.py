# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_fwhm`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mri_fwhm.md``) with FreeSurfer 8.2.0's
program, which is run, never opened."""

from __future__ import annotations

import contextlib
import re
from collections.abc import Callable, Iterator
from pathlib import Path

import nibabel as nib
import numpy as np
import scipy.io

from larmorx_validation.parity.freesurfer_lines import Files, Folder, Lines, folder

SUITE = "freesurfer-fwhm"
PROGRAM = "mri_fwhm"

GRID = (14, 12, 10)
SIZES = (3.0, 2.5, 4.0)


def fill(folder: Path) -> None:
    """Small series of every kind, masks, regressors."""
    r = np.random.default_rng(208)

    def save(name: str, v: np.ndarray, sizes: tuple[float, float, float] = SIZES, tr: float = 2.0) -> None:
        make = nib.Nifti1Image if ".nii" in name else nib.MGHImage
        image = make(v, np.diag((-sizes[0], sizes[1], sizes[2], 1)))
        if v.ndim > 3:
            image.header.set_zooms((*sizes, tr if ".nii" in name else tr * 1000))
        nib.save(image, folder / name)

    def series(grid: tuple[int, int, int], frames: int) -> np.ndarray:
        """Noise that neighbours share a little of, over a ball that is brighter than what is around it."""
        v = r.normal(0, 1, (*grid, frames))
        for axis in range(3):
            v = v + 0.6 * np.roll(v, 1, axis)
        at = np.stack(np.meshgrid(*(np.linspace(-1, 1, n) if n > 1 else np.zeros(1) for n in grid), indexing="ij"))
        inside = (at**2).sum(0) < 0.9
        t = np.arange(frames)
        return (np.where(inside, 100, 8)[..., None] + v * 2 + inside[..., None] * (0.5 * t + 3 * np.sin(t))).astype(np.float32)  # fmt: skip

    f = series(GRID, 12)
    save("f.mgz", f)
    save("f.nii.gz", f)
    save("short.nii.gz", np.round(f * 10).astype(np.int16))
    save("byte.mgz", np.clip(f, 0, 255).astype(np.uint8))
    save("int.mgh", np.round(f * 1000).astype(np.int32))
    save("few.mgz", f[..., :4])
    save("one.mgz", f[..., 0])
    save("onebyte.mgz", np.clip(f[..., 0], 0, 255).astype(np.uint8))
    save("slice.mgz", f[:, :, 4:5])
    save("thin.mgz", f[:, :, 4:6])
    save("narrow.mgz", f[4:5, :, :])
    save("tiny.mgz", f[4:7, 4:7, 4:7])
    save("five.mgz", f[4:9, 4:9, 4:9])
    save("point.mgz", f[5:6, 5:6, 5:6])
    save("cube.mgz", f, (2, 2, 2))
    save("big.mgz", series((21, 26, 17), 11), (2, 2.2, 2.4))
    save("flat.mgz", np.full((*GRID, 12), 7, np.float32))
    save("zero.mgz", np.zeros((*GRID, 12), np.float32))
    dim = f * 1e-5
    dim[:7] *= 1000
    save("dim.mgz", dim)
    odd = f.copy()
    odd[6, 5, 4, 3] = np.nan
    odd[2, 3, 4, :] = np.inf
    odd[9, 9, 7, 0] = -np.inf
    save("odd.mgz", odd)
    signs = np.where(f[..., 0] > 60, f[..., 0], np.where(r.random(GRID) < 0.5, 0.0, -0.0))
    save("signs.mgz", signs.astype(np.float32))
    save("large.mgz", (f * 1e36).astype(np.float32))
    at = np.stack(np.meshgrid(*(np.linspace(-1, 1, n) for n in GRID), indexing="ij"))
    ball = (at**2).sum(0) < 0.95
    save("m.mgz", ball.astype(np.uint8))
    save("m.nii.gz", ball.astype(np.int16))
    save("soft.mgz", np.where(ball, 0.3 + r.random(GRID), r.random(GRID) * 0.55).astype(np.float32))
    save("m4.mgz", np.repeat(ball[..., None], 4, 3).astype(np.float32))
    save("half.mgz", np.where(at[0] > 0, 1, 0.5).astype(np.float32))
    save("none.mgz", np.zeros(GRID, np.uint8))
    save("all.mgz", np.ones(GRID, np.uint8))
    small = np.zeros(GRID, np.uint8)
    small[6, 6, 5] = small[2, 3, 4] = 1
    save("few-m.mgz", small)
    save("m-other.mgz", np.ones((14, 12, 9), np.uint8))
    save("mt.mgz", np.ones((3, 3, 3), np.uint8))
    save("oddm.mgz", np.where(r.random(GRID) < 0.05, np.nan, ball).astype(np.float32))
    for k in range(11):
        nib.save(nib.Spm99AnalyzeImage(f[..., k], np.diag((-3, 2.5, 4, 1.0))), folder / f"spm{k + 1:03d}.img")
    t = np.arange(12)
    for name, x in (
        ("x", np.column_stack([np.ones(12), t - 5.5, np.cos(t)])), ("one", np.ones((12, 1))), ("rows", np.ones((11, 2)) * np.arange(2)),
        ("same", np.column_stack([np.ones(12), np.ones(12)])), ("wide", r.normal(size=(12, 12))), ("wider", r.normal(size=(12, 14))), ("zero", np.zeros((12, 1))),
    ):  # fmt: skip
        scipy.io.savemat(folder / f"{name}.mat", {"X": x}, format="4")
    (folder / "nothing.mat").write_text("")
    whole = (folder / "few-m.mgh").read_bytes() if (folder / "few-m.mgh").exists() else b""
    del whole


def mask(text: str) -> str:
    """The seed that is the clock's hidden."""
    return re.sub(r"(?m)^(Synthesizing \d+ frames, Seed = )1[6-9]\d{8}$", r"\1*", text)


def report(b: bytes) -> bytes:
    """A file, the report's without what differs from run to run."""
    if not b.startswith(b"\n8.2.0\n"):
        return b
    b = re.sub(rb"(?m)^(FREESURFER_HOME|cwd|timestamp|sysname|hostname|machine|user)( +).*$", rb"\1 *", b)
    return re.sub(rb"(?m)^(cmdline +|)\S*(mri_fwhm)\b", rb"\1\2", b)


class Masked(Folder):
    """A folder whose reports are compared without what differs from run to run."""

    def written(self) -> Files:
        return {k: report(v) for k, v in super().written().items()}


@contextlib.contextmanager
def subject(fill_it: Callable[[Path], None]) -> Iterator[Folder]:
    with folder(fill_it) as at:
        at.__class__ = Masked
        yield at


# ---------------------------------------------------------------- the lines
# (none of them asks for what the program says of its options as it runs: FreeSurfer's program is never asked for that)

F = "--i f.mgz"
M = f"{F} --mask m.mgz"
MAPS = "--ar1 a.mgh --ar1red r.mgh --fwhmvol v.mgh --fwhmvolmn vm --fwhmdat fd --dat d --sum s"
ONE = "--i one.mgz --so --o o.mgh"
O = "--o o.mgh"

GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, what is checked at once and at the end", [
        "", "--help", "--HELP x", "--version", "-version", "--VERSION", f"--version {F}", f"{F} --version --bogus", "--all-info", "--bogus", "-bogus", "-s", "s", "-", "--", "--SUM2 x", "--sum2", "-help", "--h",
        *(f"--{o}" for o in ("i", "o", "mask", "mask-thresh", "auto-mask", "nerode", "out-mask", "X", "x", "detrend", "fwhm", "Gstd", "fwhmc", "fwhmr", "fwhms", "fwhmf", "tr", "median", "to-fwhm", "to-gstd", "to-fwhm-tol", "to-fwhm-nmax", "to-fwhm-file", "sum", "dat", "fwhmdat", "fwhmvolmn", "fwhmvol", "ar1", "ar1red", "synth-frames", "seed", "nframesmin", "in_nspmzeropad", "threads", "nthreads")),
        *(f"--{o} 1" for o in ("g2", "g2c", "g2r", "g2s", "mb-rad", "mb-tan", "arN")), "--soap a b 3", "--g2 2 3", "--g2c 1.5 3 --i", "--g2 x 3 --bogus", "--g2 1 3 --bogus", "--X missing.mat", "--X nothing.mat --i f.mgz", "--detrend 3", "--detrend 3x", f"--detrend -1 {F}", f"--detrend x {F}", f"--detrend 0 {F}", f"--CheckOpts {F}", "--checkopts", f"--checkopts --X x.mat {F}",
        f"{F} --X x.mat --detrend 1", f"{F} --X x.mat --detrend -1", "--X x.mat --detrend 1", f"{M} --auto-mask .2", f"{F} --out-mask x", f"{M} --auto-mask .2 --out-mask x --X x.mat --detrend 1", "--mask m.mgz", "--i few.mgz", "--i few.mgz --nframesmin 4", "--i few.mgz --nframesmin 5", "--i few.mgz --nframesmin x", "--i few.mgz --threads x", "--i few.mgz --tr 100", "--i few.mgz --checkopts --nocheckopts", "--i one.mgz", "--i missing.mgz", "--i missing", "--i missing.nii.gz --synth", "--synth", "--synth --o x", "--synth-frames 12", f"{F} --synth-frames 3", f"{F} --synth --nosynth --nframesmin 13",
        f"{F} --ispm", "--i spm --ispm", "--i spm --ispm --in_nspmzeropad 3", "--i spm --ispm --in_nspmzeropad 3 --detrend 1 --o o.mgh", "--i spm --in_nspmzeropad 3 --ispm --synth --synth-frames 11", "--i spm --in_nspmzeropad x --ispm", f"{F} --threads 2", f"{F} --nthreads 0", f"{F} --Threads -3"]),
    "input": ("the input: every kind of volume, few frames and few voxels, values that are no numbers", [
        *(f"--i {v} {MAPS} --o o.mgh" for v in ("f.nii.gz", "short.nii.gz", "byte.mgz", "int.mgh", "slice.mgz", "thin.mgz", "narrow.mgz", "five.mgz", "tiny.mgz", "point.mgz", "cube.mgz", "big.mgz", "flat.mgz", "zero.mgz", "dim.mgz", "odd.mgz", "large.mgz")), f"--i few.mgz --so {MAPS} --o o.nii.gz", f"--i one.mgz --so {MAPS} {O}", f"--i one.mgz --nframesmin 1 --detrend 2 {MAPS} {O}", f"--i few.mgz --nframesmin 1 --detrend 2 {O}", f"--i few.mgz --nframesmin 1 --X x.mat {O}",
        f"--tr 1500 {F} {O}", f"--tr 0 {F} {O}", f"--tr -5 {F} {O}", f"--tr x {F} {O}", f"--sqr {F} {O}", f"--sqr --i short.nii.gz {O}", f"--sqr --i odd.mgz {O}", f"{F} --synth --seed 5 {O}", f"{F} --synth --seed 6 --synth-frames 10 {MAPS}", f"--i short.nii.gz --synth --seed 0 --mask m.mgz --sum s {O}", f"--i one.mgz --synth-frames 12 --seed 3 --sqr --auto-mask 1 --sum s {O}", f"--i one.mgz --synth --synth-frames -4 --seed 3 --so --fwhm 4 {O}", f"{F} --synth --seed x --dat d", f"{F} --synth --seed -1 --dat d"]),
    "mask": ("the mask: every kind, thresholds, automatic, turned round, eroded, written, what cannot be used", [
        *(f"{F} --mask {v} --out-mask om.mgz --sum s --ar1 a.mgh" for v in ("m.mgz", "m.nii.gz", "soft.mgz", "m4.mgz", "half.mgz", "none.mgz", "all.mgz", "few-m.mgz", "m-other.mgz", "oddm.mgz", "missing.mgz", "missing", "f.mgz")), *(f"{F} --mask soft.mgz --mask-thresh {t} --out-mask om.mgz --sum s" for t in ("0.9", "0", "-1", "3", "x", ".3")), f"{F} --mask half.mgz --mask-thresh .4999 --dat d", *(f"{F} --auto-mask {t} --out-mask om.mgz --sum s" for t in (".1", ".5", "0", "2.4", "3", "x", "-1")),
        "--i odd.mgz --auto-mask .5 --out-mask om.mgz", "--i int.mgh --auto-mask .5 --out-mask om.nii.gz --sum s", *(f"{M} --out-mask om.mgz --sum s --ar1 a.mgh {o}" for o in ("--mask-inv", "--nerode 1", "--nerode 2", "--nerode 9", "--nerode -2", "--nerode x", "--mask-inv --nerode 1", "--save-unmasked --save-detrended")), f"{F} --mask-inv --nerode 3 --sum s", f"{F} --mask m4.mgz --nerode 1 --mask-inv --out-mask om.mgh", f"{M} --out-mask nowhere/x.mgz", f"{F} --mask all.mgz --mask-inv", f"{F} --auto-mask .5 --mask-inv --nerode 1 --fwhm 4 {O}", f"{F} --auto-mask .5 --out-mask om.xyz"]),
    "trend": ("the trend: orders, regressors, what has no inverse, what is saved", [
        *(f"{M} --detrend {k} --save-detrended {MAPS} {O}" for k in (0, 1, 2)), f"--i big.mgz --detrend 2 --save-detrended {O}", f"--i big.mgz --detrend 1 {MAPS}", *(f"{F} --X {x}.mat --save-detrended --sum s {O}" for x in ("x", "one", "rows", "same", "wide", "wider", "zero")), f"{M} --X x.mat --fwhm 4 --save-detrended {MAPS} {O}", f"{M} --X x.mat --fwhm 4 --save-detrended --save-unmasked {MAPS} {O}", f"--i odd.mgz --detrend 2 --save-detrended {MAPS} {O}", f"--i large.mgz --detrend 1 --save-detrended {MAPS} {O}", f"--i flat.mgz --save-detrended {MAPS} {O}", f"--i dim.mgz --detrend 1 --save-detrended {MAPS} {O}"]),
    "smooth": ("the smoothings before a measurement: widths, single axes, mixtures, over the frames, squares, within the mask or everywhere", [
        *(f"{M} {o} {MAPS} {O}" for o in ("--fwhm 5", "--gstd 2", "--fwhm 5 --save-unmasked", "--fwhm 5 --save-detrended", "--fwhm 0", "--fwhm -3", "--fwhm x", "--fwhm .1", "--fwhm 80", "--gstd 3 --fwhm 2", "--fwhm 2 --gstd 3", "--fwhmc 4", "--fwhmr 4", "--fwhms 4", "--fwhmc 4 --fwhmr 3 --fwhms 6", "--fwhm 3 --fwhms 6", "--fwhm 3 --fwhms 6 --save-unmasked --save-detrended", "--fwhmc -4 --fwhmr 3", "--g2 .7 8", "--fwhm 4 --g2 .7 8", "--fwhm 4 --g2c .7 8 --g2s .2 3", "--fwhm 4 --g2r 0 8", "--fwhm 4 --g2 1 8", "--fwhm 4 --g2 -.5 8", "--fwhm 4 --g2 .5 0", "--fwhmc 4 --g2r .5 6", "--fwhmf 4000", "--fwhmf 1500 --tr 500", "--fwhmf 4 --fwhm 3", "--fwhmf 0", "--fwhmf -4", "--fwhm 4 --inorm")),
        f"{F} --fwhm 5 {MAPS} {O}", f"{F} --fwhmf 6000 --detrend 1 {MAPS} {O}", f"--i odd.mgz --fwhm 5 {MAPS} {O}", f"--i odd.mgz --mask m.mgz --fwhm 5 {MAPS} {O}", f"--i odd.mgz --mask m.mgz --fwhmr 4 --g2 .5 7 {MAPS} {O}", f"--i odd.mgz --fwhmf 5000 {MAPS} {O}", f"--i large.mgz --mask m.mgz --fwhm 5 {MAPS} {O}", *(f"--i {v} --fwhm 6 {MAPS} {O}" for v in ("slice.mgz", "narrow.mgz", "point.mgz", "big.mgz", "short.nii.gz", "flat.mgz", "zero.mgz", "five.mgz")), f"{F} --mask few-m.mgz --fwhm 5 {O}", f"{F} --mask oddm.mgz --fwhm 5 --dat d {O}", f"{F} --mask soft.mgz --fwhm 7 --sum s {O}", f"--i big.mgz --auto-mask .5 --fwhm 5 {MAPS} --o o.nii.gz", f"--threads 3 {M} --fwhm 5 {MAPS} {O}",
        *(f"{M} {o} {MAPS} {O}" for o in ("--mb-rad 3 2", "--mb-tan 3 2", "--mb-tan 3 2 --fwhm 3 --mb-rad 1 1", "--mb-tan 0 0", "--mb-tan 3 2 --save-detrended --save-unmasked")), f"{F} --mb-tan 3 2 {MAPS} {O}"]),
    "alone": ("--smooth-only: every smoothing alone and together, the median, the motion blurs, the values brought to one scale", [
        *(f"{ONE} {o}" for o in ("--fwhm 5", "--fwhm 5 --mask m.mgz", "--fwhm 5 --mask m.mgz --save-unmasked", "--gstd 2.5 --save-detrended", "--fwhmc 5", "--fwhmc 5 --fwhm 4 --mask m.mgz", "--fwhms 5 --g2 .5 9", "--fwhm 5 --inorm", "--fwhm 5 --inorm --mask m.mgz", "--fwhmr 5 --inorm --mask m.mgz --mask-inv", "--fwhm 5 --sum s --dat d --ar1 a.mgh", "--fwhm 5 --sum2 q", "--sum2 q", "--inorm", "--fwhm 5 --to-fwhm 9", "--sqr --fwhm 3", "--mask m.mgz --nerode 1 --out-mask om.mgh --fwhm 4", "--fwhm 5 --mask few-m.mgz", "--fwhm 5 --detrend 1", "--fwhm 5 --X same.mat", "--fwhmf 5",
          "--median 3", "--median 1", "--median 5", "--median 7", "--median 9", "--median 2", "--median 4", "--median 0", "--median -3", "--median x", "--median 3 --mask m.mgz", "--median 3 --fwhm 5 --inorm", "--median 25",
          "--mb-rad 3 0", "--mb-rad 3 20", "--mb-rad 8 -40", "--mb-rad 0 30", "--mb-rad 0 0", "--mb-rad -1 0", "--mb-rad x y", "--mb-tan 3 0", "--mb-tan 5 30", "--mb-tan 8 -40", "--mb-tan 0 30", "--mb-tan 0 0", "--mb-tan 2 5 --mb-rad 1 3 --fwhm 2 --fwhmc 3 --mask m.mgz --inorm")),
        "--i one.mgz --so --fwhm 5", "--i one.mgz --so --median 3", f"--smooth-only --i few.mgz --fwhm 6 --fwhmf 3000 {O}", f"--so --i few.mgz --mask m.mgz --fwhm 6 --inorm {O}", *(f"--so --i {v} --median 3 {O}" for v in ("few.mgz", "byte.mgz", "short.nii.gz", "slice.mgz", "thin.mgz", "narrow.mgz", "point.mgz", "odd.mgz", "zero.mgz", "flat.mgz", "onebyte.mgz", "signs.mgz")), *(f"--so --i {v} --median {n} {O}" for v in ("byte.mgz", "slice.mgz", "thin.mgz", "tiny.mgz") for n in (5, 7)), f"--so --i slice.mgz --median 4 {O}", f"--so --i odd.mgz --median 7 {O}", *(f"--so --i cube.mgz --mb-{w} 4 3 {O}" for w in ("rad", "tan")), f"--so --i odd.mgz --mb-rad 4 3 {O}", f"--so --i odd.mgz --mb-tan 4 3 {O}", f"--so --i odd.mgz --fwhm 4 {O}", f"--so --i odd.mgz --mask m.mgz --inorm --fwhm 4 {O}",
        *(f"--so --i {v} --fwhm 5 {O}" for v in ("byte.mgz", "onebyte.mgz", "short.nii.gz", "int.mgh", "slice.mgz", "narrow.mgz", "point.mgz", "large.mgz", "zero.mgz")), "--so --i one.mgz --fwhm 5 --o nowhere/o.mgh", "--so --i one.mgz --fwhm 5 --o o", "--so --i one.mgz --fwhm 5 --o o.nii.gz", "--so --i one.mgz --fwhm 5 --o o.img", f"{F} --median 3 {MAPS} {O}", f"--i byte.mgz --median 3 --fwhm 4 {MAPS} {O}", f"{F} --median 4 --dat d"]),
    "to": ("--to-fwhm: tolerances, counts of trials, what cannot be reached, the file, with smoothings before it", [
        *(f"{M} {o} {MAPS} --to-fwhm-file tf {O}" for o in ("--to-fwhm 9", "--to-fwhm 9 --to-fwhm-tol .01", "--to-gstd 4", "--to-fwhm 3", "--to-fwhm 5.5", "--to-fwhm 5.7", "--to-fwhm 6.2 --to-fwhm-tol .1", "--to-fwhm 0", "--to-fwhm -4", "--to-fwhm x", "--to-fwhm 9 --to-fwhm-nmax 2 --to-fwhm-tol .001", "--to-fwhm 9 --to-fwhm-nmax 0", "--to-fwhm 60 --to-fwhm-tol .5", "--to-fwhm 9 --save-unmasked", "--to-fwhm 9 --save-detrended", "--to-fwhm 12 --fwhm 4", "--to-fwhm 12 --fwhmc 4 --detrend 2", "--to-fwhm 12 --fwhm 3 --fwhmr 4 --save-unmasked", "--to-fwhm 9 --g2 .6 5", "--to-fwhm 9 --to-fwhm-tol 0 --to-fwhm-nmax 60", "--to-fwhm 9 --to-fwhm-tol -1 --to-fwhm-nmax 1", "--to-fwhm 9 --X x.mat", "--to-fwhm 9 --mb-tan 1 1", "--to-fwhm 20 --to-fwhm-tol 11")),
        f"{F} --to-fwhm 8 {MAPS} {O}", f"--i big.mgz --auto-mask .5 --to-fwhm 6 --to-fwhm-tol .05 {MAPS} {O}", "--i zero.mgz --to-fwhm 5 --sum s", "--i flat.mgz --to-fwhm 5 --sum s", f"--i dim.mgz --to-fwhm 6 {MAPS} {O}", "--i odd.mgz --to-fwhm 9 --to-fwhm-nmax 3", "--i point.mgz --to-fwhm 9 --to-fwhm-nmax 3 --sum s", f"{F} --mask few-m.mgz --to-fwhm 9 --to-fwhm-nmax 3", f"{M} --to-fwhm 9 --to-fwhm-file nowhere/x", f"{M} --to-fwhm-file tf", f"{F} --synth --seed 4 --to-fwhm 6 --to-fwhm-tol .2 {MAPS} {O}", f"--threads 3 {M} --to-fwhm 9 {MAPS} {O}"]),
    "outputs": ("the measurements' files, every one alone, further distances, what cannot be written", [
        *(f"{M} {o}" for o in ("--ar1 a.nii.gz", "--ar1red r.nii.gz", "--fwhmvol v.nii.gz", "--fwhmvolmn vm", "--fwhmdat fd", "--dat d", "--sum s", "--ar2", "--arN 1 n.mgh", "--arN 4 n.nii.gz", "--arN 0 n.mgh", "--arN 30 n.mgh", "--arN x n.mgh", "--ar2 --arN 2 n.mgh --sum s --fwhm 4", *(f"--{w} nowhere/x.mgh" for w in ("ar1", "ar1red", "fwhmvol", "fwhmvolmn", "fwhmdat", "dat", "sum", "o", "arN 2", "sum2")), "--ar1 a", "--sum2 q", "--sum2 q --fwhm 5 --o o.mgh", "--sum2 q --sqr --fwhmf 3000", "--sum s1/x", "--dat d --sum d --fwhmdat d")),
        *(f"{F} {o}" for o in ("--ar2 --arN 5 n.mgh", "--ar2 --fwhmr 3", "--o o.mgh --ar1 o.mgh")), *(f"--i {v} --ar2 --arN 3 n.mgh" for v in ("odd.mgz", "zero.mgz", "flat.mgz", "dim.mgz", "slice.mgz", "five.mgz", "tiny.mgz", "point.mgz", "big.mgz", "large.mgz")), "--i one.mgz --ar2 --so", "--i one.mgz --ar2 --nframesmin 1", "--i few.mgz --ar2 --so --mask m.mgz", "--i one.mgz --sum2 q", "--i zero.mgz --sum2 q", "--i odd.mgz --sum2 q", "--i few.mgz --sum2 q --mask m.mgz"]),
    "soap": ("--soap: the values between control points, what cannot be read", [
        "--soap f.mgz m.mgz 3 o.mgh", "--soap one.mgz m.mgz 20 o.nii.gz", "--soap one.mgz few-m.mgz 5 o.mgh", "--soap one.mgz none.mgz 5 o.mgh", "--soap one.mgz all.mgz 5 o.mgh", "--soap one.mgz m.mgz 0 o.mgh", "--soap one.mgz m.mgz -1 o.mgh", "--soap one.mgz m.mgz x o.mgh", "--soap one.mgz soft.mgz 3 o.mgh", "--soap short.nii.gz m.mgz 3 o.mgh", "--soap onebyte.mgz m.mgz 3 o.mgh", "--soap missing.mgz m.mgz 3 o.mgh", "--soap one.mgz missing.mgz 3 o.mgh", "--soap one.mgz m-other.mgz 3 o.mgh", "--soap one.mgz m.mgz 3 nowhere/o.mgh", f"{F} --bogus-not --soap one.mgz m.mgz 3 o.mgh", f"{F} --fwhm 3 --soap one.mgz m.mgz 3 o.mgh --bogus"]),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A line of options drawn together."""
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    x = lambda a, b: f"{rng.uniform(a, b):.2f}"  # noqa: E731
    values = one("f.mgz", "f.mgz", "f.nii.gz", "short.nii.gz", "byte.mgz", "int.mgh", "cube.mgz", "dim.mgz", "odd.mgz", "few.mgz", "one.mgz")  # fmt: skip
    few = values in ("few.mgz", "one.mgz")
    alone = few or rng.random() < 0.3
    smooth = [
        f"--fwhm {x(0.5, 12)}", f"--gstd {x(0.5, 4)}", f"--fwhmc {x(1, 9)}", f"--fwhmr {x(1, 9)}", f"--fwhms {x(1, 9)}", f"--fwhmf {x(500, 9000)}", f"--g2 {x(0, 1)} {x(0.5, 12)}", f"--g2{one('c', 'r', 's')} {x(-0.2, 1)} {x(0.5, 12)}",
        f"--mb-rad {x(0, 6)} {x(-20, 40)}", f"--mb-tan {x(0, 6)} {x(-20, 40)}", f"--median {one(1, 3, 3, 5, 7)}", "--sqr", "--inorm",
    ]  # fmt: skip
    masks = [f"--mask {one('m.mgz', 'm.nii.gz', 'soft.mgz', 'm4.mgz', 'half.mgz', 'oddm.mgz')}", f"--auto-mask {x(0.1, 1.5)}", "--mask-inv", f"--nerode {rng.integers(1, 3)}", f"--mask-thresh {x(0, 0.6)}"]  # fmt: skip
    more = ["--save-detrended", "--save-unmasked", f"--detrend {rng.integers(0, 3)}", "--X x.mat", "--ar2", f"--arN {rng.integers(0, 5)} n.mgh", f"--to-fwhm {x(4, 16)} --to-fwhm-tol {x(0.05, 1)} --to-fwhm-file tf", f"--tr {x(100, 3000)}", MAPS, MAPS, "--threads 2", f"--synth --seed {rng.integers(0, 99)}"]  # fmt: skip
    chosen = [str(v) for v in rng.choice(smooth, rng.integers(0, 4), replace=False)]
    if rng.random() < 0.7:
        first = masks[int(rng.integers(0, 2))]
        chosen += [first, *(str(v) for v in rng.choice(masks[2:], rng.integers(0, 3), replace=False))]
        chosen += ["--out-mask om.mgh"] if rng.random() < 0.3 else []
    chosen += [str(v) for v in rng.choice(more, rng.integers(0, 5), replace=False)]
    if any("--X" in c for c in chosen):
        chosen = [c for c in chosen if "--detrend" not in c]
    if alone:
        chosen = ["--so", *(c for c in chosen if c != "--X x.mat")]
    if any("oddm" in c for c in chosen):
        # (FreeSurfer's reader tells of a value that is no number from several threads at once: which one, and how many)
        chosen = [c for c in chosen if "--threads" not in c]
    out = one("--o o.mgh", "--o o.mgh", "--o o.nii.gz", "") if not alone else "--o o.mgh"
    return " ".join([f"--i {values}", *chosen, out]).strip()


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (40, 1), "standard": (600, 2)}, draw, {"mask": mask, "kept": ("FS-2079",), "memory": ("FS-2076", "FS-2231"), "before": True})  # fmt: skip


if __name__ == "__main__":
    import sys

    fill(Path(sys.argv[1]))
