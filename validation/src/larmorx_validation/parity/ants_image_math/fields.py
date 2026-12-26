# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations on images of vectors, displacement fields and diffusion tensors: ``vm``,
``v+``, ``v-``, ``vmresample``, ``ExtractVectorComponent``, ``ComponentToVector``,
``FuseNImagesIntoNDVectorField``, ``SetTimeSpacingWarp``, ``ReplicateDisplacement``, ``InvId``,
``Lipschitz``, ``KinematicTensor``, ``ReflectionMatrix``, ``MakeAffineTransform`` and the 21
operations on tensors."""

from __future__ import annotations

import functools

import numpy as np

from larmorx_validation.parity.ants_image_math.common import F, image_math
from larmorx_validation.parity.ants_image_math.labels import add as _add
from larmorx_validation.parity.ants_image_math.tables import _close, _data, put_series
from larmorx_validation.parity.ants_inputs import AFFINE, builder
from larmorx_validation.parity.ants_programs import AntsCase

CASES: list[AntsCase] = []
S3, S2, S4 = (11, 9, 7), (17, 13), (6, 5, 5, 4)
VECTOR, DISPLACEMENT, TENSOR = 1007, 1006, 1005
T1_MASK = "{in:" + F + "/anat/sub-01_desc-brain_mask.nii.gz}"
#: The upper triangle row by row (ITK's order) of the lower one (NIfTI's), and back.
UPPER = [0, 1, 3, 2, 4, 5]


def add(*a, **kw):
    _add(*a, cases=CASES, **kw)


def _smooth(seed: int, shape) -> np.ndarray:
    from scipy.ndimage import gaussian_filter

    d = gaussian_filter(np.random.default_rng(seed).normal(size=shape), 1.5)
    return d / d.std()


def _put(name: str, doc: str, make, *, intent: int = VECTOR, affine=AFFINE):
    """An image of the last axis' values per voxel (``intent`` 0: a scalar image)."""

    @builder(name)
    def build(t):
        import nibabel as nib

        d = np.asarray(make(), "f4")
        if intent:
            d = d.reshape(d.shape[:-1] + (1,) * (5 - d.ndim) + d.shape[-1:])
        img = nib.Nifti1Image(d, affine)
        img.header["intent_code"] = intent
        img.header["descrip"] = b"larmorx parity"
        img.set_qform(affine, code=1)
        img.set_sform(affine, code=1)
        nib.save(img, t)

    build.__doc__ = doc


def _field(seed: int, shape, scale: float = 1.5) -> np.ndarray:
    return np.stack([_smooth(seed + k, shape) * scale for k in range(len(shape))], -1)


for _n, _s, _d in (("", S3, 3), ("-2d", S2, 2), ("-4d", S4, 4)):
    _put(f"field{_n}", f"Vectors of {_d} components, smooth in space (mm).", functools.partial(_field, 301, _s))  # fmt: skip
    _put(f"field-back{_n}", "The field before with the opposite sign, and a little noise.", functools.partial(lambda s: -_field(301, s) + 0.1 * _field(311, s), _s))  # fmt: skip
    _put(f"field-scalar{_n}", "A scalar image on the field's grid.", functools.partial(_smooth, 321, _s), intent=0)  # fmt: skip
_put("field-displacement", "The field with the intent of a displacement field.", lambda: _field(301, S3), intent=DISPLACEMENT)  # fmt: skip
_put("field-displacement-2d", "The same in 2D.", lambda: _field(301, S2), intent=DISPLACEMENT)
_put("field-displacement-4d", "The same in 4D.", lambda: _field(301, S4), intent=DISPLACEMENT)
_put("field-other", "Vectors on a larger grid.", lambda: _field(331, (14, 12, 9)))
_put("field-smaller", "Vectors on a smaller grid.", lambda: _field(341, (7, 6, 5)))
_put("field-two", "Two values per voxel in 3D.", lambda: _field(301, S3)[..., :2])
_put("field-four", "Four values per voxel in 3D.", lambda: np.concatenate([_field(301, S3), _field(351, S3)[..., :1]], -1))  # fmt: skip

#: The deformation x -> F x, known everywhere.
DEFORMATION = np.array([[1.1, 0.2, 0.0], [-0.1, 0.9, 0.05], [0.0, 0.1, 1.2]])


