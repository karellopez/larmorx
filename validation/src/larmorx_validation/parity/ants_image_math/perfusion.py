# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations on perfusion and magnetization transfer images and those that interpolate a
series in time: ``PASL``, ``pCASL``, ``PASLQuantifyCBF``, ``MTR``,
``TimeSeriesInterpolationSubtraction`` and ``SliceTimingCorrection``."""

from __future__ import annotations

import functools
from dataclasses import replace

import numpy as np

from larmorx_validation.parity.ants_image_math.common import image_math
from larmorx_validation.parity.ants_image_math.tables import (
    SHAPE,
    S,
    _close,
    _data,
    put_series,
)
from larmorx_validation.parity.ants_inputs import builder
from larmorx_validation.parity.ants_programs import AntsCase

CASES: list[AntsCase] = []


def add(cid, category, description, op, *operands, dim="4", **kw):
    CASES.append(image_math(cid, category, description, op, *operands, dim=dim, **kw))


def _asl(times: int) -> np.ndarray:
    """Control (even) and label (odd) volumes, the label 1 % lower, a slow drift in both."""
    r = np.random.default_rng(111)
    d = r.uniform(800, 1200, SHAPE)[..., None] * (1 + 0.02 * np.sin(np.arange(times) * 0.4))
    return d * np.where(np.arange(times) % 2, 0.99, 1.0) + r.normal(0, 1, (*SHAPE, times))


@builder("asl-series")
def _(t):
    """A labelled series of 14 volumes, 2.5 s apart."""
    put_series(_asl(14), t, 2.5)


@builder("asl-series-odd")
def _(t):
    """A labelled series of 13 volumes."""
    put_series(_asl(13), t, 2.5)


@builder("asl-slice")
def _(t):
    """A labelled series of one slice: a 3D image, its volumes along the third axis."""
    put_series(_asl(14)[:, :, 3], t)


@builder("asl-ratio")
def _(t):
    """A difference image, 4D (two volumes)."""
    put_series(np.random.default_rng(112).uniform(0, 12, (*SHAPE, 2)), t)


@builder("asl-ratio-3d")
def _(t):
    """A difference image, 3D."""
    put_series(np.random.default_rng(112).uniform(0, 12, SHAPE), t)


@builder("asl-m0")
def _(t):
    """An equilibrium image, 0 outside a mask."""
    r = np.random.default_rng(113)
    put_series(r.uniform(900, 1500, SHAPE) * (r.random(SHAPE) < 0.8), t)


@builder("asl-m0-slice")
def _(t):
    """The equilibrium image of the one slice."""
    r = np.random.default_rng(114)
    put_series(r.uniform(900, 1500, SHAPE[:2]) * (r.random(SHAPE[:2]) < 0.8), t)


@builder("mt-on")
def _(t):
    """A magnetization transfer image: some values above the first image's, some 0."""
    r = np.random.default_rng(115)
    d = r.uniform(-200, 1700, SHAPE)
    d[r.random(SHAPE) < 0.5] = 0
    put_series(d, t)


@builder("mt-mask")
def _(t):
    """A mask on the same grid."""
    put_series(np.random.default_rng(116).integers(-1, 2, SHAPE), t)


@builder("slice-times")
def _(t):
    """Smooth courses sampled when each slice is acquired (0.3 s apart, a TR of 2.4 s)."""
    z, times = np.arange(7) * 0.3, np.arange(24) * 2.4
    at = times[None, :] + z[:, None]
    r = np.random.default_rng(117).uniform(0, 6, SHAPE)
    put_series(100 + 10 * np.sin(at[None, None] * 0.35 + r[..., None]), t, 2.4)


ASL, ODD, M0 = "{gen:asl-series}", "{gen:asl-series-odd}", "{gen:asl-m0}"


def _check_flow(labelling: str, first: bool, args, outputs, _tmp):
    """ANTS-200 to 202: the models ANTs' help states, with NumPy."""
    d = _data(args[3])
    m0 = _data(args[5]) if len(args) > 5 else np.full(d.shape[:-1], 2800.0)
    n = d.shape[-1] // 2
    delta = (d[..., 0 : 2 * n : 2] - d[..., 1 : 2 * n : 2]).mean(-1) * (1 if first else -1)
    z = np.arange(d.shape[2]) if d.ndim == 4 else 0
    if labelling == "PASL":
        denominator = 2 * 0.95 * 600.0 * np.exp(-(600.0 + 42.0 * z) / 1650.0)
    else:
        denominator = 2 * 0.85 * 1650.0 * (np.exp(-700 / 1650) - np.exp(-2800 / 1650))
    expected = np.divide(0.9 * delta, m0 * denominator, out=np.zeros(m0.shape), where=m0 != 0)
    return _close(_data(outputs[0]), expected, "the model with NumPy")


