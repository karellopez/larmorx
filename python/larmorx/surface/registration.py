# SPDX-License-Identifier: Apache-2.0
"""``register``: larmorx's own registration of cortical surfaces on the sphere, used where fMRIPrep
runs MSM.

The person's sphere is moved over the standard's until its folds (the sulcal depth, and any
further map) lie on the standard's. Two things are weighed against each other: the maps' difference,
and a price on every triangle's change of area and shape that grows without limit as a triangle
is pressed flat, so that the movement cannot fold. It is found by derivatives, from coarse meshes
to fine ones, after a search for the best rotation. See ``docs/api/surface-register.md`` for what it
does and ``docs/validation/surface-register.md`` for what was measured.
"""

from __future__ import annotations

import logging
import os
import warnings
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Literal

import numpy as np

from larmorx import _core
from larmorx.image import as_image

__all__ = [
    "DISTORTIONS",
    "Surface",
    "SurfaceRegistration",
    "lesion_weight",
    "read_map",
    "read_surface",
    "register",
]

#: How much a registration may stretch: ``"moderate"`` (the default) or ``"gentle"``.
DISTORTIONS = ("moderate", "gentle")
Distortion = Literal["moderate", "gentle"]


@dataclass(frozen=True, eq=False)
class Surface:
    """A triangle mesh.

    Attributes
    ----------
    points
        ``(vertices, 3)``: positions in mm.
    faces
        ``(triangles, 3)``: the vertices of each triangle, from 0.
    structure
        The part of the brain as GIFTI files name it (``"CortexLeft"``, ``"CortexRight"``), or ``""``.
    """

    points: np.ndarray
    faces: np.ndarray
    structure: str = ""

    def __repr__(self) -> str:
        name = f", {self.structure}" if self.structure else ""
        return f"Surface({len(self.points)} vertices, {len(self.faces)} triangles{name})"

    def save_sphere(self, path: str | os.PathLike[str]) -> None:
        """Write the surface as a sphere's GIFTI file (single precision)."""
        _core.surface_write_sphere(Path(path), *_arrays(self), self.structure)


@dataclass(frozen=True, eq=False)
class SurfaceRegistration:
    """The result of :func:`register`.

    Attributes
    ----------
    sphere
        The person's sphere on the standard's: its own vertices and triangles, radius 100 mm.
        What is resampled between the person and the standard uses it.
    rotation
        ``(3, 3)``: the rotation the movement started from.
    agreement_rotated
        The first map's correlation with the standard's after the rotation alone (``nan`` without a
        search for it).
    agreement
        Each map's correlation with the standard's at the end.
    ambiguity
        How little the place found stands out: the misfit there over the lowest one elsewhere on the
        sphere (or, where every start came to this one place, over that of maps that do not agree), on a coarse mesh. In every head measured 0.70 or less (nearly always below 0.45)
        where the cortex was laid rightly, 0.81 or more where a wrong map or the other half of
        the brain was given; a warning comes above 0.75 (``nan`` without a search for the rotation).
    area_mean, area_95
        How far the triangles' areas changed, each triangle counted by its area before: the absolute
        logarithm to base 2 of the area ratio (1: doubled or halved), its mean and the value 95 %
        of the surface stays below.
    shape_mean, shape_95
        The same for the shape: the logarithm to base 2 of a triangle's larger stretch over its
        smaller one (0: it grew alike in every direction).
    turned_over_found, laid_out_anew, turned_over_left
        The last pass on the person's own mesh: the triangles it found turned over or pressed flat
        (FreeSurfer's spheres arrive with some), the vertices it laid out anew, and the triangles
        that stay turned over: 0 unless the surface has handles.
    """

    sphere: Surface
    rotation: np.ndarray
    agreement_rotated: float
    agreement: tuple[float, ...]
    ambiguity: float
    area_mean: float
    area_95: float
    shape_mean: float
    shape_95: float
    turned_over_found: int
    laid_out_anew: int
    turned_over_left: int

    def __repr__(self) -> str:
        agree = ", ".join(f"{v:.3f}" for v in self.agreement)
        return (
            f"SurfaceRegistration({len(self.sphere.points)} vertices, agreement {agree}, "
            f"area changed {self.area_mean:.3f}, shape changed {self.shape_mean:.3f})"
        )


def _arrays(surface: Surface) -> tuple[np.ndarray, np.ndarray]:
    points = np.ascontiguousarray(surface.points, dtype=np.float64)
    faces = np.ascontiguousarray(surface.faces, dtype=np.int64)
    if points.ndim != 2 or faces.ndim != 2:
        raise ValueError("a surface has (vertices, 3) positions and (triangles, 3) faces")
    return points, faces