def _lps(shape, affine=AFFINE) -> np.ndarray:
    """Each voxel's physical point as ITK has it."""
    index = np.stack(np.indices(shape), -1).astype(float)
    return (index @ affine[:3, :3].T + affine[:3, 3]) * [-1, -1, 1]


_put("field-affine", "The displacements of a known affine deformation.", lambda: _lps(S3) @ (DEFORMATION - np.eye(3)).T)  # fmt: skip


def _matrices(seed: int, shape=S3) -> np.ndarray:
    """Diffusion tensors in mm²/s."""
    q = np.random.default_rng(seed).normal(size=(*shape, 3, 3)) * 0.6 + np.eye(3)
    return np.einsum("...ik,...jk->...ij", q, q) * 1e-3


def _triangle(m: np.ndarray) -> np.ndarray:
    return np.stack([m[..., i, j] for i, j in ((0, 0), (1, 0), (1, 1), (2, 0), (2, 1), (2, 2))], -1)


def _full(stored: np.ndarray) -> np.ndarray:
    """The matrices of a NIfTI file's lower triangles."""
    m = np.empty((*stored.shape[:-1], 3, 3))
    for k, (i, j) in enumerate(((0, 0), (1, 0), (1, 1), (2, 0), (2, 1), (2, 2))):
        m[..., i, j] = m[..., j, i] = stored[..., k]
    return m


def _odd_tensors() -> np.ndarray:
    """A background of zeros, tensors along the image's axes, in m²/s, with NaN and infinities."""
    d = _triangle(_matrices(361))
    d[:3] = 0
    for k in (1, 3, 4):
        d[3, ..., k] = 0
    d[4, 2, 2, 0], d[5, 2, 2, 1] = np.nan, np.inf
    d[6] *= 1e-6
    return d


_put("tensors", "Diffusion tensors (mm²/s).", lambda: _triangle(_matrices(361)), intent=TENSOR)
_put("tensors-odd", "Tensors of zeros, along the axes, in m²/s, with a NaN and an infinity.", _odd_tensors, intent=TENSOR)  # fmt: skip
_put("tensors-negative", "Tensors with negative eigenvalues.", lambda: _triangle(_matrices(362) - np.eye(3) * 5e-4), intent=TENSOR)  # fmt: skip
_put("tensors-as-vectors", "The tensors as six values per voxel, the upper triangle row by row.", lambda: _triangle(_matrices(361))[..., UPPER])  # fmt: skip
_put("tensors-nine", "Nine values per voxel.", lambda: _matrices(361).reshape(*S3, 9))
_put("tensors-ras", "The tensors on a grid whose axes are the physical ones (RAS+).", lambda: _triangle(_matrices(361)), intent=TENSOR, affine=np.diag([1.2, 0.9, 2.0, 1.0]))  # fmt: skip
LAS = np.diag([-1.2, 0.9, 2.0, 1.0])


def _put_volumes(name: str, doc: str, make, affine=AFFINE):
    @builder(name)
    def build(t):
        put_series(make(), t, tr=1.0, affine=affine)

    build.__doc__ = doc


_put_volumes("tensor-volumes", "The tensors as six volumes, the upper triangle row by row.", lambda: _triangle(_matrices(361))[..., UPPER])  # fmt: skip
_put_volumes("tensor-volumes-las", "The same with the first axis to the left.", lambda: _odd_tensors()[..., UPPER], affine=LAS)  # fmt: skip
_put_volumes("tensor-volumes-b0", "The same after an image without diffusion weighting.", lambda: np.concatenate([_smooth(371, S3)[..., None], _triangle(_matrices(361))[..., UPPER]], -1))  # fmt: skip
_put_volumes("tensor-volumes-five", "Five volumes.", lambda: _triangle(_matrices(361))[..., :5])
_put_volumes("tensor-mask", "Half of the tensors' grid.", lambda: _smooth(372, S3) > 0)
_put_volumes("tensor-mask-other", "A mask on a larger grid.", lambda: _smooth(373, (14, 12, 9)) > 0)
for _k, _e in enumerate(("xx", "xy", "xz", "yy", "yz", "zz")):
    _put_volumes(f"element-{_e}", f"The tensors' element {_e}.", functools.partial(lambda k: _triangle(_matrices(361))[..., UPPER[k]], _k))  # fmt: skip


