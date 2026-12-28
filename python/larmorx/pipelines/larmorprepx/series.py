# SPDX-License-Identifier: Apache-2.0
"""A functional run's volumes in the spaces of the output, each interpolated once from the raw ones
(docs/larmorprepx/design.md).

1. :func:`check_header`: an echo's header (the first echo's is checked with the motion reference).
2. :func:`native_series`: the volumes on the run's own reference, head motion and distortion taken out.
3. :func:`combine_echoes`: several echoes made one series, and the T2* map they give.
4. :func:`series_in_space`: the same volumes on the T1w's or a template's grid, from the slice-timed ones: head motion,
   distortion and the ways to the space in one interpolation; the reference and the mask beside them.
5. :func:`confounds`: the signals that are not the brain's.

Ported from fMRIPrep 25.2.6 (Apache-2.0, the NiPreps developers): ``workflows/bold/fit.py``
(``init_bold_native_wf``), ``apply.py`` (``init_bold_volumetric_resample_wf``), ``t2s.py``
(``init_bold_t2s_wf``) and ``outputs.py`` (``init_ds_volumes_wf``'s resampling).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-103: fMRIPrep hands ``--fallback-total-readout-time`` to the resampling into the run's own space and
  the T1w's, not to the one into the templates: where the metadata give no readout time, the series there keep
  their distortion, unseen. Here every space is treated alike.
"""

from __future__ import annotations

import json
import shutil
import tempfile
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Literal

import numpy as np

from larmorx import _defects, ants
from larmorx.io import save_nibabel
from larmorx.pipelines.larmorprepx._images import read, write_like
from larmorx.pipelines.larmorprepx.distortion import Correction
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.tools import Tool, own, port
from larmorx.pipelines.larmorprepx.work import stage

__all__ = [
    "Checked",
    "Combined",
    "Confounds",
    "Series",
    "SeriesInSpace",
    "check_header",
    "combine_echoes",
    "confounds",
    "native_series",
    "series_in_space",
]


#: A series in the working folder: not compressed, as the output is (once: floating point shrinks by a fifth, and
#: takes half a minute for 200 volumes at 2 mm).
SERIES = "bold.nii"


@dataclass(frozen=True)
class Checked:
    """An image whose header is sound (the raw file, when it was), and what was wrong with it."""

    image: Path
    note: str | None


@stage("checked", version=1)
def check_header(image: Path, *, out_dir: Path, settings: Settings) -> Checked:
    """niworkflows' ``ValidateImage``."""
    from larmorx.niworkflows import validate_image

    out = Path(out_dir)
    made = validate_image(image, out_dir=out, **settings.tool)
    (out / "report.html").unlink()
    return Checked(Path(made.out_file), made.warning)


# ------------------------------------------------------------------------------------------------
# The run's own space


@dataclass(frozen=True)
class Series:
    """A series of volumes (float32)."""

    image: Path
    tools: tuple[Tool, ...] = ()


def _field(
    correction: Correction | None,
    grid: Path,
    ways: Sequence[Path],
    in_file: Path,
    settings: Settings,
    *,
    fallback: bool = True,
) -> dict[str, Any]:
    """The resampler's words for the field map on ``grid``: ``ways`` leads from the run's reference to it."""
    from larmorx.pipelines.larmorprepx.fieldmaps import FieldmapEstimates, resampling_fieldmap

    if correction is None:
        return {"jacobian": False}
    made = correction.fieldmap
    field = resampling_fieldmap(
        made.name,
        FieldmapEstimates([made.name], [made.reference], [list(made.coefficients)]),
        grid,
        correction.to_fieldmap,
        correction.metadata,
        in_file,
        list(ways) or None,
        fallback_total_readout_time=correction.fallback_readout if fallback else None,
        **settings.tool,
    )
    return {
        "fieldmap": field.fieldmap,
        "pe_dir": field.pe_direction,
        "ro_time": field.readout_time,
        "jacobian": correction.jacobian,
    }


@stage("native", version=2)
def native_series(
    series: Path,
    raw: Path,
    reference: Path,
    motion: Path,
    correction: Correction | None = None,
    *,
    out_dir: Path,
    settings: Settings,
) -> Series:
    """The volumes of ``series`` (slice-timed, or as they came) on the grid of ``reference``, the run's without
    its distortion. ``raw``: the run's first echo, whose header the readout time may need."""
    from larmorx.transforms import resample_series

    made = resample_series(
        series,
        reference,
        [motion],
        **_field(correction, reference, (), raw, settings),
        **settings.tool,
    )
    path = Path(out_dir) / SERIES
    save_nibabel(made, path, n_threads=settings.n_threads)
    return Series(path, own("ResampleSeries"))


