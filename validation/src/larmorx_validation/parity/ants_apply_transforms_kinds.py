# SPDX-License-Identifier: Apache-2.0
"""``antsApplyTransforms`` beyond 3D scalar images: the ``ants-apply-transforms`` suite's cases for

- every kind of input (``-e``: vectors in index and in physical space, 3D diffusion tensors, time
  series, one volume of a series, channels, five-dimensional images), and files of another kind
  than ``-e`` says;
- 2D and 4D images and transforms, with every interpolator, output types and transform outputs;
- every transform class ITK reads from a file (the 113 names it registers, less the ones no file
  can hold), in each dimension it exists in: applied, inverted, collapsed and written back;
- transforms made from two images (``-t [fixed,moving,feature]``), the help menus, the messages of
  ``--verbose 1`` and the errors.

Both programs run with ``--verbose 1`` where they succeed, and their standard output is compared too.
The cases whose values go through the platform's ``exp``, ``log``, ``sin`` or ``cos`` (``maths``)
must be bit-identical to ANTs with CORE-MATH's functions preloaded; every other one to ANTs as built.
"""

from __future__ import annotations

import functools
import itertools
from pathlib import Path

import numpy as np

from larmorx_validation.parity import ants_programs
from larmorx_validation.parity.ants_inputs import builder
from larmorx_validation.parity.ants_programs import AntsCase
from larmorx_validation.parity.harness import BOTH_ERROR, PASS, CaseResult

PROGRAM = "antsApplyTransforms"
SHAPE = (12, 14, 10)
#: 2D grids: an image's and a reference's.
FLAT = np.array([[1.5, 0, 0, -9], [0, 1.2, 0, -8], [0, 0, 1, 0], [0, 0, 0, 1.0]])
FLAT_REFERENCE = np.array([[1.1, 0, 0, -8], [0, 1.3, 0, -7], [0, 0, 1, 0], [0, 0, 0, 1.0]])


def turned(zooms, about_z: float, about_x: float, origin) -> np.ndarray:
    """A voxel-to-world affine of voxels ``zooms`` turned about z, then about x."""
    cz, sz, cx, sx = np.cos(about_z), np.sin(about_z), np.cos(about_x), np.sin(about_x)
    rz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    rx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    a = np.eye(4)
    a[:3, :3] = rz @ rx @ np.diag(zooms)
    a[:3, 3] = origin
    return a


GRID = turned((1.5, 1.2, 2.0), 0.3, 0.1, (-9, -11, -7))
REFERENCE = turned((1.1, 1.4, 1.7), -0.2, 0.25, (-8, -9, -6))
VECTOR, TENSOR = 1007, 1005


def put(data, target: Path, affine, *, intent: int = 0, zooms=(), slope=None) -> None:
    """An image with its axes' spacings beyond the third, an intent and (patched into the header, the
    stored values kept) a scale."""
    import gzip

    import nibabel as nib

    img = nib.Nifti1Image(np.asarray(data), affine)
    h = img.header
    h.set_xyzt_units("mm", "sec")
    h.set_qform(affine, code=1)
    h.set_sform(affine, code=1)
    if intent:
        h["intent_code"] = intent
    if zooms:
        h["pixdim"][4 : 4 + len(zooms)] = zooms
    nib.save(img, target)
    if slope is not None:
        with gzip.open(target, "rb") as f:
            raw = bytearray(f.read())
        raw[112:120] = np.array([slope, 1.0], h.endianness + "f4").tobytes()
        with gzip.open(target, "wb") as f:
            f.write(bytes(raw))


def _rng(seed: int):
    return np.random.default_rng(seed)


@builder("at-scalar")
def _(t):
    """A 3D float image (12 x 14 x 10) on an oblique grid."""
    put(_rng(60).uniform(0, 100, SHAPE).astype("f4"), t, GRID)


@builder("at-reference")
def _(t):
    """A 3D reference grid (13 x 11 x 9), oblique the other way."""
    put(np.zeros((13, 11, 9), "f4"), t, REFERENCE)


@builder("at-vectors")
def _(t):
    """A 3D image of 3-component vectors on at-scalar's grid."""
    put(_rng(61).normal(0, 2, (*SHAPE, 1, 3)).astype("f4"), t, GRID, intent=VECTOR)


@builder("at-vectors-scaled")
def _(t):
    """at-vectors with a scale of 2 and an offset of 1 in its header (float)."""
    put(_rng(61).normal(0, 2, (*SHAPE, 1, 3)).astype("f4"), t, GRID, intent=VECTOR, slope=2.0)


@builder("at-vectors-int16-scaled")
def _(t):
    """An int16 image of vectors with a scale of 0.5 and an offset of 1."""
    d = _rng(62).integers(-50, 50, (*SHAPE, 1, 3)).astype("i2")
    put(d, t, GRID, intent=VECTOR, slope=0.5)


def _tensors() -> np.ndarray:
    """Diffusion tensors (mm²/s), a background of zeros, NIfTI's lower triangle row by row."""
    q = _rng(63).normal(size=(*SHAPE, 3, 3))
    m = np.einsum("...ij,...kj->...ik", q, q) * 1e-3 + np.eye(3) * 2e-4
    m[:2] = 0
    order = [(0, 0), (1, 0), (1, 1), (2, 0), (2, 1), (2, 2)]
    return np.stack([m[..., i, j] for i, j in order], -1)[..., None, :].astype("f4")


@builder("at-tensors")
def _(t):
    """A 3D image of diffusion tensors (NIFTI_INTENT_SYMMATRIX), zeros in its first two planes."""
    put(_tensors(), t, GRID, intent=TENSOR)


@builder("at-matrices")
def _(t):
    """The tensors of at-tensors as 3 x 3 matrices of nine values."""
    a = _tensors()[..., 0, :]
    order = [0, 1, 3, 1, 2, 4, 3, 4, 5]
    put(a[..., order][..., None, :], t, GRID, intent=VECTOR)


