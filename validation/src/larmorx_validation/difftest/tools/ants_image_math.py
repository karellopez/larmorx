# SPDX-License-Identifier: Apache-2.0
"""ImageMath: every operation larmorx ports, with random operands, dimensions and inputs.

The grammar is ``ImageMath <dim> <out> <operation> <image> [operands...]``; each operation's
operands are drawn from the forms its parity cases use (numbers in every spelling ANTs' parser
meets, images on the same grid or another, masks), and the input's content suits the operation
(binary or label images for morphology, components and distance maps). ANTs and larmorx run at
one thread; larmorx in ``reproduce`` mode, then its default for D13's fix pass.
"""

from __future__ import annotations

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, required
from larmorx_validation.difftest.tools import _ants

NUMBERS = (
    "2.5",
    "-0.5",
    "0",
    "-0",
    "1e-9",
    "2",
    "0.37",
    "1e40",
    "-3.25",
    "7",
    "+5",
    ".5",
    "5.",
    "1e",
    "-",
    "1",
)
ARITHMETIC = (
    "m",
    "+",
    "-",
    "/",
    "^",
    "max",
    "exp",
    "addtozero",
    "overadd",
    "Decision",
    "total",
    "mean",
    "vtotal",
)
BINARY_OPS = (
    "FillHoles",
    "GetLargestComponent",
    "D",
    "MaurerDistance",
    "ExtractContours",
    "MD",
    "ME",
    "MO",
    "MC",
)
#: The operations on a tensor image, with what follows it.
TENSORS = {
    "TensorFA": (),
    "TensorFANumerator": (),
    "TensorFADenominator": (),
    "TensorMeanDiffusion": (),
    "TensorRadialDiffusion": (),
    "TensorAxialDiffusion": (),
    "TensorIOTest": (),
    "TensorToPhysicalSpace": (),
    "TensorToLocalSpace": (),
    "ValidTensor": (),
    "ITKTensorToFSL": (),
    "TensorEigenvalue": ("0", "1", "2"),
    "TensorToVector": ("0", "1", "2"),
    "TensorToVectorComponent": ("0", "2", "3", "5", "8"),
    "ExtractComponentFrom3DTensor": ("xx", "xy", "xz", "yy", "yz", "zz"),
    "SmoothTensorImage": ("0.8", "2"),
}
#: The operations on images of vectors.
VECTORS = ("vm", "v+", "v-", "ExtractVectorComponent", "InvId", "Lipschitz", "KinematicTensor")
#: Operations on values, grids and series (2026-12-23), by the dimensions drawn for them.
MORE = {
    "Byte": (2, 3, 4),
    "WindowImage": (2, 3, 4),
    "SigmoidImage": (2, 3, 4),
    "FlattenImage": (2, 3, 4),
    "CorruptImage": (2, 3, 4),
    "PValueImage": (2, 3, 4),
    "HistogramMatch": (2, 3, 4),
    "NeighborhoodStats": (2, 3, 4),
    "CorrelationUpdate": (2, 3, 4),
    "PearsonCorrelation": (2, 3, 4),
    "SetOrGetPixel": (2, 3),
    "MajorityVoting": (2, 3, 4),
    "MostLikely": (2, 3, 4),
    "mresample": (2, 3, 4),
    "ExtractSlice": (2, 3, 4),
    "SetTimeSpacing": (2, 3, 4),
    "ClosestSimplifiedHeaderMatrix": (2, 3, 4),
    "stack": (2, 3, 4),
    "stack2": (2, 3, 4),
    "Project": (2, 3, 4),
    "Translate": (2, 3, 4),
    "CenterImage2inImage1": (2, 3, 4),
    "ReplicateImage": (2, 3, 4),
    "ShiftImageSlicesInTime": (2, 3, 4),
    "TriPlanarView": (3, 4),
    "TimeSeriesMask": (4,),
    "TimeSeriesSimpleSubtraction": (4,),
    "AverageOverDimension": (4,),
    # tables, perfusion and labels (2026-12-24)
    "TimeSeriesToMatrix": (4,),
    "ComputeTimeSeriesLeverage": (4,),
    "ThreeTissueConfounds": (4,),
    "TimeSeriesInterpolationSubtraction": (4,),
    "PASL": (3, 4),
    "pCASL": (3, 4),
    "MTR": (3,),
    "LabelStats": (2, 3, 4),
    "LabelThickness": (2, 3, 4),
    "LabelSurfaceArea": (2, 3, 4),
    "RemoveLabelInterfaces": (2, 3, 4),
    "ClusterThresholdVariate": (2, 3, 4),
    "CorrelationVoting": (2, 3),
    "PureTissueN4WeightMask": (2, 3, 4),
    "PropagateLabelsThroughMask": (3, 2, 4),
    "oldPropagateLabelsThroughMask": (3, 2, 4),
    "Sharpen": (2, 3, 4),
    "Canny": (3, 2, 4),
    "PeronaMalik": (2, 3, 4),
    "Convolve": (2, 3, 4),
    "InPaint": (2, 3, 4),
    "PoissonDiffusion": (3, 2),
    "NeighborhoodCorrelation": (3, 2),
    "NormalizedCorrelation": (3, 2),
    "Mattes": (3, 2),
    "ConvertImageSetToMatrix": (3, 2, 4),
    "FuseNImagesIntoNDVectorField": (3, 2, 4),
    "CompareHeadersAndImages": (2, 3, 4),
    "BlobDetector": (3, 2),
    **{op: (2, 3, 4) for op in ("vm", "v+", "v-", "ExtractVectorComponent", "InvId", "Lipschitz")},
    "KinematicTensor": (3, 2),
    **dict.fromkeys(TENSORS, (3,)),
}
#: Of these, the ones that write a table: what they add to the output's name, and its ending.
TABLES = {
    "TimeSeriesToMatrix": "o.csv",
    "ComputeTimeSeriesLeverage": "o.csv",
    "ThreeTissueConfounds": "o_compcorr.csv",
    "LabelStats": "o.csv",
}
#: Of these, the ones that print their result and write nothing.
PRINTS = ("PearsonCorrelation", "NeighborhoodCorrelation", "NormalizedCorrelation", "Mattes")
#: Of these, the ones whose images are labels.
LABELS = (
    "MajorityVoting",
    "LabelStats",
    "LabelThickness",
    "LabelSurfaceArea",
    "RemoveLabelInterfaces",
)
#: Values as drawn: no offset, no special or extreme values.
PLAIN = {"specials": 0.0, "extreme": 0.0, "scaling": 0.0}
OPERATIONS = (
    *ARITHMETIC,
    "abs",
    "Neg",
    "G",
    "GD",
    "GE",
    "GO",
    "GC",
    *BINARY_OPS,
    "PadImage",
    "ThresholdAtMean",
    "Normalize",
    "RescaleImage",
    "ReplaceVoxelValue",
    "TruncateImageIntensity",
    "UnsharpMask",
    "Laplacian",
    "Grad",
    *MORE,
)
#: Defects whose correction an operation's result need not show: the sign ITK-168 loses in both
#: images of a product, and what the memory behind a short axis held when ANTs ran (ITK-98).
SILENT = {"vm": ("ITK-168",), "TimeSeriesInterpolationSubtraction": ("ITK-98",)}
#: How often each operation is drawn (the pipelines' operations a little more).
WEIGHTS = (
    {op: 1.0 for op in OPERATIONS}
    | dict.fromkeys(MORE, 0.8)
    | {
        "m": 2.0,
        "G": 2.0,
        "MD": 1.5,
        "ME": 1.5,
        "FillHoles": 1.5,
        "GetLargestComponent": 1.5,
        "TruncateImageIntensity": 2.0,
        "Normalize": 1.5,
        "PadImage": 1.5,
        "ThresholdAtMean": 1.5,
    }
)