def gen(name: str) -> str:
    return "{gen:" + name + "}"


V, W = gen("field"), gen("field-back")
DIMS = (("3", ""), ("2", "-2d"), ("4", "-4d"))

A = "vector-arithmetic"
for dim, n in DIMS:
    f, g, s = gen(f"field{n}"), gen(f"field-back{n}"), gen(f"field-scalar{n}")
    for op, word in (("vm", "product"), ("v+", "sum"), ("v-", "difference")):
        add(f"{A}/{word}-{dim}d", A, f"the {word} of two fields (-d {dim})", op, f, g, dim=dim)
    add(f"{A}/number-{dim}d", A, "a field times a number", "vm", f, "2.5", dim=dim)
    add(f"{A}/scalar-{dim}d", A, "a field times a scalar image: its value for every component (in 4D ANTs gives the last one an alpha of 1, ANTS-216)", "vm", f, s, dim=dim)  # fmt: skip
    add(f"{A}/resample-{dim}d", A, "vmresample: zeros in ANTs (ANTS-217)", "vmresample", f, g, dim=dim)  # fmt: skip
add(f"{A}/larger", A, "a second field on a larger grid, read at the first one's indices", "v+", V, gen("field-other"))  # fmt: skip
add(f"{A}/smaller", A, "a second field on a smaller grid: ANTs reads outside it (ANTS-07)", "v+", V, gen("field-smaller"), undefined_values="ANTs reads the second image outside its voxels")  # fmt: skip
add(f"{A}/two-values", A, "two values per voxel in 3D: multiplied, as a gray value and its alpha (ANTS-216)", "v+", gen("field-two"), "1")  # fmt: skip
add(f"{A}/four-values", A, "four values per voxel in 3D: the first three (ANTS-216)", "v+", gen("field-four"), "1")  # fmt: skip
add(f"{A}/resample-number", A, "vmresample with a number: zeros in ANTs (ANTS-217)", "vmresample", V, "2")  # fmt: skip
add(f"{A}/missing", A, "a second image that is not there: ANTs crashes", "vm", V, "{missing:none.nii}", expect="error")  # fmt: skip


def _check_resampled(args, outputs, _tmp):
    """ANTS-217: linear interpolation of each component, the same extent, with SciPy."""
    from scipy.ndimage import map_coordinates

    first, second = _data(args[3])[..., 0, :], _data(args[4])[..., 0, :]
    n, m = first.shape[:3], second.shape[:3]
    at = np.stack(np.indices(n)) * (np.array(m) / n)[:, None, None, None]
    inside = (at < np.array(m)[:, None, None, None] - 0.5).all(0)
    got, good = _data(outputs[0])[..., 0, :], []
    for c in range(3):
        out = map_coordinates(second[..., c], at, order=1, mode="nearest")
        good.append(np.abs(got[..., c] - np.where(inside, out, first[0, 0, 0, c])).max())
    return max(good) < 1e-5, f"SciPy: max |diff| {max(good):.1e}", max(good)


add(f"{A}/resample-other", A, "vmresample of a field on another grid (ANTS-217)", "vmresample", V, gen("field-other"), fix_expect=_check_resampled)  # fmt: skip

C = "vector-components"
for dim, n in DIMS:
    f, s = gen(f"field{n}"), gen(f"field-scalar{n}")
    add(f"{C}/extract-{dim}d", C, "the second component", "ExtractVectorComponent", f, "1", dim=dim)
    add(f"{C}/compose-{dim}d", C, "three images as one of three channels", "ComponentToVector", s, s, s, dim=dim)  # fmt: skip
    add(f"{C}/spacing-{dim}d", C, "another spacing of the last axis", "SetTimeSpacingWarp", f, "3.5", dim=dim)  # fmt: skip