def flow(labelling: str, first: bool):
    return functools.partial(_check_flow, labelling, first)


P = "perfusion"
for op, short in (("PASL", "pasl"), ("pCASL", "pcasl")):
    add(f"{P}/{short}/control-first", P, "the control first, no M0 image: 2800", op, ASL, "1", stdout=True, maths=True, fix_expect=flow(op, True))  # fmt: skip
    add(f"{P}/{short}/m0", P, "the label first, an M0 image with zeros: ANTs uses its zeros only and writes NaN there (ANTS-200 to 202)", op, ASL, "0", M0, stdout=True, maths=True, fix_expect=flow(op, False))  # fmt: skip
    add(f"{P}/{short}/one-slice", P, "a series of one slice (-d 3) and an odd number of volumes", op, "{gen:asl-slice}", "1", "{gen:asl-m0-slice}", dim="3", stdout=True, maths=True, fix_expect=flow(op, True))  # fmt: skip
    add(f"{P}/{short}/no-flag", P, "without the flag of the first volume: ANTs aborts", op, ASL, expect="error")  # fmt: skip
add(f"{P}/pasl/odd", P, "an odd number of volumes: the last one has no pair", "PASL", ODD, "1", stdout=True, maths=True, fix_expect=flow("PASL", True))  # fmt: skip
add(f"{P}/pasl/parameter-list", P, "the parameter list of ANTs' help, which ANTs ignores (ANTS-205)", "PASL", ASL, "1", M0, "{tmp}/parameters.txt", files=(("parameters.txt", "TI1 700\n"),), stdout=True, maths=True)  # fmt: skip


def _check_quantified(ti2: float, delay: float, args, outputs, _tmp):
    """ANTS-203: the QUIPSS II model with NumPy, in ml/100 g/min."""
    d, m0 = _data(args[3]), _data(args[4])
    z = np.arange(m0.shape[2])
    factor = 6e6 * 0.9 / (2 * 0.95 * 700 * np.exp(-(ti2 + delay * z) / 1664.0))
    scale = np.divide(factor, m0, out=np.zeros(m0.shape), where=m0 != 0)
    return _close(_data(outputs[0]), d * (scale[..., None] if d.ndim == 4 else scale), "NumPy")


Q = "pasl-quantify"
add(f"{Q}/defaults", Q, "a 4D difference, the help's parameters: ANTs aborts for every image (ANTS-203)", "PASLQuantifyCBF", "{gen:asl-ratio}", M0, expect="error", fix_expect=functools.partial(_check_quantified, 1900.0, 45.0))  # fmt: skip
add(f"{Q}/parameters", Q, "a 3D difference, TI2 and SliceDelay given", "PASLQuantifyCBF", "{gen:asl-ratio-3d}", M0, "TI2=1700", "SliceDelay=20", dim="3", expect="error", fix_expect=functools.partial(_check_quantified, 1700.0, 20.0))  # fmt: skip
add(f"{Q}/unknown-parameter", Q, "a parameter ANTs does not know and ignores (ANTS-205)", "PASLQuantifyCBF", "{gen:asl-ratio}", M0, "TI3=1", expect="error", silent_ok=("ANTS-203", "ANTS-205"))  # fmt: skip

# Known flows (2026-12-24): where ANTs gives nothing to compare with, or something else than the
# model it states, series made by the published equations from a flow that is known, with noise.
PAIRS, NOISE = 100, 2.0


def _true_flow() -> np.ndarray:
    """20 to 80 ml/100 g/min, along the first axis."""
    x = np.linspace(20, 80, SHAPE[0])
    return np.broadcast_to(x[:, None, None], SHAPE)


