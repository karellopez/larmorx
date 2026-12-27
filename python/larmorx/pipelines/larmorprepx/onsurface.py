# SPDX-License-Identifier: Apache-2.0
"""A functional run on FreeSurfer's surfaces (docs/larmorprepx/design.md): the participant's own (``fsnative``), and the
average of forty people that FreeSurfer calls ``fsaverage``, whole or with fewer vertices.

:func:`on_surface`: at every vertex the run's volumes in the T1w's space are read at six points through the cortex and averaged; for
fsaverage each of its vertices then takes the values of the participant's vertices that FreeSurfer's registration puts there.

Ported from fMRIPrep 25.2.6 (Apache-2.0, the NiPreps developers): ``workflows/bold/resampling.py`` (``init_bold_surf_wf``), and
niworkflows 1.15.2's ``interfaces/surf.py`` (``GiftiSetAnatomicalStructure``).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-111: with ``--medial-surface-nan`` nothing happens: the step that should put "not a number" on the middle wall looks for
  the surface's name in the file's name, where it has not stood since fMRIPrep names the file after the run.
- PIPE-106: the files say who made them on which computer (:mod:`.surfaces`).
"""

from __future__ import annotations

import shutil
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx import _defects
from larmorx.pipelines.larmorprepx import _gifti, _lta
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.surfaces import HEMISPHERES, Pair, Reconstruction, _clean, _way
from larmorx.pipelines.larmorprepx.templates import SurfaceSpace
from larmorx.pipelines.larmorprepx.tools import Tool, freesurfer_variables, port
from larmorx.pipelines.larmorprepx.work import stage

__all__ = ["OnSurface", "on_surface", "programs"]

#: Where the cortex is read: from the white matter's surface to the outer one, every fifth of the way.
THROUGH_THE_CORTEX = (0.0, 1.0, 0.2)
#: What the parcels of fsaverage are called where there is no cortex.
WALL = ("Unknown", "Medial_wall")


def programs() -> list[tuple[str, str, str]]:
    """The program this stage runs, and what for (:func:`.tools.check`)."""
    return [("freesurfer", "mri_vol2surf", "the functional images on FreeSurfer's surfaces")]


@dataclass(frozen=True)
class OnSurface:
    """The run on ``space``, one GIFTI file a hemisphere (``.func.gii``, one array a volume)."""

    space: str
    files: Pair
    tools: tuple[Tool, ...] = ()


@stage("onsurf", version=1)
def on_surface(
    in_t1w: Path,
    made: Reconstruction,
    to_t1w: Path,
    space: SurfaceSpace,
    *,
    wall_nan: bool = False,
    out_dir: Path,
    settings: Settings,
) -> OnSurface:
    """``in_t1w``: the run's volumes in the T1w's space; ``to_t1w``: the way from FreeSurfer's space to the T1w's; ``wall_nan``: "not a
    number" on the middle wall, which is no cortex (without it: what lies there)."""
    from larmorx import freesurfer
    from larmorx.freesurfer import formats
    from larmorx.transforms._linalg import inv

    out = Path(out_dir)
    implementation, tool = port("freesurfer", "mri_vol2surf", settings)
    # the program finds the surfaces by their place in a folder of participants
    subjects, own = out / "subjects", made.folder.name
    names = [f"surf/{h}.{s}" for _, h in HEMISPHERES for s in ("white", "thickness", "sphere.reg")]
    for name in ("mri/orig.mgz", *names):
        path = subjects / own / name
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(made[name], path)
    target = own
    if space.sphere is not None:
        target = space.name
        (subjects / target / "surf").mkdir(parents=True, exist_ok=True)
        for source, (_, h) in zip(space.sphere, HEMISPHERES, strict=True):
            sphere = _gifti.read(source)
            points, faces = sphere.of("POINTSET").data, sphere.of("TRIANGLE").data
            formats.write_surface(
                formats.Surface(points, faces), subjects / target / "surf" / f"{h}.sphere.reg"
            )
    way = _lta.write_way(
        inv(_way(to_t1w)), out / "way.lta", moving=made["mri/T1.mgz"], target=in_t1w
    )
    if wall_nan:
        detail = f"the middle wall of {space.name} "
        detail += "keeps its values" if settings.reproduce else 'is "not a number", as asked for'
        _defects.warn(
            [("PIPE-111", "niworkflows medial_wall_to_nan", settings.upstream_defects, detail)]
        )
    files = []
    for i, (letter, h) in enumerate(HEMISPHERES):
        path = out / f"{h}.bold.func.gii"
        with freesurfer_variables(settings, subjects):
            freesurfer.mri_vol2surf(
                in_t1w, h, path, reg=way, srcsubject=own, trgsubject=target, interp="trilinear",
                projfrac_avg=THROUGH_THE_CORTEX, out_type="gii", subjects_dir=subjects, implementation=implementation, **settings.tool,
            )  # fmt: skip
        series = _gifti.read(path)
        series.metadata["AnatomicalStructurePrimary"] = f"Cortex{'Left' if letter == 'L' else 'Right'}"  # fmt: skip
        if wall_nan and not settings.reproduce:
            wall = _wall(made, space, i, len(series.arrays[0].data))
            for a in series.arrays:
                a.data[wall] = np.nan
        if not settings.reproduce:
            _clean(series, path)
        files.append(_gifti.write(series, path))
    shutil.rmtree(subjects)
    way.unlink()
    return OnSurface(space.name, (files[0], files[1]), (tool,))


def _wall(made: Reconstruction, space: SurfaceSpace, i: int, count: int) -> np.ndarray:
    """The vertices that are no cortex: by FreeSurfer's label of the participant's, by the parcels of fsaverage."""
    from larmorx.freesurfer import formats

    if space.parcels is None:
        wall = np.ones(count, dtype=bool)
        wall[formats.read_label(made.pair("label/cortex.label")[i]).vertices] = False
        return wall
    parcels = _gifti.read(space.parcels[i])
    return np.isin(parcels.arrays[0].data, [e.key for e in parcels.labels if e.name in WALL])
