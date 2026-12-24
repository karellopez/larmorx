# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_place_surface.toml: edit that.
"""``lx.freesurfer.mris_place_surface``: FreeSurfer 8.2.0's ``mris_place_surface``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    AnnotationLike,
    Argument,
    LabelLike,
    OverlayLike,
    PathLike,
    Program,
    ProgramResult,
    SurfaceLike,
    VolumeLike,
)
from larmorx.freesurfer.formats import Surface
from larmorx.image import Image

__all__ = ["MrisPlaceSurfaceResult", "mris_place_surface"]

PROGRAM = Program(
    "mris_place_surface",
    (
        Argument("surface", "--i", "surface"),
        Argument("output", "--o", "surface", out=True, main=True),
        Argument("white", "--white", "flag"),
        Argument("pial", "--pial", "flag"),
        Argument("lh", "--lh", "flag"),
        Argument("rh", "--rh", "flag"),
        Argument("invol", "--invol", "volume"),
        Argument("wm", "--wm", "volume"),
        Argument("seg", "--seg", "volume"),
        Argument("adgws_in", "--adgws-in", "file"),
        Argument("aparc", "--aparc", "annotation"),
        Argument("nsmooth", "--nsmooth", "int"),
        Argument("smooth_after_rip", "--smooth-after-rip", "flag"),
        Argument("repulse_surf", "--repulse-surf", "surface"),
        Argument("white_surf", "--white-surf", "surface"),
        Argument("pin_medial_wall", "--pin-medial-wall", "label"),
        Argument("blend_surf", "--blend-surf", "float surface"),
        Argument("mmvol", "--mmvol", "volume str"),
        Argument("mm_min_inside", "--mm_min_inside", "float"),
        Argument("mm_max_inside", "--mm_max_inside", "float"),
        Argument("mm_min_outside", "--mm_min_outside", "float"),
        Argument("mm_max_outside", "--mm_max_outside", "float"),
        Argument("restore_255", "--restore-255", "flag"),
        Argument("no_intensity_proc", "--no-intensity-proc", "flag"),
        Argument("fill_lat_vents", "--fill-lat-vents", "float int int"),
        Argument("stopmask", "--stopmask", "volume"),
        Argument("cover_seg", "--cover-seg", "volume"),
        Argument("max_cbv_dist", "--max-cbv-dist", "float"),
        Argument("first_peak_d1", "--first-peak-d1", "flag", off="--no-first-peak-d1"),
        Argument("first_peak_d2", "--first-peak-d2", "flag", off="--no-first-peak-d2"),
        Argument("neg_sign", "--neg-sign", "flag"),
        Argument("cbv_zero", "--cbv-zero", "flag", off="--no-cbv-zero"),
        Argument("alt_border_low", "--alt-border-low", "label float"),
        Argument("white_border_hi", "--white_border_hi", "float"),
        Argument("white_border_low", "--white_border_low", "float"),
        Argument("white_border_low_factor", "--white_border_low_factor", "float"),
        Argument("white_inside_hi", "--white_inside_hi", "float"),
        Argument("white_outside_hi", "--white_outside_hi", "float"),
        Argument("white_outside_low", "--white_outside_low", "float"),
        Argument("pial_border_hi", "--pial_border_hi", "float"),
        Argument("pial_border_low", "--pial_border_low", "float"),
        Argument("pial_inside_hi", "--pial_inside_hi", "float"),
        Argument("pial_outside_hi", "--pial_outside_hi", "float"),
        Argument("pial_outside_low", "--pial_outside_low", "float"),
        Argument("rip_label", "--rip-label", "label"),
        Argument("rip_overlay", "--rip-overlay", "overlay"),
        Argument("rip_surf", "--rip-surf", "surface"),
        Argument("rip_midline", "--rip-midline", "flag", off="--no-rip-midline"),
        Argument("rip_bg", "--rip-bg", "flag", off="--no-rip-bg"),
        Argument("rip_bg_lof", "--rip-bg-lof", "flag", off="--no-rip-bg-lof"),
        Argument("rip_bg_no_annot", "--rip-bg-no-annot", "flag"),
        Argument("rip_freeze", "--rip-freeze", "flag", off="--no-rip-freeze"),
        Argument("rip_lesion", "--rip-lesion", "flag", off="--no-rip-lesion"),
        Argument("rip_wmsa", "--rip-wmsa", "flag", off="--no-rip-wmsa"),
        Argument("no_rip", "--no-rip", "flag"),
        Argument("rip_projection", "--rip-projection", "float float float"),
        Argument("intensity", "--intensity", "float"),
        Argument("curv", "--curv", "float"),
        Argument("spring", "--spring", "float"),
        Argument("tspring", "--tspring", "float"),
        Argument("nspring", "--nspring", "float"),
        Argument("repulse", "--repulse", "float"),
        Argument("surf_repulse", "--surf-repulse", "float"),
        Argument("hinge", "--hinge", "float"),
        Argument("spring_nzr", "--spring_nzr", "float"),
        Argument("location", "--location", "float"),
        Argument("location_mov_len", "--location-mov-len", "float"),
        Argument("n_averages", "--n_averages", "int"),
        Argument("subiters", "--subiters", "int"),
        Argument("shrink", "--shrink", "float"),
        Argument("target_points", "--tps", "float file int int int float int float"),
        Argument("target_points_used", "--tps-targetpointset", "file", out=True),
        Argument("target_vertices", "--tps-vertexpointset", "file", out=True),
        Argument("target_mask", "--tps-mask", "overlay", out=True),
        Argument("target_vectors", "--tps-vector", "file", out=True),
        Argument("target_patch", "--tps-patch", "file", out=True),
        Argument("prepared", "--outvol", "volume", out=True),
        Argument("prepared_only", "--outvol-only", "volume", out=True, instead=True),
        Argument("adgws_out", "--adgws-out", "file", out=True),
        Argument("ripflag", "--ripflag-out", "overlay", out=True),
        Argument("local_max", "--local-max", "overlay", out=True),
        Argument("target", "--target", "surface", out=True),
        Argument(
            "thickness", "--thickness", "surface surface int float values", out=True, instead=True
        ),
        Argument("curv_map", "--curv-map", "surface int int values", out=True, instead=True),
        Argument("area_map", "--area-map", "surface values", out=True, instead=True),
        Argument(
            "fit",
            "--fit",
            "surface volume surface float float float float int surface",
            out=True,
            instead=True,
        ),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisPlaceSurfaceResult(ProgramResult):
    """What :func:`mris_place_surface` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The placed surface.
    target_points_used
        The points used in the end.
    target_vertices
        The vertices they pull.
    target_mask
        These vertices as a mask.
    target_vectors
        Lines from the vertices to the points, a file of tracts.
    target_patch
        The part of the surface around these vertices.
    prepared
        The image after its preparation.
    prepared_only
        The same, and nothing else.
    adgws_out
        The intensities of the tissues that were used.
    ripflag
        The vertices that stayed (1).
    local_max
        The vertices whose place is a strongest change of the image (1).
    target
        The places found, as a surface.
    thickness
        Measures the cortex's thickness, and nothing else: the white surface, the outer one, how
        many rings of neighbours the nearest vertex is looked for in (recon-all: 20), and the
        largest thickness (5 mm).
    curv_map
        Measures a surface's mean curvature, and nothing else: the surface, over how many rings of
        neighbours (2), averaged how many times (10).
    area_map
        Measures the area at each vertex, and nothing else: the surface.
    fit
        Moves a surface by four weights alone (location, hinge, spring_nzr, repulse), so many times:
        the surface, a volume whose voxel size counts, a surface that is not read, the weights, the
        times.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path
    target_points_used: Path | None
    target_vertices: Path | None
    target_mask: np.ndarray | Path | None
    target_vectors: Path | None
    target_patch: Path | None
    prepared: Image | Path | None
    prepared_only: Image | Path | None
    adgws_out: Path | None
    ripflag: np.ndarray | Path | None
    local_max: np.ndarray | Path | None
    target: Surface | Path | None
    thickness: np.ndarray | Path | None
    curv_map: np.ndarray | Path | None
    area_map: np.ndarray | Path | None
    fit: Surface | Path | None


