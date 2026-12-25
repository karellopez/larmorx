# SPDX-License-Identifier: Apache-2.0
"""DICOM files as ANTs' programs write them, through ITK's ``GDCMImageIO``: slices, volumes, colours
and the pixel types ResampleImage has.

GDCM gives every file new identifiers and the time it was made, so no run of ANTs is cached, and the
comparison leaves these out (:func:`~larmorx_validation.parity.ants_format_files.opened`): every other
byte is compared, the JPEG 2000 frames among them."""

from __future__ import annotations

import functools
from pathlib import Path

import numpy as np

from larmorx_validation.parity.ants_inputs import builder
from larmorx_validation.parity.ants_programs import AntsCase

KIND = "dicom-written"
ANEW = "its identifiers and its time are made anew in every run"
C, S = np.cos(0.3), np.sin(0.3)
#: Rotated about z and about x.
TURNED = np.array([[C, -S, 0], [S, C, 0], [0, 0, 1]]) @ np.array([[1, 0, 0], [0, C, -S], [0, S, C]])


def _affine(turn=None, first: float = 1.0, at=(10.0, -20.0, 30.5)) -> np.ndarray:
    """Voxels of 1.5 x 1.25 x 2.7 mm; ``first``: -1 for a first axis to the left."""
    a = np.eye(4)
    a[:3, :3] = (np.eye(3) if turn is None else turn) @ np.diag([1.5 * first, 1.25, 2.7])
    a[:3, 3] = at
    return a


def _smooth(shape, noise: float = 4.0, scale: float = 1.0) -> np.ndarray:
    r = np.random.default_rng(601)
    i = np.indices(shape)
    d = 100 + 60 * np.sin(i[0] / 7.0) * np.cos(i[1] / 5.0)
    for k, x in enumerate(i[2:]):
        d = d + (8 - 3 * k) * x
    return (d + r.normal(size=shape) * noise) * scale


def _put(name: str, doc: str, make, affine) -> None:
    @builder(f"dcm-{name}")
    def build(target):
        import nibabel as nib

        nib.save(nib.Nifti1Image(np.asarray(make(), "f4"), affine), target)

    build.__doc__ = doc


LPS = np.diag([-1.5, -1.25, 2.7, 1.0])
V = (30, 26, 5)
_put("ras", "A volume in RAS+.", functools.partial(_smooth, V), _affine())
_put("lps", "A volume along DICOM's own axes.", functools.partial(_smooth, V), LPS)
_put("las", "A volume whose first axis runs to the left.", functools.partial(_smooth, V), _affine(first=-1))  # fmt: skip
_put("oblique", "An oblique volume.", functools.partial(_smooth, V), _affine(TURNED))
_put("oblique-las", "An oblique volume, its first axis to the left.", functools.partial(_smooth, V), _affine(TURNED, -1))  # fmt: skip
_put("large", "Slices of more than one code-block.", functools.partial(_smooth, (150, 130, 3), 20), _affine(TURNED))  # fmt: skip
_put("series", "Three volumes.", functools.partial(_smooth, (24, 20, 6, 3)), _affine())
_put("tiny", "Noise in 8 x 8 voxels.", functools.partial(_smooth, (8, 8, 3), 40), _affine())
_put("column", "Slices of one column.", functools.partial(_smooth, (1, 20, 3)), _affine())
_put("one", "A volume of one oblique slice.", functools.partial(_smooth, (30, 26, 1)), _affine(TURNED))  # fmt: skip
_put("slice", "A slice.", functools.partial(_smooth, (31, 26)), LPS)
_put("slice-wide", "A slice with values of three signs and sizes.", functools.partial(_smooth, (31, 26), 30, 300), LPS)  # fmt: skip
_put("slice-huge", "A slice with values beyond 32 bits.", functools.partial(_smooth, (31, 26), 30, 2e7), LPS)  # fmt: skip


def _read_back(args, outputs, tmp: Path):
    """ANTs itself reads larmorx's file: every voxel of ANTs' own 8-bit image is at its place."""
    import nibabel as nib

    from larmorx_validation.parity.ants_programs import _run_ants

    dim, _, op, image = args[:4]
    truth, back = tmp / "truth.nii", tmp / "back.nii"
    for a in ([dim, str(truth), op, image], [dim, str(back), "m", str(outputs[0]), "1"]):
        code, _, err = _run_ants("ImageMath", a, never=ANEW)
        if code or not Path(a[1]).exists():
            return False, f"ANTs: exit {code} {err[-200:]}", None
    a, b = nib.load(truth), nib.load(back)
    x, y = np.asarray(a.dataobj), np.asarray(b.dataobj)
    ijk = np.indices(x.shape).reshape(3, -1)
    at = np.linalg.inv(b.affine) @ a.affine @ np.vstack([ijk, np.ones(ijk.shape[1])])
    near = np.rint(at[:3]).astype(int)
    off = float(np.abs(at[:3] - near).max())
    inside = ((near >= 0) & (near < np.array(y.shape)[:, None])).all(0)
    same = inside.all() and np.array_equal(y[tuple(near)], x.ravel())
    what = f"{inside.mean():.0%} of the voxels inside, {off:.1e} voxels off at most"
    return bool(same and off < 1e-3), f"read by ANTs: {what}", off