add(f"{C}/extract-beyond", C, "a component the image does not have: a line, exit 0", "ExtractVectorComponent", V, "7", stdout=True, expect="error")  # fmt: skip
add(f"{C}/extract-scalar", C, "the only component of a scalar image", "ExtractVectorComponent", gen("field-scalar"), "0")  # fmt: skip
add(f"{C}/extract-tensor", C, "an element of a tensor in ITK's order", "ExtractVectorComponent", gen("tensors"), "2")  # fmt: skip
add(f"{C}/compose-one", C, "one image: a scalar image", "ComponentToVector", gen("field-scalar"))
add(f"{C}/compose-sizes", C, "images of two sizes: an error, exit 1", "ComponentToVector", gen("field-scalar"), gen("tensor-mask-other"), expect="error")  # fmt: skip
add(f"{C}/fuse", C, "a field from three images", "FuseNImagesIntoNDVectorField", gen("field-scalar"), gen("tensor-mask"), gen("element-xx"))  # fmt: skip
add(f"{C}/fuse-two", C, "two images in 3D: ANTs crashes", "FuseNImagesIntoNDVectorField", gen("field-scalar"), gen("tensor-mask"), expect="error")  # fmt: skip


def _check_turned(sign: float, args, outputs, _tmp):
    """ITK-168: the component with the sign of its axis in LPS+."""
    truth = _data(args[3])[..., int(args[4])].reshape(_data(outputs[0]).shape) * sign
    return _close(_data(outputs[0]), truth, "the component", 1e-7)


for dim, _signs in (("2", (-1, -1)), ("4", (-1, -1, 1, 1))):
    for _k, _sign in enumerate(_signs):
        add(f"{C}/displacement-{dim}d-{_k}", C, "a displacement field's component: ITK turns two of every three values (ITK-168)", "ExtractVectorComponent", gen(f"field-displacement-{dim}d"), str(_k), dim=dim, fix_expect=functools.partial(_check_turned, _sign))  # fmt: skip
    add(f"{C}/spacing-displacement-{dim}d", C, "read and written with ITK's signs (ITK-168)", "SetTimeSpacingWarp", gen(f"field-displacement-{dim}d"), "3", dim=dim)  # fmt: skip
add(f"{C}/spacing-displacement", C, "a displacement field keeps its intent and its RAS+ vectors", "SetTimeSpacingWarp", gen("field-displacement"), "3")  # fmt: skip
add(f"{C}/spacing-default", C, "a spacing of 1", "SetTimeSpacingWarp", V)
add(f"{C}/replicate-2d", C, "a 2D field three times (the new component is memory in ANTs, ANTS-218)", "ReplicateDisplacement", gen("field-2d"), "3", "2.5", "1", dim="2")  # fmt: skip
add(f"{C}/replicate-3d", C, "a 3D field twice", "ReplicateDisplacement", V, "2", "2.5", "0")  # fmt: skip
add(f"{C}/replicate-4d", C, "a 4D field: NIfTI holds no vectors in five dimensions", "ReplicateDisplacement", gen("field-4d"), "2", "2.5", "0", dim="4", expect="error")  # fmt: skip
add(f"{C}/replicate-4d-mha", C, "a 4D field, to a format that holds five dimensions", "ReplicateDisplacement", gen("field-4d"), "2", "2.5", "0", dim="4", out="o.mha")  # fmt: skip
add(f"{C}/replicate-few", C, "too few operands: nothing, exit 0", "ReplicateDisplacement", V, "2", expect="error")  # fmt: skip

M = "displacement-measures"
for dim, n in DIMS:
    f, g = gen(f"field{n}"), gen(f"field-back{n}")
    add(f"{M}/inverse-{dim}d", M, "how far one field undoes the other", "InvId", f, g, dim=dim)
    add(f"{M}/lipschitz-{dim}d", M, "the largest stretching from each voxel", "Lipschitz", f, dim=dim)  # fmt: skip
add(f"{M}/inverse-grids", M, "a second field on another grid, left by some points", "InvId", V, gen("field-other"))  # fmt: skip


def _check_strain(which: str, args, outputs, _tmp):
    """ANTS-225: the tensors of the known deformation, with NumPy."""
    f = DEFORMATION
    right, left = f.T @ f, f @ f.T

    def root(m):
        w, v = np.linalg.eigh(m)
        return v @ np.diag(np.sqrt(w)) @ v.T

    truth = {
        "d": f.T,
        "l": (right - np.eye(3)) / 2,
        "e": (np.eye(3) - np.linalg.inv(left)) / 2,
        "rc": right,
        "lc": left,
        "rs": root(right),
        "ls": root(left),
    }[which]
    # The file holds the lower triangle; for "d" ANTs' elements are the upper ones.
    stored = np.array([truth[0, 0], truth[0, 1], truth[1, 1], truth[0, 2], truth[1, 2], truth[2, 2]])  # fmt: skip
    worst = float(np.abs(_data(outputs[0]).reshape(-1, 6) - stored).max())
    return worst < 1e-5, f"the known deformation: max |diff| {worst:.1e}", worst


