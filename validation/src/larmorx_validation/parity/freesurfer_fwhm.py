# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_fwhm`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mri_fwhm.md``) with FreeSurfer 8.2.0's
program, which is run, never opened."""

from __future__ import annotations

import contextlib
import re
from collections import Counter
from collections.abc import Callable, Iterator
from pathlib import Path

import nibabel as nib
import numpy as np
import scipy.io

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Files, Folder, Lines, compare_lines, folder
from larmorx_validation.parity.freesurfer_segreg import run_lines
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-fwhm"
PROGRAM = "mri_fwhm"

GRID = (14, 12, 10)
SIZES = (3.0, 2.5, 4.0)


def volumes(folder: Path, r: np.random.Generator, grid: tuple[int, int, int] = GRID, sizes: tuple[float, ...] = SIZES, frames: int = 12, rough: float = 0.6) -> None:  # fmt: skip
    """A series of every kind, masks and regressors on a grid; ``rough``: how much of a voxel its neighbour shares."""

    def save(name: str, v: np.ndarray, sizes: tuple[float, ...] = sizes, tr: float = 2.0) -> None:
        make = nib.Nifti1Image if ".nii" in name else nib.MGHImage
        image = make(v, np.diag((-sizes[0], sizes[1], sizes[2], 1)))
        if v.ndim > 3:
            image.header.set_zooms((*sizes, tr if ".nii" in name else tr * 1000))
        nib.save(image, folder / name)

    def series(grid: tuple[int, int, int], frames: int) -> np.ndarray:
        """Noise that neighbours share a little of, over a ball that is brighter than what is around it."""
        v = r.normal(0, 1, (*grid, frames))
        for axis in range(3):
            v = v + rough * np.roll(v, 1, axis)
        ends = [np.linspace(-1, 1, n) if n > 1 else np.zeros(1) for n in grid]
        inside = (np.stack(np.meshgrid(*ends, indexing="ij")) ** 2).sum(0) < 0.9
        t = np.arange(frames)
        course = inside[..., None] * (0.5 * t + 3 * np.sin(t))
        return (np.where(inside, 100, 8)[..., None] + v * 2 + course).astype(np.float32)

    f = series(grid, frames)
    save("f.mgz", f)
    save("f.nii.gz", f)
    save("short.nii.gz", np.round(f * 10).astype(np.int16))
    save("byte.mgz", np.clip(f, 0, 255).astype(np.uint8))
    save("int.mgh", np.round(f * 1000).astype(np.int32))
    save("few.mgz", f[..., :4])
    save("one.mgz", f[..., 0])
    save("onebyte.mgz", np.clip(f[..., 0], 0, 255).astype(np.uint8))
    save("cube.mgz", f, (2, 2, 2))
    if grid == GRID:
        save("slice.mgz", f[:, :, 4:5])
        save("thin.mgz", f[:, :, 4:6])
        save("narrow.mgz", f[4:5, :, :])
        save("tiny.mgz", f[4:7, 4:7, 4:7])
        save("five.mgz", f[4:9, 4:9, 4:9])
        save("point.mgz", f[5:6, 5:6, 5:6])
        save("big.mgz", series((21, 26, 17), 11), (2, 2.2, 2.4))
    save("flat.mgz", np.full((*grid, frames), 7, np.float32))
    save("zero.mgz", np.zeros((*grid, frames), np.float32))
    dim = f * 1e-5
    dim[: grid[0] // 2] *= 1000
    save("dim.mgz", dim)
    odd = f.copy()
    at = lambda *far: tuple(int(n * x) for n, x in zip(grid, far, strict=True))  # noqa: E731
    odd[*at(0.45, 0.45, 0.45), 3] = np.nan
    odd[at(0.15, 0.3, 0.45)] = np.inf
    odd[*at(0.65, 0.8, 0.75), 0] = -np.inf
    save("odd.mgz", odd)
    # (slices whose samples lie half a voxel from one another, and voxels of a size that no `float` holds)
    save("ties.mgz", f[..., :2], (1.576, 1.576, 2))
    save("uneven.mgz", f[..., :2], (1.234, 3.21, 0.9))
    mixed = f.copy()
    mixed[at(0.45, 0.45, 0.45)] = np.where(np.arange(frames) > 0, np.nan, -np.nan)
    mixed[at(0.6, 0.45, 0.45)] = np.where(np.arange(frames) > 0, -np.nan, np.nan)
    save("nans.mgz", mixed)
    signs = np.where(f[..., 0] > 60, f[..., 0], np.where(r.random(grid) < 0.5, 0.0, -0.0))
    save("signs.mgz", signs.astype(np.float32))
    save("large.mgz", (f * 1e36).astype(np.float32))
    places = np.stack(np.meshgrid(*(np.linspace(-1, 1, n) for n in grid), indexing="ij"))
    ball = (places**2).sum(0) < 0.95
    save("m.mgz", ball.astype(np.uint8))
    save("m.nii.gz", ball.astype(np.int16))
    save("soft.mgz", np.where(ball, 0.3 + r.random(grid), r.random(grid) * 0.55).astype(np.float32))
    save("m4.mgz", np.repeat(ball[..., None], 4, 3).astype(np.float32))
    two = np.stack([ball, r.random(grid) < 0.97], -1)
    save("m2.mgz", two.astype(np.uint8))
    save("half.mgz", np.where(places[0] > 0, 1, 0.5).astype(np.float32))
    save("none.mgz", np.zeros(grid, np.uint8))
    save("all.mgz", np.ones(grid, np.uint8))
    small = np.zeros(grid, np.uint8)
    small[at(0.45, 0.5, 0.5)] = small[at(0.15, 0.3, 0.4)] = 1
    save("few-m.mgz", small)
    save("m-other.mgz", np.ones((*grid[:2], grid[2] - 1), np.uint8))
    save("oddm.mgz", np.where(r.random(grid) < 0.05, np.nan, ball).astype(np.float32))
    t = np.arange(frames)
    for name, x in (
        ("x", np.column_stack([np.ones(frames), t - frames / 2 + 0.5, np.cos(t)])), ("one", np.ones((frames, 1))), ("rows", np.ones((frames - 1, 2)) * np.arange(2)),
        ("same", np.column_stack([np.ones(frames), np.ones(frames)])), ("wide", r.normal(size=(frames, frames))), ("wider", r.normal(size=(frames, frames + 2))), ("zero", np.zeros((frames, 1))),
    ):  # fmt: skip
        scipy.io.savemat(folder / f"{name}.mat", {"X": x}, format="4")
    if grid == GRID:
        for k in range(11):
            affine = np.diag((-sizes[0], sizes[1], sizes[2], 1.0))
            nib.save(nib.Spm99AnalyzeImage(f[..., k], affine), folder / f"spm{k + 1:03d}.img")


def fill(folder: Path) -> None:
    """Small series of every kind, masks, regressors."""
    volumes(folder, np.random.default_rng(208))
    (folder / "nothing.mat").write_text("")


def mask(text: str) -> str:
    """The seed that is the clock's hidden."""
    return re.sub(r"(?m)^(Synthesizing \d+ frames, Seed = )1[6-9]\d{8}$", r"\1*", text)


