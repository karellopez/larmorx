# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_diff.toml: edit that.
"""``lx.freesurfer.mri_diff``: FreeSurfer 8.2.0's ``mri_diff``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.image import Image

__all__ = ["MriDiffResult", "mri_diff"]

PROGRAM = Program(
    "mri_diff",
    (
        Argument("notallow_res", "--notallow-res", "flag"),
        Argument("notallow_acq", "--notallow-acq", "flag"),
        Argument("notallow_geo", "--notallow-geo", "flag"),
        Argument("notallow_prec", "--notallow-prec", "flag"),
        Argument("notallow_pix", "--notallow-pix", "flag"),
        Argument("notallow_ori", "--notallow-ori", "flag"),
        Argument("qa", "--qa", "flag"),
        Argument("pix_only", "--pix-only", "flag"),
        Argument("count", "--count", "flag"),
        Argument("no_exit_on_diff", "--no-exit-on-diff", "flag"),
        Argument("thresh", "--thresh", "float"),
        Argument("count_thresh", "--count-thresh", "int"),
        Argument("res_thresh", "--res-thresh", "float"),
        Argument("geo_thresh", "--geo-thresh", "float"),
        Argument("absdiff", "--absdiff", "flag", off="--no-absdiff"),
        Argument("diffabs", "--diffabs", "flag"),
        Argument("diffpct", "--diffpct", "flag"),
        Argument("rss", "--rss", "flag"),
        Argument("ssd", "--ssd", "flag"),
        Argument("rms", "--rms", "flag"),
        Argument("diff_imag", "--diff-imag", "flag"),
        Argument("log_file", "--log", "text", out=True),
        Argument("diff", "--diff", "volume", out=True),
        Argument("avg_diff", "--avg-diff", "text", out=True),
        Argument("suspicious", "--diff_label_suspicious", "volume", out=True),
        Argument("segdiff", "--segdiff", "int volume", out=True),
        Argument("diff_ctab", "--diff-ctab", "flag"),
        Argument("verbose", "--verbose", "flag"),
        Argument("first", None, "volume"),
        Argument("second", None, "volume"),
    ),
    answers=(101, 102, 103, 104, 105, 106, 107, 201, 202),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriDiffResult(ProgramResult):
    """What :func:`mri_diff` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    log_file
        What was compared, where and when, and the last difference; not written where nothing
        differs.
    diff
        The difference at every voxel.
    avg_diff
        Its mean, a number.
    suspicious
        The first volume, with 999 where the two differ.
    segdiff
        A label, and where each volume has it: 3 in both, 1 in the first, 2 in the second. The label
        -1: the first one's value where the two differ.
    status
        0 where nothing differs, else the last difference met: 101 the size, 102 the voxels' sides,
        103 the scan's parameters, 104 the place, 105 the type, 106 the values, 107 the orientation,
        201 two morphs, 202 the colour tables.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    log_file: str | Path | None
    diff: Image | Path | None
    avg_diff: str | Path | None
    suspicious: Image | Path | None
    segdiff: Image | Path | None
    status: int


def mri_diff(
    first: VolumeLike,
    second: VolumeLike,
    *,
    notallow_res: bool = False,
    notallow_acq: bool = False,
    notallow_geo: bool = False,
    notallow_prec: bool = False,
    notallow_pix: bool = False,
    notallow_ori: bool = False,
    qa: bool = False,
    pix_only: bool = False,
    count: bool = False,
    no_exit_on_diff: bool = False,
    thresh: float | None = None,
    count_thresh: int | None = None,
    res_thresh: float | None = None,
    geo_thresh: float | None = None,
    absdiff: bool | None = None,
    diffabs: bool = False,
    diffpct: bool = False,
    rss: bool = False,
    ssd: bool = False,
    rms: bool = False,
    diff_imag: bool = False,
    log_file: PathLike | bool = False,
    diff: PathLike | bool = False,
    avg_diff: PathLike | bool = False,
    suspicious: PathLike | bool = False,
    segdiff: tuple[int] | tuple[int, PathLike] | None = None,
    diff_ctab: bool = False,
    verbose: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriDiffResult:
    """FreeSurfer's ``mri_diff``: compares two volumes, their headers and every voxel, or two morphs,
    and says in what they differ.

    The checks are made in turn: the size, the voxels' sides, the scan's parameters, the place in
    the scanner, the type of the voxels, their values, the orientation. The first difference ends
    the comparison unless ``no_exit_on_diff`` is given. Two volumes that differ are an answer and no
    failure: ``status`` says it. recon-all's scripts use it to see whether a step changed anything.

    Parameters
    ----------
    first
        A volume, or a morph (``.m3z``).
    second
        The one it is compared with.
    notallow_res
        ``--notallow-res``. The voxels' sides may differ.
    notallow_acq
        ``--notallow-acq``. The scan's parameters may.
    notallow_geo
        ``--notallow-geo``. The place in the scanner may.
    notallow_prec
        ``--notallow-prec``. The type of the voxels may.
    notallow_pix
        ``--notallow-pix``. The values may.
    notallow_ori
        ``--notallow-ori``. The orientation may.
    qa
        ``--qa``. Neither the values nor the place are compared.
    pix_only
        ``--pix-only``. Only the values are compared.
    count
        ``--count``. The values are compared (after ``qa``).
    no_exit_on_diff
        ``--no-exit-on-diff``. Every check is made, whatever the ones before found.
    thresh
        ``--thresh``. Values nearer than this do not differ (0).
    count_thresh
        ``--count-thresh``. As many values may differ (0).
    res_thresh
        ``--res-thresh``. The voxels' sides may differ by this, in mm (0).
    geo_thresh
        ``--geo-thresh``. Each number of the matrix to the scanner's coordinates may, or of a
        morph's affine matrix (0).
    absdiff
        ``--absdiff``, ``--no-absdiff``. The differences without their sign (they are).
    diffabs
        ``--diffabs``. The difference between the values without their signs.
    diffpct
        ``--diffpct``. The difference in percent of the two values' mean.
    rss
        ``--rss``. ``diff`` holds the root of the squares' sum over the frames.
    ssd
        ``--ssd``. Says the sum of the squared differences.
    rms
        ``--rms``. Says the root of their mean, over the values that are 0 in neither.
    diff_imag
        ``--diff-imag``. Of complex volumes the imaginary parts.
    log_file
        ``--log``. What was compared, where and when, and the last difference; not written where
        nothing differs. ``True``: in memory.
    diff
        ``--diff``. The difference at every voxel. ``True``: in memory.
    avg_diff
        ``--avg-diff``. Its mean, a number. ``True``: in memory.
    suspicious
        ``--diff_label_suspicious``. The first volume, with 999 where the two differ. ``True``: in
        memory.
    segdiff
        ``--segdiff``. A label, and where each volume has it: 3 in both, 1 in the first, 2 in the
        second. The label -1: the first one's value where the two differ. With a file's name as one
        value more it is written there, else it comes back in memory.
    diff_ctab
        ``--diff-ctab``. The colour tables the two carry are compared too.
    verbose
        ``--verbose``. Says every value that differs, or every node of a morph.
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
    MriDiffResult
        What was found (``status``, and in words ``log``), and the volumes and texts asked for. A
        failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriDiffResult, locals())