def _operands(d: gen.Draw, op: str, main: dict, inputs: dict) -> list[str]:
    def other_image(name: str = "b", grid: dict | None = None, **kw) -> str:
        if grid is not None:
            inputs[name] = _ants.image(
                d.child(name), len(main["shape"]), weights=None, **grid, **kw
            )
        elif d.chance("operand on another grid", 0.1):
            inputs[name] = _ants.image(d.child(name), len(main["shape"]), **kw)
        else:
            inputs[name] = _ants.same_grid(main, d.child(name), **kw)
        return "{in:" + name + "}"

    def opt(name: str, values) -> list[str]:
        v = d.choice(name, tuple(values))
        return list(v) if isinstance(v, tuple) else ([] if v is None else [v])

    if op in ARITHMETIC:
        kind = d.choice("operand", ("image", "number", "none"), (0.45, 0.45, 0.1))
        if kind == "image":
            return [other_image()]
        if kind == "number":
            return [d.choice("number", NUMBERS)]
        return []
    if op in ("abs", "Neg"):
        return []
    if op == "G":
        return opt("sigma", (None, "0", "0.5", "1", "1.5", "2", "3", "1x2", "1x2x0.5", "1.5x"))
    if op in ("GD", "GE", "GO", "GC"):
        return [d.choice("radius", ("0", "1", "2", "3"))]
    if op in ("MD", "ME", "MO", "MC"):
        return [
            d.choice("radius", ("1", "2", "3")),
            *opt("value", (None, None, "0", "1", "2", "0.6")),
        ]
    if op == "FillHoles":
        return opt("threshold", (None, "0.3", "0.5", "1", "1.5", "2", "3"))
    if op == "GetLargestComponent":
        return opt("min size", (None, "0", "5", "400"))
    if op == "MaurerDistance":
        return opt("threshold", (None, "0", "0.6", "2"))
    if op == "ExtractContours":
        return opt("label", (None, "0"))
    if op == "D":
        return []
    if op == "PadImage":
        return [
            d.choice("pad", ("-3", "-2.5", "-1", "0", "1", "2", "3", "4")),
            *opt("value", (None, None, "7", "-1")),
        ]
    if op == "ThresholdAtMean":
        return opt("factor", (None, "0", "0.5", "1.5"))
    if op == "Normalize":
        kind = d.choice("normalize operand", ("none", "mask", "0", "1"))
        if kind == "mask":
            inputs["mask"] = _ants.mask_of(main, d.child("mask"))
            return ["{in:mask}"]
        return [] if kind == "none" else [kind]
    if op == "RescaleImage":
        return list(
            d.choice("range", (("0", "1"), ("-1", "1"), ("0", "255"), ("100", "200"), ("5", "5")))
        )
    if op == "ReplaceVoxelValue":
        return list(
            d.choice(
                "replace",
                (
                    ("0", "50", "1"),
                    ("40", "80", "-1"),
                    ("80", "40", "0"),
                    ("1", "2", "7"),
                    ("0", "0", "3"),
                ),
            )
        )
    if op == "TruncateImageIntensity":
        form = d.choice("truncate", ("none", "lo", "lo-hi-bins", "mask"))
        if form == "none":
            return []
        if form == "lo":
            return [d.choice("lo", ("0.05", "0.01", "0.2"))]
        words = list(
            d.choice(
                "lo hi bins",
                (
                    ("0.01", "0.999", "256"),
                    ("0.1", "0.9", "1"),
                    ("0.02", "0.98", "64"),
                    ("0", "1", "128"),
                    ("0.25", "0.75", "16"),
                ),
            )
        )
        if form == "mask":
            inputs["mask"] = _ants.mask_of(main, d.child("mask"))
            words.append("{in:mask}")
        return words
    if op == "UnsharpMask":
        return list(
            d.choice("unsharp", ((), ("0.5", "1"), ("1", "2", "5"), ("0.8", "1.5", "0", "1")))
        )
    if op == "Laplacian":
        return list(
            d.choice("laplacian", ((), ("1",), ("1.5",), ("1.5", "1"), ("2", "0"), ("0.8",)))
        )
    if op == "Grad":
        return list(d.choice("grad", ((), ("1",), ("1.5",), ("2", "1"), ("0",))))
    if op in MORE:
        return _more(d, op, main, other_image, opt)
    raise ValueError(op)