# ------------------------------------------------------------------------------------------------
# Several echoes


@dataclass(frozen=True)
class Combined:
    """``image``: the echoes as one series, each voxel's weighted by its own decay; ``t2star``: the time of that
    decay (s)."""

    image: Path
    t2star: Path
    tools: tuple[Tool, ...] = ()


@stage("echoes", version=1)
def combine_echoes(
    echoes: Sequence[Path],
    echo_times: Sequence[float],
    mask: Path,
    *,
    fit: Literal["curvefit", "loglin"] = "curvefit",
    out_dir: Path,
    settings: Settings,
) -> Combined:
    """tedana's ``t2smap``, inside the run's mask grown by two voxels. ``echo_times`` in seconds."""
    from larmorx.niworkflows.morphology import binary_dilation
    from larmorx.tedana import t2smap

    out = Path(out_dir)
    implementation, tool = port("tedana", "t2smap", settings)
    grown = binary_dilation(mask, radius=2, out_dir=out, **settings.tool)
    # fMRIPrep 25.2.6's tedana (25.0.1) capped the values of failed fits, as the correction of TED-05 does; the
    # release larmorx follows (26.0.3) leaves them, and they spread over their neighbours in the output spaces
    older = settings.versions.fmriprep == "25.2.6"
    nodes = Path(tempfile.mkdtemp(prefix="t", dir=out))
    t2smap(
        [Path(e) for e in echoes],
        [te * 1000 for te in echo_times],
        mask=grown,
        fittype=fit,
        out_dir=nodes,
        libraries="shared" if older else "newest",
        implementation=implementation,
        quiet=True,
        n_threads=settings.n_threads,
        upstream_defects="fix" if older else settings.upstream_defects,
    )
    image = Path(shutil.move(nodes / "desc-optcom_bold.nii.gz", out / "bold.nii.gz"))
    t2star = Path(shutil.move(nodes / "T2starmap.nii.gz", out / "t2star.nii.gz"))
    shutil.rmtree(nodes)
    Path(grown).unlink()
    return Combined(image, t2star, (tool,))


# ------------------------------------------------------------------------------------------------
# The T1w's space and the templates'


@dataclass(frozen=True)
class SeriesInSpace:
    """A run on a grid of the output: its volumes (``image``), its reference, its brain mask, and with several
    echoes the T2* map."""

    image: Path
    reference: Path
    mask: Path
    t2star: Path | None = None
    tools: tuple[Tool, ...] = ()


@stage("space", version=2)
def series_in_space(
    series: Path,
    reference: Path,
    mask: Path,
    target: Path,
    target_mask: Path,
    to_t1w: Path,
    to_template: Path | None = None,
    motion: Path | None = None,
    correction: Correction | None = None,
    *,
    native: bool = True,
    t2star: Path | None = None,
    out_dir: Path,
    settings: Settings,
) -> SeriesInSpace:
    """``series`` (slice-timed; of several echoes the combined one, without ``motion`` and ``correction``: they
    were taken out before) on the grid of ``target``: with ``native`` the part of it that ``target_mask`` covers at
    the run's voxel size, else its own."""
    from larmorx.niworkflows import generate_sampling_reference
    from larmorx.transforms import resample_series

    out, run, v = Path(out_dir), settings.tool, settings.versions
    grid = Path(
        generate_sampling_reference(
            target,
            reference,
            fov_mask=target_mask,
            keep_native=native,
            out_dir=out,
            niworkflows_version=v.niworkflows,
            nilearn_version=v.nilearn,
            scipy_version=v.scipy,
            **run,
        )
    )
    ways = [to_t1w] if to_template is None else [to_t1w, to_template]
    forgotten = (
        to_template is not None and correction is not None and _needs_fallback(correction, series)
    )
    if forgotten:
        detail = f"the metadata of {series.name} give no readout time, only --fallback-total-readout-time does: "
        detail += (
            "the series on the template keeps its distortion, as fMRIPrep's"
            if settings.reproduce
            else "used on the template as well (fMRIPrep's series there keep their distortion)"
        )
        name = "fMRIPrep init_bold_wf"
        _defects.warn([("PIPE-103", name, settings.upstream_defects, detail)])
    words = _field(
        correction, grid, ways, series, settings, fallback=not (forgotten and settings.reproduce)
    )
    made = resample_series(
        series, grid, [*([motion] if motion is not None else []), *ways], **words, **run
    )
    path = out / SERIES
    save_nibabel(made, path, n_threads=settings.n_threads)
    like, back = read(grid), list(reversed(ways))

    def moved(image: Path, name: str, how: str, dtype: str, precision: str) -> Path:
        found = ants.apply_transforms(
            image, grid, back, interpolation=how, precision=precision, **run
        )
        values = np.asarray(found.data)
        if dtype != "float32":  # a mask, interpolated in floating point
            values = np.rint(values).astype(dtype)
        return write_like(values, like, out / name)

    lanczos = ("LanczosWindowedSinc", "float32", "float32")
    result = SeriesInSpace(
        path,
        moved(reference, "reference.nii.gz", *lanczos),
        moved(mask, "mask.nii.gz", "MultiLabel", "uint8", "float64"),
        None if t2star is None else moved(t2star, "t2star.nii.gz", *lanczos),
        own("ResampleSeries", "antsApplyTransforms"),
    )
    if grid.parent == out:
        grid.unlink()
    return result


