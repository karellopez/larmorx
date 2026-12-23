# SPDX-License-Identifier: Apache-2.0
"""antsApplyTransforms: random images, reference grids, transform chains and interpolators.

Chains of one to three transforms, each a random linear transform (affine, Euler, versor rigid,
similarity, translation; rational rotations) in an ITK text, MATLAB or HDF5 file, or a smooth
displacement field (a NIfTI vector image), each possibly inverted (linear ones only; ANTs
refuses an inverted field); every interpolator; ``--float``, output types, a default value,
time series (``-e 3``). Since 2026-12-24 half of the cases are of the other kinds
(:func:`_draw_kinds`): vectors, tensors, channels and five-dimensional images in 3D, every kind in 2D
and 4D, and every class of transform ITK reads. The parity runner compares ANTs as built and with CORE-MATH preloaded;
larmorx must be bit-identical to the second.
"""

from __future__ import annotations

import re

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool
from larmorx_validation.difftest.tools import _ants

INTERPOLATORS = (
    "Linear",
    "NearestNeighbor",
    "BSpline",
    "BSpline[0]",
    "BSpline[2]",
    "BSpline[5]",
    "Gaussian",
    "Gaussian[1.5,2]",
    "CosineWindowedSinc",
    "HammingWindowedSinc",
    "LanczosWindowedSinc",
    "WelchWindowedSinc",
    "BlackmanWindowedSinc",
    "MultiLabel",
    "MultiLabel[0.8]",
    "GenericLabel",
)


def _linear(d: gen.Draw, k: int) -> dict:
    kind = d.choice(
        f"transform{k}",
        (
            "AffineTransform",
            "Euler3DTransform",
            "VersorRigid3DTransform",
            "Similarity3DTransform",
            "TranslationTransform",
            "MatrixOffsetTransformBase",
        ),
        (3, 1, 1, 1, 1, 0.5),
    )
    centre = [d.step(f"centre{k}{j}", -10.0, 10.0, 0.5) for j in range(3)]
    shift = [d.step(f"shift{k}{j}", -6.0, 6.0, 0.25) for j in range(3)]
    q = (
        d.integer(f"qa{k}", 6, 40),
        d.integer(f"qb{k}", -2, 2),
        d.integer(f"qc{k}", -2, 2),
        d.integer(f"qd{k}", -2, 2),
    )
    r = gen.rotation(q)
    if kind in ("AffineTransform", "MatrixOffsetTransformBase"):
        m = r.copy()
        for i in range(3):
            for j in range(3):
                m[i, j] += d.step(f"shear{k}{i}{j}", -0.05, 0.05, 0.01)
        return {
            "type": f"{kind}_double_3_3",
            "parameters": gen.affine_parameters(m, shift),
            "fixed": centre,
        }
    if kind == "Euler3DTransform":
        angles = [d.step(f"angle{k}{j}", -0.2, 0.2, 0.01) for j in range(3)]
        return {
            "type": "Euler3DTransform_double_3_3",
            "parameters": [*angles, *shift],
            "fixed": [*centre, 0.0],
        }
    if kind == "VersorRigid3DTransform":
        _, b, c, dd = gen._unit_quaternion(q)
        return {
            "type": "VersorRigid3DTransform_double_3_3",
            "parameters": [b, c, dd, *shift],
            "fixed": centre,
        }
    if kind == "Similarity3DTransform":
        _, b, c, dd = gen._unit_quaternion(q)
        return {
            "type": "Similarity3DTransform_double_3_3",
            "parameters": [b, c, dd, *shift, d.choice(f"scale{k}", (1.0, 1.1, 0.9))],
            "fixed": centre,
        }
    return {"type": "TranslationTransform_double_3_3", "parameters": shift, "fixed": []}