STRAINS = {"d": "deformation gradient", "l": "Lagrangian strain", "e": "Eulerian strain", "rc": "right Cauchy-Green", "lc": "left Cauchy-Green", "rs": "right stretch", "ls": "left stretch"}  # fmt: skip
for w, what in STRAINS.items():
    add(f"{M}/strain-{w}", M, f"the {what} of a smooth field (ANTS-225)", "KinematicTensor", V, w)
    add(f"{M}/strain-{w}-2d", M, f"the {what} in 2D", "KinematicTensor", gen("field-2d"), w, dim="2")  # fmt: skip
    add(f"{M}/strain-{w}-known", M, f"the {what} of a known affine deformation (ANTS-225)", "KinematicTensor", gen("field-affine"), w, fix_expect=functools.partial(_check_strain, w))  # fmt: skip
add(f"{M}/strain-unknown", M, "a word it does not know: nothing, exit 0", "KinematicTensor", V, "x", expect="error")  # fmt: skip

X = "image-transforms"
for dim, n in DIMS:
    s = gen(f"field-scalar{n}")
    add(f"{X}/reflection-{dim}d", X, "a reflection about the centre of mass", "ReflectionMatrix", s, "0", dim=dim, out="o.mat")  # fmt: skip
    add(f"{X}/identity-{dim}d", X, "the identity", "MakeAffineTransform", "1", dim=dim, out="o.txt")
add(f"{X}/reflection-text", X, "the last axis, as text", "ReflectionMatrix", gen("field-scalar"), "2", out="o.txt")  # fmt: skip
add(f"{X}/reflection-axis", X, "an axis the image does not have: the identity in ANTs (ANTS-219)", "ReflectionMatrix", gen("field-scalar"), "7", out="o.txt")  # fmt: skip
add(f"{X}/reflection-zero", X, "an image of zeros: about the origin", "ReflectionMatrix", "{gen:regions-none}", "1", out="o.txt")  # fmt: skip
add(f"{X}/reflection-brain", X, "a real brain mask", "ReflectionMatrix", T1_MASK, "0", out="o.mat")
add(f"{X}/reflection-name", X, "a name no transform file has: ITK throws", "ReflectionMatrix", gen("field-scalar"), "0", out="o.xyz", expect="error")  # fmt: skip

# ------------------------------------------------------------------------------------------------
# Tensors

T, ODD, NEG, RAS = gen("tensors"), gen("tensors-odd"), gen("tensors-negative"), gen("tensors-ras")
D = "tensor-measures"
MEASURES = ("TensorFA", "TensorFANumerator", "TensorFADenominator", "TensorMeanDiffusion", "TensorRadialDiffusion", "TensorAxialDiffusion", "TensorEigenvalue")  # fmt: skip


def _check_measure(op: str, args, outputs, _tmp):
    """ANTS-220: the measures of every tensor, with NumPy."""
    # ITK's NIfTI reader makes 0 of a NaN and of an infinity.
    stored = np.nan_to_num(_data(args[3])[..., 0, :], nan=0, posinf=0, neginf=0)
    e = np.linalg.eigvalsh(_full(stored))
    out = {"TensorRadialDiffusion": e[..., :2].mean(-1), "TensorAxialDiffusion": e[..., 2]}[op]
    return _close(_data(outputs[0]), out, "NumPy", 1e-6)


for op in MEASURES:
    add(f"{D}/{op}", D, "tensors in mm²/s", op, T)
    kw = {"fix_expect": functools.partial(_check_measure, op)} if "Radial" in op or "Axial" in op else {}  # fmt: skip
    add(f"{D}/{op}-odd", D, "zeros, tensors along the axes or in m²/s (background in ANTs, ANTS-220), a NaN, an infinity", op, ODD, **kw)  # fmt: skip
    add(f"{D}/{op}-negative", D, "negative eigenvalues", op, NEG)