def read_surface(path: str | os.PathLike[str]) -> Surface:
    """The surface of a GIFTI file (``.surf.gii``) or of FreeSurfer's own (``lh.sphere``)."""
    (points, faces), structure = _core.surface_read(Path(path))
    return Surface(points, faces, structure)


def read_map(path: str | os.PathLike[str]) -> np.ndarray:
    """The values of a map, one a vertex: of a GIFTI file (its first array) or of FreeSurfer's own
    (``lh.sulc``)."""
    return _core.surface_read_map(Path(path))


def lesion_weight(
    mask: Any, white: Any, pial: Any, *, margin: float = 0.0, n_threads: int = 1
) -> np.ndarray:
    """How much each vertex counts beside a lesion: what :func:`register` takes as ``weight``.

    Parameters
    ----------
    mask
        The lesion on the person's image: a path, an image, or ``(array, affine)``; the voxels that hold
        a number other than 0.
    white, pial
        The person's white and pial surfaces of one half of the brain, on the sphere's own mesh:
        paths of FreeSurfer's own files (``lh.white``; they hold where in the scanner they lie) or of
        GIFTI files, or surfaces, in the mask's coordinates (mm, RAS).
    margin
        How far around the lesion the cortex counts nothing either, in mm along the surface (default 0: the mask
        as it was drawn).
    n_threads
        Worker threads (0 = all logical CPUs). The result does not depend on it.

    Returns
    -------
    numpy.ndarray
        One number a vertex: 0 where the cortex between the two surfaces meets the lesion, or lies within
        ``margin`` of such a place; 1 elsewhere, so 1 everywhere when the lesion lies in the other half of the brain.
    """
    image = as_image(mask)
    data = np.asarray(image.data)
    shape = data.shape + (1,) * (3 - data.ndim)
    if any(n != 1 for n in shape[3:]):
        raise ValueError("the lesion's mask has more than one volume")
    if np.iscomplexobj(data):
        raise ValueError("the lesion's mask: complex numbers are no mask")
    surfaces = [_arrays(_as_surface(s, _core.surface_read_anatomy)) for s in (white, pial)]
    # (what is not a number is not the lesion: some programs write it outside of the brain)
    lesion = np.ascontiguousarray(((data < 0) | (data > 0)).ravel(order="F"))
    affine = np.asarray(image.affine, dtype=np.float64)
    threads = _threads(n_threads)
    return _core.surface_lesion_weight(lesion, shape[:3], affine, *surfaces, float(margin), threads)


def _threads(n: int) -> int:
    if int(n) < 0:
        raise ValueError(f"n_threads is 0 (all logical CPUs) or more, not {n}")
    return int(n)


def _as_surface(value: Any, read=_core.surface_read) -> Surface:
    if isinstance(value, Surface):
        return value
    if isinstance(value, (str, os.PathLike)):
        (points, faces), structure = read(Path(value))
        return Surface(points, faces, structure)
    points, faces = value
    return Surface(np.asarray(points), np.asarray(faces))


def _as_maps(value: Any, invert: bool, named: bool = False) -> list[np.ndarray]:
    """One map or several: paths or arrays. With a ``named`` standard FreeSurfer's own files are turned:
    their sulcal depth grows into the sulci."""
    if isinstance(value, (str, os.PathLike)) or (isinstance(value, np.ndarray) and value.ndim == 1):
        value = [value]
    if named and all(
        isinstance(v, (str, os.PathLike)) and _core.surface_is_freesurfer_map(Path(v))
        for v in value
    ):
        invert = True
    maps = [
        read_map(v) if isinstance(v, (str, os.PathLike)) else np.asarray(v, dtype=np.float64)
        for v in value
    ]
    if any(m.ndim != 1 for m in maps):
        raise ValueError("a map is one number a vertex")
    return [np.ascontiguousarray(-m if invert else m) for m in maps]


def _standard(name: str, hemisphere: str | None, person: Surface):
    """A named standard's sphere and sulcal map, fetched at the first use."""
    from larmorx import _fetch

    folder, files = _core.surface_standard_files(name)
    if files:
        what = f"the {name} standard sphere and its sulcal depth"
        _fetch.fetch(what, folder, files, say=logging.getLogger("larmorx").info)
    (points, faces), structure, values = _core.surface_standard(name, hemisphere, person.structure)
    return Surface(points, faces, structure), [values]