def _values(d: gen.Draw, dims: int, components: int, intent: int = 1007) -> dict:
    """An image of ``components`` values per voxel: the grid's axes, then the components."""
    shape = [d.integer(f"n{k}", 5, 14) for k in range(min(dims, 3))]
    shape += [1] * (3 - len(shape)) + [d.integer("volumes", 2, 4) if dims == 4 else 1, components]
    return {
        "kind": "nifti",
        "shape": shape,
        "geometry": gen.draw_geometry(d) if dims > 2 else gen.plumb_geometry((1.5, 1.2, 1.0)),
        "content": {"type": "noise", "seed": d.seed()},
        "values": {"scale": 0.05, "offset": -2.5},
        "dtype": d.choice("dtype", ("float32", "float32", "float64", "int16")),
        "header": {"intent_code": intent},
        "suffix": ".nii.gz",
    }


def _draw_kinds(d: gen.Draw) -> dict:
    """The kinds of images and the dimensions beyond 3D scalar images and series."""
    from larmorx_validation.parity.ants_apply_transforms_kinds import CLASSES

    dim = d.choice("dimension", (2, 3, 4), (2, 4, 1))
    kinds = {
        2: ("scalar", "vector", "time-series", "multichannel", "physical-vector"),
        3: ("scalar", "vector", "tensor", "multichannel", "five-dimensional", "physical-vector"),
        4: ("scalar", "vector", "multichannel", "physical-vector"),
    }[dim]
    kind = d.choice("kind", kinds)
    source = d.child("image")
    if kind == "tensor":
        image = _values(source, 3, 6, 1005)
        image["dtype"] = source.choice("tensor dtype", ("float32", "float64"))
        image["tensor"] = {
            "seed": source.seed(),
            "scale": 4096,
            "background": source.choice("background", (0.0, 0.2)),
        }
    elif kind == "scalar" or (kind == "time-series" and dim == 2):
        ndim = 3 if kind == "time-series" else dim
        image = _ants.image(source, ndim, specials=0.0, **({"lo": 3, "hi": 16} if ndim > 2 else {}))
    elif kind == "five-dimensional":
        image = _values(source, 3, source.integer("sub-bricks", 1, 3), 0)
        image["shape"][3] = source.integer("fourth axis", 1, 3)
    else:
        n = source.integer("channels", 2, 5) if kind == "multichannel" else dim
        image = _values(source, dim, n)
    reference = _ants.image(
        d.child("reference"), dim, contents=("constant",), weights=None, specials=0.0, extreme=0.0,
        scaling=0.0, **({"lo": 3, "hi": 14} if dim > 2 else {}),
    )  # fmt: skip
    inputs = {"image": image, "reference": reference}
    # Not AzimuthElevationToCartesianTransform, which larmorx refuses in both modes (ITK-125).
    names = [n for n in CLASSES if n.endswith(f"-{dim}") and not n.startswith("Azimuth")]
    groups, options = [], [f"-e {kind}", f"-d {dim}"]
    for k in range(d.choice("chain length", (0, 1, 2, 3), (0.5, 3, 2, 0.5))):
        if d.chance(f"field{k}", 0.25) and dim > 2:
            inputs[f"field{k}"] = {
                **_values(d.child(f"field{k}"), dim, dim),
                "values": {"scale": 0.01, "offset": -0.5},
                "dtype": "float32",
            }
            word = "{in:" + f"field{k}" + "}"
            options.append("displacement field")
        else:
            name = d.choice(f"class{k}", tuple(names))
            cls, parameters, fixed = CLASSES[name]
            t = {
                "type": f"{cls}_double_{dim}_{dim}",
                "parameters": [float(v) for v in parameters],
                "fixed": [float(v) for v in fixed],
            }
            inputs[f"t{k}"] = {"kind": "itk-text", "transforms": [t], "suffix": ".txt"}
            word = "{in:" + f"t{k}" + "}"
            if d.chance(f"invert{k}", 0.3):
                word = f"[{word},1]"
            options.append(f"{cls} transform")
        groups.append({"name": f"transform {k}", "args": ["-t", word], "optional": True})
    interp = d.choice("interpolation", INTERPOLATORS)
    groups.append({"name": "interpolation", "args": ["-n", interp], "optional": True})
    options.append(interp.split("[")[0])
    if d.chance("float", 0.3):
        groups.append({"name": "float", "args": ["--float", "1"], "optional": True})
    if d.chance("output type", 0.2):
        u = d.choice("output pixel type", ("short", "float", "double"))
        groups.append({"name": "type", "args": ["-u", u], "optional": True})
    if d.chance("default value", 0.3):
        f = "0.0007" if kind == "tensor" else "2.5"
        groups.append({"name": "default", "args": ["-f", f], "optional": True})
    head = ["-d", str(dim), "-e", kind, "-i", "{in:image}", "-r", "{in:reference}", "-o", "{out}"]
    return {
        "groups": [{"name": "call", "args": head, "optional": False}, *groups],
        "inputs": inputs,
        "options": options,
        "extra": {"keep_inputs": ["image", "reference"], "kinds": True},
    }