def mris_place_surface(
    surface: SurfaceLike | None = None,
    output: PathLike | None = None,
    *,
    white: bool = False,
    pial: bool = False,
    lh: bool = False,
    rh: bool = False,
    invol: VolumeLike | None = None,
    wm: VolumeLike | None = None,
    seg: VolumeLike | None = None,
    adgws_in: PathLike | None = None,
    aparc: AnnotationLike | None = None,
    nsmooth: int | None = None,
    smooth_after_rip: bool = False,
    repulse_surf: SurfaceLike | None = None,
    white_surf: SurfaceLike | None = None,
    pin_medial_wall: LabelLike | None = None,
    blend_surf: tuple[float, SurfaceLike] | None = None,
    mmvol: tuple[VolumeLike, str] | None = None,
    mm_min_inside: float | None = None,
    mm_max_inside: float | None = None,
    mm_min_outside: float | None = None,
    mm_max_outside: float | None = None,
    restore_255: bool = False,
    no_intensity_proc: bool = False,
    fill_lat_vents: tuple[float, int, int] | None = None,
    stopmask: VolumeLike | None = None,
    cover_seg: VolumeLike | None = None,
    max_cbv_dist: float | None = None,
    first_peak_d1: bool | None = None,
    first_peak_d2: bool | None = None,
    neg_sign: bool = False,
    cbv_zero: bool | None = None,
    alt_border_low: tuple[LabelLike, float] | None = None,
    white_border_hi: float | None = None,
    white_border_low: float | None = None,
    white_border_low_factor: float | None = None,
    white_inside_hi: float | None = None,
    white_outside_hi: float | None = None,
    white_outside_low: float | None = None,
    pial_border_hi: float | None = None,
    pial_border_low: float | None = None,
    pial_inside_hi: float | None = None,
    pial_outside_hi: float | None = None,
    pial_outside_low: float | None = None,
    rip_label: LabelLike | None = None,
    rip_overlay: OverlayLike | None = None,
    rip_surf: SurfaceLike | None = None,
    rip_midline: bool | None = None,
    rip_bg: bool | None = None,
    rip_bg_lof: bool | None = None,
    rip_bg_no_annot: bool = False,
    rip_freeze: bool | None = None,
    rip_lesion: bool | None = None,
    rip_wmsa: bool | None = None,
    no_rip: bool = False,
    rip_projection: tuple[float, float, float] | None = None,
    intensity: float | None = None,
    curv: float | None = None,
    spring: float | None = None,
    tspring: float | None = None,
    nspring: float | None = None,
    repulse: float | None = None,
    surf_repulse: float | None = None,
    hinge: float | None = None,
    spring_nzr: float | None = None,
    location: float | None = None,
    location_mov_len: float | None = None,
    n_averages: int | None = None,
    subiters: int | None = None,
    shrink: float | None = None,
    target_points: tuple[float, PathLike, int, int, int, float, int, float] | None = None,
    target_points_used: PathLike | bool = False,
    target_vertices: PathLike | bool = False,
    target_mask: PathLike | bool = False,
    target_vectors: PathLike | bool = False,
    target_patch: PathLike | bool = False,
    prepared: PathLike | bool = False,
    prepared_only: PathLike | bool = False,
    adgws_out: PathLike | bool = False,
    ripflag: PathLike | bool = False,
    local_max: PathLike | bool = False,
    target: PathLike | bool = False,
    thickness: tuple[SurfaceLike, SurfaceLike, int, float]
    | tuple[SurfaceLike, SurfaceLike, int, float, PathLike]
    | None = None,
    curv_map: tuple[SurfaceLike, int, int] | tuple[SurfaceLike, int, int, PathLike] | None = None,
    area_map: tuple[SurfaceLike] | tuple[SurfaceLike, PathLike] | None = None,
    fit: tuple[SurfaceLike, VolumeLike, SurfaceLike, float, float, float, float, int]
    | tuple[SurfaceLike, VolumeLike, SurfaceLike, float, float, float, float, int, PathLike]
    | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisPlaceSurfaceResult:
    """FreeSurfer's ``mris_place_surface``: moves a surface to where the gray matter begins (``white``)
    or ends (``pial``) in the image.

    For each vertex the place along its normal is looked for where the image changes most from white
    to gray matter, or from gray matter to what lies outside; then all vertices are moved towards
    these places together, held by their neighbours, without passing through each other. Four times
    over, from a coarse look to a fine one. Vertices where there is no cortex (the midline, the
    basal ganglia) can be told to stay.

    recon-all places with it the white surface twice (``?h.white.preaparc``, ``?h.white``) and the
    outer one (``?h.pial.T1``), and measures them: ``thickness``, ``curv_map`` and ``area_map`` are
    its small modes, which do that alone and need none of the other arguments. A placement needs
    ``white`` or ``pial``, ``lh`` or ``rh``, ``surface``, ``invol``, ``seg``, ``wm`` and
    ``adgws_in``.

    Parameters
    ----------
    surface
        ``--i``. The surface to start from.
    output
        ``--o``. The placed surface. Without a name it comes back in memory.
    white
        ``--white``. Places the border between white and gray matter.
    pial
        ``--pial``. Places the outer border of the gray matter.
    lh
        ``--lh``. The left hemisphere.
    rh
        ``--rh``. The right hemisphere.
    invol
        ``--invol``. The image, with white matter at 110 (``brain.finalsurfs.mgz``).
    wm
        ``--wm``. The segmentation of the white matter (``wm.mgz``).
    seg
        ``--seg``. The segmentation of the brain (``aseg.presurf.mgz``).
    adgws_in
        ``--adgws-in``. What the intensities of the tissues are, a file of ``mris_autodet_gwstats``.
    aparc
        ``--aparc``. The regions of the cortex, which help to find where there is none.
    nsmooth
        ``--nsmooth``. Smooths the surface so many times first (0).
    smooth_after_rip
        ``--smooth-after-rip``. Does so after the vertices that stay are chosen.
    repulse_surf
        ``--repulse-surf``. A surface to keep away from: the white one, for the outer one.
    white_surf
        ``--white-surf``. The white surface, for ``pin_medial_wall`` and ``mmvol``.
    pin_medial_wall
        ``--pin-medial-wall``. The label of the cortex: every vertex outside it gets the white
        surface's place at the end.
    blend_surf
        ``--blend-surf``. Starts from a mixture: this part of that surface, the rest of ``surface``.
    mmvol
        ``--mmvol``. A second image in register with the first, and its kind (``t2`` or ``flair``),
        for the outer surface.
    mm_min_inside
        ``--mm_min_inside``. The second image: the smallest intensity inside the outer surface.
    mm_max_inside
        ``--mm_max_inside``. The largest inside.
    mm_min_outside
        ``--mm_min_outside``. The smallest outside.
    mm_max_outside
        ``--mm_max_outside``. The largest outside.
    restore_255
        ``--restore-255``. The image's voxels of 255 become 110, for the white surface.
    no_intensity_proc
        ``--no-intensity-proc``. The image is taken as it is; else the bright voxels outside the
        white matter are taken out.
    fill_lat_vents
        ``--fill-lat-vents``. Fills the lateral ventricles, and the white matter so many mm around
        them, with 110.
    stopmask
        ``--stopmask``. The search does not go into this mask.
    cover_seg
        ``--cover-seg``. Covers this segmentation instead of looking at the image.
    max_cbv_dist
        ``--max-cbv-dist``. How far from the surface a vertex's place is looked for (5 mm).
    first_peak_d1
        ``--first-peak-d1``, ``--no-first-peak-d1``. Takes the first strong change of the image
        instead of the strongest.
    first_peak_d2
        ``--first-peak-d2``, ``--no-first-peak-d2``. The same with the change of the change.
    neg_sign
        ``--neg-sign``. The image is dark in the white matter and bright outside.
    cbv_zero
        ``--cbv-zero``, ``--no-cbv-zero``. Looks for where the image is 0.
    alt_border_low
        ``--alt-border-low``. Another lower limit of the border's intensity in this label, between
        white (0) and gray matter (1).
    white_border_hi
        ``--white_border_hi``. The highest intensity of the white surface's border; this limit and
        the next ones in place of ``adgws_in``'s.
    white_border_low
        ``--white_border_low``. Its lowest.
    white_border_low_factor
        ``--white_border_low_factor``. Its lowest, as a part of the way from white (0) to gray
        matter (1).
    white_inside_hi
        ``--white_inside_hi``. The highest intensity inside it.
    white_outside_hi
        ``--white_outside_hi``. The highest outside it.
    white_outside_low
        ``--white_outside_low``. The lowest outside it.
    pial_border_hi
        ``--pial_border_hi``. The highest intensity of the outer surface's border.
    pial_border_low
        ``--pial_border_low``. Its lowest.
    pial_inside_hi
        ``--pial_inside_hi``. The highest inside it.
    pial_outside_hi
        ``--pial_outside_hi``. The highest outside it.
    pial_outside_low
        ``--pial_outside_low``. The lowest outside it.
    rip_label
        ``--rip-label``. Only the vertices of this label move.
    rip_overlay
        ``--rip-overlay``. The vertices with 0.5 or more here stay.
    rip_surf
        ``--rip-surf``. The surface on which the vertices that stay are looked for (``surface``).
    rip_midline
        ``--rip-midline``, ``--no-rip-midline``. The vertices beside the midline stay (they do, but
        with ``rip_label``).
    rip_bg
        ``--rip-bg``, ``--no-rip-bg``. The vertices beside the basal ganglia stay.
    rip_bg_lof
        ``--rip-bg-lof``, ``--no-rip-bg-lof``. Those of the lateral orbitofrontal region too.
    rip_bg_no_annot
        ``--rip-bg-no-annot``. Wherever they lie, without ``aparc``.
    rip_freeze
        ``--rip-freeze``, ``--no-rip-freeze``. The vertices beside voxels of 247 in the segmentation
        stay (they do).
    rip_lesion
        ``--rip-lesion``, ``--no-rip-lesion``. Those beside lesions (25 and 57) stay.
    rip_wmsa
        ``--rip-wmsa``, ``--no-rip-wmsa``. Those beside abnormal white matter (77, 78 and 79) stay.
    no_rip
        ``--no-rip``. Every vertex moves.
    rip_projection
        ``--rip-projection``. Where along the normal the segmentation is looked at: from, to and
        step (-2, 2 and 0.5 mm).
    intensity
        ``--intensity``. The weight of the pull towards the place found (0.2).
    curv
        ``--curv``. The weight of a smooth curvature (1).
    spring
        ``--spring``. The weight of springs between neighbours (0).
    tspring
        ``--tspring``. The weight of the springs' part along the surface (0.3).
    nspring
        ``--nspring``. The weight of their part along the normal (0.3).
    repulse
        ``--repulse``. The weight of the push between vertices that come close (5, white).
    surf_repulse
        ``--surf-repulse``. The weight of the push away from ``repulse_surf`` (5, outer).
    hinge
        ``--hinge``. The weight of flat angles between triangles (0).
    spring_nzr
        ``--spring_nzr``. The weight of edges of one length (0).
    location
        ``--location``. The weight of a pull towards the place itself, not its intensity (0).
    location_mov_len
        ``--location-mov-len``. How far one step of that pull goes.
    n_averages
        ``--n_averages``. Over how many neighbours the movement is averaged at first (4, white; 16,
        outer).
    subiters
        ``--subiters``. How often the surface is moved for the places found once (1).
    shrink
        ``--shrink``. Shrinks the triangles larger than the mean by so many standard deviations
        first.
    target_points
        ``--tps``. Points to pass through: a weight, a file of points, over how many neighbours,
        holes filled or not (1 or 0), left out by the angle or not, the angle, by the distance or
        not, the distance.
    target_points_used
        ``--tps-targetpointset``. The points used in the end.
    target_vertices
        ``--tps-vertexpointset``. The vertices they pull.
    target_mask
        ``--tps-mask``. These vertices as a mask. ``True``: in memory.
    target_vectors
        ``--tps-vector``. Lines from the vertices to the points, a file of tracts.
    target_patch
        ``--tps-patch``. The part of the surface around these vertices.
    prepared
        ``--outvol``. The image after its preparation. ``True``: in memory.
    prepared_only
        ``--outvol-only``. The same, and nothing else. ``True``: in memory.
    adgws_out
        ``--adgws-out``. The intensities of the tissues that were used.
    ripflag
        ``--ripflag-out``. The vertices that stayed (1). ``True``: in memory.
    local_max
        ``--local-max``. The vertices whose place is a strongest change of the image (1). ``True``:
        in memory.
    target
        ``--target``. The places found, as a surface. ``True``: in memory.
    thickness
        ``--thickness``. Measures the cortex's thickness, and nothing else: the white surface, the
        outer one, how many rings of neighbours the nearest vertex is looked for in (recon-all: 20),
        and the largest thickness (5 mm). With a file's name as one value more it is written there,
        else it comes back in memory.
    curv_map
        ``--curv-map``. Measures a surface's mean curvature, and nothing else: the surface, over how
        many rings of neighbours (2), averaged how many times (10). With a file's name as one value
        more it is written there, else it comes back in memory.
    area_map
        ``--area-map``. Measures the area at each vertex, and nothing else: the surface. With a
        file's name as one value more it is written there, else it comes back in memory.
    fit
        ``--fit``. Moves a surface by four weights alone (location, hinge, spring_nzr, repulse), so
        many times: the surface, a volume whose voxel size counts, a surface that is not read, the
        weights, the times. With a file's name as one value more it is written there, else it comes
        back in memory.
    subjects_dir
        The folder of the subjects; this process's ``SUBJECTS_DIR`` without it.
    n_threads
        The threads, 0 every processor. The result does not depend on it.
    implementation
        ``"replica"``, FreeSurfer's program translated, which the package ``larmorx-freesurfer``
        brings; the only one there is (``"auto"`` runs it).
    rounding
        ``"auto"``, ``"exact"`` or ``"original"``: whose last bits the exponentials, sines and the
        like have (``docs/architecture.md``).
    upstream_defects
        ``"fix"``, or ``"reproduce"`` for FreeSurfer's result bit for bit where a defect of its is
        corrected.

    Returns
    -------
    MrisPlaceSurfaceResult
        The placed surface (``output``), or what the mode asked for measured. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisPlaceSurfaceResult, locals())