# An axis permutation (its direction's diagonal is 0), and the opposite permutation.
PERMUTED = np.array([[0, 3.0, 0, 50.25], [0, 0, 3.0, 16.75], [3.0, 0, 0, 57.25], [0, 0, 0, 1]])
TURNED = np.array([[-0.0, 2.0, 0, 30], [0, -0.0, 2.0, 10], [-2.0, 0, -0.0, 80], [0, 0, 0, 1]])


def _oblique() -> np.ndarray:
    """A grid whose second axis has three negative cosines in ITK's space."""
    from nibabel.quaternions import quat2mat

    a = np.eye(4)
    a[:3, :3] = quat2mat([-1, 1, 16, -10]) * [-2.0, 2.0, 2.0]
    a[:3, 3] = [-1.25, 26.75, -14.25]
    return a


@builder("at-tensors-oblique")
def _(t):
    """Tensors on an oblique grid, a third of them 0 (background)."""
    d = _tensors().copy()
    d[_rng(80).random(SHAPE) < 0.35] = 0
    put(d, t, _oblique(), intent=TENSOR)


@builder("at-permuted-reference")
def _(t):
    """The permuted grid alone."""
    put(np.zeros(SHAPE, "f4"), t, PERMUTED)


@builder("at-scalar-turned")
def _(t):
    """A scalar image on another permuted grid."""
    put(_rng(81).normal(100, 30, SHAPE).astype("f4"), t, TURNED)


@builder("at-channels")
def _(t):
    """A 3D image of five channels."""
    put(_rng(64).normal(0, 9, (*SHAPE, 1, 5)).astype("f4"), t, GRID, intent=VECTOR)


@builder("at-series")
def _(t):
    """A series of four volumes, 2.5 s apart."""
    put(_rng(65).uniform(0, 100, (*SHAPE, 4)).astype("f4"), t, GRID, zooms=(2.5,))


@builder("at-five")
def _(t):
    """A five-dimensional image as AFNI writes statistics: four sub-bricks along the fifth axis."""
    put(_rng(66).uniform(0, 100, (*SHAPE, 1, 4)).astype("f4"), t, GRID, zooms=(2.5, 3.5))


@builder("at-five-full")
def _(t):
    """A five-dimensional image with three volumes along its fourth axis and four along its fifth."""
    put(_rng(67).uniform(0, 100, (*SHAPE, 3, 4)).astype("f4"), t, GRID, zooms=(2.5, 3.5))


@builder("at-field")
def _(t):
    """A smooth 3D displacement field on at-scalar's grid."""
    g = np.meshgrid(*(np.arange(n) for n in SHAPE), indexing="ij")
    d = [1.5 * np.sin(g[1] / 3), 1.2 * np.cos(g[0] / 4), 0.8 * np.sin(g[2] / 2 + g[0] / 5)]
    put(np.stack(d, -1)[..., None, :].astype("f4"), t, GRID, intent=VECTOR)


@builder("at-2d")
def _(t):
    """A 2D float image (24 x 20)."""
    put(_rng(68).uniform(0, 100, (24, 20)).astype("f4"), t, FLAT)


@builder("at-2d-labels")
def _(t):
    """A 2D image of labels 0 to 4 in blocks of two voxels."""
    put(_rng(69).integers(0, 5, (12, 10)).astype("i2").repeat(2, 0).repeat(2, 1), t, FLAT)


@builder("at-2d-reference")
def _(t):
    """A 2D reference grid (19 x 23)."""
    put(np.zeros((19, 23), "f4"), t, FLAT_REFERENCE)


@builder("at-2d-vectors")
def _(t):
    """A 2D image of 2-component vectors."""
    put(_rng(70).normal(0, 2, (24, 20, 1, 1, 2)).astype("f4"), t, FLAT, intent=VECTOR)


@builder("at-2d-channels")
def _(t):
    """A 2D image of four channels."""
    put(_rng(71).normal(0, 9, (24, 20, 1, 1, 4)).astype("f4"), t, FLAT, intent=VECTOR)


@builder("at-2d-series")
def _(t):
    """A series of five 2D images (a 3D file)."""
    put(_rng(72).uniform(0, 100, (24, 20, 5)).astype("f4"), t, FLAT)


@builder("at-2d-five")
def _(t):
    """A 2D image with four sub-bricks along a fifth axis."""
    put(_rng(73).uniform(0, 100, (24, 20, 1, 1, 4)).astype("f4"), t, FLAT)


@builder("at-2d-field")
def _(t):
    """A smooth 2D displacement field on at-2d's grid."""
    g = np.meshgrid(np.arange(24), np.arange(20), indexing="ij")
    d = np.stack([1.5 * np.sin(g[1] / 3), 1.2 * np.cos(g[0] / 4)], -1)
    put(d[:, :, None, None, :].astype("f4"), t, FLAT, intent=VECTOR)


@builder("at-4d-labels")
def _(t):
    """A 4D image of labels 0 to 3."""
    d = _rng(74).integers(0, 4, (*SHAPE, 4)).astype("u1")
    put(d, t, GRID, zooms=(2.5,))


@builder("at-4d-reference")
def _(t):
    """A 4D reference grid (13 x 11 x 9 x 5, 1.7 s)."""
    put(np.zeros((13, 11, 9, 5), "f4"), t, REFERENCE, zooms=(1.7,))


@builder("at-4d-vectors")
def _(t):
    """A 4D image of 4-component vectors."""
    d = _rng(75).normal(0, 2, (*SHAPE, 3, 4)).astype("f4")
    put(d, t, GRID, intent=VECTOR, zooms=(2.5,))


@builder("at-4d-channels")
def _(t):
    """A 4D image of three channels."""
    d = _rng(76).normal(0, 2, (*SHAPE, 3, 3)).astype("f4")
    put(d, t, GRID, intent=VECTOR, zooms=(2.5,))


