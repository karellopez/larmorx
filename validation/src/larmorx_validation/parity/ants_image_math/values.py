# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations on voxel values and their statistics: ``Byte``, ``WindowImage``,
``SigmoidImage``, ``FlattenImage``, ``Finite``, ``CorruptImage``, ``PValueImage``,
``HistogramMatch``, ``NeighborhoodStats``, ``CorrelationUpdate``, ``PearsonCorrelation``,
``CountVoxelDifference``, ``MinMaxMean``, ``Where``, ``SetOrGetPixel``, ``MajorityVoting``,
``MostLikely`` and ``AverageLabels``."""

from __future__ import annotations

from larmorx_validation.parity import known_results as known
from larmorx_validation.parity.ants_image_math.common import (
    BOLDREF,
    CONSTANT,
    CSF,
    FRACTIONAL,
    GM,
    HEAD,
    HEAD_I16,
    INT32,
    LARGER,
    MASK,
    OPERAND,
    OUTLIERS,
    PROBSEG,
    SERIES,
    SLICE,
    T1_PREP,
    T1_RAW,
    TINY,
    TISSUES,
    WM,
    image_math,
)
from larmorx_validation.parity.ants_programs import AntsCase

ZEROS = "{gen:zeros-uint8}"
HOLES = "{gen:holes-uint8}"
COMPONENTS = "{gen:components-uint8}"
SIGNED_ZEROS = "{gen:signed-zeros-float32}"
MISSING = "{missing:none.nii.gz}"

CASES: list[AntsCase] = []


def add(*args, **kw):
    CASES.append(image_math(*args, **kw))


# --- Byte ---------------------------------------------------------------------------------------
B = "byte"
add(f"{B}/head", B, "the head's range stretched to 0-255, truncated", "Byte", HEAD)
add(f"{B}/int16-scaled", B, "a scaled int16 image", "Byte", HEAD_I16)
add(f"{B}/outliers", B, "negative values and values up to 1e6", "Byte", OUTLIERS)
add(f"{B}/constant", B, "a constant image: every voxel 0", "Byte", CONSTANT)
add(f"{B}/zeros", B, "an image of zeros", "Byte", ZEROS)
add(f"{B}/2d", B, "a 2D image", "Byte", SLICE, dim="2")
add(f"{B}/4d", B, "a 4D series", "Byte", SERIES, dim="4")
add(f"{B}/t1w", B, "a raw T1w", "Byte", T1_RAW)

# --- WindowImage --------------------------------------------------------------------------------
W = "window"
add(f"{W}/head", W, "20-90 mapped to 0-1", "WindowImage", HEAD, "20", "90", "0", "1")
add(f"{W}/int32", W, "large int32 values", "WindowImage", INT32, "-1e8", "3e8", "-5.5", "7")
add(
    f"{W}/empty-window",
    W,
    "a window of one value: values equal to it are NaN (0 / 0)",
    "WindowImage",
    CONSTANT,
    "42",
    "42",
    "0",
    "1",
)
add(f"{W}/2d", W, "a 2D image", "WindowImage", SLICE, "10", "50", "0", "255", dim="2")
add(f"{W}/4d", W, "a 4D series", "WindowImage", SERIES, "10", "50", "0", "255", dim="4")
add(
    f"{W}/reversed",
    W,
    "a window minimum above its maximum",
    "WindowImage",
    HEAD,
    "90",
    "20",
    "0",
    "1",
)
add(
    f"{W}/reversed-output",
    W,
    "an output minimum above its maximum: the contrast turned round",
    "WindowImage",
    HEAD,
    "20",
    "90",
    "1",
    "0",
)
add(
    f"{W}/three-numbers",
    W,
    "three numbers: ANTs throws std::exception",
    "WindowImage",
    HEAD,
    "20",
    "90",
    "0",
    expect="error",
)

# --- SigmoidImage -------------------------------------------------------------------------------
S = "sigmoid"
add(f"{S}/defaults", S, "alpha 1, beta 0", "SigmoidImage", OPERAND)
add(f"{S}/alpha-beta", S, "alpha 12.5, beta 55", "SigmoidImage", HEAD, "12.5", "55")
add(
    f"{S}/negative-alpha",
    S,
    "a negative alpha: a falling sigmoid",
    "SigmoidImage",
    HEAD,
    "-7",
    "40",
)
add(
    f"{S}/zero-alpha",
    S,
    "alpha 0: 0, 1 and NaN where the value is beta",
    "SigmoidImage",
    CONSTANT,
    "0",
    "42",
)
add(f"{S}/2d", S, "a 2D image", "SigmoidImage", SLICE, "10", "50", dim="2")
add(f"{S}/4d", S, "a 4D series", "SigmoidImage", SERIES, "10", "50", dim="4")
add(f"{S}/t1w", S, "a preprocessed T1w", "SigmoidImage", T1_PREP, "60", "300", tier="standard")

# --- FlattenImage -------------------------------------------------------------------------------
F = "flatten"
add(f"{F}/half", F, "values above half the maximum", "FlattenImage", HEAD, "0.5")
add(f"{F}/default", F, "no fraction: 1, the image itself", "FlattenImage", HEAD)
add(f"{F}/outliers", F, "outliers, a tenth of the maximum", "FlattenImage", OUTLIERS, "0.1")
add(f"{F}/negative-fraction", F, "a negative fraction", "FlattenImage", HEAD, "-0.25")
add(f"{F}/2d", F, "a 2D image", "FlattenImage", SLICE, "0.3", dim="2")
add(f"{F}/4d", F, "a 4D series", "FlattenImage", SERIES, "0.3", dim="4")

# --- Finite -------------------------------------------------------------------------------------
N = "finite"
add(f"{N}/outliers", N, "NaN and -inf (ITK's NIfTI reader makes them 0 first)", "Finite", OUTLIERS)
add(f"{N}/replacement", N, "a replacement value, which ANTs ignores", "Finite", OUTLIERS, "7")
add(f"{N}/2d", N, "a 2D image", "Finite", SLICE, dim="2")
add(f"{N}/4d", N, "a 4D series", "Finite", SERIES, dim="4")

# --- CorruptImage -------------------------------------------------------------------------------
K = "corrupt"
add(
    f"{K}/defaults",
    K,
    "noise 1, smoothing 1 (rand() is never seeded: the same noise in every run)",
    "CorruptImage",
    HEAD,
)
add(
    f"{K}/noise-only",
    K,
    "noise 25, no smoothing: the image read is written",
    "CorruptImage",
    HEAD,
    "25",
    "0",
)
add(
    f"{K}/smoothing",
    K,
    "noise 10, a variance of 2.5 voxels squared",
    "CorruptImage",
    HEAD,
    "10",
    "2.5",
)
add(
    f"{K}/large-variance",
    K,
    "a variance of 800 voxels squared: ITK's kernel is NaN (ANTS-14)",
    "CorruptImage",
    HEAD,
    "10",
    "800",
)
add(f"{K}/2d", K, "a 2D image", "CorruptImage", SLICE, "5", "1", dim="2")
add(f"{K}/4d", K, "a 4D series, smoothed along time too", "CorruptImage", SERIES, "5", "1", dim="4")

# --- PValueImage --------------------------------------------------------------------------------
P = "p-value"
TMAP = "{gen:t-values}"
for dof in ("1", "2", "7", "19", "20", "21", "120", "100000"):
    add(
        f"{P}/dof-{dof}",
        P,
        f"t values from -45 to 45, {dof} degrees of freedom",
        "PValueImage",
        TMAP,
        dof,
        fix_expect=known.expect_p_values(float(dof)),
    )
add(f"{P}/default", P, "no degrees of freedom given: 1", "PValueImage", TMAP)
add(
    f"{P}/dof-0",
    P,
    "0 degrees of freedom: a step (refused by default)",
    "PValueImage",
    TMAP,
    "0",
)
add(f"{P}/2d", P, "a 2D image", "PValueImage", SLICE, "12", dim="2")
add(f"{P}/4d", P, "a 4D series", "PValueImage", SERIES, "12", dim="4")

# --- HistogramMatch -----------------------------------------------------------------------------
H = "histogram-match"
add(f"{H}/defaults", H, "255 bins, 64 points", "HistogramMatch", HEAD, HEAD_I16)
add(f"{H}/bins-points", H, "32 bins, 5 points", "HistogramMatch", HEAD, OUTLIERS, "32", "5")
add(
    f"{H}/at-mean",
    H,
    "only values above the mean",
    "HistogramMatch",
    HEAD,
    HEAD_I16,
    "128",
    "20",
    "1",
)
add(f"{H}/other-grid", H, "a reference of another size", "HistogramMatch", HEAD, LARGER, "64", "10")
add(f"{H}/constant-source", H, "a constant source", "HistogramMatch", CONSTANT, HEAD)
add(f"{H}/constant-reference", H, "a constant reference", "HistogramMatch", HEAD, CONSTANT)
add(f"{H}/no-points", H, "0 match points", "HistogramMatch", HEAD, OUTLIERS, "32", "0")
add(f"{H}/2d", H, "2D images", "HistogramMatch", SLICE, SLICE, "16", "7", dim="2")
add(f"{H}/4d", H, "4D series", "HistogramMatch", SERIES, SERIES, "16", "7", dim="4")
add(
    f"{H}/t1w",
    H,
    "a raw T1w to a preprocessed one",
    "HistogramMatch",
    T1_RAW,
    T1_PREP,
    "1024",
    "7",
    "1",
    tier="standard",
)

# --- NeighborhoodStats --------------------------------------------------------------------------
Q = "neighborhood-stats"
for k, name in enumerate(
    ("mean", "minimum", "maximum", "variance", "sigma", "skewness", "kurtosis", "entropy")
):
    add(f"{Q}/{name}", Q, f"the {name} in a radius of 1", "NeighborhoodStats", HEAD, str(k), "1")
    add(
        f"{Q}/{name}-tissues",
        Q,
        f"the {name} of labels in a radius of 2",
        "NeighborhoodStats",
        TISSUES,
        str(k),
        "2",
    )
add(
    f"{Q}/radius-0",
    Q,
    "radius 0: the variance of one value is NaN",
    "NeighborhoodStats",
    HEAD,
    "3",
    "0",
)
add(f"{Q}/radius-0-skewness", Q, "radius 0: skewness 0", "NeighborhoodStats", HEAD, "5", "0")
add(f"{Q}/constant", Q, "a constant image: kurtosis 0", "NeighborhoodStats", CONSTANT, "6", "1")
add(f"{Q}/large-radius", Q, "a radius of 5 on a 4-voxel cube", "NeighborhoodStats", TINY, "7", "5")
add(f"{Q}/2d", Q, "a 2D image", "NeighborhoodStats", SLICE, "4", "3", dim="2")
add(
    f"{Q}/4d",
    Q,
    "a 4D series: neighbours along time too",
    "NeighborhoodStats",
    SERIES,
    "5",
    "1",
    dim="4",
)
add(
    f"{Q}/unknown",
    Q,
    "statistic 9: 'Unrecognized option', exit 0 and nothing written",
    "NeighborhoodStats",
    TINY,
    "9",
    "1",
    expect="error",
)
add(
    f"{Q}/no-radius",
    Q,
    "no radius: ANTs reads past the arguments",
    "NeighborhoodStats",
    TINY,
    "1",
    expect="error",
)
add(
    f"{Q}/boldref",
    Q,
    "entropy of a boldref in a radius of 2",
    "NeighborhoodStats",
    BOLDREF,
    "7",
    "2",
)

# --- CorrelationUpdate --------------------------------------------------------------------------
U = "correlation-update"
add(f"{U}/defaults", U, "radius 2", "CorrelationUpdate", HEAD, HEAD_I16)
add(f"{U}/radius-1", U, "radius 1, an operand with zeros", "CorrelationUpdate", HEAD, OPERAND, "1")
add(f"{U}/radius-0", U, "radius 0: 0 everywhere", "CorrelationUpdate", HEAD, OPERAND, "0")
add(
    f"{U}/too-large",
    U,
    "a radius larger than the image: nothing changes",
    "CorrelationUpdate",
    TINY,
    TINY,
    "3",
)
add(
    f"{U}/larger-second",
    U,
    "a larger second image, read at the first's indices",
    "CorrelationUpdate",
    HEAD,
    LARGER,
    "1",
)
add(f"{U}/2d", U, "2D images", "CorrelationUpdate", SLICE, SLICE, "2", dim="2")
add(f"{U}/4d", U, "4D series", "CorrelationUpdate", SERIES, SERIES, "1", dim="4")
add(
    f"{U}/one-image",
    U,
    "one image: nothing is written, exit 0",
    "CorrelationUpdate",
    HEAD,
    expect="error",
)

# --- PearsonCorrelation -------------------------------------------------------------------------
R = "pearson"
printed = {"outputs": (), "stdout": True}
add(f"{R}/pair", R, "two images", "PearsonCorrelation", HEAD, HEAD_I16, **printed)
add(f"{R}/masked", R, "inside a mask", "PearsonCorrelation", HEAD, HEAD_I16, MASK, **printed)
add(f"{R}/itself", R, "an image and itself", "PearsonCorrelation", HEAD, HEAD, **printed)
add(
    f"{R}/empty-mask",
    R,
    "an empty mask: -nan",
    "PearsonCorrelation",
    HEAD,
    HEAD_I16,
    ZEROS,
    **printed,
)
add(f"{R}/constant", R, "a constant image", "PearsonCorrelation", HEAD, CONSTANT, **printed)
add(f"{R}/larger-second", R, "a larger second image", "PearsonCorrelation", HEAD, LARGER, **printed)
add(f"{R}/2d", R, "2D images", "PearsonCorrelation", SLICE, SLICE, dim="2", **printed)
add(f"{R}/4d", R, "4D series", "PearsonCorrelation", SERIES, SERIES, dim="4", **printed)
add(
    f"{R}/probability-maps",
    R,
    "real grey- and white-matter maps",
    "PearsonCorrelation",
    GM,
    WM,
    tier="standard",
    **printed,
)

# --- CountVoxelDifference -----------------------------------------------------------------------
V = "count-voxel-difference"


def text(*args, **kw):
    """A case whose output is a text file."""
    c = image_math(*args, outputs=("{out:o.txt}",), **kw)
    CASES.append(AntsCase(**{**c.__dict__, "args": (c.args[0], "{out:o.txt}", *c.args[2:])}))


text(f"{V}/mask", V, "inside a mask", "CountVoxelDifference", HEAD, HEAD_I16, MASK)
text(f"{V}/empty-mask", V, "an empty mask: zeros", "CountVoxelDifference", HEAD, HEAD_I16, ZEROS)
text(f"{V}/2d", V, "2D images", "CountVoxelDifference", SLICE, SLICE, SLICE, dim="2")
text(f"{V}/4d", V, "4D series", "CountVoxelDifference", SERIES, SERIES, SERIES, dim="4")
text(
    f"{V}/no-mask",
    V,
    "no mask: ANTs uses a null image",
    "CountVoxelDifference",
    HEAD,
    HEAD_I16,
    expect="error",
)

# --- MinMaxMean, Where, SetOrGetPixel -----------------------------------------------------------
M = "min-max-mean"
silent = {"outputs": (), "stdout": True}
add(f"{M}/head", M, "computed and not printed", "MinMaxMean", HEAD, **silent)
add(f"{M}/2d", M, "a 2D image", "MinMaxMean", SLICE, dim="2", **silent)
add(f"{M}/4d", M, "a 4D series", "MinMaxMean", SERIES, dim="4", **silent)
add(
    f"{M}/zeros",
    M,
    "an image of zeros: ITK throws (a total mass of 0)",
    "MinMaxMean",
    ZEROS,
    expect="error",
    outputs=("{out}",),
)
E = "where"
add(f"{E}/value", E, "the voxels of value 3", "Where", TISSUES, "3", **silent)
add(
    f"{E}/mask-tolerance",
    E,
    "inside a mask, within 0.5",
    "Where",
    HEAD,
    "60",
    MASK,
    "0.5",
    **silent,
)
add(f"{E}/2d", E, "a 2D image", "Where", SLICE, "0", dim="2", **silent)
add(f"{E}/4d", E, "a 4D series", "Where", SERIES, "50", "", "0.01", dim="4", **silent)
G = "set-or-get-pixel"
add(f"{G}/set", G, "one voxel set", "SetOrGetPixel", HEAD, "1.5e3", "3", "4", "5")
add(f"{G}/set-2d", G, "one voxel set in 2D", "SetOrGetPixel", SLICE, "-7", "3", "4", dim="2")
add(
    f"{G}/fractional-index",
    G,
    "a fractional index is truncated",
    "SetOrGetPixel",
    HEAD,
    "9",
    "3.9",
    "4.2",
    "-0.5",
)
add(
    f"{G}/physical",
    G,
    "a position in mm (an oblique grid)",
    "SetOrGetPixel",
    HEAD,
    "9",
    "4.4",
    "-3.1",
    "2.6",
    "1",
)
add(
    f"{G}/physical-2d",
    G,
    "a position in mm in 2D",
    "SetOrGetPixel",
    SLICE,
    "9",
    "-4.4",
    "-7.1",
    "1",
    dim="2",
)
add(f"{G}/get", G, "Get prints nothing", "SetOrGetPixel", HEAD, "Get", "3", "4", "5", **silent)
add(
    f"{G}/outside",
    G,
    "a voxel outside the image: nothing is written, exit 0",
    "SetOrGetPixel",
    HEAD,
    "1",
    "300",
    "4",
    "5",
    expect="error",
)
add(
    f"{G}/negative",
    G,
    "a negative index",
    "SetOrGetPixel",
    HEAD,
    "1",
    "-1",
    "4",
    "5",
    expect="error",
)
add(
    f"{G}/4d",
    G,
    "it exists in 2D and 3D only",
    "SetOrGetPixel",
    SERIES,
    "1",
    "1",
    "1",
    "1",
    "1",
    dim="4",
    expect="error",
)

# --- MajorityVoting -----------------------------------------------------------------------------
J = "majority-voting"
L1, L2, L3 = ("{gen:labels-" + k + "}" for k in ("a", "b", "c"))
add(f"{J}/three", J, "three label images", "MajorityVoting", L1, L2, L3)
add(f"{J}/ties", J, "two images: every disagreement is a tie", "MajorityVoting", L1, L2)
add(f"{J}/four", J, "four images", "MajorityVoting", L3, L1, L2, TISSUES)
add(f"{J}/2d", J, "2D images", "MajorityVoting", SLICE, SLICE, dim="2")
add(f"{J}/4d", J, "4D images", "MajorityVoting", SERIES, SERIES, dim="4")
add(
    f"{J}/fraction",
    J,
    "a fraction of 0.9: other voxels 0, marked in a second image",
    "MajorityVoting",
    "0.9",
    L1,
    L2,
    L3,
    outputs=("{out}", "{out:out_Mask.nii.gz}"),
)
add(
    f"{J}/one-image",
    J,
    "one image: nothing is written, exit 0",
    "MajorityVoting",
    L1,
    expect="error",
)
add(f"{J}/negative-label", J, "a negative label", "MajorityVoting", INT32, INT32, expect="error")
CASES.append(
    AntsCase(
        f"{J}/fraction-nii",
        J,
        "a fraction with an uncompressed output: ANTs names the mask ou_Maskt.nii",
        "ImageMath",
        ("3", "{out:out.nii}", "MajorityVoting", "0.6", L1, L2, L3),
        outputs=("{out:out.nii}",),
        silent_ok=("ANTS-168",),
    )
)

# --- MostLikely ---------------------------------------------------------------------------------
Y = "most-likely"
add(
    f"{Y}/three",
    Y,
    "three probability maps above 0.2",
    "MostLikely",
    "0.2",
    PROBSEG,
    FRACTIONAL,
    "{gen:fractional-b}",
)
add(f"{Y}/zero-threshold", Y, "a threshold of 0", "MostLikely", "0", FRACTIONAL, PROBSEG)
add(
    f"{Y}/negative-threshold",
    Y,
    "a negative threshold: values must still be above 0",
    "MostLikely",
    "-50",
    OPERAND,
    HEAD,
)
add(f"{Y}/2d", Y, "2D images", "MostLikely", "10", SLICE, SLICE, dim="2")
add(f"{Y}/4d", Y, "4D images", "MostLikely", "10", SERIES, dim="4")
add(f"{Y}/tissues", Y, "real tissue maps", "MostLikely", "0.3", GM, WM, CSF, tier="standard")
add(
    f"{Y}/no-image",
    Y,
    "a threshold alone: ITK cannot write an empty image",
    "MostLikely",
    "0.2",
    expect="error",
)

# --- AverageLabels ------------------------------------------------------------------------------
A = "average-labels"
add(
    f"{A}/three",
    A,
    "label images: ANTs crashes at the first label",
    "AverageLabels",
    L1,
    L2,
    L3,
    outputs=("{out:out0001.nii.gz}",),
    expect="error",
    fix_expect=known.expect_shares,
)
add(
    f"{A}/no-label",
    A,
    "images without a label: nothing to write",
    "AverageLabels",
    ZEROS,
    ZEROS,
    **silent,
)
add(
    f"{A}/2d",
    A,
    "2D images",
    "AverageLabels",
    SLICE,
    SLICE,
    dim="2",
    outputs=("{out:out0001.nii.gz}",),
    expect="error",
)

# --- the images' own failures -------------------------------------------------------------------
add("values/missing-input", "dispatch", "a missing image", "Byte", MISSING, expect="error")