def _values_back(kind: str, args, outputs, tmp: Path):
    """ANTs itself reads the values larmorx wrote."""
    import nibabel as nib

    from larmorx_validation.parity.ants_programs import _run_ants, _run_larmorx

    back, plain = tmp / "back.nii", tmp / "plain.nii"
    code, _, err = _run_ants(
        "ResampleImage", ["2", str(outputs[0]), str(back), args[3], "1", "1", "7"], never=ANEW
    )
    if code or not back.exists():
        return False, f"ANTs: exit {code} {err[-200:]}", None
    _run_larmorx("ResampleImage", [*args[:2], str(plain), *args[3:]], mode="fix")
    a, b = (np.asarray(nib.load(p).dataobj, "f8") for p in (plain, back))
    off = float(np.abs(a - b).max())
    return off == 0, f"read by ANTs: {off:g} off at most ({kind})", off


def cases() -> list[AntsCase]:
    out = []
    quiet = ("ITK-135", "ANTS-06")

    def add(cid: str, what: str, program: str, args, ending: str = ".dcm", **kw) -> None:
        name = f"{{out:o{ending}}}"
        args = tuple(name if a == "OUT" else a for a in args)
        kw = {"silent_ok": quiet, "nondeterministic": ANEW} | kw
        out.append(AntsCase(f"{KIND}/{cid}", KIND, what, program, args, outputs=(name,), **kw))

    def byte(cid: str, what: str, image: str, dim: str = "3", **kw) -> None:
        add(cid, what, "ImageMath", (dim, "OUT", "Byte", image), **kw)

    for name, what in (
        ("ras", "a volume in RAS+, in frames of lossless JPEG 2000"),
        ("lps", "a volume along DICOM's own axes"),
        ("oblique", "an oblique volume: orientation and positions"),
        ("large", "frames of several code-blocks"),
    ):
        byte(name, what, f"{{gen:dcm-{name}}}")
    for name in ("las", "oblique-las"):
        what = "left-handed axes: ITK's slice positions run the other way (ITK-165)"
        byte(name, what, f"{{gen:dcm-{name}}}", fix_expect=_read_back)
    byte("series", "a series: ITK mixes its volumes' slices (ITK-164)", "{gen:dcm-series}", "4")
    byte("tiny", "noise in a few voxels: ANTs crashes (ITK-166)", "{gen:dcm-tiny}", expect="error", fix_expect=_read_back)  # fmt: skip
    byte("column", "slices of one column: refused (ITK-166)", "{gen:dcm-column}", expect="error", fix_expect=_read_back)  # fmt: skip
    byte("one-slice", "a volume of one slice: its place is lost (ITK-135)", "{gen:dcm-one}")
    byte("slice", "a slice, named .DICOM", "{gen:dcm-slice}", "2", ending=".DICOM")
    byte("slice-dcm", "a slice, named .DCM", "{gen:dcm-slice}", "2", ending=".DCM")
    add("planes", "TriPlanarView, named .dicom", "ImageMath", ("3", "OUT", "TriPlanarView", "{gen:dcm-ras}"), ".dicom")  # fmt: skip
    add("colours", "a tensor image's colours, not compressed", "ImageMath", ("3", "OUT", "TensorColor", "{gen:tensors}"))  # fmt: skip

    types = ("char", "unsigned char", "short", "unsigned short", "int", "unsigned int", "float", "double")  # fmt: skip
    for k, kind in enumerate(types):
        fails = {"expect": "error"} if k > 5 else {}
        for name in ("slice-wide", "slice-huge")[: 2 if k in (4, 5) else 1]:
            check = functools.partial(_values_back, kind)
            args = ("2", f"{{gen:dcm-{name}}}", "OUT", "31x26", "1", "1", str(k))
            extra = {"fix_expect": check} if k < 6 else {}
            what = f"a slice of {kind}" + (" (ITK-167)" if k in (4, 5) else "")
            add(f"{name}-type-{k}", what, "ResampleImage", args, **fails, **extra)
        fails = {} if k in (1, 3) else {"expect": "error"}
        args = ("3", "{gen:dcm-oblique}", "OUT", "30x26x5", "1", "1", str(k))
        add(f"volume-type-{k}", f"a volume of {kind}: bytes and words without a sign only", "ResampleImage", args, **fails)  # fmt: skip
    return out