@builder("at-4d-field")
def _(t):
    """A smooth 4D displacement field."""
    g = np.meshgrid(*(np.arange(n) for n in (*SHAPE, 4)), indexing="ij")
    d = [
        1.5 * np.sin(g[1] / 3),
        1.2 * np.cos(g[0] / 4),
        0.8 * np.sin(g[2] / 2 + g[0] / 5),
        0.3 * np.cos(g[3] + g[0] / 7),
    ]
    put(np.stack(d, -1).astype("f4"), t, GRID, intent=VECTOR, zooms=(2.5,))


# ------------------------------------------------------------------------------------------------
# Transform files


def itk_text(name: str, parameters, fixed) -> str:
    def row(v):
        return " ".join(repr(float(x)) for x in v)

    return (
        f"#Insight Transform File V1.0\n#Transform 0\nTransform: {name}\n"
        f"Parameters: {row(parameters)}\nFixedParameters: {row(fixed)}\n"
    )


_M2, _M3 = [1.1, 0.1, -0.2, 0.9], [1.1, 0.1, -0.05, -0.2, 0.9, 0.15, 0.05, 0.1, 1.05]
_M4 = [1.1, 0.1, -0.05, 0, -0.2, 0.9, 0.15, 0, 0.05, 0.1, 1.05, 0.1, 0, 0, 0.1, 1.02]
_C2, _C3, _C4 = [1.0, 2.0], [1.0, 2.0, 3.0], [1.0, 2.0, 3.0, 0.5]
_T2, _T3, _T4 = [1.0, -1.0], [1.0, -1.0, 0.5], [1.0, -1.0, 0.5, 0.3]
_V = [0.1, -0.2, 0.15]
_TURN = [np.cos(0.3), -np.sin(0.3), 0, np.sin(0.3), np.cos(0.3), 0, 0, 0, 1]

#: name -> (class, parameters, fixed parameters): one file of every class ITK reads, by dimension
#: (the text after the class's name).
CLASSES: dict[str, tuple[str, list[float], list[float]]] = {}
for _d, _m, _c, _t in (("2", _M2, _C2, _T2), ("3", _M3, _C3, _T3), ("4", _M4, _C4, _T4)):
    CLASSES[f"Affine-{_d}"] = ("AffineTransform", _m + _t, _c)
    CLASSES[f"MatrixOffset-{_d}"] = ("MatrixOffsetTransformBase", _m + _t, _c)
    CLASSES[f"Scale-{_d}"] = ("ScaleTransform", [1.2, 0.8, 1.1, 0.9][: int(_d)], _c)
    CLASSES[f"Translation-{_d}"] = ("TranslationTransform", _t, [])
    CLASSES[f"Identity-{_d}"] = ("IdentityTransform", [], [])
CLASSES |= {
    "CenteredAffine-2": ("CenteredAffineTransform", [*_M2, 3.0, -1.5, *_T2], _C2),
    "CenteredRigid2D-2": ("CenteredRigid2DTransform", [0.3, 3.0, -1.5, *_T2], _C2),
    "CenteredSimilarity2D-2": ("CenteredSimilarity2DTransform", [1.1, 0.3, 3.0, -1.5, *_T2], _C2),
    "Euler2D-2": ("Euler2DTransform", [0.3, *_T2], _C2),
    "Rigid2D-2": ("Rigid2DTransform", [-0.2, *_T2], _C2),
    "Similarity2D-2": ("Similarity2DTransform", [0.9, 0.25, *_T2], _C2),
    "CenteredAffine-3": ("CenteredAffineTransform", [*_M3, 3.0, -1.5, 0.5, *_T3], _C3),
    "CenteredEuler3D-3": ("CenteredEuler3DTransform", [0.2, -0.1, 0.3, 3.0, -1.5, 0.5, *_T3], _C3),
    "CenteredEuler3D-zyx-3": (
        "CenteredEuler3DTransform",
        [0.2, -0.1, 0.3, 3.0, -1.5, 0.5, *_T3],
        [*_C3, 1.0],
    ),
    "Euler3D-3": ("Euler3DTransform", [0.3, -0.2, 0.5, *_T3], [*_C3, 0.0]),
    "Euler3D-zyx-3": ("Euler3DTransform", [0.3, -0.2, 0.5, *_T3], [*_C3, 1.0]),
    "ComposeScaleSkewVersor3D-3": (
        "ComposeScaleSkewVersor3DTransform",
        [*_V, *_T3, 1.1, 0.9, 1.05, 0.05, -0.02, 0.03],
        _C3,
    ),
    "FixedCenterOfRotationAffine-3": ("FixedCenterOfRotationAffineTransform", _M3 + _T3, _C3),
    "QuaternionRigid-3": ("QuaternionRigidTransform", [*_V, 0.96, *_T3], _C3),
    "Rigid3D-3": ("Rigid3DTransform", _TURN + _T3, _C3),
    "ScalableAffine-3": ("ScalableAffineTransform", _M3 + _T3, _C3),
    "ScaleLogarithmic-3": ("ScaleLogarithmicTransform", [0.2, -0.1, 0.05], _C3),
    "ScaleSkewVersor3D-3": (
        "ScaleSkewVersor3DTransform",
        [*_V, *_T3, 1.1, 0.9, 1.05, 0.05, -0.02, 0.03, 0.01, 0.04, -0.03],
        _C3,
    ),
    "ScaleVersor3D-3": ("ScaleVersor3DTransform", [*_V, *_T3, 1.1, 0.9, 1.05], _C3),
    "Similarity3D-3": ("Similarity3DTransform", [*_V, *_T3, 1.1], _C3),
    "VersorRigid3D-3": ("VersorRigid3DTransform", [*_V, *_T3], _C3),
    "Versor-3": ("VersorTransform", _V, _C3),
    # A second rotation, for chains whose rotations do not commute.
    "Euler3D-other-3": ("Euler3DTransform", [-0.4, 0.6, 0.1, 0.0, 1.0, 0.25], [0.0, 0.0, 0.0, 0.0]),
    # A spherical grid no file can describe: its geometry is not among its parameters.
    "AzimuthElevation-3": ("AzimuthElevationToCartesianTransform", _M3 + _T3, _C3),
}
#: The classes whose matrix takes sines and cosines, or whose parameters exponentials.
_MATHS = ("Euler", "Rigid2D", "Similarity2D", "ScaleLogarithmic")