def draw(d: gen.Draw) -> dict:
    if d.chance("other kinds", 0.5):
        return _draw_kinds(d)
    series = d.chance("time series", 0.12)
    image = _ants.image(d.child("image"), 4 if series else 3, lo=2, hi=24, specials=0.05)
    label = d.chance("label image", 0.2)
    if label:
        image["content"] = {
            **image["content"],
            "type": "labels",
            "centre": [0.0, 0.0, 0.0],
            "size": 20.0,
            "axes": [1.0, 1.0, 1.0],
            "n": d.integer("labels", 2, 6),
        }
        image["dtype"] = d.choice("label dtype", ("uint8", "int16", "float32"))
        image["values"] = {"scale": 1.0, "offset": 0.0}
        image["scaling"] = None
    reference = gen.draw_image(
        d.child("reference"),
        3,
        lo=2,
        hi=24,
        contents=("constant",),
        specials=0.0,
        extreme=0.0,
        scaling=0.1,
    )
    inputs = {"image": image, "reference": reference}
    transforms = []
    for k in range(d.choice("chain length", (0, 1, 1, 2, 3), (0.5, 3, 1, 1.5, 0.5))):
        if d.chance(f"field{k}", 0.2):
            fshape = [d.integer(f"field n{k}{j}", 4, 16) for j in range(3)]
            name = f"field{k}"
            inputs[name] = {
                "kind": "nifti",
                "shape": [*fshape, 1, 3],
                "geometry": gen.plumb_geometry(
                    (d.choice(f"field spacing{k}", (2.0, 3.0, 4.0)),) * 3,
                    [d.step(f"field origin{k}{j}", -20.0, 0.0, 1.0) for j in range(3)],
                ),
                "field": {
                    "seed": d.seed(),
                    "amplitude": d.choice(f"field amplitude{k}", (0.5, 2.0, 4.0)),
                },
                "dtype": d.choice(f"field dtype{k}", ("float32", "float64")),
                "content": {"type": "zeros", "seed": 0},
                "suffix": ".nii.gz",
            }
            transforms.append(("{in:" + name + "}", False))
            continue
        t = _linear(d, k)
        fmt = d.choice(f"format{k}", (".txt", ".mat", ".h5"), (2, 2, 1))
        name = f"t{k}"
        if fmt == ".txt":
            inputs[name] = {"kind": "itk-text", "transforms": [t], "suffix": ".txt"}
        elif fmt == ".mat":
            if t["type"].startswith("TranslationTransform"):
                t = {
                    "type": "AffineTransform_double_3_3",
                    "parameters": [1, 0, 0, 0, 1, 0, 0, 0, 1, *t["parameters"]],
                    "fixed": [0.0, 0.0, 0.0],
                }
            inputs[name] = {"kind": "itk-mat", "transform": t, "suffix": ".mat"}
        else:
            inputs[name] = {"kind": "itk-h5", "transforms": [t], "suffix": ".h5"}
        transforms.append(("{in:" + name + "}", d.chance(f"invert{k}", 0.25)))
    interp = d.choice(
        "interpolation",
        ("MultiLabel", "GenericLabel", "NearestNeighbor") if label else INTERPOLATORS,
    )
    extra = []
    options = [interp.split("[")[0], f"{len(transforms)} transforms"]
    if series:
        extra += ["-e", "3"]
        options.append("-e 3")
    if d.chance("float", 0.3):
        extra += ["--float", "1"]
        options.append("--float 1")
    if d.chance("output type", 0.25):
        extra += [
            "-u",
            d.choice("output pixel type", ("char", "uchar", "short", "int", "float", "double")),
        ]
        options.append("-u")
    if d.chance("default value", 0.2):
        extra += ["-f", d.choice("default", ("0", "-1", "100", "0.5"))]
        options.append("-f")
    options += [
        f"{t['type'].split('_')[0]} transform"
        for n, s in inputs.items()
        if n.startswith("t") and s.get("kind", "").startswith("itk")
        for t in (s.get("transforms") or [s.get("transform")])
    ]
    options += [f"{s['suffix']} file" for n, s in inputs.items() if n.startswith("t")]
    if any(n.startswith("field") for n in inputs):
        options.append("displacement field")
    if any(inv for _, inv in transforms):
        options.append("inverted transform")
    # The scenario's own form (catalog paths): the groups only list what shrinking may drop.
    groups = [
        {
            "name": "transform " + p[4:-1],
            "args": ["-t", p if not inv else f"[{p},1]"],
            "optional": True,
        }
        for p, inv in transforms
    ]
    groups.append({"name": "interpolation", "args": ["-n", interp], "optional": False})
    for i in range(0, len(extra), 2):
        groups.append({"name": f"option {extra[i]}", "args": extra[i : i + 2], "optional": True})
    return {
        "groups": groups,
        "inputs": inputs,
        "options": options,
        "extra": {"keep_inputs": ["image", "reference"]},
    }


