# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs that move a surface: ``mris_inflate`` (FreeSurfer 8.2.0).

Clean rooms (``crates/larmorx-fs-surfaces``, Apache-2.0, written from ``specs/freesurfer-mris-inflate.md`` and
``specs/mris_inflate.md``); ``implementation="replica"`` raises ``NotImplementedError`` until the package of
FreeSurfer's replicas is released.
"""

from __future__ import annotations

import os
import re
import tempfile
from dataclasses import dataclass
from typing import Any, Literal

import numpy as np

from larmorx import _core, _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName
from larmorx.freesurfer import _run

__all__ = ["InflatedSurface", "mris_inflate"]

#: The first bytes of a surface file of triangles.
_TRIANGLES = b"\xff\xff\xfe"


@dataclass(frozen=True)
class InflatedSurface:
    """An inflated surface and its sulcal depth.

    Attributes
    ----------
    coordinates
        One row a vertex, mm (``float32``), the surface's box centred on 0.
    faces
        The three vertices of each face (``int32``).
    sulc
        How far each vertex moved along its normals, mm (``float32``), its mean taken away: below 0 on
        the gyri, above 0 in the sulci. ``None`` when it was not asked for.
    """

    coordinates: np.ndarray
    faces: np.ndarray
    sulc: np.ndarray | None


def _number(v: Any) -> str:
    return str(v) if isinstance(v, int) else repr(float(v))


def _written(surface: Any, folder: str) -> str:
    """The surface's file: as given, or made from ``(coordinates, faces)``."""
    if isinstance(surface, (str, os.PathLike)):
        return os.path.abspath(os.fspath(surface))
    if isinstance(surface, InflatedSurface):
        surface = (surface.coordinates, surface.faces)
    at, faces = (np.asarray(a) for a in surface)
    if at.ndim != 2 or at.shape[1] != 3 or faces.ndim != 2 or faces.shape[1] != 3:
        raise ValueError("a surface in memory is (coordinates, faces), each with three columns")
    if faces.size and (faces.min() < 0 or faces.max() >= len(at)):
        raise ValueError("a face names a vertex the surface does not have")
    path = os.path.join(folder, "surface")
    with open(path, "wb") as f:
        f.write(_TRIANGLES + b"created by larmorx\n\n")
        f.write(np.array([len(at), len(faces)], ">i4").tobytes())
        f.write(at.astype(">f4").tobytes() + faces.astype(">i4").tobytes())
    return path


def _read_surface(path: str) -> tuple[np.ndarray, np.ndarray]:
    with open(path, "rb") as f:
        b = f.read()
    if b[:3] != _TRIANGLES:
        raise RuntimeError(f"{path} is not a surface file of triangles")
    at = b.index(b"\n\n", 3) + 2
    vertices, faces = (int(n) for n in np.frombuffer(b, ">i4", 2, at))
    where = np.frombuffer(b, ">f4", 3 * vertices, at + 8).astype("=f4").reshape(-1, 3)
    corners = np.frombuffer(b, ">i4", 3 * faces, at + 8 + 12 * vertices)
    return where, corners.astype("=i4").reshape(-1, 3)