for k in ("0", "1", "2"):
    add(f"{D}/eigenvalue-{k}", D, f"the eigenvalue of rank {k}", "TensorEigenvalue", T, k)
    add(f"{D}/vector-{k}", D, f"its eigenvector (rank {k})", "TensorToVector", T, k)
add(f"{D}/eigenvalue-3", D, "a rank beyond the last: the mean in ANTs (ANTS-224)", "TensorEigenvalue", T, "3")  # fmt: skip
add(f"{D}/eigenvalue-below", D, "a rank of -1: the radial diffusivity in ANTs (ANTS-224)", "TensorEigenvalue", T, "-1")  # fmt: skip
for k in range(9):
    add(f"{D}/component-{k}", D, "a component of the principal direction, or an element", "TensorToVectorComponent", T, str(k))  # fmt: skip
add(f"{D}/vector-odd", D, "the principal directions of the odd tensors (ANTS-220)", "TensorToVector", ODD)  # fmt: skip
add(f"{D}/vector-default", D, "the largest eigenvalue's by default", "TensorToVector", T)
add(f"{D}/as-vectors", D, "six values per voxel that are no matrix in the header", "TensorFA", gen("tensors-as-vectors"))  # fmt: skip
add(f"{D}/nine", D, "nine values per voxel: ITK's NIfTI reader refuses them as tensors", "TensorFA", gen("tensors-nine"))  # fmt: skip
add(f"{D}/scalar", D, "a scalar image: no tensor", "TensorFA", gen("field-scalar"), expect="error")
add(f"{D}/colour", D, "the directions as colours", "TensorColor", T)
add(f"{D}/colour-mask", D, "within a mask", "TensorColor", T, gen("tensor-mask"))
add(f"{D}/colour-odd", D, "the odd tensors' colours", "TensorColor", ODD)
add(f"{D}/colour-negative", D, "anisotropies above 1: the bytes wrap around in ANTs (ANTS-06)", "TensorColor", NEG)  # fmt: skip
add(f"{D}/colour-hdr", D, "a pair of files", "TensorColor", T, out="o.hdr", outputs=("o.hdr", "o.img"))  # fmt: skip

E = "tensor-images"
add(f"{E}/copy", E, "read and written", "TensorIOTest", T)
add(f"{E}/mask", E, "zeros outside a mask", "TensorMask", T, gen("tensor-mask"))
add(f"{E}/mask-background", E, "isotropic tensors outside a mask", "TensorMask", T, gen("tensor-mask"), "0.0007")  # fmt: skip
add(f"{E}/mask-larger", E, "a mask on a larger grid", "TensorMask", T, gen("tensor-mask-other"))
add(f"{E}/mask-word", E, "a diffusivity that is no number: ANTs aborts", "TensorMask", T, gen("tensor-mask"), "x", expect="error")  # fmt: skip


def _check_frame(op: str, args, outputs, _tmp):
    """ANTS-221, ANTS-222: ``D T Dᵀ``, ``Dᵀ T D`` and the absolute eigenvalues, with NumPy."""
    import nibabel as nib

    img = nib.load(args[3])
    m = _full(_data(args[3])[..., 0, :])
    r = img.affine[:3, :3]
    d = np.diag([-1, -1, 1]) @ (r / np.linalg.norm(r, axis=0))
    if op == "TensorToLocalSpace":
        d = d.T
    if op == "ValidTensor":
        d = np.eye(3)
    w, v = np.linalg.eigh(m)
    m = np.einsum("...ik,...k,...jk->...ij", v, np.abs(w), v)
    out = _triangle(np.einsum("ia,...ab,jb->...ij", d, m, d))
    return _close(_data(outputs[0])[..., 0, :], out, "NumPy", 2e-6)


for op in ("TensorToPhysicalSpace", "TensorToLocalSpace", "ValidTensor"):
    check = functools.partial(_check_frame, op)
    add(f"{E}/{op}", E, "an oblique grid (ANTS-221, ANTS-222)", op, T, fix_expect=check)
    add(f"{E}/{op}-ras", E, "a grid along the physical axes: xz and yz change their signs", op, RAS, fix_expect=check)  # fmt: skip
    add(f"{E}/{op}-negative", E, "negative eigenvalues made positive", op, NEG, fix_expect=check)