def case(
    recipe: dict,
    impl: str,
    *,
    case_prefix: str | None = None,
    cid: str | None = None,
    description: str | None = None,
    **kw,
):
    if recipe.get("extra", {}).get("kinds"):
        return _ants.ants_case(
            recipe,
            "antsApplyTransforms",
            case_prefix=case_prefix,
            cid=cid,
            description=description,
            maths=True,
            # With the identity for an inverted scale's matrix (ITK-122) the order of the rotations
            # may not matter, and the other way round.
            one_mode=("ANTS-187", "ITK-120", "ITK-122"),
            **kw,
        )
    from larmorx_validation.difftest import inputs
    from larmorx_validation.parity.ants_apply_transforms import Scenario
    from larmorx_validation.parity.harness import Case

    prefix = _ants.prefix_of(recipe, case_prefix)

    def key(name: str) -> str:
        return "dt:" + inputs.key(prefix, name)

    transforms, interp, extra = [], "Linear", []
    for g in recipe["groups"]:
        if g["name"].startswith("transform "):
            word = g["args"][1]
            inverted = word.startswith("[")
            name = re.search(r"\{in:([^{}]+)\}", word).group(1)
            transforms.append((key(name), inverted))
        elif g["name"] == "interpolation":
            interp = g["args"][1]
        else:
            extra += g["args"]
    s = Scenario(key("image"), key("reference"), tuple(transforms), interp, tuple(extra), **kw)
    words = " ".join(a for g in recipe["groups"] for a in g["args"])
    return Case(
        cid or _ants.case_id(recipe), "difftest", description or f"random case: {words}"[:300], s
    )


def run(impl: str):
    from larmorx_validation.parity.ants_apply_transforms import run_case

    return run_case


TOOL = Tool(
    name="ants-apply-transforms",
    title="antsApplyTransforms",
    suite="ants-apply-transforms",
    implementations=("port",),
    draw=draw,
    case=case,
    run=run,
    exact_checks=("bit-identical with CORE-MATH",),
    timeout=240,
    weight=1.5,
    payload_fields=("tier", "expect_error"),
    unavailable=_ants.ants_unavailable,
)