def mris_inflate(
    surface: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    sulc: str | None = "sulc",
    hemisphere: Literal["lh", "rh"] | None = None,
    steps: int = 10,
    averages: int = 16,
    distance: float = 0.1,
    normalized_spring: float = 1.0,
    spring: float = 0.0,
    normal_spring: float = 0.0,
    tangential_spring: float = 0.0,
    curvature: float = 0.0,
    sphere: float = 0.0,
    target: float = 0.015,
    dt: float = 0.9,
    momentum: float = 0.9,
    line_minimization: bool = False,
    hops: int = 2,
    smoothing: int = 0,
    rescale: bool = True,
    zero_mean: bool = True,
    talairach: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> InflatedSurface:
    """FreeSurfer's ``mris_inflate``: a folded cortical surface made smooth, as a balloon is blown up, while
    vertices that were near stay as far apart as they were; and how far each vertex moved along its
    normals, the sulcal depth.

    With the defaults it is recon-all's call (``?h.smoothwm`` to ``?h.inflated`` and ``?h.sulc``).

    Parameters
    ----------
    surface
        A surface file, or ``(coordinates, faces)``. The side comes from the file's name (``lh.``,
        ``rh.``) unless ``hemisphere`` says it.
    output
        The surface file to write; the sulcal depth is written beside it. ``None``: only returned.
    sulc
        The sulcal depth's name: ``<folder of output>/<lh or rh>.<sulc>``. ``None``: neither written
        nor returned (``-no-save-sulc``).
    steps, averages
        The steps of a pass (``-n``), and the averages of the gradient in the first pass (``-a``), halved
        from pass to pass down to 0.
    distance, normalized_spring, spring, normal_spring, tangential_spring, curvature, sphere
        The weights of the pull towards the original distances (``-dist``) and of the springs
        (``-spring_norm``, ``-spring``, ``-nspring``, ``-tspring``), of the curvature (``-curv``), and of
        the pull to a sphere of 128 mm (``-sphere``), which makes a sphere instead.
    target
        The inflation ends once the surface's height over its tangent planes is below it (``-f``).
    dt, momentum, line_minimization
        The time step (``-dt``), what is kept of the last step (``-m``), and the steps found by line
        minimization instead (``-lm``).
    hops
        The neighbours whose distances are kept: within 1, 2 or 3 edges (``-nbrs``).
    smoothing
        Averages of the positions before the inflation (``-avgs``).
    rescale
        False: the surface is not brought back to its original area (``-scale 0``).
    zero_mean
        False: the sulcal depth keeps its mean (``-mm``).
    talairach
        The surface is moved to Talairach space first, when it has a transform (``-T``).
    n_threads
        The same numbers for any count.

    Returns
    -------
    InflatedSurface
        Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mris_inflate", implementation)
    if sulc is not None and (not sulc or os.sep in sulc or "/" in sulc):
        raise ValueError("sulc is the end of a file's name, without a folder")
    values: list[tuple[str, object, object]] = [
        ("-n", steps, 10),
        ("-a", averages, 16),
        ("-dist", distance, 0.1),
        ("-spring_norm", normalized_spring, 1.0),
        ("-spring", spring, 0.0),
        ("-nspring", normal_spring, 0.0),
        ("-tspring", tangential_spring, 0.0),
        ("-curv", curvature, 0.0),
        ("-sphere", sphere, 0.0),
        ("-f", target, 0.015),
        ("-dt", dt, 0.9),
        ("-m", momentum, 0.9),
        ("-nbrs", hops, 2),
        ("-avgs", smoothing, 0),
    ]
    words = [w for name, v, usual in values if v != usual for w in (name, _number(v))]
    # (after the time step and the momentum, which choose the momentum's steps)
    words += ["-lm"] if line_minimization else []
    words += ["-T"] if talairach else []
    words += [] if zero_mean else ["-mm"]
    words += [] if rescale else ["-scale", "0"]
    words += [f"-{hemisphere}"] if hemisphere else []
    words += ["-no-save-sulc"] if sulc is None else ["-sulc", sulc]
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        given = _written(surface, folder)
        out = os.path.join(folder, "inflated")
        if output is not None:
            out = os.path.abspath(os.fspath(output))
        env = [
            *_run.environment(upstream_defects),
            ("OMP_NUM_THREADS", str(max(1, n_threads))),
        ]
        code, said, told = _core.freesurfer_run(
            "mris_inflate", [*words, given, out], env, None, None
        )
        _run.messages("mris_inflate", code, said, told)
        at, faces = _read_surface(out)
        depth = None
        written = re.search(r"^writing sulcal depths to (.*)$", told, re.MULTILINE)
        if written:
            with open(written[1], "rb") as f:
                depth = np.frombuffer(f.read(), ">f4", offset=15).astype("=f4")
        return InflatedSurface(at, faces, depth)