def _check_smooth(sigma: float, args, outputs, _tmp):
    """ANTS-223: the logarithms smoothed along the three axes, with SciPy's Gaussian (ITK's is a
    recursive approximation of it)."""
    import nibabel as nib
    from scipy.ndimage import gaussian_filter1d

    zooms = np.linalg.norm(nib.load(args[3]).affine[:3, :3], axis=0)
    w, v = np.linalg.eigh(_full(_data(args[3])[..., 0, :]))
    logs = np.einsum("...ik,...k,...jk->...ij", v, np.log(w), v)
    for a in range(3):
        logs = gaussian_filter1d(logs, sigma / zooms[a], axis=a, mode="nearest", truncate=8)
    w, v = np.linalg.eigh(logs)
    out = _triangle(np.einsum("...ik,...k,...jk->...ij", v, np.exp(w), v))
    return _close(_data(outputs[0])[..., 0, :], out, "SciPy", 0.03)


for s in ("1.5", "4"):
    add(f"{E}/smooth-{s}", E, f"smoothed by {s} mm: along the first axis only in ANTs (ANTS-223)", "SmoothTensorImage", T, s, stdout=True, maths=True, fix_expect=functools.partial(_check_smooth, float(s)))  # fmt: skip
add(f"{E}/smooth-odd", E, "zeros, a NaN and an infinity among them", "SmoothTensorImage", ODD, "2", maths=True)  # fmt: skip

Y = "tensor-formats"
VOL, LASV, B0, FIVE = gen("tensor-volumes"), gen("tensor-volumes-las"), gen("tensor-volumes-b0"), gen("tensor-volumes-five")  # fmt: skip
add(f"{Y}/from-6", Y, "six volumes", "4DTensorTo3DTensor", VOL, stdout=True)
add(f"{Y}/from-7", Y, "seven volumes: the first one left out", "4DTensorTo3DTensor", B0)
add(f"{Y}/from-5", Y, "five volumes: ANTs aborts", "4DTensorTo3DTensor", FIVE, stdout=True, expect="error")  # fmt: skip
add(f"{Y}/from-3d", Y, "a 3D image: nothing, exit 0", "4DTensorTo3DTensor", gen("field-scalar"), expect="error")  # fmt: skip
add(f"{Y}/fsl", Y, "FSL's volumes on a grid whose determinant is positive", "FSLTensorToITK", VOL, stdout=True)  # fmt: skip
add(f"{Y}/fsl-las", Y, "a negative determinant, not mirrored; NaN among them", "FSLTensorToITK", LASV, stdout=True)  # fmt: skip
add(
    f"{Y}/fsl-7", Y, "seven volumes: ANTs aborts", "FSLTensorToITK", B0, stdout=True, expect="error"
)
add(f"{Y}/fsl-3d", Y, "a 3D image: ANTs aborts", "FSLTensorToITK", gen("field-scalar"), expect="error")  # fmt: skip
for name, image in (("oblique", T), ("odd", ODD), ("ras", RAS)):
    add(f"{Y}/to-fsl-{name}", Y, "to FSL's volumes (their time offset is memory in ANTs, ANTS-226)", "ITKTensorToFSL", image, stdout=True)  # fmt: skip
for e in ("xx", "xy", "xz", "yy", "yz", "zz"):
    add(f"{Y}/element-{e}", Y, "an element", "ExtractComponentFrom3DTensor", T, e)
add(f"{Y}/element-unknown", Y, "no element: a line, exit 0", "ExtractComponentFrom3DTensor", T, "aa", stdout=True, expect="error")  # fmt: skip
add(f"{Y}/element-none", Y, "no word: nothing, exit 0", "ExtractComponentFrom3DTensor", T, expect="error")  # fmt: skip
_elements = image_math(f"{Y}/from-elements", Y, "six images named by their element", "ComponentTo3DTensor", "{out:e}")  # fmt: skip
CASES.append(
    AntsCase(
        **{
            **_elements.__dict__,
            "copies": tuple(
                (f"e{e}.nii.gz", gen(f"element-{e}")) for e in ("xx", "xy", "xz", "yy", "yz", "zz")
            ),
        }
    )
)