def _lost(model: str) -> np.ndarray:
    """The label's difference from the control for the true flow, per unit of the equilibrium
    magnetization: PASL as Wong et al. (1998, QUIPSS II), pCASL as Wang et al. (2005)."""
    f = _true_flow() / 6e6 / 0.9  # ml/100 g/min to 1/ms, over lambda
    z = np.arange(SHAPE[2])
    if model == "PASL":
        return 2 * 0.95 * 600.0 * np.exp(-(600.0 + 42.0 * z) / 1650.0) * f
    if model == "pCASL":
        return 2 * 0.85 * 1650.0 * (np.exp(-700 / 1650) - np.exp(-2800 / 1650)) * f
    return 2 * 0.95 * 700.0 * np.exp(-(1900.0 + 45.0 * z) / 1664.0) * f


def _equilibrium() -> np.ndarray:
    return np.random.default_rng(118).uniform(900, 1500, SHAPE)


@builder("asl-truth-m0")
def _(t):
    """The equilibrium image of the series made from a known flow."""
    put_series(_equilibrium(), t)


def _known_series(model: str, seed: int) -> np.ndarray:
    r = np.random.default_rng(seed)
    m0, n = _equilibrium(), 2 * PAIRS
    drift = 1 + 0.003 * np.sin(np.arange(n) * 0.05)
    d = 0.8 * m0[..., None] * drift + r.normal(0, NOISE, (*SHAPE, n))
    d[..., 1::2] -= (m0 * _lost(model))[..., None]
    return d


@builder("asl-truth-pasl")
def _(t):
    """100 pairs of a pulsed labelling made from a known flow, a drift and noise."""
    put_series(_known_series("PASL", 119), t, 2.5)


@builder("asl-truth-pcasl")
def _(t):
    """100 pairs of a pseudo-continuous labelling made from a known flow, a drift and noise."""
    put_series(_known_series("pCASL", 120), t, 4.0)


@builder("asl-truth-difference")
def _(t):
    """100 differences of a pulsed labelling made from a known flow, with noise."""
    r = np.random.default_rng(121)
    d = (_equilibrium() * _lost("QUIPSS"))[..., None]
    put_series(d + r.normal(0, NOISE * 2**0.5, (*SHAPE, PAIRS)), t, 2.5)


def _check_truth(model: str, args, outputs, tmp):
    """The flow found against the flow the series was made from, beside what the noise allows."""
    found = _data(outputs[0])
    # PASLQuantifyCBF gives one flow a difference, in ml/100 g/min; the others their mean in 1/ms.
    found = found.mean(-1) if model == "QUIPSS" else found * 6e6
    true = _true_flow()
    allowed = NOISE * (2 / PAIRS) ** 0.5 / (_equilibrium() * _lost(model)) * true
    error = float(np.sqrt(np.mean((found - true) ** 2)))
    by_noise = float(np.sqrt(np.mean(allowed**2)))
    bias = float(np.mean(found - true))
    ok = error < 1.15 * by_noise and abs(bias) < 4 * by_noise / true.size**0.5
    detail = (
        f"a flow of 20 to 80 ml/100 g/min found with an error of {error:.2f} (the noise alone "
        f"gives {by_noise:.2f}) and a mean {bias:+.3f} beside it"
    )
    theirs = tmp / "ants" / outputs[0].name
    if theirs.exists():
        ratio = float(np.median(_data(theirs) * 6e6 / true))
        detail += f"; ANTs' flow is {ratio:.3g} times the true one"
    return ok, detail, f"{error:.3g}"


KNOWN = "a known flow, 100 pairs with noise"
M0_TRUE = "{gen:asl-truth-m0}"
for op, short in (("PASL", "pasl"), ("pCASL", "pcasl")):
    add(f"{P}/{short}/truth", P, f"{KNOWN} (ANTS-200, ANTS-201)", op, f"{{gen:asl-truth-{short}}}", "1", M0_TRUE, stdout=True, maths=True, fix_expect=functools.partial(_check_truth, op))  # fmt: skip
add(f"{Q}/truth", Q, f"{KNOWN}: ANTs aborts for every image (ANTS-203)", "PASLQuantifyCBF", "{gen:asl-truth-difference}", M0_TRUE, expect="error", fix_expect=functools.partial(_check_truth, "QUIPSS"))  # fmt: skip

R = "transfer-ratio"
add(f"{R}/whole", R, "ratios below 0 and above 1, both images 0 (ANTS-202)", "MTR", M0, "{gen:mt-on}", dim="3")  # fmt: skip
add(f"{R}/mask", R, "with a mask", "MTR", M0, "{gen:mt-on}", "{gen:mt-mask}", dim="3")
add(f"{R}/one-image", R, "one image: nothing is written, exit 0", "MTR", M0, dim="3", expect="error")  # fmt: skip