def class_text(name: str) -> str:
    """The text file of :data:`CLASSES`' ``name``."""
    cls, parameters, fixed = CLASSES[name]
    d = name.rsplit("-", 1)[1]
    return itk_text(f"{cls}_double_{d}_{d}", parameters, fixed)


def write_class(name: str, folder: Path) -> Path:
    path = folder / f"{name}.txt"
    path.write_text(class_text(name), encoding="utf-8")
    return path


def _files(*names: str) -> tuple[tuple[str, str], ...]:
    return tuple((f"{n}.txt", class_text(n)) for n in names)


# ------------------------------------------------------------------------------------------------
# The cases

I3 = ("-i", "{gen:at-scalar}", "-r", "{gen:at-reference}")
I2 = ("-i", "{gen:at-2d}", "-r", "{gen:at-2d-reference}")
I4 = ("-i", "{gen:at-series}", "-r", "{gen:at-4d-reference}")
R3, R2, R4 = ("-r", "{gen:at-reference}"), ("-r", "{gen:at-2d-reference}"), I4[2:]
OUT = ("-v", "1", "-o", "{out}")
AFF3, AFF2, AFF4 = (
    ("-t", "{tmp}/Affine-3.txt"),
    ("-t", "{tmp}/Affine-2.txt"),
    ("-t", "{tmp}/Affine-4.txt"),
)
WARP3, WARP2, WARP4 = (
    ("-t", "{gen:at-field}"),
    ("-t", "{gen:at-2d-field}"),
    ("-t", "{gen:at-4d-field}"),
)
ROT3 = ("-t", "{tmp}/Euler3D-3.txt")


def _collapsed_chain(
    kind: str, args: list[str], outputs: list[Path], tmp: Path
) -> tuple[bool, str, object]:
    """The correction of ANTS-187 and ITK-120 against ANTs itself: a chain of linear transforms and
    the one affine transform ANTs collapses it to map every point alike, so they must turn vectors
    and tensors alike; ANTs' own result with the collapsed transform is the known one."""
    import nibabel as nib

    both, out = tmp / "collapsed.mat", tmp / "ants-collapsed.nii.gz"
    chain = [w for a, b in itertools.pairwise(args) if a == "-t" for w in (a, b)]
    image, reference = args[args.index("-i") + 1], args[args.index("-r") + 1]
    for call in (
        ["-d", "3", *chain, "-o", f"Linear[{both}]"],
        ["-d", "3", "-e", kind, "-i", image, "-r", reference, "-t", str(both), "-n", "NearestNeighbor", "-o", str(out)],
    ):  # fmt: skip
        code, _o, err = ants_programs.run_ants(PROGRAM, call)
        if code != 0:
            return False, f"ANTs exit {code}: {err[-200:]}", None
    a, b = (np.asanyarray(nib.load(p).dataobj) for p in (out, outputs[0]))
    worst = float(np.abs(a - b).max() / np.abs(a).max())
    return (
        worst < 1e-12,
        f"ANTs through the collapsed chain: max |diff| {worst:.1e} of its largest",
        worst,
    )


def _case(cid: str, category: str, description: str, *args: str, **kw) -> AntsCase:
    kw.setdefault("stdout", True)
    return AntsCase(cid, category, description, PROGRAM, args, **kw)