def report(b: bytes) -> bytes:
    """A file, the report's without what differs from run to run."""
    if not b.startswith(b"\n8.2.0\n"):
        return b
    b = re.sub(
        rb"(?m)^(FREESURFER_HOME|cwd|timestamp|sysname|hostname|machine|user)( +).*$", rb"\1 *", b
    )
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
OUT = "--o o.mgh"

GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, what is checked at once and at the end", [
        "", "--help", "--HELP x", "--version", "-version", "--VERSION", f"--version {F}", f"{F} --version --bogus", "--all-info", "--bogus", "-bogus", "-s", "s", "-", "--", "--SUM2 x", "--sum2", "-help", "--h",
        *(f"--{o}" for o in ("i", "o", "mask", "mask-thresh", "auto-mask", "nerode", "out-mask", "X", "x", "detrend", "fwhm", "Gstd", "fwhmc", "fwhmr", "fwhms", "fwhmf", "tr", "median", "to-fwhm", "to-gstd", "to-fwhm-tol", "to-fwhm-nmax", "to-fwhm-file", "sum", "dat", "fwhmdat", "fwhmvolmn", "fwhmvol", "ar1", "ar1red", "synth-frames", "seed", "nframesmin", "in_nspmzeropad", "threads", "nthreads")),
        *(f"--{o} 1" for o in ("g2", "g2c", "g2r", "g2s", "mb-rad", "mb-tan", "arN")), "--soap a b 3", "--g2 2 3", "--g2c 1.5 3 --i", "--g2 x 3 --bogus", "--g2 1 3 --bogus", "--X missing.mat", "--X nothing.mat --i f.mgz", "--detrend 3", "--detrend 3x", f"--detrend -1 {F}", f"--detrend x {F}", f"--detrend 0 {F}", f"--CheckOpts {F}", "--checkopts", f"--checkopts --X x.mat {F}",
        f"{F} --X x.mat --detrend 1", f"{F} --X x.mat --detrend -1", "--X x.mat --detrend 1", f"{M} --auto-mask .2", f"{F} --out-mask x", f"{M} --auto-mask .2 --out-mask x --X x.mat --detrend 1", "--mask m.mgz", "--i few.mgz", "--i few.mgz --nframesmin 4", "--i few.mgz --nframesmin 5", "--i few.mgz --nframesmin x", "--i few.mgz --threads x", "--i few.mgz --tr 100", "--i few.mgz --checkopts --nocheckopts", "--i one.mgz", "--i missing.mgz", "--i missing", "--i missing.nii.gz --synth", "--synth", "--synth --o x", "--synth-frames 12", f"{F} --synth-frames 3", f"{F} --synth --nosynth --nframesmin 13",
        f"{F} --ispm", "--i spm --ispm", "--i spm --ispm --in_nspmzeropad 3", "--i spm --ispm --in_nspmzeropad 3 --detrend 1 --o o.mgh", "--i spm --in_nspmzeropad 3 --ispm --synth --synth-frames 11", "--i spm --in_nspmzeropad x --ispm", "--i spm --in_nspmzeropad 3", "--i spm --in_nspmzeropad 2 --dat d", f"{F} --threads 2", f"{F} --nthreads 0", f"{F} --Threads -3"]),
    "input": ("the input: every kind of volume, few frames and few voxels, values that are no numbers", [
        *(f"--i {v} {MAPS} --o o.mgh" for v in ("nans.mgz", "f.nii.gz", "short.nii.gz", "byte.mgz", "int.mgh", "slice.mgz", "thin.mgz", "narrow.mgz", "five.mgz", "tiny.mgz", "point.mgz", "cube.mgz", "big.mgz", "flat.mgz", "zero.mgz", "dim.mgz", "odd.mgz", "large.mgz")), f"--i few.mgz --so {MAPS} --o o.nii.gz", f"--i one.mgz --so {MAPS} {OUT}", f"--i one.mgz --nframesmin 1 --detrend 2 {MAPS} {OUT}", f"--i few.mgz --nframesmin 1 --detrend 2 {OUT}", f"--i few.mgz --nframesmin 1 --X x.mat {OUT}",
        f"--tr 1500 {F} {OUT}", f"--tr 0 {F} {OUT}", f"--tr -5 {F} {OUT}", f"--tr x {F} {OUT}", f"--sqr {F} {OUT}", f"--sqr --i short.nii.gz {OUT}", f"--sqr --i odd.mgz {OUT}", f"{F} --synth --seed 5 {OUT}", f"{F} --seed 5 {OUT}", "--i odd.mgz --auto-mask .1 --arN 1 n.mgh", f"{F} --synth --seed 6 --synth-frames 10 {MAPS}", f"--i short.nii.gz --synth --seed 0 --mask m.mgz --sum s {OUT}", f"--i one.mgz --synth-frames 12 --seed 3 --sqr --auto-mask 1 --sum s {OUT}", f"--i one.mgz --synth --synth-frames -4 --seed 3 --so --fwhm 4 {OUT}", f"{F} --synth --seed x --dat d", f"{F} --synth --seed -1 --dat d"]),
    "mask": ("the mask: every kind, thresholds, automatic, turned round, eroded, written, what cannot be used", [
        *(f"{F} --mask {v} --out-mask om.mgz --sum s --ar1 a.mgh" for v in ("m.mgz", "m.nii.gz", "soft.mgz", "m4.mgz", "half.mgz", "none.mgz", "all.mgz", "few-m.mgz", "m-other.mgz", "oddm.mgz", "missing.mgz", "missing", "f.mgz")), *(f"{F} --mask soft.mgz --mask-thresh {t} --out-mask om.mgz --sum s" for t in ("0.9", "0", "-1", "3", "x", ".3")), f"{F} --mask half.mgz --mask-thresh .4999 --dat d", *(f"{F} --auto-mask {t} --out-mask om.mgz --sum s" for t in (".1", ".5", "0", "2.4", "3", "x", "-1")),
        "--i odd.mgz --auto-mask .5 --out-mask om.mgz", "--i int.mgh --auto-mask .5 --out-mask om.nii.gz --sum s", *(f"{M} --out-mask om.mgz --sum s --ar1 a.mgh {o}" for o in ("--mask-inv", "--nerode 1", "--nerode 2", "--nerode 9", "--nerode -2", "--nerode x", "--mask-inv --nerode 1", "--save-unmasked --save-detrended")), f"{F} --mask-inv --nerode 3 --sum s", f"{F} --mask m4.mgz --nerode 1 --mask-inv --out-mask om.mgh", *(f"{F} --mask m2.mgz --nerode {k} --out-mask om.mgz --sum s" for k in (0, 1, 2)), f"{F} --mask m2.mgz --mask-inv --nerode 1 --out-mask om.mgz --sum s", f"{M} --out-mask nowhere/x.mgz", f"{F} --mask all.mgz --mask-inv", f"{F} --auto-mask .5 --mask-inv --nerode 1 --fwhm 4 {OUT}", f"{F} --auto-mask .5 --out-mask om.xyz"]),
    "trend": ("the trend: orders, regressors, what has no inverse, what is saved", [
        *(f"{M} --detrend {k} --save-detrended {MAPS} {OUT}" for k in (0, 1, 2)), f"--i big.mgz --detrend 2 --save-detrended {OUT}", f"--i big.mgz --detrend 1 {MAPS}", *(f"{F} --X {x}.mat --save-detrended --sum s {OUT}" for x in ("x", "one", "rows", "same", "wide", "wider", "zero")), f"{M} --X x.mat --fwhm 4 --save-detrended {MAPS} {OUT}", f"{M} --X x.mat --fwhm 4 --save-detrended --save-unmasked {MAPS} {OUT}", f"--i odd.mgz --detrend 2 --save-detrended {MAPS} {OUT}", f"--i large.mgz --detrend 1 --save-detrended {MAPS} {OUT}", f"--i flat.mgz --save-detrended {MAPS} {OUT}", f"--i dim.mgz --detrend 1 --save-detrended {MAPS} {OUT}"]),
    "smooth": ("the smoothings before a measurement: widths, single axes, mixtures, over the frames, squares, within the mask or everywhere", [
        *(f"{M} {o} {MAPS} {OUT}" for o in ("--fwhm 5", "--gstd 2", "--fwhm 5 --save-unmasked", "--fwhm 5 --save-detrended", "--fwhm 0", "--fwhm -3", "--fwhm x", "--fwhm .1", "--fwhm 80", "--gstd 3 --fwhm 2", "--fwhm 2 --gstd 3", "--fwhmc 4", "--fwhmr 4", "--fwhms 4", "--fwhmc 4 --fwhmr 3 --fwhms 6", "--fwhm 3 --fwhms 6", "--fwhm 3 --fwhms 6 --save-unmasked --save-detrended", "--fwhmc -4 --fwhmr 3", "--g2 .7 8", "--fwhm 4 --g2 .7 8", "--fwhm 4 --g2c .7 8 --g2s .2 3", "--fwhm 4 --g2r 0 8", "--fwhm 4 --g2 1 8", "--fwhm 4 --g2 -.5 8", "--fwhm 4 --g2 .5 0", "--fwhmc 4 --g2r .5 6", "--fwhmf 4000", "--fwhmf 1500 --tr 500", "--fwhmf 4 --fwhm 3", "--fwhmf 0", "--fwhmf -4", "--fwhm 4 --inorm")),
        f"{F} --fwhm 5 {MAPS} {OUT}", f"{F} --fwhmf 6000 --detrend 1 {MAPS} {OUT}", f"--i odd.mgz --fwhm 5 {MAPS} {OUT}", f"--i odd.mgz --mask m.mgz --fwhm 5 {MAPS} {OUT}", f"--i odd.mgz --mask m.mgz --fwhmr 4 --g2 .5 7 {MAPS} {OUT}", f"--i odd.mgz --fwhmf 5000 {MAPS} {OUT}", f"--i large.mgz --mask m.mgz --fwhm 5 {MAPS} {OUT}", *(f"--i {v} --fwhm 6 {MAPS} {OUT}" for v in ("slice.mgz", "narrow.mgz", "point.mgz", "big.mgz", "short.nii.gz", "flat.mgz", "zero.mgz", "five.mgz")), f"{F} --mask few-m.mgz --fwhm 5 {OUT}", f"{F} --mask oddm.mgz --fwhm 5 --dat d {OUT}", f"{F} --mask soft.mgz --fwhm 7 --sum s {OUT}", f"--i big.mgz --auto-mask .5 --fwhm 5 {MAPS} --o o.nii.gz", f"--threads 3 {M} --fwhm 5 {MAPS} {OUT}",
        *(f"{M} {o} {MAPS} {OUT}" for o in ("--mb-rad 3 2", "--mb-tan 3 2", "--mb-tan 3 2 --fwhm 3 --mb-rad 1 1", "--mb-tan 0 0", "--mb-tan 3 2 --save-detrended --save-unmasked")), f"{F} --mb-tan 3 2 {MAPS} {OUT}"]),
    "alone": ("--smooth-only: every smoothing alone and together, the median, the motion blurs, the values brought to one scale", [
        *(f"{ONE} {o}" for o in ("--fwhm 5", "--fwhm 5 --mask m.mgz", "--fwhm 5 --mask m.mgz --save-unmasked", "--gstd 2.5 --save-detrended", "--fwhmc 5", "--fwhmc 5 --fwhm 4 --mask m.mgz", "--fwhms 5 --g2 .5 9", "--fwhm 5 --inorm", "--fwhm 5 --inorm --mask m.mgz", "--fwhmr 5 --inorm --mask m.mgz --mask-inv", "--fwhm 5 --sum s --dat d --ar1 a.mgh", "--fwhm 5 --sum2 q", "--sum2 q", "--inorm", "--fwhm 5 --to-fwhm 9", "--sqr --fwhm 3", "--mask m.mgz --nerode 1 --out-mask om.mgh --fwhm 4", "--fwhm 5 --mask few-m.mgz", "--fwhm 5 --detrend 1", "--fwhm 5 --X same.mat", "--fwhmf 5",
          "--median 3", "--median 1", "--median 5", "--median 7", "--median 9", "--median 2", "--median 4", "--median 0", "--median -3", "--median x", "--median 3 --mask m.mgz", "--median 3 --fwhm 5 --inorm", "--median 25",
          "--mb-rad 3 0", "--mb-rad 3 20", "--mb-rad 8 -40", "--mb-rad 0 30", "--mb-rad 0 0", "--mb-rad -1 0", "--mb-rad x y", "--mb-tan 3 0", "--mb-tan 5 30", "--mb-tan 8 -40", "--mb-tan 0 30", "--mb-tan 0 0", "--mb-tan 2 5 --mb-rad 1 3 --fwhm 2 --fwhmc 3 --mask m.mgz --inorm")),
        "--i one.mgz --so --fwhm 5", "--i one.mgz --so --median 3", f"--smooth-only --i few.mgz --fwhm 6 --fwhmf 3000 {OUT}", f"--so --i few.mgz --mask m.mgz --fwhm 6 --inorm {OUT}", *(f"--so --i {v} --median 3 {OUT}" for v in ("few.mgz", "byte.mgz", "short.nii.gz", "slice.mgz", "thin.mgz", "narrow.mgz", "point.mgz", "odd.mgz", "zero.mgz", "flat.mgz", "onebyte.mgz", "signs.mgz")), *(f"--so --i {v} --median {n} {OUT}" for v in ("byte.mgz", "slice.mgz", "thin.mgz", "tiny.mgz") for n in (5, 7)), f"--so --i slice.mgz --median 4 {OUT}", f"--so --i odd.mgz --median 7 {OUT}", *(f"--so --i cube.mgz --mb-{w} 4 3 {OUT}" for w in ("rad", "tan")), f"--so --i odd.mgz --mb-rad 4 3 {OUT}", f"--so --i odd.mgz --mb-tan 4 3 {OUT}", f"--so --i odd.mgz --fwhm 4 {OUT}", f"--so --i odd.mgz --mask m.mgz --inorm --fwhm 4 {OUT}",
        *(f"--so --i ties.mgz --mb-rad {m} {OUT}" for m in ("2.08 20.49", "4.71 -13.09", "2.82 36.96", ".26 35.66")), *(f"--so --i uneven.mgz --mb-{m} {OUT}" for m in ("rad 4 10", "tan 4 10", "rad 2.69 -15.57", "tan 5.41 -11.74 --mb-rad 3.99 21.31")),
        *(f"--so --i {v} --fwhm 5 {OUT}" for v in ("byte.mgz", "onebyte.mgz", "short.nii.gz", "int.mgh", "slice.mgz", "narrow.mgz", "point.mgz", "large.mgz", "zero.mgz")), "--so --i one.mgz --fwhm 5 --o nowhere/o.mgh", "--so --i one.mgz --fwhm 5 --o o", "--so --i one.mgz --fwhm 5 --o o.nii.gz", "--so --i one.mgz --fwhm 5 --o o.img", f"{F} --median 3 {MAPS} {OUT}", f"--i byte.mgz --median 3 --fwhm 4 {MAPS} {OUT}", f"{F} --median 4 --dat d"]),
    "to": ("--to-fwhm: tolerances, counts of trials, what cannot be reached, the file, with smoothings before it", [
        *(f"{M} {o} {MAPS} --to-fwhm-file tf {OUT}" for o in ("--to-fwhm 9", "--to-fwhm 9 --to-fwhm-tol .01", "--to-gstd 4", "--to-fwhm 3", "--to-fwhm 5.5", "--to-fwhm 5.7", "--to-fwhm 6.2 --to-fwhm-tol .1", "--to-fwhm 0", "--to-fwhm -4", "--to-fwhm x", "--to-fwhm 9 --to-fwhm-nmax 2 --to-fwhm-tol .001", "--to-fwhm 9 --to-fwhm-nmax 0", "--to-fwhm 60 --to-fwhm-tol .5", "--to-fwhm 9 --save-unmasked", "--to-fwhm 9 --save-detrended", "--to-fwhm 12 --fwhm 4", "--to-fwhm 12 --fwhmc 4 --detrend 2", "--to-fwhm 12 --fwhm 3 --fwhmr 4 --save-unmasked", "--to-fwhm 9 --g2 .6 5", "--to-fwhm 9 --to-fwhm-tol 0 --to-fwhm-nmax 60", "--to-fwhm 9 --to-fwhm-tol -1 --to-fwhm-nmax 1", "--to-fwhm 9 --X x.mat", "--to-fwhm 9 --mb-tan 1 1", "--to-fwhm 20 --to-fwhm-tol 11")),
        f"{F} --to-fwhm 8 {MAPS} {OUT}", f"--i big.mgz --auto-mask .5 --to-fwhm 6 --to-fwhm-tol .05 {MAPS} {OUT}", "--i zero.mgz --to-fwhm 5 --sum s", "--i flat.mgz --to-fwhm 5 --sum s", f"--i dim.mgz --to-fwhm 6 {MAPS} {OUT}", "--i odd.mgz --to-fwhm 9 --to-fwhm-nmax 3", "--i point.mgz --to-fwhm 9 --to-fwhm-nmax 3 --sum s", f"{F} --mask few-m.mgz --to-fwhm 9 --to-fwhm-nmax 3", f"{M} --to-fwhm 9 --to-fwhm-file nowhere/x", f"{M} --to-fwhm-file tf", f"{F} --synth --seed 4 --to-fwhm 6 --to-fwhm-tol .2 {MAPS} {OUT}", f"--threads 3 {M} --to-fwhm 9 {MAPS} {OUT}"]),
    "outputs": ("the measurements' files, every one alone, further distances, what cannot be written", [
        *(f"{M} {o}" for o in ("--ar1 a.nii.gz", "--ar1red r.nii.gz", "--fwhmvol v.nii.gz", "--fwhmvolmn vm", "--fwhmdat fd", "--dat d", "--sum s", "--ar2", "--arN 1 n.mgh", "--arN 4 n.nii.gz", "--arN 0 n.mgh", "--arN 30 n.mgh", "--arN x n.mgh", "--ar2 --arN 2 n.mgh --sum s --fwhm 4", *(f"--{w} nowhere/x.mgh" for w in ("ar1", "ar1red", "fwhmvol", "fwhmvolmn", "fwhmdat", "dat", "sum", "o", "arN 2", "sum2")), "--ar1 a", "--sum2 q", "--sum2 q --fwhm 5 --o o.mgh", "--sum2 q --sqr --fwhmf 3000", "--sum s1/x", "--dat d --sum d --fwhmdat d")),
        *(f"{F} {o}" for o in ("--ar2 --arN 5 n.mgh", "--ar2 --fwhmr 3", "--o o.mgh --ar1 o.mgh")), *(f"--i {v} --ar2 --arN 3 n.mgh" for v in ("odd.mgz", "nans.mgz", "zero.mgz", "flat.mgz", "dim.mgz", "slice.mgz", "five.mgz", "tiny.mgz", "point.mgz", "big.mgz", "large.mgz")), "--i one.mgz --ar2 --so", "--i one.mgz --ar2 --nframesmin 1", f"--i one.mgz --ar2 --so --arN 2 n.mgh {MAPS} {OUT}", "--i slice.mgz --synth-frames 1 --nframesmin 1 --ar2 --seed 3", *(f"{F} --ar2 --arN 1 n.mgh {MAPS} {OUT}".replace(f" {k} ", " nowhere/x ") for k in ("fd", "vm", "d")), "--i few.mgz --ar2 --so --mask m.mgz", "--i one.mgz --sum2 q", "--i zero.mgz --sum2 q", "--i odd.mgz --sum2 q", "--i few.mgz --sum2 q --mask m.mgz"]),
    # (a count of rounds below 0, or that is no number, waits for the library's function: larmorx-fs-core copies the volume then)
    "soap": ("--soap: the values between control points, what cannot be read", [
        "--soap f.mgz m.mgz 3 o.mgh", "--soap one.mgz m.mgz 20 o.nii.gz", "--soap one.mgz few-m.mgz 5 o.mgh", "--soap one.mgz none.mgz 5 o.mgh", "--soap one.mgz all.mgz 5 o.mgh", "--soap one.mgz m.mgz 0 o.mgh", "--soap one.mgz soft.mgz 3 o.mgh", "--soap short.nii.gz m.mgz 3 o.mgh", "--soap onebyte.mgz m.mgz 3 o.mgh", "--soap missing.mgz m.mgz 3 o.mgh", "--soap one.mgz missing.mgz 3 o.mgh", "--soap one.mgz m-other.mgz 3 o.mgh", "--soap one.mgz m.mgz 3 nowhere/o.mgh", f"{F} --bogus-not --soap one.mgz m.mgz 3 o.mgh", f"{F} --fwhm 3 --soap one.mgz m.mgz 3 o.mgh --bogus"]),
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
    masks = [f"--mask {one('m.mgz', 'm.nii.gz', 'soft.mgz', 'm4.mgz', 'half.mgz', 'oddm.mgz', 'm2.mgz')}", f"--auto-mask {x(0.1, 1.5)}", "--mask-inv", f"--nerode {rng.integers(1, 3)}", f"--mask-thresh {x(0, 0.6)}"]  # fmt: skip
    more = ["--save-detrended", "--save-unmasked", f"--detrend {rng.integers(0, 3)}", "--X x.mat", "--ar2", f"--arN {rng.integers(0, 5)} n.mgh", f"--to-fwhm {x(4, 16)} --to-fwhm-tol {x(0.05, 1)} --to-fwhm-file tf", f"--tr {x(100, 3000)}", MAPS, MAPS, "--threads 2", f"--synth --seed {rng.integers(0, 99)}"]  # fmt: skip
    chosen = [str(v) for v in rng.choice(smooth, rng.integers(0, 4), replace=False)]
    if rng.random() < 0.7:
        first = masks[int(rng.integers(0, 2))]
        chosen += [
            first,
            *(str(v) for v in rng.choice(masks[2:], rng.integers(0, 3), replace=False)),
        ]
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


