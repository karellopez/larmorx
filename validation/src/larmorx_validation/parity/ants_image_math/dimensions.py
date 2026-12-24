# SPDX-License-Identifier: Apache-2.0
"""ImageMath's first operations in 2D and 4D: one case for each dimension in which the other
modules only use them in 3D (the completeness table, docs/completeness/ants.md, names them)."""

from __future__ import annotations

from larmorx_validation.parity.ants_image_math.arithmetic import POWF
from larmorx_validation.parity.ants_image_math.common import SERIES, SLICE, image_math
from larmorx_validation.parity.ants_programs import AntsCase

C = "dimensions"
SHORT_SERIES = "{gen:series-4d-operand}"
SLICE_OPERAND = "{gen:slice-2d-operand}"

#: operation -> its operands after the first image, in 2D and in 4D
OPERATIONS: dict[str, tuple[str, ...]] = {
    "+": ("{b}",),
    "-": ("{b}",),
    "/": ("{b}",),
    "^": ("2",),
    "exp": ("0.01",),
    "max": ("{b}",),
    "abs": (),
    "addtozero": ("{b}",),
    "overadd": ("{b}",),
    "total": ("{b}",),
    "mean": ("{b}",),
    "vtotal": ("{b}",),
    "Decision": ("7",),
    "Neg": (),
    "Normalize": (),
    "ThresholdAtMean": ("0.9",),
    "RescaleImage": ("-1", "1"),
    "ReplaceVoxelValue": ("10", "20", "3"),
}

CASES: list[AntsCase] = [
    image_math(
        f"{C}/{operation}-{dim}d",
        C,
        f"{operation} in {dim}D",
        operation,
        image,
        *(operand if o == "{b}" else o for o in operands),
        dim=dim,
        stdout=operation in ("total", "mean"),
        **({"tolerance_ulps": 1, "reason": POWF} if operation == "^" else {}),
    )
    for operation, operands in OPERATIONS.items()
    for dim, image, operand in (("2", SLICE, SLICE_OPERAND), ("4", SERIES, SHORT_SERIES))
]
