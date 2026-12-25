# SPDX-License-Identifier: Apache-2.0
"""Parity of ``larmorx ants MultiplyImages`` with ANTs 2.6.5's ``MultiplyImages``."""

from __future__ import annotations

from larmorx_validation.parity.ants_image_math.common import (
    GM,
    HEAD,
    HEAD_I16,
    LARGER,
    MASK,
    OPERAND,
    SERIES,
    SLICE,
    T1_MASK,
    T1_PREP,
)
from larmorx_validation.parity.ants_inputs import AFFINE, builder
from larmorx_validation.parity.ants_programs import AntsCase, make_suite


def _line(target, components: int) -> None:
    """A 1D image of 12 voxels (of vectors, for more than one component)."""
    import nibabel as nib
    import numpy as np

    r = np.random.default_rng(301 + components)
    shape = (12,) if components == 1 else (12, 1, 1, 1, components)
    image = nib.Nifti1Image(r.normal(3, 2, shape).astype(np.float32), AFFINE)
    if components > 1:
        image.header.set_intent("vector")
    nib.save(image, target)


@builder("line")
def _(t):
    """A 1D image."""
    _line(t, 1)


@builder("line-vectors")
def _(t):
    """1D vectors of two components."""
    _line(t, 2)


def multiply(cid, category, description, first, second, dim="3", **kw) -> AntsCase:
    """``MultiplyImages <dim> <first> <second> {out}``."""
    return AntsCase(
        f"{category}/{cid}",
        category,
        description,
        "MultiplyImages",
        (dim, first, second, "{out}"),
        **kw,
    )


def all_cases() -> list[AntsCase]:
    P, V, E = "product", "components", "errors"
    return [
        multiply(
            "image-image", P, "the phantom x an operand with zeros and negatives", HEAD, OPERAND
        ),
        multiply("image-mask", P, "the phantom x a uint8 mask", HEAD, MASK),
        multiply("image-scalar", P, "the phantom x 2.5", HEAD, "2.5"),
        multiply("image-negative-scalar", P, "the phantom x -0.5", HEAD, "-0.5"),
        multiply(
            "scalar-text",
            P,
            "a second argument '3abc' that is not a file: atof gives 3",
            HEAD,
            "3abc",
        ),
        multiply(
            "missing-file",
            P,
            "a second file that does not exist: read as a number, atof gives 0",
            HEAD,
            "{missing:none.nii.gz}",
        ),
        multiply(
            "larger-operand", P, "a larger second image (read at the same indices)", HEAD, LARGER
        ),
        multiply("int16-scaled", P, "scaled int16 x the phantom", HEAD_I16, HEAD),
        multiply("dim2", P, "a 2D image", SLICE, "2", dim="2"),
        multiply("dim4", P, "a 4D series", SERIES, "0.5", dim="4"),
        multiply(
            "real-T1w-mask",
            P,
            "fMRIPrep's T1w x its brain mask",
            T1_PREP,
            T1_MASK,
            tier="standard",
        ),
        multiply("real-GM-scalar", P, "a GM probability map x 0.5", GM, "0.5", tier="standard"),
        # Vectors and tensors, component by component (2026-12-24).
        multiply("vectors-number", V, "3D vectors x 2.5", "{gen:at-vectors}", "2.5"),
        multiply(
            "vectors-vectors", V, "3D vectors x themselves", "{gen:at-vectors}", "{gen:at-vectors}"
        ),
        multiply(
            "vectors-scalar",
            V,
            "3D vectors x a scalar image",
            "{gen:at-vectors}",
            "{gen:at-scalar}",
        ),
        multiply("tensors-number", V, "tensors x 1000", "{gen:at-tensors}", "1000"),
        multiply(
            "tensors-tensors", V, "tensors x themselves", "{gen:at-tensors}", "{gen:at-tensors}"
        ),
        multiply(
            "tensors-scalar",
            V,
            "tensors x a scalar image: all 0 in ANTs (ANTS-214)",
            "{gen:at-tensors}",
            "{gen:at-scalar}",
        ),
        multiply(
            "vectors-2d",
            V,
            "2D vectors x themselves",
            "{gen:at-2d-vectors}",
            "{gen:at-2d-vectors}",
            dim="2",
        ),
        multiply(
            "vectors-4d",
            V,
            "4D vectors of four components x a scalar series (ANTS-214)",
            "{gen:at-4d-vectors}",
            "{gen:at-4d-labels}",
            dim="4",
        ),
        multiply(
            "channels",
            V,
            "five components, which ANTs reads as one gray value (ITK-124)",
            "{gen:at-channels}",
            "2",
        ),
        multiply(
            "scalar-vectors",
            V,
            "a scalar image x vectors, read as gray values (ITK-124)",
            "{gen:at-scalar}",
            "{gen:at-vectors}",
        ),
        AntsCase(
            f"{E}/no-output-name",
            E,
            "no output name: ANTs prints 'missing output filename' and aborts",
            "MultiplyImages",
            ("3", HEAD, "2"),
            outputs=(),
            expect="error",
        ),
        multiply(
            "missing-first",
            E,
            "a first image that does not exist",
            "{missing:none.nii.gz}",
            "2",
            expect="error",
        ),
        multiply("dim1", P, "a 1D image", "{gen:line}", "2", dim="1"),
        multiply(
            "dim1-of-slice", P, "a 2D image read in 1D: its first line", SLICE, SLICE, dim="1"
        ),
        multiply(
            "vectors-1d", V, "1D vectors x a 1D image", "{gen:line-vectors}", "{gen:line}", dim="1"
        ),
        multiply("dimension-5", E, "dimension 5", HEAD, "2", dim="5", expect="error"),
    ]


def panel_cases() -> list[AntsCase]:
    """The data panel's tier: every MultiplyImages node of the fourteen fMRIPrep oracle runs
    (sMRIPrep's relabelling in the brain extraction), and products on panel images."""
    from larmorx_validation.parity import fmriprep_nodes
    from larmorx_validation.parity import panel_images as P

    return [
        *fmriprep_nodes.ants_cases("MultiplyImages"),
        P.ants_case(
            "MultiplyImages",
            "lesion/stroke-t2w",
            "a T2w times its manual lesion mask (uint8)",
            ("3", P.STROKE_T2W, P.STROKE_LESION, "{out}"),
            [P.STROKE_T2W, P.STROKE_LESION],
        ),
        P.ants_case(
            "MultiplyImages",
            "scalar/bold-mb4-philips",
            "a 588-volume float32 series times 0.5 (MultiplyImages 4)",
            ("4", P.BOLD_MB4_PHILIPS, "0.5", "{out}"),
            [P.BOLD_MB4_PHILIPS],
        ),
    ]


def suite():
    return make_suite(
        "ants-multiply-images",
        "MultiplyImages",
        "`larmorx ants MultiplyImages` / `lx.ants.multiply_images` (crate larmorx-ants)",
        all_cases,
        panel=panel_cases,
    )