def _more(d: gen.Draw, op: str, main: dict, other_image, opt) -> list[str]:
    """The operands of the operations of :data:`MORE` after the first image."""
    ndim = len(main["shape"])

    def number(name: str, *values: str) -> str:
        return d.choice(name, values)

    if op in ("Byte", "ClosestSimplifiedHeaderMatrix"):
        return []
    if op == "WindowImage":
        low, high = d.choice(
            "window", (("10", "60"), ("-5", "0.5"), ("0", "1000"), ("50", "50"), ("60", "10"))
        )
        return [low, high, *d.choice("output range", (("0", "1"), ("-3", "255"), ("1", "0")))]
    if op == "SigmoidImage":
        return opt("sigmoid", (None, ("5",), ("12", "40"), ("-3", "1"), ("0.01", "50")))
    if op == "FlattenImage":
        return opt("fraction", (None, "0.5", "0.05", "1.5", "0", "-0.5"))
    if op == "CorruptImage":
        return opt("noise", (None, ("5",), ("20", "0"), ("3", "2.5"), ("0", "1"), ("7", "-1")))
    if op == "PValueImage":
        return opt("degrees of freedom", (None, "1", "2", "9", "30", "500", "0"))
    if op == "HistogramMatch":
        return [
            other_image(),
            *opt("histogram", (None, ("32",), ("64", "7"), ("128", "20", "1"), ("1", "3"))),
        ]
    if op == "NeighborhoodStats":
        return [str(d.integer("statistic", 0, 7)), number("radius", "0", "1", "2", "3")]
    if op == "CorrelationUpdate":
        return [other_image(), *opt("radius", (None, "0", "1", "2"))]
    if op == "PearsonCorrelation":
        return [other_image(), *([other_image("mask")] if d.chance("mask", 0.4) else [])]
    if op == "SetOrGetPixel":
        index = [str(d.integer(f"index {k}", -1, n)) for k, n in enumerate(main["shape"])]
        return [number("value", "7", "-1e3", "0"), *index, *opt("physical", (None, "0", "1"))]
    if op == "MajorityVoting":
        others = [
            other_image(f"b{k}", contents=("labels",), **PLAIN)
            for k in range(d.integer("images", 1, 3))
        ]
        return others
    if op == "MostLikely":
        return [other_image(f"b{k}") for k in range(d.integer("images", 0, 2))]
    if op in ("mresample", "stack", "stack2", "CenterImage2inImage1"):
        return [other_image()]
    if op == "ExtractSlice":
        return [str(d.integer("slice", 0, main["shape"][-1]))]
    if op == "SetTimeSpacing":
        return opt("spacing", (None, "0.8", "3.3", "2e-3", "0"))
    if op == "Project":
        return [str(d.integer("axis", 0, ndim - 1)), number("projection", "0", "1", "2")]
    if op == "Translate":
        return [number(f"shift {k}", "0", "1", "-2.5", "0.3", "40") for k in range(ndim)]
    if op == "ReplicateImage":
        return [
            number("copies", "1", "2", "5"),
            number("spacing", "1", "2.5"),
            number("origin", "0", "-3"),
        ]
    if op == "ShiftImageSlicesInTime":
        return opt("shift", (None, "1", "3", "-1", "-2", "50", ("2", "0"), ("-1", "1")))
    if op == "TriPlanarView":
        return opt(
            "view",
            (None, ("0.2",), ("0.05", "0.3"), ("0", "0", "3"), ("0.1", "0.1", "0", "1", "2")),
        )
    if op == "TimeSeriesMask":
        return ["{in:mask}"]
    if op == "TimeSeriesSimpleSubtraction":
        return opt("mean", (None, "0", "1"))
    if op == "AverageOverDimension":
        return [str(d.integer("axis", 0, 3))]
    if op in ("TimeSeriesToMatrix", "ThreeTissueConfounds"):
        return ["{in:mask}", *(("1", "1") if op == "ThreeTissueConfounds" else ())]
    if op == "ComputeTimeSeriesLeverage":
        return [number("neighbours", "2", "4", "5", "30")]
    if op == "TimeSeriesInterpolationSubtraction":
        return opt("interpolation", (None, "linear", "bspline", ("bspline", "1"), ("linear", "0")))
    if op in ("PASL", "pCASL"):
        return [number("first is control", "0", "1")]
    if op == "MTR":
        return [other_image(), *([other_image("mask")] if d.chance("mask", 0.4) else [])]
    if op == "LabelStats":
        return [other_image()] if d.chance("values", 0.7) else []
    if op in ("LabelThickness", "RemoveLabelInterfaces"):
        return []
    if op == "LabelSurfaceArea":
        return opt("radius", (None, "1", "2", "3"))
    if op == "ClusterThresholdVariate":
        return [other_image("mask"), *opt("smallest", (None, "1", "5", "300"))]
    if op == "CorrelationVoting":
        images = [other_image(f"b{k}") for k in range(2)]
        labels = [other_image(f"l{k}", contents=("labels",), **PLAIN) for k in range(2)]
        return [*images, *labels, number("radius", "1", "2", "3")]
    if op == "PureTissueN4WeightMask":
        return [other_image(f"b{k}") for k in range(d.integer("images", 0, 2))]
    if op in ("PropagateLabelsThroughMask", "oldPropagateLabelsThroughMask"):
        labels = other_image("labels", contents=("labels", "sparse"), **PLAIN)
        return [labels, *opt("stop", (None, "3", "20", ("100", "1"), ("50", "2"), ("100", "0")))]
    if op == "Sharpen":
        return opt("use the spacing", (None, "0", "1"))
    if op == "Canny":
        return [number("sigma", "0.5", "1", "2"), *d.choice("thresholds", (("1", "5"), ("0", "0.5"), ("10", "30")))]  # fmt: skip
    if op == "PeronaMalik":
        return [number("iterations", "1", "3", "10"), *opt("conductance", (None, "0.5", "2"))]
    if op == "Convolve":
        lo = {"lo": 1, "hi": 5} if ndim > 2 else {"shape": [3, 4]}
        return [other_image("kernel", contents=("blobs", "noise"), grid=lo), *opt("normalize", (None, "0", "1"))]  # fmt: skip
    if op == "InPaint":
        return [number("iterations", "1", "4"), *opt("reach", (None, "2", "3.5"))]
    if op == "PoissonDiffusion":
        labels = other_image("labels", contents=("labels",), **PLAIN)
        return [labels, *opt("diffusion", (None, ("0.8",), ("1", "2"), ("1.5", "1", "30"), ("1", "1", "80", "1e-3")))]  # fmt: skip
    if op == "NeighborhoodCorrelation":
        return [other_image(), *opt("radius", (None, "1", "2", "4"))]
    if op == "NormalizedCorrelation":
        return [other_image()]
    if op == "Mattes":
        return [other_image(), *opt("bins", (None, "8", "20", "64"))]
    if op == "ConvertImageSetToMatrix":
        return [other_image("b")] * d.integer("images", 1, 2)
    if op == "FuseNImagesIntoNDVectorField":
        return [other_image(f"b{k}") for k in range(ndim - 1)]
    if op == "CompareHeadersAndImages":
        return [other_image()]
    if op == "BlobDetector":
        return [number("blobs", "1", "5", "30")]
    if op in TENSORS:
        return [number("which", *TENSORS[op])] if TENSORS[op] else []
    raise ValueError(op)