def _ramp_difference(args, outputs, _tmp):
    """ANTS-197: control and label interpolated linearly at the same times, with NumPy (the label's
    last volume held beyond its end)."""
    d = _data(args[3])
    n = d.shape[3]
    t = np.arange(1, n - 1)

    def at(first):
        own, x = d[..., first::2], (t - first) / 2.0
        x = np.clip(x, 0, own.shape[3] - 1)
        k = np.minimum(x.astype(int), own.shape[3] - 1)
        up = np.minimum(k + 1, own.shape[3] - 1)
        return own[..., k] * (1 - (x - k)) + own[..., up] * (x - k)

    return _close(_data(outputs[0]), at(0) - at(1), "linear interpolation with NumPy", 1e-3)


I = "interpolation-subtraction"  # noqa: E741
W = ("{out:o.nii.gz}", "{out:control.nii.gz}", "{out:label.nii.gz}")
for how in ("linear", "sinc", "bspline"):
    c = image_math(f"{I}/{how}", I, f"{how}: the difference, the control and the label (ANTS-197: ANTs' label stands one TR too late)", "TimeSeriesInterpolationSubtraction", ASL, how, "0", *W[1:], dim="4", outputs=W, maths=True, fix_expect=_ramp_difference if how == "linear" else None)  # fmt: skip
    CASES.append(replace(c, args=(c.args[0], W[0], *c.args[2:])))
add(f"{I}/default", I, "no interpolation named: linear", "TimeSeriesInterpolationSubtraction", ASL)
add(f"{I}/mean", I, "the mean of the differences", "TimeSeriesInterpolationSubtraction", ASL, "bspline", "1", maths=True)  # fmt: skip
add(f"{I}/unknown", I, "an unknown interpolation, linear in ANTs (ANTS-205)", "TimeSeriesInterpolationSubtraction", ASL, "cubic")  # fmt: skip
add(f"{I}/odd", I, "an odd number of volumes: ANTs writes outside its memory (ANTS-198)", "TimeSeriesInterpolationSubtraction", ODD, "linear", expect="error", fix_expect=_ramp_difference)  # fmt: skip
add(f"{I}/control-only", I, "the control series without the label's: ANTs aborts (ANTS-198)", "TimeSeriesInterpolationSubtraction", ASL, "linear", "0", "{tmp}/control.nii.gz", expect="error")  # fmt: skip


def _check_slice_times(rtol: float, args, outputs, _tmp):
    """ANTS-199: the smooth courses' true values at the start of each volume, but near the ends."""
    r = np.random.default_rng(117).uniform(0, 6, SHAPE)
    expected = 100 + 10 * np.sin(np.arange(24) * 2.4 * 0.35 + r[..., None])
    got = _data(outputs[0])
    ok, _, value = _close(got[..., 5:-5], expected[..., 5:-5], "", rtol)
    error, before = (np.abs(x - expected)[..., 5:-5].max() for x in (got, _data(args[3])))
    detail = (
        f"at most {error:.3g} beside the courses' true values of 90 to 110 (before: {before:.3g})"
    )
    return ok, detail, value


K = "slice-timing"
T = "{gen:slice-times}"
for how, extra, rtol in (
    ("linear", ("0.3",), 1e-2),
    ("bspline", ("0.3", "bspline"), 2e-3),
    ("bspline-5", ("0.3", "bspline", "5"), 1e-3),
    ("sinc", ("0.3", "sinc"), 5e-3),
    ("sinc-7", ("0.3", "sinc", "7"), 5e-3),
):
    add(f"{K}/{how}", K, f"{' '.join(extra)}: ANTs writes nothing for any series (ANTS-199)", "SliceTimingCorrection", T, *extra, stdout=True, expect="error", fix_expect=functools.partial(_check_slice_times, rtol))  # fmt: skip
add(f"{K}/default", K, "no delay: the TR over the slices", "SliceTimingCorrection", S, expect="error")  # fmt: skip
add(f"{K}/too-long", K, "slices that do not fit in the TR: ANTs prints the times", "SliceTimingCorrection", T, "0.9", stdout=True, expect="error")  # fmt: skip
