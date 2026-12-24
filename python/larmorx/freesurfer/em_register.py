# SPDX-License-Identifier: Apache-2.0
"""``mri_em_register``: the affine registration of a head to a labelled atlas (FreeSurfer 8.2.0).

The program looks for the twelve numbers that place a head in a probabilistic atlas: those under which
the head's brightness is most likely at some 3,000 points of the atlas whose structures it knows
(Fischl et al. 2002, "Whole brain segmentation: automated labeling of neuroanatomical structures in
the human brain", Neuron 33:341-355). recon-all's classic stream runs it twice: on the whole head for
the skull stripping (``skull=True`` and the atlas with a skull), and on the brain for everything that
uses the subcortical atlas (``mask`` and ``unknown_spacing=3``).

larmorx's is a clean room of the whole program (``crates/larmorx-fs-atlas``, Apache-2.0, written from
``specs/freesurfer-mri-em-register.md``), built for speed: seconds where FreeSurfer's takes minutes. It
follows FreeSurfer's search and its rounding, so its transforms are FreeSurfer's to the last digit of
the file. ``implementation="replica"`` runs FreeSurfer's exact replica, the program
``larmorx-freesurfer``.

The atlas is a file of FreeSurfer's (``$FREESURFER_HOME/average/RB_all_2020-01-02.gca``, or
``RB_all_withskull_2020_01_02.gca``), which larmorx does not ship.
"""

from __future__ import annotations

import os
import re
import tempfile
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any, Literal

import numpy as np

from larmorx import _defects, _replica
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run

__all__ = ["EmRegisterResult", "mri_em_register"]

_TOOL = "mri_em_register"
#: The search's criteria and the options that ask for them.
_CRITERIA: dict[str, list[str]] = {
    "probability": [],
    "robust": ["-robust"],
    "variance": ["-var"],
}


@dataclass(frozen=True)
class EmRegisterResult:
    """What ``mri_em_register`` found and wrote.

    Attributes
    ----------
    matrix
        The transform from the head's voxels to the atlas's voxels: 4 x 4, single precision, as the
        file holds it.
    log_probability
        The mean log probability of the samples under the transform the search ended with (the
        program's ``log(p)``, three decimals); the best the search found, not of the last alignment.
    intensity_scale
        What the head's intensities were multiplied by to match the atlas's.
    samples
        How many points of the atlas the search used.
    log
        The program's standard output.
    files
        The files written (``"transform"`` and ``"log"``), when ``output`` was given; empty otherwise.
    implementation
        What computed them (:class:`larmorx.Implementation`: larmorx's clean room).
    """

    matrix: np.ndarray
    log_probability: float
    intensity_scale: float
    samples: int
    log: str
    files: dict[str, str]
    implementation: _replica.Implementation