def _draw_vectors(d: gen.Draw, op: str) -> dict:
    """An operation on images of vectors or tensors."""
    from larmorx_validation.difftest.tools.ants_apply_transforms import _values

    dim = d.choice("vector dimension", MORE[op])
    source = d.child("a")
    if op in TENSORS:
        main = _values(source, 3, 6, 1005)
        main["dtype"] = source.choice("tensor dtype", ("float32", "float64"))
        main["tensor"] = {
            "seed": source.seed(),
            "scale": 4096,
            "background": source.choice("background", (0.0, 0.2)),
        }
    else:
        main = _values(source, dim, dim, source.choice("intent", (1006, 1007)))
    inputs = {"a": main}

    def second(name: str) -> str:
        inputs[name] = main | {
            "content": {"type": "noise", "seed": d.child(name).seed()},
        }
        return "{in:" + name + "}"

    if op in TENSORS:
        operands = _more(d, op, main, None, None)
    elif op in ("vm", "v+", "v-"):
        operands = [second("b") if d.chance("vectors", 0.6) else d.choice("number", ("2", "-0.5"))]
    elif op == "ExtractVectorComponent":
        operands = [str(d.integer("component", 0, dim - 1))]
    elif op == "InvId":
        operands = [second("b")]
    elif op == "KinematicTensor":
        operands = [d.choice("strain", ("d", "l", "e", "rc", "lc", "rs", "ls"))]
    else:
        operands = []
    groups = [
        required("dimension", str(dim)),
        required("output", "{out}"),
        required("operation", op),
        required("image", "{in:a}"),
        *([required("operands", *operands)] if operands else []),
    ]
    options = [op, f"{op} ({len(operands)} operands)", f"dimension {dim}"]
    return {"groups": groups, "inputs": inputs, "options": options}


