# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations on image grids and headers: ``mresample``, ``ExtractSlice``,
``SetTimeSpacing``, ``ClosestSimplifiedHeaderMatrix``, ``CoordinateComponentImages``,
``MakeImage``, ``stack``, ``stack2``, ``TileImages``, ``TriPlanarView``, ``Project``,
``Translate``, ``CenterImage2inImage1``, ``ReplicateImage``, ``ShiftImageSlicesInTime``,
``ConvertVectorToImage`` and ``ConvertImageToFile``."""

from __future__ import annotations

from dataclasses import replace

from larmorx_validation.parity import known_results as known
from larmorx_validation.parity.ants_image_math.common import (
    BOLD_4D,
    HEAD,
    HEAD_I16,
    LARGER,
    LAS,
    MASK,
    MNI_2MM,
    NEG_PIXDIM,
    OUTLIERS,
    PROBSEG,
    SERIES,
    SLICE,
    T1_RAW,
    TINY,
    image_math,
)
from larmorx_validation.parity.ants_programs import AntsCase

ZEROS = "{gen:zeros-uint8}"
OBLIQUE = "{gen:oblique-45}"
SLICE_B = "{gen:slice-2d-small}"
SLICE_C = "{gen:slice-2d-wide}"
SERIES_B = "{gen:series-4d-short}"
TURNED = "{gen:head-turned}"
SAGITTAL = "{gen:sagittal-float32}"

CASES: list[AntsCase] = []


def add(*args, **kw):
    CASES.append(image_math(*args, **kw))


def named(output: str, *args, **kw):
    """A case whose output has a name of its own (a prefix, a text file)."""
    c = image_math(*args, **kw)
    CASES.append(replace(c, args=(c.args[0], output, *c.args[2:])))


silent = {"outputs": (), "stdout": True}

# --- mresample ----------------------------------------------------------------------------------
M = "mresample"
add(
    f"{M}/larger-to-head",
    M,
    "an image of another size stretched over the head's extent",
    "mresample",
    HEAD,
    LARGER,
)
add(f"{M}/same-grid", M, "an image of the same size", "mresample", HEAD, OUTLIERS)
add(
    f"{M}/tiny-to-series",
    M,
    "4D: a series resampled to itself (ITK's floor, ITK-01)",
    "mresample",
    SERIES,
    SERIES_B,
    dim="4",
)
add(f"{M}/2d", M, "2D images", "mresample", SLICE, SLICE_B, dim="2")
add(f"{M}/number", M, "a number: an image of zeros", "mresample", HEAD, "2")

# --- ExtractSlice -------------------------------------------------------------------------------
E = "extract-slice"
add(f"{E}/first", E, "slice 0 of an oblique volume", "ExtractSlice", HEAD, "0")
add(f"{E}/middle", E, "slice 13", "ExtractSlice", HEAD_I16, "13")
add(f"{E}/volume", E, "a volume of a 4D series", "ExtractSlice", SERIES, "3", dim="4")
add(f"{E}/row", E, "a row of a 2D image: a 1D image", "ExtractSlice", SLICE, "5", dim="2")
for name, image in (("reversed", "{gen:slice-2d-reversed}"), ("reversed-x", "{gen:slice-2d-left}")):
    add(
        f"{E}/row-{name}",
        E,
        "a row of a 2D image whose first axis runs to the left: the unused direction of the 1D "
        "image stays +0",
        "ExtractSlice",
        image,
        "5",
        dim="2",
    )
add(f"{E}/las", E, "a left-handed grid", "ExtractSlice", LAS, "2")
add(
    f"{E}/sagittal",
    E,
    "a sagittal volume: the slice's direction is singular, ITK throws",
    "ExtractSlice",
    SAGITTAL,
    "2",
    expect="error",
)
add(
    f"{E}/beyond",
    E,
    "a slice beyond the last: nothing is written, exit 0",
    "ExtractSlice",
    HEAD,
    "28",
    expect="error",
)
add(f"{E}/negative", E, "slice -1", "ExtractSlice", HEAD, "-1", expect="error")
add(
    f"{E}/bold",
    E,
    "a volume of a real BOLD series",
    "ExtractSlice",
    BOLD_4D,
    "100",
    dim="4",
    tier="standard",
)

# --- SetTimeSpacing -----------------------------------------------------------------------------
S = "set-time-spacing"
add(f"{S}/series", S, "a TR of 0.8 s", "SetTimeSpacing", SERIES, "0.8", dim="4")
add(f"{S}/default", S, "no spacing: 1", "SetTimeSpacing", SERIES, dim="4")
add(f"{S}/3d", S, "3D: the slice thickness", "SetTimeSpacing", HEAD, "3.3")
add(f"{S}/2d", S, "a 2D image", "SetTimeSpacing", SLICE, "2", dim="2")
add(
    f"{S}/zero",
    S,
    "a spacing of 0: ITK throws",
    "SetTimeSpacing",
    SERIES,
    "0",
    dim="4",
    expect="error",
)
add(
    f"{S}/negative",
    S,
    "a negative spacing: ITK throws",
    "SetTimeSpacing",
    SERIES,
    "-2",
    dim="4",
    expect="error",
)

# --- ClosestSimplifiedHeaderMatrix --------------------------------------------------------------
H = "simplified-header"
add(
    f"{H}/oblique",
    H,
    "an oblique head: the nearest axes, the origin at two decimals",
    "ClosestSimplifiedHeaderMatrix",
    HEAD,
)
add(
    f"{H}/45-degrees",
    H,
    "a rotation of 45 degrees: four elements round to 1 or -1, no direction",
    "ClosestSimplifiedHeaderMatrix",
    OBLIQUE,
)
add(f"{H}/negative-pixdim", H, "a flipped axis", "ClosestSimplifiedHeaderMatrix", NEG_PIXDIM)
add(f"{H}/sagittal", H, "a sagittal volume", "ClosestSimplifiedHeaderMatrix", SAGITTAL)
add(f"{H}/4d", H, "a 4D series", "ClosestSimplifiedHeaderMatrix", SERIES, dim="4")
add(f"{H}/2d", H, "a 2D image", "ClosestSimplifiedHeaderMatrix", SLICE, dim="2")

# --- CoordinateComponentImages ------------------------------------------------------------------
C = "coordinates"
for name, image, dim in (("head", HEAD, 3), ("series", SERIES, 4), ("slice", SLICE, 2)):
    named(
        "{out:c}",
        f"{C}/{name}",
        C,
        f"the coordinates of a {dim}D image, one image per axis",
        "CoordinateComponentImages",
        image,
        dim=str(dim),
        outputs=tuple(f"{{out:c{k}.nii.gz}}" for k in range(dim)),
    )

# --- MakeImage ----------------------------------------------------------------------------------
K = "make-image"
add(f"{K}/3d", K, "10 x 11 x 12 zeros", "MakeImage", "10", "11", "12")
add(f"{K}/2d", K, "10 x 11 zeros", "MakeImage", "10", "11", dim="2")
add(f"{K}/4d", K, "4D zeros", "MakeImage", "5", "4", "3", "2", dim="4")
add(
    f"{K}/missing-size",
    K,
    "two sizes in 3D: the third is 0",
    "MakeImage",
    "10",
    "11",
    expect="error",
)

# --- stack, stack2 ------------------------------------------------------------------------------
T = "stack"
add(f"{T}/3d", T, "three volumes along z", "stack", HEAD, HEAD, HEAD)
add(f"{T}/4d", T, "two series of different lengths", "stack", SERIES, SERIES_B, dim="4")
add(f"{T}/2d", T, "two 2D images", "stack", SLICE, SLICE, dim="2")
add(f"{T}/one", T, "one image", "stack", HEAD)
add(
    f"{T}/other-grid",
    T,
    "another grid: nothing is written, exit 0",
    "stack",
    HEAD,
    LARGER,
    expect="error",
)
add(
    f"{T}/other-direction",
    T,
    "another direction: nothing is written, exit 0",
    "stack",
    HEAD,
    TURNED,
    expect="error",
)
U = "stack2"
add(f"{U}/3d", U, "two volumes: the output's direction is the identity", "stack2", HEAD, HEAD_I16)
add(
    f"{U}/different-sizes",
    U,
    "a larger second image: each at the start of the axes",
    "stack2",
    HEAD,
    LARGER,
)
add(f"{U}/4d", U, "two series", "stack2", SERIES, SERIES_B, dim="4")
add(f"{U}/2d", U, "two 2D images of different sizes", "stack2", SLICE, SLICE_B, dim="2")
add(f"{U}/one-image", U, "one image: ANTs reads past its arguments", "stack2", HEAD, expect="error")

# --- TileImages ---------------------------------------------------------------------------------
I = "tile"  # noqa: E741
add(
    f"{I}/same-size",
    I,
    "five images in two columns",
    "TileImages",
    "2",
    SLICE,
    SLICE,
    SLICE,
    SLICE,
    SLICE,
    dim="2",
    stdout=True,
)
add(
    f"{I}/different-sizes",
    I,
    "images of different sizes: tiles by the last one's",
    "TileImages",
    "2",
    SLICE,
    SLICE_C,
    SLICE_B,
    dim="2",
    stdout=True,
)
add(
    f"{I}/largest-last",
    I,
    "the largest image last",
    "TileImages",
    "3",
    SLICE_B,
    SLICE,
    SLICE_C,
    dim="2",
    stdout=True,
)
add(f"{I}/no-columns", I, "0 columns", "TileImages", "0", SLICE, dim="2", expect="error")
add(f"{I}/no-image", I, "no image", "TileImages", "2", dim="2", expect="error")

# --- TriPlanarView ------------------------------------------------------------------------------
P = "tri-planar"
add(
    f"{P}/defaults",
    P,
    "the middle slices, a tenth of the grey levels cut at each end",
    "TriPlanarView",
    HEAD,
)
add(
    f"{P}/options",
    P,
    "0.02 and 0.3 cut, slices 10, 11 and 12",
    "TriPlanarView",
    HEAD,
    "0.02",
    "0.3",
    "10",
    "11",
    "12",
)
add(
    f"{P}/slices-outside",
    P,
    "slices beyond the image: an empty panel",
    "TriPlanarView",
    HEAD,
    "0",
    "0",
    "100",
    "11",
    "-1",
)
add(f"{P}/crossed-clamps", P, "clamps that cross", "TriPlanarView", HEAD, "0.8", "0.7")
add(f"{P}/4d", P, "a series: its last volume", "TriPlanarView", SERIES, dim="4")
add(f"{P}/template", P, "the MNI template at 2 mm", "TriPlanarView", MNI_2MM)

# --- Project ------------------------------------------------------------------------------------
J = "project"
for axis in range(3):
    for which, what in enumerate(("sum", "maximum", "minimum")):
        add(
            f"{J}/{what}-{axis}",
            J,
            f"the {what} along axis {axis}",
            "Project",
            HEAD,
            str(axis),
            str(which),
            fix_expect=known.expect_projected_origin(axis),
        )
add(f"{J}/4d", J, "the maximum over time", "Project", SERIES, "3", "1", dim="4")
add(f"{J}/2d", J, "the sum of a 2D image's rows", "Project", SLICE, "1", "0", dim="2")
add(f"{J}/negative-values", J, "the maximum of negative values", "Project", OUTLIERS, "2", "1")
add(
    f"{J}/unknown",
    J,
    "projection 3: nothing is written, exit 0",
    "Project",
    HEAD,
    "2",
    "3",
    **silent,
)
add(
    f"{J}/no-axis", J, "axis 3 of a 3D image: ITK throws", "Project", HEAD, "3", "0", expect="error"
)
add(f"{J}/t1w", J, "the maximum of a raw T1w along z", "Project", T1_RAW, "2", "1")

# --- Translate ----------------------------------------------------------------------------------
R = "translate"
add(f"{R}/3d", R, "3.7, -2.2 and 5 mm on an oblique grid", "Translate", HEAD, "3.7", "-2.2", "5")
add(f"{R}/zero", R, "no translation", "Translate", HEAD, "0", "0", "0")
add(
    f"{R}/axis-aligned", R, "along one axis of an aligned grid", "Translate", PROBSEG, "1", "0", "0"
)
add(f"{R}/2d", R, "a 2D image", "Translate", SLICE, "2.5", "-1.5", dim="2")
add(f"{R}/4d", R, "a 4D series, in time too", "Translate", SERIES, "1", "2", "-1", "0.5", dim="4")
add(f"{R}/beyond", R, "beyond the image: zeros", "Translate", HEAD, "1000", "0", "0")
add(
    f"{R}/two-numbers",
    R,
    "two numbers in 3D: ANTs reads past its arguments",
    "Translate",
    HEAD,
    "1",
    "2",
    expect="error",
)
add(
    f"{R}/one-number",
    R,
    "one number in 3D: nothing is written, exit 0",
    "Translate",
    HEAD,
    "1",
    expect="error",
)

# --- CenterImage2inImage1 -----------------------------------------------------------------------
Q = "center"
add(f"{Q}/head", Q, "a head centred on a larger grid", "CenterImage2inImage1", LARGER, HEAD)
add(
    f"{Q}/finer",
    Q,
    "onto a finer grid: gaps between the voxels",
    "CenterImage2inImage1",
    HEAD,
    LARGER,
)
add(f"{Q}/2d", Q, "2D images", "CenterImage2inImage1", SLICE, SLICE_C, dim="2")
add(f"{Q}/4d", Q, "4D series", "CenterImage2inImage1", SERIES, SERIES_B, dim="4")
add(f"{Q}/empty", Q, "an image of zeros has no centre: zeros", "CenterImage2inImage1", HEAD, ZEROS)

# --- ReplicateImage -----------------------------------------------------------------------------
L = "replicate"
add(f"{L}/3d", L, "a volume 4 times, a TR of 2.5 s", "ReplicateImage", HEAD, "4", "2.5", "0.5")
add(f"{L}/2d", L, "a 2D image to 3D", "ReplicateImage", SLICE, "3", "1.5", "-2", dim="2")
add(f"{L}/4d", L, "a series to 5D", "ReplicateImage", SERIES, "2", "3", "1", dim="4")
add(
    f"{L}/two-numbers",
    L,
    "no origin: ANTs reads past its arguments",
    "ReplicateImage",
    HEAD,
    "4",
    "2.5",
    expect="error",
)
add(
    f"{L}/one-number",
    L,
    "one number: nothing is written, exit 0",
    "ReplicateImage",
    HEAD,
    "4",
    expect="error",
)
add(
    f"{L}/zero-spacing",
    L,
    "a spacing of 0: ITK throws",
    "ReplicateImage",
    HEAD,
    "4",
    "0",
    "0",
    expect="error",
)

# --- ShiftImageSlicesInTime ---------------------------------------------------------------------
W = "shift-slices"
add(f"{W}/default", W, "one volume later", "ShiftImageSlicesInTime", SERIES, dim="4")
add(f"{W}/axis", W, "7 voxels along y", "ShiftImageSlicesInTime", HEAD, "7", "1")
add(
    f"{W}/more-than-once",
    W,
    "a shift longer than the axis",
    "ShiftImageSlicesInTime",
    HEAD,
    "65",
    "0",
)
add(
    f"{W}/negative",
    W,
    "-1: ANTs shifts by 4294967295 modulo the axis",
    "ShiftImageSlicesInTime",
    SERIES,
    "-1",
    dim="4",
    fix_expect=known.expect_shift(-1, 3),
)
add(
    f"{W}/negative-power-of-two",
    W,
    "-1 on an axis of 32: the same either way",
    "ShiftImageSlicesInTime",
    HEAD,
    "-1",
    "0",
)
add(f"{W}/2d", W, "a 2D image", "ShiftImageSlicesInTime", SLICE, "3", dim="2")

# --- ConvertVectorToImage, ConvertImageToFile ---------------------------------------------------
V = "vector-to-image"
add(
    f"{V}/mask",
    V,
    "a 2D image's values in a mask",
    "ConvertVectorToImage",
    "{gen:small-mask}",
    SLICE,
)
add(f"{V}/2d", V, "2D", "ConvertVectorToImage", SLICE_B, SLICE, dim="2")
add(f"{V}/4d", V, "4D", "ConvertVectorToImage", "{gen:small-mask-4d}", SLICE, dim="4")
F = "image-to-file"
text = {"outputs": ("{out:o.txt}",)}
named(
    "{out:o.txt}",
    f"{F}/mask",
    F,
    "the values in a mask",
    "ConvertImageToFile",
    HEAD,
    "{gen:small-mask}",
    **text,
)
named(
    "{out:o.txt}",
    f"{F}/outliers",
    F,
    "large, negative and small values",
    "ConvertImageToFile",
    OUTLIERS,
    MASK,
    **text,
)
named("{out:o.txt}", f"{F}/2d", F, "2D", "ConvertImageToFile", SLICE, SLICE, dim="2", **text)
named(
    "{out:o.txt}",
    f"{F}/4d",
    F,
    "4D",
    "ConvertImageToFile",
    SERIES,
    "{gen:small-mask-4d}",
    dim="4",
    **text,
)
named(
    "{out:o.txt}",
    f"{F}/no-mask",
    F,
    "without its optional mask ANTs crashes",
    "ConvertImageToFile",
    TINY,
    expect="error",
    **text,
)