def register(
    sphere: Any,
    maps: Any,
    reference_sphere: Any = None,
    reference_maps: Any = None,
    *,
    reference: str | None = None,
    hemisphere: str | None = None,
    distortion: Distortion = "moderate",
    prices: Sequence[float] | None = None,
    invert: bool = False,
    weight: Any = None,
    importance: Sequence[float] = (),
    rotation: bool = True,
    finest: int = 6,
    strict: bool = False,
    n_threads: int = 1,
) -> SurfaceRegistration:
    """Lay a person's cortex, drawn on a sphere, over a standard one until the folds of both agree.

    Parameters
    ----------
    sphere
        The person's sphere before any registration (FreeSurfer's ``?h.sphere``): the path of a
        GIFTI file or of FreeSurfer's own, a :class:`Surface`, or ``(points, faces)``. Its radius
        does not matter.
    maps
        The person's map, or a list of maps with the most telling one first: the path of a GIFTI
        file or of FreeSurfer's own (``lh.sulc``), or one number a vertex. The sulcal depth is what the method was measured with.
    reference_sphere, reference_maps
        The standard's sphere and the same maps of it, in the same order.
    reference
        In their place, a standard by its name: ``"fsLR"``, the one fMRIPrep's CIFTI files use, with
        the sulcal depth as its map. Its files (9 MB, the HCP pipelines') are fetched into larmorx's
        data cache at the first use and checked.
    hemisphere
        ``"L"`` or ``"R"``: which half ``reference`` is for, when neither the sphere's file nor its
        name (``lh.sphere``) says it.
    distortion
        ``"moderate"`` (default): the folds agree better than after FreeSurfer's registration, at
        about half its distortion. ``"gentle"``: about the distortion of MSM with fMRIPrep's settings.
    prices
        The prices of a change of shape, of a change of area, and how much faster than their size
        large changes cost, in place of ``distortion`` (moderate: ``(0.5, 0.5, 2)``; gentle:
        ``(0.45, 0.8, 50)``).
    invert
        Turn the sign of the person's maps. FreeSurfer's sulcal depth and curvature grow into the
        sulci, fsLR's average maps onto the gyri. With ``reference`` FreeSurfer's own file is
        turned without being asked.
    weight
        How much each of the person's vertices counts, 0 to 1 (a path or one number a vertex): 0
        where the maps say nothing; a change of shape or area costs a fifth there, so that the cortex
        around it can go to its place. Beside a lesion: :func:`lesion_weight`.
    importance
        How much each map counts (default 1 each).
    rotation
        Search for the best rotation first (default). ``False`` when the spheres lie on each other
        already.
    finest
        The finest mesh the movement is found on: 3 (642 points) to 7 (163,842); 6 has 40,962.
    strict
        Raise a ``ValueError`` where a warning would be given.
    n_threads
        Worker threads (0 = all logical CPUs). The result does not depend on it.

    Returns
    -------
    SurfaceRegistration
        The moved sphere, how well the maps agree, and how much was stretched.

    Warns
    -----
    UserWarning
        The person's first map fits the standard's better with its sign turned; the maps find no
        clear place on the standard's (``ambiguity``); triangles stay turned over because the
        surface has handles.
    """
    if distortion not in DISTORTIONS:
        raise ValueError(f"distortion must be one of {', '.join(DISTORTIONS)}, not {distortion!r}")
    if prices is not None:
        prices = tuple(float(p) for p in prices)
        if len(prices) != 3 or not all(0 <= p < np.inf for p in prices):
            raise ValueError("prices are three numbers of 0 or more: shape, area, steep")
    if (reference is None) != (reference_sphere is not None and reference_maps is not None):
        raise ValueError("give reference, or reference_sphere and reference_maps")
    person, own = _as_surface(sphere), _as_maps(maps, invert, reference is not None)
    if reference is None:
        target, theirs = _as_surface(reference_sphere), _as_maps(reference_maps, False)
    else:
        target, theirs = _standard(reference, hemisphere, person)
    if weight is not None:
        (weight,) = _as_maps(weight, False)
    importance = [float(v) for v in importance]
    if len(importance) > len(own) or not all(0 <= v < np.inf for v in importance):
        raise ValueError("importance is a number of 0 or more for each map")
    out = _core.surface_register(
        _arrays(person),
        own,
        _arrays(target),
        theirs,
        weight,
        importance,
        distortion,
        prices,
        int(finest),
        bool(rotation),
        _threads(n_threads),
    )
    lines = out.pop("warnings").splitlines()
    if strict and lines:
        raise ValueError("\n".join(line.removeprefix("warning: ") for line in lines))
    for line in lines:
        warnings.warn(line.removeprefix("warning: "), UserWarning, stacklevel=2)
    structure = person.structure or target.structure
    moved = Surface(out.pop("points"), person.faces, structure)
    rotated = out.pop("rotated")
    return SurfaceRegistration(
        sphere=moved,
        agreement_rotated=rotated,
        agreement=tuple(out.pop("agreement")),
        **out,
    )