def _needs_fallback(correction: Correction, series: Path) -> bool:
    """Whether only the fallback gives a readout time."""
    from larmorx.transforms import distortion_parameters

    if correction.fallback_readout is None:
        return False
    alone = distortion_parameters(correction.metadata, series, None, upstream_defects="reproduce")
    return alone.readout_time is None


# ------------------------------------------------------------------------------------------------
# The confounds


@dataclass(frozen=True)
class Confounds:
    """``table``: a column a signal, a row a volume; ``description``: what each column is (JSON);
    ``acompcor``, ``tcompcor``, ``crown``: the voxels the components come from (the first in the order CSF, WM, both),
    for the report."""

    table: Path
    description: Path
    acompcor: tuple[Path, ...]
    tcompcor: Path
    crown: Path
    tools: tuple[Tool, ...] = ()


@stage("confounds", version=1)
def confounds(
    series: Path,
    mask: Path,
    motion_reference: Path,
    motion: Path,
    dummy_scans: int,
    t1w_mask: Path,
    tissues: Sequence[Path],
    to_t1w: Path,
    repetition_time: float | None,
    *,
    all_components: bool = False,
    fd_threshold: float = 0.5,
    dvars_threshold: float = 1.5,
    reconstructed: bool = False,
    out_dir: Path,
    settings: Settings,
) -> Confounds:
    """fMRIPrep's ``init_bold_confs_wf`` (:func:`.confounds.bold_confounds`) on the run in its own
    space. ``tissues``: the grey matter's, white matter's and fluid's fractions; ``reconstructed``: with FreeSurfer
    fMRIPrep makes the masks of aCompCor another way (PIPE-79)."""
    from larmorx.pipelines.larmorprepx.confounds import bold_confounds

    out, v = Path(out_dir), settings.versions
    nodes = Path(tempfile.mkdtemp(prefix="n", dir=out))
    made = bold_confounds(
        series,
        mask,
        motion_reference,
        motion,
        dummy_scans,
        t1w_mask,
        list(tissues),
        to_t1w,
        metadata={} if repetition_time is None else {"RepetitionTime": repetition_time},
        out_dir=nodes,
        regressors_all_comps=all_components,
        regressors_dvars_th=dvars_threshold,
        regressors_fd_th=fd_threshold,
        freesurfer=reconstructed,
        fmriprep_version=v.fmriprep,
        niworkflows_version=v.niworkflows,
        numpy_version=v.numpy,
        scipy_version=v.scipy,
        pandas_version=v.pandas,
        **settings.tool,
    )

    def kept(image: str, name: str) -> Path:
        return write_like(read(image), read(image), out / name)

    description = out / "confounds.json"
    description.write_text(
        json.dumps(made.confounds_metadata, indent=1) + "\n", encoding="utf-8", newline="\n"
    )
    result = Confounds(
        Path(shutil.copyfile(made.confounds_file, out / "confounds.tsv")),
        description,
        tuple(
            kept(m, f"acompcor_{name}.nii.gz")
            for m, name in zip(made.acompcor_masks, ("csf", "wm", "both"), strict=True)
        ),
        kept(made.tcompcor_mask, "tcompcor.nii.gz"),
        kept(made.crown_mask, "crown.nii.gz"),
        own("confounds"),
    )
    shutil.rmtree(nodes)
    return result