# fmt: off
def _cases() -> list[AntsCase]:
    out: list[AntsCase] = []

    def add(cid, category, description, *args, **kw):
        out.append(_case(cid, category, description, *args, **kw))

    # Vectors and tensors.
    v, t = ("-i", "{gen:at-vectors}", *R3), ("-i", "{gen:at-tensors}", *R3)
    k = "kinds/vectors"
    add(f"{k}/index", "vectors", "-e vector through an affine: vectors in index space, turned from the image's axes to the reference's and by the affine's rotation", "-d", "3", "-e", "vector", *v, *AFF3, *OUT, files=_files("Affine-3"))
    add(f"{k}/physical-inverse", "vectors", "-e physical-vector through an inverted affine", "-d", "3", "-e", "6", *v, "-t", "[{tmp}/Affine-3.txt,1]", *OUT, files=_files("Affine-3"))
    add(f"{k}/chain", "vectors", "-e physical-vector through a displacement field and an affine (its approximate inverse Jacobian at each voxel; ANTS-187: the rotations' order)", "-d", "3", "-e", "6", *v, *WARP3, *AFF3, *OUT, files=_files("Affine-3"))
    add(f"{k}/chain-float", "vectors", "--float 1: the same chain, a default value and nearest-neighbour interpolation", "-d", "3", "-e", "1", *v, *WARP3, *AFF3, "--float", "1", "-f", "2", "-n", "NearestNeighbor", *OUT, files=_files("Affine-3"))
    add(f"{k}/two-rotations", "vectors", "two rotations that do not commute (ANTS-187): larmorx's default against ANTs through the same chain collapsed to one transform", "-d", "3", "-e", "6", *v, *ROT3, "-t", "{tmp}/Euler3D-other-3.txt", "-n", "NearestNeighbor", *OUT, files=_files("Euler3D-3", "Euler3D-other-3"), maths=True, fix_expect=functools.partial(_collapsed_chain, "6"))
    add(f"{k}/short", "vectors", "-u short: the vectors cast", "-d", "3", "-e", "1", *v, "-u", "short", *OUT)
    add(f"{k}/scaled", "vectors", "a vector image with a scale in its header (ITK-121: ITK scales the first third of its values)", "-d", "3", "-e", "6", "-i", "{gen:at-vectors-scaled}", *R3, *OUT)
    add(f"{k}/scaled-int16", "vectors", "the same in int16 (ITK-121: ITK corrupts its memory and aborts; larmorx's default reads it)", "-d", "3", "-e", "6", "-i", "{gen:at-vectors-int16-scaled}", *R3, *OUT, nondeterministic="ITK writes outside its memory")
    add(f"{k}/scaled-field", "vectors", "a displacement field with a scale in its header as a transform (ITK-121)", "-d", "3", *I3, "-t", "{gen:at-vectors-scaled}", *OUT)
    add(f"{k}/inverted-scale", "vectors", "a rotation and an inverted ScaleTransform (ITK-122: its matrix stays the identity in ITK)", "-d", "3", "-e", "6", *v, *ROT3, "-t", "[{tmp}/Scale-3.txt,1]", *OUT, files=_files("Euler3D-3", "Scale-3"), maths=True, one_mode=("ANTS-187",))
    k = "kinds/tensors"
    add(f"{k}/affine", "tensors", "-e tensor through an affine: interpolated as logarithms, turned by the preservation of the principal direction; -f gives the background's diffusivity", "-d", "3", "-e", "tensor", *t, *AFF3, "-f", "0.0007", *OUT, files=_files("Affine-3"), maths=True)
    add(f"{k}/chain", "tensors", "through a displacement field and an affine (ITK-120: the rotations' order), no background value", "-d", "3", "-e", "2", *t, *WARP3, *AFF3, *OUT, files=_files("Affine-3"), maths=True)
    add(f"{k}/chain-float", "tensors", "--float 1: the same chain", "-d", "3", "-e", "2", *t, *WARP3, *AFF3, "-f", "0.0007", "--float", "1", *OUT, files=_files("Affine-3"), maths=True)
    add(f"{k}/two-rotations", "tensors", "two rotations that do not commute (ITK-120): larmorx's default against ANTs through the same chain collapsed to one transform", "-d", "3", "-e", "2", *t, *ROT3, "-t", "{tmp}/Euler3D-other-3.txt", "-n", "NearestNeighbor", *OUT, files=_files("Euler3D-3", "Euler3D-other-3"), maths=True, fix_expect=functools.partial(_collapsed_chain, "2"))
    add(f"{k}/zeros", "tensors", "background tensors on an oblique grid: the signs of their zeros are the direction's (random testing, 2026-12-24)", "-d", "3", "-e", "2", "-i", "{gen:at-tensors-oblique}", "-r", "{gen:at-tensors-oblique}", "-n", "NearestNeighbor", *OUT, maths=True)
    add("kinds/scalar/permuted", "scalar", "two permuted grids: the zeros of the output's direction keep the input's signs (random testing, 2026-12-24)", "-d", "3", "-i", "{gen:at-scalar-turned}", "-r", "{gen:at-permuted-reference}", *OUT)
    add(f"{k}/output-type", "tensors", "-u float, which ANTs ignores for tensors (ANTS-189)", "-d", "3", "-e", "2", *t, "-n", "NearestNeighbor", "-u", "float", *OUT, maths=True)
    add(f"{k}/matrices", "tensors", "a file of nine values per voxel: the upper triangle of each 3 x 3 matrix", "-d", "3", "-e", "2", "-i", "{gen:at-matrices}", *R3, *OUT, maths=True)
    add(f"{k}/inverted-scale", "tensors", "an inverted ScaleTransform (ITK-122)", "-d", "3", "-e", "2", *t, "-t", "[{tmp}/Scale-3.txt,1]", *OUT, files=_files("Scale-3"), maths=True)
    # Series, channels, five dimensions.
    k = "kinds/series"
    s = ("-i", "{gen:at-series}", *R3)
    add(f"{k}/verbose", "series", "-e time-series: every volume, listed with --verbose 1", "-d", "3", "-e", "time-series", *s, *AFF3, *OUT, files=_files("Affine-3"))
    add(f"{k}/one-volume", "series", "--time-index 2: one volume of the series", "-d", "3", "-e", "3", "--time-index", "2", *s, *AFF3, *OUT, files=_files("Affine-3"))
    add(f"{k}/three-dimensional", "series", "-e 3 of a 3D file: a series of one volume", "-d", "3", "-e", "3", *I3, *OUT)
    add(f"{k}/index-of-a-scalar", "series", "--time-index without -e 3 is not used: a 4D file is refused as a scalar image", "-d", "3", "-e", "0", "--time-index", "2", *s, *OUT, expect="error")
    add(f"{k}/index-beyond", "series", "--time-index beyond the series", "-d", "3", "-e", "3", "--time-index", "9", *s, *OUT, expect="error")
    k = "kinds/channels"
    add(f"{k}/five", "channels", "-e multichannel: five channels", "-d", "3", "-e", "multichannel", "-i", "{gen:at-channels}", *R3, *WARP3, *OUT)
    add(f"{k}/one", "channels", "-e 4 of a scalar image: written as a scalar image", "-d", "3", "-e", "4", *I3, *OUT)
    add(f"{k}/tensors", "channels", "-e 4 of a tensor image: ITK's order of its six elements, written as a vector", "-d", "3", "-e", "4", "-i", "{gen:at-tensors}", *R3, *OUT)
    add(f"{k}/int-float", "channels", "--float 1 -u int", "-d", "3", "-e", "4", "-i", "{gen:at-channels}", *R3, "--float", "1", "-u", "int", *OUT)
    k = "kinds/five-dimensional"
    add(f"{k}/sub-bricks", "five-dimensional", "-e five-dimensional: AFNI's sub-bricks along the fifth axis", "-d", "3", "-e", "five-dimensional", "-i", "{gen:at-five}", *R3, *AFF3, *OUT, files=_files("Affine-3"))
    add(f"{k}/two-axes", "five-dimensional", "three volumes along the fourth axis too (ANTS-188: ANTs keeps the last)", "-d", "3", "-e", "5", "-i", "{gen:at-five-full}", *R3, *OUT)
    # Files that are not of the kind -e says (ANTS-190, ITK-124).
    for cid, e, image, what in (
        ("scalar-as-vectors", "1", "at-scalar", "a scalar image read as vectors"),
        ("channels-as-vectors", "1", "at-channels", "five channels read as 3-component vectors"),
        ("series-as-channels", "4", "at-series", "a series read as channels: its first volume"),
        ("vectors-as-series", "3", "at-vectors", "a vector image read as a series: gray values (ITK-124)"),
        ("channels-as-series", "3", "at-channels", "five channels read as a series (ITK-124)"),
        ("five-as-series", "3", "at-five-full", "a five-dimensional image read as a series: its first 4D block"),
    ):  # fmt: skip
        add(f"kinds/other/{cid}", "other-kind", f"{what}; larmorx's default refuses", "-d", "3", "-e", e, "-i", f"{{gen:{image}}}", *R3, *OUT)
    add("kinds/other/channels-as-tensors", "other-kind", "five channels read as tensors: no conversion (ANTs crashes)", "-d", "3", "-e", "2", "-i", "{gen:at-channels}", *R3, *OUT, expect="error")
    add("kinds/other/vectors-as-scalar", "other-kind", "a vector image without -e", "-d", "3", "-i", "{gen:at-vectors}", *R3, *OUT, expect="error")
    add("kinds/other/reference-4d", "other-kind", "a 4D reference: its first volume's grid (ITK-02: with the identity direction)", "-d", "3", "-i", "{gen:at-scalar}", "-r", "{gen:at-series}", *OUT)

    # 2D and 4D.
    for d, image, labels, warp, aff, name in (
        ("2", I2, ("-i", "{gen:at-2d-labels}", *R2), WARP2, AFF2, "Affine-2"),
        ("4", I4, ("-i", "{gen:at-4d-labels}", *R4), WARP4, AFF4, "Affine-4"),
    ):
        k = f"dimension-{d}"
        for interp in ("Linear", "NearestNeighbor", "BSpline", "BSpline[2]", "BSpline[5]", "Gaussian", "Gaussian[1.5,2]", "LanczosWindowedSinc", "CosineWindowedSinc", "HammingWindowedSinc", "WelchWindowedSinc", "BlackmanWindowedSinc"):  # fmt: skip
            add(f"{k}/interpolation/{interp}", k, f"-d {d} -n {interp} through an affine", "-d", d, *image, *aff, "-n", interp, "-f", "3.5", *OUT, files=_files(name), maths=interp.endswith("Sinc") or interp.startswith("Gaussian"))
        for interp in ("GenericLabel", "MultiLabel", "MultiLabel[0.8]"):
            add(f"{k}/interpolation/{interp}", k, f"-d {d} -n {interp} -u uchar: labels", "-d", d, *labels, *aff, "-n", interp, "-u", "uchar", *OUT, files=_files(name))
        add(f"{k}/chain", k, f"-d {d}: a displacement field and an affine", "-d", d, *image, *warp, *aff, *OUT, files=_files(name))
        add(f"{k}/chain-float", k, f"-d {d} --float 1: the same chain, B-spline interpolation", "-d", d, *image, *warp, *aff, "-n", "BSpline", "--float", "1", *OUT, files=_files(name))
        add(f"{k}/identity", k, f"-d {d} without -t", "-d", d, *image, *OUT)
        add(f"{k}/inverse", k, f"-d {d}: an inverted affine, -u short", "-d", d, *image, "-t", f"[{{tmp}}/{name}.txt,1]", "-u", "short", *OUT, files=_files(name))
        add(f"{k}/inverted-field", k, f"-d {d}: a displacement field has no inverse", "-d", d, *image, "-t", f"[{warp[1]},1]", *OUT, expect="error")
        vectors = f"{{gen:at-{d}d-vectors}}"
        ref = R2 if d == "2" else R4
        add(f"{k}/vectors", k, f"-d {d} -e vector through a chain (ANTS-187)", "-d", d, "-e", "1", "-i", vectors, *ref, *warp, *aff, *OUT, files=_files(name))
        add(f"{k}/physical-vectors-float", k, f"-d {d} -e physical-vector --float 1", "-d", d, "-e", "6", "-i", vectors, *ref, *aff, "--float", "1", *OUT, files=_files(name))
        add(f"{k}/channels", k, f"-d {d} -e multichannel", "-d", d, "-e", "4", "-i", f"{{gen:at-{d}d-channels}}", *ref, *aff, *OUT, files=_files(name))
    add("dimension-2/series", "dimension-2", "-d 2 -e 3: 2D images along a third axis", "-d", "2", "-e", "3", "-i", "{gen:at-2d-series}", *R2, *AFF2, *OUT, files=_files("Affine-2"))
    add("dimension-2/index-beyond", "dimension-2", "-d 2 --time-index beyond the series (ANTS-192: ANTs checks other memory, then throws)", "-d", "2", "-e", "3", "--time-index", "9", "-i", "{gen:at-2d-series}", *R2, *OUT, expect="error")
    add("dimension-2/five-dimensional", "dimension-2", "-d 2 -e 5 (ANTS-188: ANTs crashes; larmorx's default resamples every sub-brick)", "-d", "2", "-e", "5", "-i", "{gen:at-2d-five}", *R2, *AFF2, *OUT, files=_files("Affine-2"), nondeterministic="ANTs writes outside its indices")
    add("dimension-4/five-dimensional", "dimension-4", "-d 4 -e 5 (ANTS-188: ANTs crashes)", "-d", "4", "-e", "5", "-i", "{gen:at-five-full}", *R4, *AFF4, *OUT, files=_files("Affine-4"), nondeterministic="ANTs reads an index it never set")
    add("dimension-2/tensors", "dimension-2", "-d 2 -e tensor: not implemented in ANTs", "-d", "2", "-e", "2", "-i", "{gen:at-2d-channels}", *R2, *OUT, expect="error")
    for e, what in (("2", "tensor"), ("3", "time-series")):
        add(f"dimension-4/{what}", "dimension-4", f"-d 4 -e {what}: not implemented in ANTs, which ends with exit status 0 (ANTS-191)", "-d", "4", "-e", e, *I4, "-v", "1", "-o", "{out}", outputs=())
    add("dimension-5", "errors", "-d 5", "-d", "5", *I3, *OUT, expect="error")
    add("dimension-2/three-dimensional-transform", "dimension-2", "a 3D transform file with -d 2", "-d", "2", *I2, *AFF3, *OUT, files=_files("Affine-3"), expect="error")
    add("dimension-3/two-dimensional-image", "errors", "a 2D image with -d 3", "-d", "3", "-i", "{gen:at-2d}", *R3, *OUT, expect="error")
    add("dimension-3/two-dimensional-reference", "dimension-3", "a 2D reference with -d 3: one slice", "-d", "3", "-i", "{gen:at-scalar}", *R2, *OUT)

    # Every transform class.
    for name in CLASSES:
        d = name.rsplit("-", 1)[1]
        if name in ("Euler3D-other-3",):
            continue
        image, ref = {"2": (I2, R2), "3": (I3, R3), "4": (I4, R4)}[d]
        f = "{tmp}/" + name + ".txt"
        maths = any(m in name for m in _MATHS)
        refused = name in ("Rigid3D-3", "AzimuthElevation-3")
        kw = {"files": _files(name), "maths": maths}
        k = f"classes/{name}"
        if refused:
            why = (
                "ITK cannot read the class it writes (ITK-123); larmorx's default can"
                if name == "Rigid3D-3"
                else "its geometry is not in the file"
            )
            add(k, "classes", f"-t {CLASSES[name][0]}, -d {d}: {why}", "-d", d, *image, "-t", f, *OUT, **({"expect": "divergence", "reason": f"{why} (ITK-125): ITK maps through a default spherical grid; larmorx refuses the file"} if name != "Rigid3D-3" else {}), **kw)
            continue
        add(f"{k}/apply", "classes", f"-t {CLASSES[name][0]}, -d {d}", "-d", d, *image, "-t", f, *OUT, **kw)
        add(f"{k}/inverse", "classes", f"-t [{CLASSES[name][0]},1], -d {d}, --float 1", "-d", d, *image, "-t", f"[{f},1]", "--float", "1", *OUT, **kw)
        text = {"outputs": ("{out:t.txt}",)}
        add(f"{k}/written", "classes", f"-o CompositeTransform[...] of {CLASSES[name][0]} and its inverse, -d {d}: the classes and parameters ITK writes", "-d", d, "-t", f, "-t", f"[{f},1]", "-v", "1", "-o", "CompositeTransform[{out:t.txt}]", **text, **kw)
        if not name.startswith("Identity"):
            add(f"{k}/collapsed", "classes", f"-o Linear[...] of an inverted {CLASSES[name][0]}, -d {d}" + (" (ITK-122: the identity)" if "Scale-" in name or "ScaleL" in name else ""), "-d", d, "-t", f"[{f},1]", "-v", "1", "-o", "Linear[{out:t.txt}]", **text, **kw)

    # Transforms made from two images.
    k = "initializers"
    add(f"{k}/centres-3", k, "-t [fixed,moving,0]: the images' centres, -d 3", "-d", "3", *I3, "-t", "[{gen:at-reference},{gen:at-scalar},0]", *OUT)
    add(f"{k}/masses-3", k, "-t [fixed,moving,1]: the centres of mass", "-d", "3", *I3, "-t", "[{gen:at-scalar},{gen:head-float32},1]", *OUT)
    add(f"{k}/origins-3-float", k, "-t [fixed,moving,2] --float 1: the origins", "-d", "3", *I3, "-t", "[{gen:at-reference},{gen:at-scalar},2]", "--float", "1", *OUT)
    add(f"{k}/chain-3", k, "a chain of a file and two images, written as a composite", "-d", "3", *AFF3, "-t", "[{gen:at-reference},{gen:at-scalar},2]", "-v", "1", "-o", "CompositeTransform[{out:t.txt}]", files=_files("Affine-3"), outputs=("{out:t.txt}",))
    add(f"{k}/centres-2", k, "-d 2", "-d", "2", *I2, "-t", "[{gen:at-2d-reference},{gen:at-2d},0]", *OUT)
    add(f"{k}/centres-4", k, "-d 4", "-d", "4", *I4, "-t", "[{gen:at-4d-reference},{gen:at-series},0]", *OUT)
    add(f"{k}/vectors", k, "a vector image as an initializer's (ITK-124: gray values)", "-d", "3", *I3, "-t", "[{gen:at-scalar},{gen:at-vectors},1]", *OUT)

    # The command line.
    k = "command-line"
    add(f"{k}/help", k, "--help: ANTs' menu", "--help", outputs=())
    add(f"{k}/short-help", k, "-h: the short menu", "-h", outputs=())
    add(f"{k}/no-arguments", k, "no argument: the menu, exit status 1", expect="error")
    add(f"{k}/default-dimension", k, "without -d: 3; -z changes nothing", *I3, *AFF3, "-z", "1", *OUT, files=_files("Affine-3"))
    add(f"{k}/identity-keyword", k, "-t identity and -t [identity,1]", "-d", "3", *I3, "-t", "identity", "-t", "[identity,1]", *OUT)
    add(f"{k}/quiet", k, "-e 0 and -v 0", "-d", "3", "-e", "0", *I3, *AFF3, "-v", "0", "-o", "{out}", files=_files("Affine-3"))
    add(f"{k}/physical-vector", k, "-e physical-vector by its name", "-d", "3", "-e", "physical-vector", *v, *AFF3, *OUT, files=_files("Affine-3"))
    add(f"{k}/multilabel-alpha", k, "-n MultiLabel[sigma,alpha] in 2D: ANTs ignores alpha (ANTS-33)", "-d", "2", "-i", "{gen:at-2d-labels}", "-r", "{gen:at-2d-reference}", "-n", "MultiLabel[1.5,2]", *OUT, maths=True)
    add(f"{k}/generic-label-linear", k, "-n GenericLabel[Linear] in 2D", "-d", "2", "-i", "{gen:at-2d-labels}", "-r", "{gen:at-2d-reference}", "-n", "GenericLabel[Linear]", *OUT)
    add(f"{k}/no-output", k, "without -o ANTs writes nothing and ends with exit status 0 (ANTS-193)", "-d", "3", *I3, "-v", "1", outputs=())
    add(f"{k}/exponent-default", k, "-f 1e2", "-d", "3", *I3, "-f", "1e2", *OUT)
    for cid, what, *args in (
        ("invalid-flag", "an option ANTs does not have", "-d", "3", *I3, "--bogus", "3", *OUT),
        ("unknown-type", "-e 7", "-d", "3", "-e", "7", *I3, *OUT),
        ("dimension-text", "-d x: not a number", "-d", "x", *I3, *OUT),
        ("default-text", "-f abc: not a number", "-d", "3", *I3, "-f", "abc", *OUT),
        ("no-reference", "without -r", "-d", "3", "-i", "{gen:at-scalar}", *OUT),
        ("no-input", "without -i", "-d", "3", *R3, *OUT),
        ("no-input-bracket", "-o [file,0] without -i", "-d", "3", *R3, "-v", "1", "-o", "[{out},0]"),
        ("missing-input", "an input that does not exist", "-d", "3", "-i", "{missing:none.nii.gz}", *R3, *OUT),
        ("missing-reference", "a reference that does not exist", "-d", "3", "-i", "{gen:at-scalar}", "-r", "{missing:none.nii.gz}", *OUT),
        ("missing-transform", "a transform that does not exist", "-d", "3", *I3, "-t", "{missing:none.mat}", *OUT),
        ("missing-transform-2d", "a transform that does not exist, -d 2", "-d", "2", *I2, "-t", "{missing:none.mat}", *OUT),
        ("missing-initializer", "an initializer's image that does not exist", "-d", "3", *I3, "-t", "[{missing:none.nii.gz},{gen:at-scalar},0]", *OUT),
        ("unknown-interpolator", "-n Bogus", "-d", "3", *I3, "-n", "Bogus", *OUT),
        ("spline-order", "-n BSpline[7]", "-d", "3", *I3, "-n", "BSpline[7]", *OUT),
        ("linear-without-name", "-o Linear without a file", "-d", "3", *I3, "-v", "1", "-o", "Linear"),
        ("field-without-name", "-o DisplacementField without a file", "-d", "3", *I3, "-v", "1", "-o", "DisplacementField"),
        ("linear-of-a-field", "-o Linear of a displacement field, -d 2", "-d", "2", *WARP2, "-v", "1", "-o", "Linear[{out:t.txt}]"),
    ):  # fmt: skip
        add(f"{k}/{cid}", "errors", what, *args, expect="error")
    return out


