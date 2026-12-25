# SPDX-License-Identifier: Apache-2.0
"""ITK's image formats beside NIfTI: random images (every geometry, type and content the other tools
draw) written by ImageMath into a random format, floats or 8-bit integers, with ITK's dictionary
of the input or without; the written files are compared byte for byte, compressed parts opened."""

from __future__ import annotations

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, required
from larmorx_validation.difftest.tools import _ants

#: Ending -> the dimensions ANTs writes it in without leaving memory in the file (ITK-131).
ENDINGS = {
    ".mha": (2, 3, 4),
    ".mhd": (2, 3, 4),
    ".nrrd": (2, 3, 4),
    ".nhdr": (2, 3, 4),
    ".vtk": (2, 3, 4),
    ".gipl": (2, 3, 4),
    ".gipl.gz": (2, 3),
    ".mgh": (3,),
    ".mgz": (3,),
    ".mrc": (2, 3, 4),
    ".spr": (2, 3, 4),
    ".h5": (2, 3, 4),
    ".nia": (2, 3, 4),
    ".tif": (2, 3, 4),
    ".png": (2, 3),
    ".jpg": (2, 3),
    ".bmp": (2, 3),
    ".pic": (2, 3, 4),
    ".lsm": (2, 3),
    ".mnc": (2, 3),
    ".j2k": (2, 3),
}


def draw(d: gen.Draw) -> dict:
    ending = d.choice("ending", tuple(ENDINGS))
    dims = ENDINGS[ending]
    dim = d.choice("dimension", dims, tuple({3: 0.5, 2: 0.3, 4: 0.2}[n] for n in dims))
    pictures = ending in (".png", ".jpg", ".bmp", ".pic", ".lsm")
    # (Of floats ITK writes a JPEG 2000 file without a picture: ITK-159.)
    weights = (0.1, 0.1, 0.8) if pictures else (0.4, 0.4, 0.2)
    weights = (0.0, 0.0, 1.0) if ending == ".j2k" else weights
    operation = d.choice("operation", ("m", "Normalize", "Byte"), weights)
    return {
        "groups": [
            required("dimension", str(dim)),
            required("output", "{out:o" + ending + "}"),
            required("operation", operation),
            required("input", "{in:a}"),
            *([required("operand", "2")] if operation == "m" else []),
        ],
        "inputs": {"a": _ants.image(d.child("a"), dim)},
        "options": [f"{ending} {dim}D", operation],
        "extra": {"ending": ending},
    }


def _case(recipe: dict, impl: str, **kw):
    return _ants.ants_case(
        recipe,
        "ImageMath",
        outputs=("{out:o" + recipe["extra"]["ending"] + "}",),
        # Named, and nothing seen of it where both modes then refuse to write: a picture of one row in a volume, floats as
        # PNG, a series as VTK.
        silent_ok=("ITK-135", "ITK-146", "ANTS-13"),
        **kw,
    )


def _run(impl: str):
    from larmorx_validation.parity.ants_programs import run_case

    return run_case


FORMATS = Tool(
    name="ants-image-formats",
    title="ITK's image formats",
    suite="ants-image-formats",
    implementations=("port",),
    draw=draw,
    case=_case,
    run=_run,
    crash_kw={"expect": "error"},
    timeout=180,
    weight=0.6,
    unavailable=_ants.ants_unavailable,
)

__all__ = ["FORMATS"]