def lines(*texts: str) -> list[str]:
    """The lines as they are: no variable is set before one."""
    return list(texts)


# ---------------------------------------------------------------- real images

PREP = workspace() / "oracles" / "fmriprep-25.2.6"
#: A functional series of fMRIPrep's runs and its brain mask, without their ends.
SERIES = {
    "sub-01": PREP / "ds000005-sub-01-noreconall/out/sub-01/func/sub-01_task-mixedgamblestask_run-01_desc-",
    "sub-02": PREP / "ds002422-sub-02-noreconall/out/sub-02/func/sub-02_task-arithm_run-01_desc-",
}  # fmt: skip
#: Heads and reference images (``validation/investigations/freesurfer-cleanroom-cortex/heads.py make``).
HEADS = workspace() / "oracles" / "inputs" / "fs-cortex" / "heads"


def real_lines(name: str, long: bool) -> list[str]:
    """A series measured with every map and report, smoothed within its mask and, where ``long``, to a width."""
    start = f"--i {SERIES[name]}preproc_bold.nii.gz --mask {SERIES[name]}brain_mask.nii.gz"
    out = [
        f"{start} --detrend 2 {MAPS} --ar2 --arN 3 n.mgh",
        f"{start} --so --fwhm 6 --o o.nii.gz",
    ]
    if long:
        out += [
            f"{start} --to-fwhm 8 --to-fwhm-tol .2 --to-fwhm-file tf --sum s --o o.mgh",
            f"{start} --fwhm 4 --nerode 1 --detrend 1 --save-detrended --sum s --o o.nii.gz",
        ]
    return out