# fmt: on
CASES: list[AntsCase] = _cases()


def output_scenarios():
    """Transform outputs of 2D and 4D chains (``ants_transform_output``'s comparison: MATLAB bytes,
    HDF5 datasets, NIfTI vectors)."""
    from larmorx_validation.parity.ants_transform_output import OutputScenario

    out = []
    for d in ("2", "4"):
        ref = ("-r", f"{{image:at-{d}d-reference}}")
        warp, aff = ("-t", f"{{image:at-{d}d-field}}"), ("-t", f"[{{class:Affine-{d}}},1]")
        single = ("--float", "1")
        for cid, desc, name, args in (
            ("linear.mat", "-o Linear[x.mat,1]", "l.mat", (*aff, "-o", "Linear[{out}/l.mat,1]")),
            ("linear.h5", "-o Linear[x.h5] --float 1", "l.h5", (*aff, *single, "-o", "Linear[{out}/l.h5]")),
            ("composite.mat", "-o CompositeTransform[x.mat]", "c.mat", (*aff, *aff, "-o", "CompositeTransform[{out}/c.mat]")),
            ("composite.h5", "-o CompositeTransform[x.h5] of a field and an affine", "c.h5", (*warp, *aff, "-o", "CompositeTransform[{out}/c.h5]")),
            ("field.nii.gz", "-o DisplacementField[x.nii.gz] of a field and an affine", "f.nii.gz", (*ref, *warp, *aff, "-o", "DisplacementField[{out}/f.nii.gz]")),
            ("field-linear.nii.gz", "-o [x.nii.gz,1] of an affine, --float 1", "f.nii.gz", (*ref, *aff, *single, "-o", "[{out}/f.nii.gz,1]")),
            ("field.h5", "-o DisplacementField[x.h5]", "f.h5", (*ref, *aff, "-o", "DisplacementField[{out}/f.h5]")),
            ("field.hdf5", "-o DisplacementField[x.hdf5] --float 1", "f.hdf5", (*ref, *aff, *single, "-o", "DisplacementField[{out}/f.hdf5]")),
            ("no-transforms.mat", "-o CompositeTransform[x.mat] without -t", "e.mat", ("-o", "CompositeTransform[{out}/e.mat]")),
        ):  # fmt: skip
            out.append(
                (
                    f"transform-output/dimension-{d}/{cid}",
                    "transform-output",
                    f"-d {d} {desc}",
                    OutputScenario(args, (name,), dimension=d),
                )
            )
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    """The record's lines on these cases."""
    maths = {c.id for c in CASES if c.maths}
    done = [r for r in results if r.status == PASS]
    exact = [r for r in done if r.case not in maths]
    through = [r for r in done if r.case in maths]

    def identical(r: CaseResult) -> bool:
        return all(c.value == 0 for c in r.checks if c.name.endswith("bit-identical"))

    native = [
        r
        for r in through
        if all(c.detail.startswith("0 of ") for c in r.checks if "as built" in c.name)
    ]
    refused = sum(r.status == BOTH_ERROR for r in results)
    return [
        f"**Beyond 3D scalar images** (every `-e` kind, 2D and 4D, every transform class ITK reads, "
        f"initializers, menus, messages): {len(done)} of {len(results)} cases pass and {refused} are "
        f"refused by both. {sum(map(identical, exact))} of the {len(exact)} that do not go through the "
        f"platform's maths library are bit-identical to ANTs as built, standard output included; of the "
        f"{len(through)} that do, {sum(map(identical, through))} are bit-identical to ANTs with "
        f"CORE-MATH's functions ({len(native)} to ANTs as built too).",
        *ants_programs.known_summary(results),
    ]