def draw(d: gen.Draw) -> dict:
    op = d.choice("operation", OPERATIONS, [WEIGHTS[o] for o in OPERATIONS])
    if op in TENSORS or op in VECTORS:
        return _draw_vectors(d, op)
    dim = d.choice("dimension", (3, 2, 4), (0.7, 0.15, 0.15))
    if op in ("vtotal", "total", "mean") and dim == 4:
        dim = 3
    if op in MORE and dim not in MORE[op]:
        dim = MORE[op][0]
    ndim = dim
    if op not in MORE and d.chance("image dimension differs", 0.04):
        ndim = d.choice("image ndim", (2, 3, 4))
    binary = op in BINARY_OPS or (
        op in ("GD", "GE", "GO", "GC") and d.chance("labels for grey morphology", 0.3)
    )
    contents = ("labels", "sparse", "head", "zeros", "constant") if binary else None
    weights = (5, 2, 1, 0.3, 0.3) if binary else None
    kw = {"contents": contents, "weights": weights} if binary else {}
    if op in LABELS:
        # Labels from 0 up: ANTs' votes for a negative one depend on memory (ANTS-186).
        kw = {"contents": ("labels",), "weights": None} | PLAIN
    main = _ants.image(d.child("a"), ndim, **kw)
    inputs = {"a": main}
    if op in ("TimeSeriesMask", "TimeSeriesToMatrix", "ThreeTissueConfounds", "ConvertImageSetToMatrix"):  # fmt: skip
        inputs["mask"] = _ants.mask_of(main, d.child("mask"))
    operands = _operands(d, op, main, inputs)
    return {
        "groups": [
            required("dimension", str(dim)),
            required("output", ("{out:o.csv}" if op in TABLES else "{out}")),
            required("operation", op),
            *([required("threshold", "0.2")] if op == "MostLikely" else []),
            *(
                [required("rows", d.choice("rows", ("0", "1"))), required("mask", "{in:mask}")]
                if op == "ConvertImageSetToMatrix"
                else []
            ),
            required("image", "{in:a}"),
            *([required("operands", *operands)] if operands else []),
        ],
        "inputs": inputs,
        "options": [f"{op}", f"{op} ({len(operands)} operands)", f"dimension {dim}"],
    }


def case(recipe: dict, impl: str, **kw):
    operation = recipe["options"][0]
    if operation in PRINTS:
        kw |= {"outputs": (), "stdout": True}
    if operation in ("BlobDetector", "NeighborhoodStats", "GD", "GE", "GO", "GC"):
        # (On a thin image the last five depend on how ITK cuts it among its threads: ITK-95.)
        kw["ants_threads"] = 1
    kw["silent_ok"] = SILENT.get(operation, ())
    if operation in TABLES:
        kw |= {"outputs": ("{out:" + TABLES[operation] + "}",)}
    return _ants.ants_case(recipe, "ImageMath", **kw)


def run(impl: str):
    from larmorx_validation.parity.ants_programs import run_case

    return run_case


TOOL = Tool(
    name="ants-image-math",
    title="ImageMath",
    suite="ants-image-math",
    implementations=("port",),
    draw=draw,
    case=case,
    run=run,
    exact_checks=("bit-identical",),
    crmath_retry=True,
    timeout=180,
    weight=1.5,
    unavailable=_ants.ants_unavailable,
)
