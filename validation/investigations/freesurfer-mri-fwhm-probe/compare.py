# SPDX-License-Identifier: Apache-2.0
"""mri_fwhm as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official program,
never reads it. The behaviour it checks is ``specs/mri_fwhm.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s.

The inputs of a case (each in a folder of its own):

- ``small``: series of 16 x 14 x 12 voxels of 2 x 2.5 x 3 mm and 12 frames (smooth noise on a level;
  as integers; of 3 frames; of one slice; constant in half; with values that are not numbers), masks, matrices to
  take out; ``--random <n>`` adds ``n`` calls drawn at random;
- ``big``: the first 40 volumes of a head's functional series (``ds000005``, larmorx-testdata: 64 x 64 x 34 voxels): bbregister's call and
  the usual ones.

    python -P validation/investigations/freesurfer-mri-fwhm-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_fwhm' \\
        [--modes reproduce,fix] [--only <case,...>] [--random <n>] [--seed <s>] [--no-big]

The time stamp and a seed from the clock are masked. The official program is never given ``--gdiag`` (a
diagnostic setting: its licence check would print the licence file). Run it boxed.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402

SHAPE, VOXEL, N = (16, 14, 12), (2.0, 2.5, 3.0), 12
BOLD = "sub-01/func/sub-01_task-mixedgamblestask_run-01_bold.nii.gz"


def lia(shape: tuple[int, ...], v: tuple[float, float, float]) -> np.ndarray:
    a, b, c = (n / 2 * s for n, s in zip(shape, v, strict=False))
    return np.array([[-v[0], 0, 0, a], [0, 0, v[2], -c], [0, -v[1], 0, b], [0, 0, 0, 1.0]])


def save(path: Path, data: np.ndarray, v: tuple[float, float, float] = VOXEL) -> None:
    img = nb.MGHImage(data, lia(data.shape, v))
    if data.ndim == 4:
        img.header.set_zooms((*v, 2000.0))
    nb.save(img, str(path))


def smooth(rng: np.random.Generator, shape: tuple[int, ...], rounds: int) -> np.ndarray:
    f = rng.normal(size=shape)
    for _ in range(rounds):
        for ax in range(3):
            f = (np.roll(f, 1, ax) + 2 * f + np.roll(f, -1, ax)) / 4
    return f


def make_small(ws: Path, d: Path) -> None:
    import scipy.io

    rng = np.random.default_rng(12)
    x, y, z = np.meshgrid(*[np.arange(n) for n in SHAPE], indexing="ij")
    ball = ((x - 7.5) / 7) ** 2 + ((y - 6.5) / 6) ** 2 + ((z - 5.5) / 5.4) ** 2 < 1
    level = np.where(ball, 900.0, 40.0)[..., None]
    f = smooth(rng, (*SHAPE, N), 2) * 60 + level
    save(d / "f.mgz", f.astype(np.float32))
    save(d / "white.mgz", (rng.normal(size=(*SHAPE, N)) * 20 + 100).astype(np.float32))
    save(d / "short.mgz", np.rint(f).astype(np.int16))
    save(d / "few.mgz", f[..., :3].astype(np.float32))
    save(d / "one.mgz", f[..., 0].astype(np.float32))
    save(d / "slice.mgz", f[:, :, 5:6].astype(np.float32))
    half = f.copy()
    half[:8] = 7.0
    save(d / "half.mgz", half.astype(np.float32))
    save(d / "flat.mgz", np.full((*SHAPE, N), 3.0, np.float32))
    bits = f.astype(np.float32).view(np.uint32).copy()
    bits[4, 5, 6, 2], bits[9, 6, 5, 7], bits[3, 3, 3, 0] = 0x7FC00000, 0xFFC00000, 0x80000000
    save(d / "nan.mgz", bits.view(np.float32))
    zeros = np.rint(smooth(rng, (*SHAPE, 2), 1) * 3) * -0.5
    save(d / "zeros.mgz", zeros.astype(np.float32))
    save(d / "mask.mgz", ball.astype(np.uint8))
    save(d / "part.mgz", np.where(ball, rng.uniform(0.2, 1.4, SHAPE), 0).astype(np.float32))
    save(d / "none.mgz", np.zeros(SHAPE, np.uint8))
    save(d / "thin.mgz", (ball & (z == 5)).astype(np.uint8))
    save(d / "othermask.mgz", ball[:10].astype(np.uint8))
    save(d / "twomask.mgz", np.stack([ball, x > 5], axis=-1).astype(np.uint8))
    t = np.arange(N, dtype=float)
    for name, m in {
        "x": np.stack([np.ones(N), t, np.sin(t)], axis=1),
        "short": np.stack([np.ones(5), np.arange(5.0)], axis=1),
        "same": np.stack([np.ones(N), np.ones(N)], axis=1),
    }.items():
        scipy.io.savemat(str(d / f"{name}.mat"), {"X": m}, format="4")
    (d / "text.mat").write_text("1 2\n3 4\n", encoding="utf-8")
    (d / "shut").mkdir()
    (d / "shut").chmod(0o555)


def make_big(ws: Path, d: Path) -> None:
    # the first 40 volumes of the raw series (larmorx-testdata's ds000005)
    img = nb.load(str(Path.home() / ".cache/larmorx-testdata/data/openneuro/ds000005" / BOLD))
    nb.save(img.slicer[..., :40], str(d / "bold.nii.gz"))
    mean = np.asarray(img.dataobj[..., :40]).mean(axis=-1).astype(np.float32)
    nb.save(nb.Nifti1Image(mean, img.affine), str(d / "mean.nii.gz"))


ALL = ["--ar1", "ar1.mgz", "--ar1red", "red.mgz", "--fwhmvol", "vol.mgz", "--fwhmvolmn", "vol.dat",
       "--fwhmdat", "mean.dat", "--sum", "sum.txt", "--dat", "one.dat"]  # fmt: skip
F = ["--i", "f.mgz"]
M = ["--mask", "mask.mgz"]
SMALL: list[tuple[str, list[str]]] = [
    # the command line
    ("nothing", []),
    ("help", ["--help"]),
    ("version", ["--version"]),
    ("version-first", ["--version", *F]),
    ("all-info", ["-all-info"]),
    ("unknown", ["--zzz"]),
    ("single-dash", ["-i", "f.mgz"]),
    ("sum2-case", ["--SUM2", "x", *F]),
    ("no-input", ["--fwhm", "3"]),
    ("x-and-detrend", [*F, "--X", "x.mat", "--detrend", "1"]),
    ("two-masks", [*F, *M, "--auto-mask", ".2"]),
    ("out-mask-alone", [*F, "--out-mask", "o.mgz"]),
    ("detrend-3", [*F, "--detrend", "3"]),
    ("checkopts", [*F, "--checkopts"]),
    ("nocheckopts", ["--checkopts", "--nocheckopts", *F]),
    ("debug", ["--debug", *F, "--tr", "1500", "--fwhm", "4"]),
    *((f"no-value{o}", [*F, o]) for o in ("--i", "--fwhm", "--mb-rad", "--g2", "--arN", "--soap", "--X")),
    ("one-value-of-two", [*F, "--mb-tan", "3"]),
    # what cannot be read, or does not fit
    ("missing", ["--i", "missing.mgz"]),
    ("missing-mask", [*F, "--mask", "missing.mgz"]),
    ("missing-x", [*F, "--X", "missing.mat"]),
    ("text-x", [*F, "--X", "text.mat"]),
    ("short-x", [*F, "--X", "short.mat"]),
    ("same-x", [*F, "--X", "same.mat"]),
    ("other-mask", [*F, "--mask", "othermask.mgz"]),
    ("empty-mask", [*F, "--mask", "none.mgz"]),
    ("few-frames", ["--i", "few.mgz"]),
    ("few-frames-allowed", ["--i", "few.mgz", "--nframesmin", "3", *ALL]),
    # the smoothness
    ("plain", F),
    ("all", [*F, *ALL]),
    ("masked", [*F, *M, *ALL]),
    ("masked-short", ["--i", "short.mgz", *M, *ALL]),
    ("auto-mask", [*F, "--auto-mask", ".2", "--out-mask", "m.mgz", *ALL]),
    ("auto-mask-default", ["--auto-mask", "x", *F]),
    ("mask-inv", [*F, *M, "--mask-inv", "--out-mask", "m.mgz", "--sum", "s.txt"]),
    ("mask-thresh", [*F, "--mask", "part.mgz", "--mask-thresh", "0.9", "--out-mask", "m.mgz", "--sum", "s.txt"]),
    ("mask-two-frames", [*F, "--mask", "twomask.mgz", "--out-mask", "m.mgz"]),
    ("erode", [*F, *M, "--nerode", "1", "--out-mask", "m.mgz", "--sum", "s.txt"]),
    ("erode-all", [*F, *M, "--nerode", "9"]),
    ("thin-mask", [*F, "--mask", "thin.mgz", *ALL]),
    ("ar2", [*F, "--ar2", "--ar1", "a.mgz"]),
    ("ar2-one-frame", ["--i", "one.mgz", "--nframesmin", "1", "--ar2"]),
    ("ar2-one-slice", ["--i", "slice.mgz", "--nframesmin", "1", "--synth-frames", "1", "--ar2"]),
    ("ar2-masked", [*F, *M, "--ar2"]),
    ("arn", [*F, "--arN", "3", "n.mgz"]),
    ("arn-masked", [*F, *M, "--arN", "9", "n.mgz"]),
    ("arn-0", [*F, "--arN", "0", "n.mgz"]),
    ("half", ["--i", "half.mgz", *ALL, "--ar2"]),
    ("flat", ["--i", "flat.mgz", *ALL, "--ar2"]),
    ("slice", ["--i", "slice.mgz", *ALL]),
    ("nan", ["--i", "nan.mgz", *ALL]),
    ("nan-masked", ["--i", "nan.mgz", *M, "--ar2", "--detrend", "1", *ALL]),
    ("nan-frames", ["--i", "nan.mgz", "--fwhmf", "4000", "--o", "o.mgz"]),
    ("nan-smoothed", ["--i", "nan.mgz", *M, "--fwhm", "5", "--o", "o.mgz", "--inorm", "--so"]),
    ("nan-arn", ["--i", "nan.mgz", "--arN", "2", "n.mgz", "--sqr", "--auto-mask", ".1"]),
    ("detrend-1", [*F, "--detrend", "1", *ALL]),
    ("detrend-2", [*F, "--detrend", "2", *ALL]),
    ("detrend-below-0", [*F, "--detrend", "-4"]),
    ("x", [*F, "--X", "x.mat", *ALL]),
    ("sqr", [*F, "--sqr", *ALL]),
    ("ispm", ["--ispm", "--i", "spm"]),
    ("nspmzeropad", ["--in_nspmzeropad", "3", "--i", "spm"]),
    # smoothed by a width
    ("fwhm", [*F, "--fwhm", "5", *ALL]),
    ("fwhm-out", [*F, "--fwhm", "5", "--o", "o.mgz"]),
    ("fwhm-masked", [*F, *M, "--fwhm", "6", "--o", "o.mgz", *ALL]),
    ("fwhm-unmasked", [*F, *M, "--fwhm", "6", "--o", "o.mgz", "--save-unmasked"]),
    ("fwhm-detrended", [*F, *M, "--fwhm", "6", "--o", "o.mgz", "--save-detrended"]),
    ("gstd", [*F, "--gstd", "2", "--o", "o.mgz", "--dat", "d.txt"]),
    ("fwhm-0", [*F, "--fwhm", "0", "--o", "o.mgz"]),
    ("fwhm-text", [*F, "--fwhm", "x3", "--o", "o.mgz"]),
    ("axes", [*F, "--fwhmc", "4", "--fwhms", "7", "--o", "o.mgz", "--dat", "d.txt"]),
    ("axis-r", [*F, *M, "--fwhmr", "4", "--fwhm", "3", "--o", "o.mgz"]),
    ("frames", [*F, "--fwhmf", "5000", "--o", "o.mgz", "--dat", "d.txt"]),
    ("frames-masked-tr", [*F, *M, "--fwhmf", "3", "--tr", "2", "--o", "o.mgz"]),
    ("frames-no-tr", [*F, "--fwhmf", "3", "--tr", "0", "--o", "o.mgz"]),
    ("g2", [*F, *M, "--fwhm", "4", "--g2", ".7", "12", "--o", "o.mgz"]),
    ("g2-unmasked", [*F, "--fwhm", "4", "--g2", ".7", "12", "--o", "o.mgz"]),
    ("g2-axes", [*F, "--fwhm", "4", "--g2c", ".7", "12", "--g2r", ".5", "9", "--g2s", "1", "3", "--o", "o.mgz"]),
    ("g2-above-1", [*F, "--g2", "1.5", "3"]),
    ("g2r-above-1", [*F, "--g2r", "1.5", "3"]),
    # to a width
    ("to", [*F, *M, "--to-fwhm", "9", "--to-fwhm-file", "to.txt", "--o", "o.mgz", *ALL]),
    ("to-fine", [*F, *M, "--to-fwhm", "8", "--to-fwhm-tol", ".001", "--sum", "s.txt"]),
    ("to-unmasked", ["--i", "white.mgz", "--to-fwhm", "6", "--to-fwhm-tol", ".05", "--o", "o.mgz", "--dat", "d.txt"]),
    ("to-gstd", ["--i", "white.mgz", "--to-gstd", "2.5", "--dat", "d.txt"]),
    ("to-near", [*F, "--to-fwhm", "5", "--to-fwhm-tol", "4"]),
    ("to-less", [*F, "--to-fwhm", "1"]),
    ("to-rounds", ["--i", "white.mgz", "--to-fwhm", "5", "--to-fwhm-tol", "1e-9", "--to-fwhm-nmax", "3"]),
    ("to-far", [*F, "--to-fwhm", "60"]),
    ("to-flat", ["--i", "flat.mgz", "--to-fwhm", "6"]),
    ("to-tol-0", ["--i", "white.mgz", "--to-fwhm", "5", "--to-fwhm-tol", "-1", "--to-fwhm-nmax", "2"]),
    # only smoothed
    ("so", ["--so", "--fwhm", "5", "--i", "one.mgz", "--o", "o.mgz"]),
    ("so-in-place", ["--smooth-only", "--fwhm", "5", "--i", "few.mgz", "--o", "few.mgz"]),
    ("so-masked", ["--so", "--fwhm", "5", *F, *M, "--o", "o.mgz"]),
    ("so-unmasked", ["--so", "--fwhm", "5", *F, *M, "--save-unmasked", "--o", "o.mgz"]),
    ("so-axes", ["--so", "--fwhmc", "5", "--fwhmr", "2", *F, *M, "--o", "o.nii.gz"]),
    ("so-inorm", ["--so", "--fwhm", "4", "--inorm", *F, *M, "--o", "o.mgz"]),
    ("so-inorm-unmasked", ["--so", "--fwhmr", "4", "--inorm", *F, "--o", "o.mgz"]),
    ("inorm-alone", ["--inorm", *F, "--o", "o.mgz"]),
    ("so-nothing", ["--so", "--i", "few.mgz", "--o", "o.mgz"]),
    ("so-no-output", ["--so", "--fwhm", "4", *F]),
    ("so-shut", ["--so", "--fwhm", "4", *F, "--o", "shut/o.mgz"]),
    ("so-g2", ["--so", "--fwhm", "4", "--g2", ".6", "10", *F, *M, "--o", "o.mgz"]),
    ("median", ["--so", "--median", "3", *F, "--o", "o.mgz"]),
    ("median-5", ["--median", "5", "--i", "few.mgz", "--nframesmin", "1", "--o", "o.mgz"]),
    ("median-1", ["--so", "--median", "1", *F, "--o", "o.mgz"]),
    ("median-0", ["--so", "--median", "0", *F, "--o", "o.mgz"]),
    ("median-2", ["--so", "--median", "2", "--i", "one.mgz", "--o", "o.mgz"]),
    ("median-slice", ["--so", "--median", "3", "--i", "slice.mgz", "--o", "o.mgz"]),
    ("median-zeros", ["--so", "--median", "3", "--i", "zeros.mgz", "--o", "o.mgz"]),
    ("median-nan", ["--so", "--median", "3", "--i", "nan.mgz", "--o", "o.mgz"]),
    ("median-short", ["--so", "--median", "5", "--i", "short.mgz", "--o", "o.mgz"]),
    ("median-measured", ["--median", "3", *F, *ALL]),
    # the motion blurs
    ("radial", ["--so", "--mb-rad", "2", "20", *F, "--o", "o.mgz"]),
    ("radial-0", ["--so", "--mb-rad", "0", "30", "--i", "one.mgz", "--o", "o.mgz"]),
    ("tangential", ["--so", "--mb-tan", "3", "15", *F, "--o", "o.mgz"]),
    ("both-blurs", ["--so", "--mb-tan", "3", "15", "--mb-rad", "2", "-4", "--i", "few.mgz", "--o", "o.mgz"]),
    ("blur-below-0", ["--so", "--mb-rad", "-3", "0", "--i", "one.mgz", "--o", "o.mgz"]),
    ("blur-measured", ["--mb-rad", "2", "20", *F, "--o", "o.mgz", *ALL]),
    ("tangential-measured", ["--mb-tan", "2", "20", *F, "--o", "o.mgz"]),
    # noise
    ("synth", ["--synth", *F, "--o", "o.mgz", "--sum", "s.txt"]),
    ("synth-seed", ["--synth-frames", "11", "--seed", "53", *F, "--o", "o.mgz", *ALL]),
    ("synth-seed-2", ["--seed", "54", *F, "--fwhm", "5", "--o", "o.mgz"]),
    ("synth-few", ["--synth-frames", "4", *F]),
    ("nosynth", ["--synth", "--nosynth", *F]),
    ("synth-alone", ["--synth"]),
    # files
    ("sum2", [*F, "--sum2", "s2.txt"]),
    ("sum2-smoothed", ["--i", "few.mgz", "--sum2", "s2.txt", "--fwhm", "3"]),
    ("sum2-shut", [*F, "--sum2", "shut/s2.txt"]),
    *((f"shut{o}", [*F, "--fwhm", "3", "--to-fwhm", "9", o, "shut/x"])
      for o in ("--sum", "--dat", "--fwhmdat", "--fwhmvolmn", "--to-fwhm-file")),
    *((f"shut{o}", [*F, o, "shut/x.mgz"]) for o in ("--o", "--ar1", "--ar1red", "--fwhmvol")),
    ("shut-mask", [*F, *M, "--out-mask", "shut/x.mgz"]),
    ("soap", ["--soap", "one.mgz", "mask.mgz", "3", "o.mgz", *F]),
    ("soap-missing", ["--soap", "missing.mgz", "mask.mgz", "3", "o.mgz"]),
    ("soap-missing-mask", ["--soap", "one.mgz", "missing.mgz", "3", "o.mgz"]),
    ("soap-shut", ["--soap", "one.mgz", "mask.mgz", "3", "shut/o.mgz"]),
    ("threads", ["--threads", "2", *F, "--nthreads", "1", "--fwhm", "4", "--dat", "d.txt"]),
]  # fmt: skip
#: Cases whose official run writes past its memory or prints what it held: only the exit status counts with
#: ``reproduce``.
MEMORY = {"median-2", "text-x", "median-short"}
#: NaNs kept as they are read.
NANS = {"nan", "nan-masked", "nan-frames", "nan-smoothed", "nan-arn", "median-nan"}
BIG: list[tuple[str, list[str]]] = [
    ("big-bbregister", ["--so", "--fwhm", "5", "--i", "bold.nii.gz", "--o", "o.nii.gz"]),
    ("big-measured", ["--i", "bold.nii.gz", "--auto-mask", ".2", "--sum", "s.txt", "--ar1red", "r.mgz"]),
    ("big-smoothed", ["--i", "bold.nii.gz", "--auto-mask", ".2", "--fwhm", "5", "--o", "o.nii.gz", "--detrend", "2",
                      "--dat", "d.txt"]),
]  # fmt: skip


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: an input, a mask or none, a smoothing or two, some of the outputs."""

    def some(p: float) -> bool:
        return bool(rng.uniform() < p)

    def num(lo: float, hi: float) -> str:
        return f"{rng.uniform(lo, hi):.3g}"

    w = [
        "--i",
        str(
            rng.choice(
                ["f.mgz", "white.mgz", "short.mgz", "half.mgz", "few.mgz", "one.mgz", "slice.mgz"]
            )
        ),
    ]
    if some(0.6):
        w += ["--nframesmin", "1"]
    if some(0.45):
        w += ["--mask", str(rng.choice(["mask.mgz", "part.mgz", "thin.mgz", "twomask.mgz"]))]
        if some(0.3):
            w += ["--mask-thresh", num(0, 1.2)]
    elif some(0.4):
        w += ["--auto-mask", num(0.05, 1.2)]
    if "mask" in " ".join(w):
        w += ["--mask-inv"] if some(0.15) else []
        w += ["--nerode", "1"] if some(0.2) else []
        w += ["--out-mask", "m.mgz"] if some(0.3) else []
    if some(0.12):
        w += ["--sqr"]
    if some(0.45):
        w += [str(rng.choice(["--fwhm", "--gstd"])), num(0, 9)]
    for o in ("--fwhmc", "--fwhmr", "--fwhms"):
        w += [o, num(0, 9)] if some(0.12) else []
    if some(0.1):
        w += ["--fwhmf", num(500, 9000)]
    if some(0.12):
        w += [str(rng.choice(["--g2", "--g2c", "--g2r", "--g2s"])), num(0, 1), num(2, 14)]
    for o in ("--mb-rad", "--mb-tan"):
        w += [o, num(0, 5), num(-10, 40)] if some(0.12) else []
    if some(0.1) and "short.mgz" not in w:
        w += ["--median", str(rng.choice([1, 3, 5]))]
    if some(0.2):
        w += [
            "--to-fwhm",
            num(2, 14),
            "--to-fwhm-tol",
            num(0.01, 0.8),
            "--to-fwhm-nmax",
            str(rng.integers(0, 12)),
        ]
    if some(0.3):
        w += ["--detrend", str(rng.integers(-1, 3))]
    elif some(0.15):
        w += ["--X", "x.mat"]
    if some(0.12):
        w += ["--synth-frames", str(rng.integers(1, 14))]
    if some(0.6):
        w += ["--o", "o.mgz"]
        w += ["--save-unmasked"] if some(0.3) else []
        w += ["--save-detrended"] if some(0.3) else []
        w += ["--so"] if some(0.3) else []
        w += ["--inorm"] if some(0.2) else []
    if some(0.15):
        w += ["--arN", str(rng.integers(0, 6)), "n.mgz"]
    if some(0.15):
        w += ["--ar2"]
    for k in range(0, len(ALL), 2):
        w += ALL[k : k + 2] if some(0.35) else []
    return w


def cases(random: int, seed: int) -> list[Case]:
    out = [
        Case(n, w, memory=n in MEMORY, env={"FS_LEAVE_NANS": "1"} if n in NANS else {})
        for n, w in SMALL
    ]
    out += [blackbox.random_case(PROBE, seed + k) for k in range(random)]
    out += [Case(n, w, "big") for n, w in BIG]
    return out


STAMPS = ((r"timestamp \S+", "timestamp T"), (r"(Seed = |seed  )\d{8,}", r"\1S"),
          (r"PlatformVersion: \S+", "PlatformVersion: V"))  # fmt: skip


def mask(text: str) -> str:
    for p, to in STAMPS:
        text = re.sub(p, to, text)
    return text


PROBE = Probe(
    program="mri_fwhm",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    volatile=(r"timestamp \S+", r"(Seed = |seed  )\d{8,}", r"TimeStamp: \S+"),
    mask=mask,
    mask_files=mask,
    refused=("--gdiag",),
    drawn=drawn,
)

if __name__ == "__main__":
    sys.exit(blackbox.main(PROBE, __doc__))