def anatomical_lines(name: str) -> list[str]:
    """A head's anatomical volume smoothed and filtered, its functional reference image smoothed within a mask."""
    head = HEADS / name
    return [
        f"--i {head}/mri/orig.mgz --so --fwhm 4 --o o.mgz",
        f"--i {head}/mri/brainmask.mgz --so --median 3 --o o.mgz",
        f"--i {head}/mov.nii.gz --auto-mask .5 --out-mask om.nii.gz --so --fwhm 5 --o o.nii.gz",
    ]


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    long = tier != "smoke"
    for name, start in SERIES.items():
        if Path(f"{start}preproc_bold.nii.gz").exists() and (long or name == "sub-01"):
            what = "fMRIPrep's functional series measured and smoothed"
            out.append(Case(f"series-{name}", "recorded", what, ("series", name, long)))
    for name in ("sub-01", "sub-16"):
        if (HEADS / name / "mri/orig.mgz").exists() and (long or name == "sub-01"):
            what = "a head's volumes smoothed and filtered"
            out.append(Case(f"volumes-{name}", "recorded", what, ("volumes", name)))
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind = case.payload[0]
    if kind not in ("series", "volumes"):
        run_lines(case, checks, LINES, subject)
        return
    how: Counter[str] = Counter()
    of = {"series": real_lines, "volumes": anatomical_lines}[kind]
    chosen = of(*case.payload[1:])
    with subject(lambda where: None) as at:
        # (FreeSurfer's program takes minutes to smooth a series to a width)
        wrong = compare_lines(PROGRAM, chosen, at, how, **LINES.more)
    checks(f"{len(chosen)} calls: every file and line", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong)[:2000])  # fmt: skip
    checks("how they compare", True, metric="calls", value=how["the same"], threshold="reported", detail=", ".join(f"{k} {v}" for k, v in how.items()))  # fmt: skip


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on small made series of every type, with values that are no numbers among them; two "
        "functional series of fMRIPrep's runs measured, smoothed within their masks and smoothed to a width, two heads' anatomical volumes smoothed and filtered: every file, bit for bit, and every line.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_fwhm: the clean room",
        tool="larmorx freesurfer mri_fwhm (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's mri_fwhm, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_fwhm.md` and runs of FreeSurfer's program.",
        highlights=highlights,
    )  # fmt: skip


if __name__ == "__main__":
    import sys

    fill(Path(sys.argv[1]))