def mri_em_register(
    image: Any,
    atlas: str | os.PathLike[str],
    output: str | os.PathLike[str] | None = None,
    *,
    mask: Any = None,
    skull: bool = False,
    unknown_spacing: int | None = None,
    transform: str | os.PathLike[str] | None = None,
    spacing: int | None = None,
    scales: int | None = None,
    max_angle: float | None = None,
    max_scale: float | None = None,
    max_translation: float | None = None,
    angle_steps: int | None = None,
    scale_steps: int | None = None,
    tolerance: float | None = None,
    rigid: bool = False,
    clamp: float | None = None,
    prior: float | None = None,
    use_variance: bool = True,
    intensity_scale: float | None = None,
    criterion: Literal["probability", "robust", "variance"] = "probability",
    ventricle_spacing: int | None = None,
    options: Sequence[str] = (),
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> EmRegisterResult:
    """FreeSurfer's ``mri_em_register``: the affine transform that places ``image`` in ``atlas``.

    ``image`` is a path or an in-memory image: the head, its intensities corrected (recon-all's
    ``nu.mgz``). ``.mgh`` and ``.mgz`` files are read as they are; any other is loaded
    (:func:`larmorx.load`) and its first volume used. ``mask`` (``-mask``), of the same kind: the
    voxels where it is below 5 are set to 0. ``atlas`` is a ``.gca`` or ``.gcz`` file.

    recon-all's two calls are ``skull=True`` (``-skull``, with the atlas that has a skull), and
    ``unknown_spacing=3`` (``-uns 3``) with ``mask`` the brain mask. ``transform`` (``-t``) starts from
    an ``.lta`` file from voxels to voxels instead of a search over the translations.

    The other options are FreeSurfer's; ``None`` leaves FreeSurfer's default
    (``docs/api/freesurfer-mri-em-register.md`` says what each does). ``intensity_scale`` multiplies the
    head's intensities by that number instead of finding it from the white matter's (``-iscale``).

    ``criterion`` is what the search looks for: the most likely transform, the one under which the most
    points fit well (``"robust"``, ``-robust``), or the one with the least variance of the intensities
    within each structure (``"variance"``, ``-var``). ``ventricle_spacing`` (``-vent_spacing``, in mm) keeps
    the white matter's points that far from the ventricles, for a head with large ones.

    ``options`` takes any other options of FreeSurfer's program as its command line does, for example
    ``("-norm", "norm.mgz")``: the page lists them all. The files they name are looked for, and written,
    in the output's folder unless their path is absolute. An atlas of several contrasts takes ``image`` as
    a list, one image for each.

    ``output`` writes the transform there, an ``.lta`` file, and the program's log
    (``<name>.log``) beside it (the command writes the log in the current folder, and adds to one that
    is there). Without it nothing is written and the result holds everything.

    The result does not depend on ``n_threads`` (0: every logical CPU). A run that fails raises
    :class:`RuntimeError` with the program's messages, a missing input ``FileNotFoundError``.
    ``implementation="replica"`` runs FreeSurfer's exact replica (the program
    ``larmorx-freesurfer``), which ``"auto"`` takes where it is found.
    """
    _defects.check(upstream_defects)
    chosen = _run.choose(_TOOL, implementation)
    n = int(n_threads)
    if n < 0:
        raise ValueError(f"n_threads must be 0 (all) or positive, not {n_threads}")
    if output is not None and not os.fspath(output).lower().endswith(".lta"):
        raise ValueError(f"output must be an .lta file, not {os.fspath(output)!r}")
    for name, count, least in (
        ("scales", scales, 0),
        ("angle_steps", angle_steps, 1),
        ("scale_steps", scale_steps, 1),
        ("spacing", spacing, 1),
    ):
        if count is not None and count < least:
            raise ValueError(f"{name} must be at least {least}, not {count}")

    args: list[str] = []
    if skull:
        args.append("-skull")
    for option, count in (
        ("-uns", unknown_spacing),
        ("-spacing", spacing),
        ("-scales", scales),
        ("-steps", angle_steps),
        ("-nscales", scale_steps),
    ):
        if count is not None:
            args += [option, str(int(count))]
    for option, number in (
        ("-max_angle", max_angle),
        ("-max_scale", max_scale),
        ("-trans", max_translation),
        ("-tol", tolerance),
        ("-clamp", clamp),
        ("-prior", prior),
        ("-iscale", intensity_scale),
    ):
        if number is not None:
            args += [option, repr(float(number))]
    if rigid:
        args.append("-rigid")
    if not use_variance:
        args.append("-novar")
    if criterion not in _CRITERIA:
        raise ValueError(f"criterion must be one of {', '.join(_CRITERIA)}, not {criterion!r}")
    args += _CRITERIA[criterion]
    if ventricle_spacing is not None:
        args += ["-vent_spacing", str(int(ventricle_spacing))]
    if transform is not None:
        args += ["-t", _existing(transform, "transform")]
    args += [os.fspath(v) for v in options]
    images = list(image) if isinstance(image, list) else [image]
    if not images:
        raise ValueError("image must hold at least one image")

    with tempfile.TemporaryDirectory(prefix="larmorx-em-register-") as tmp:
        # the program writes its log where it runs: beside the transform
        out = (
            os.path.join(tmp, "transform.lta")
            if output is None
            else os.path.abspath(os.fspath(output))
        )
        folder, name = os.path.split(out)
        os.makedirs(folder, exist_ok=True)
        if mask is not None:
            masks = os.path.join(tmp, "mask")
            os.mkdir(masks)
            args += ["-mask", _run.volume(mask, masks)]
        inputs = []
        for k, one in enumerate(images):
            of_its_own = os.path.join(tmp, f"image{k}")
            os.mkdir(of_its_own)
            inputs.append(_run.volume(one, of_its_own))
        log, _, ran = _run.run_chosen(
            _TOOL,
            [*args, *inputs, _existing(atlas, "atlas"), name],
            chosen,
            cwd=folder,
            n_threads=n,
            upstream_defects=upstream_defects,
            rounding=rounding,
        )
        matrix = _read_matrix(out)
    files = (
        {}
        if output is None
        else {"transform": out, "log": os.path.join(folder, f"{os.path.splitext(name)[0]}.log")}
    )
    passes = re.findall(r"^pass \d+, spacing \d+: log\(p\) = (\S+)", log, re.M)
    scale = re.search(r"^scaling channel 0 by (\S+)", log, re.M)
    points = re.findall(r"^spacing=\d+, using (\d+) sample points", log, re.M)
    given = 1.0 if intensity_scale is None else float(intensity_scale)
    return EmRegisterResult(
        matrix=matrix,
        log_probability=float(passes[-1]) if passes else float("nan"),
        intensity_scale=float(scale[1]) if scale else given,
        samples=int(points[-1]) if points else 0,
        log=log,
        files=files,
        implementation=ran,
    )


def _existing(path: str | os.PathLike[str], what: str) -> str:
    """The absolute path of an input file, or ``FileNotFoundError``."""
    full = os.path.abspath(os.fspath(path))
    if not os.path.exists(full):
        raise FileNotFoundError(f"{what} {os.fspath(path)} does not exist")
    return full


def _read_matrix(path: str) -> np.ndarray:
    """The matrix of an ``.lta`` file of one transform."""
    with open(path, encoding="utf-8", errors="replace") as f:
        lines = [line.split() for line in f]
    at = lines.index(["1", "4", "4"]) + 1
    return np.array(lines[at : at + 4], dtype=np.float32)
