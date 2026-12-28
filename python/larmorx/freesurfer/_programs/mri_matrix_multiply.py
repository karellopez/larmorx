# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_matrix_multiply.toml: edit that.
"""``lx.freesurfer.mri_matrix_multiply``: FreeSurfer 8.2.0's ``mri_matrix_multiply``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult

__all__ = ["MriMatrixMultiplyResult", "mri_matrix_multiply"]

PROGRAM = Program(
    "mri_matrix_multiply",
    (
        Argument("im", "-im", "file", many=True),
        Argument("iim", "-iim", "file", many=True),
        Argument("fsl", "-fsl", "flag"),
        Argument("bin", "-bin", "flag"),
        Argument("subject", "-s", "str"),
        Argument("output", "-om", "file", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriMatrixMultiplyResult(ProgramResult):
    """What :func:`mri_matrix_multiply` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The product, a ``.dat`` or a ``.xfm`` (any name with ``fsl``).
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Path


def mri_matrix_multiply(
    output: PathLike | None = None,
    *,
    im: Sequence[PathLike] = (),
    iim: Sequence[PathLike] = (),
    fsl: bool = False,
    bin: bool = False,
    subject: str | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriMatrixMultiplyResult:
    """FreeSurfer's ``mri_matrix_multiply``: multiplies the matrices of transform files, each as it is
    or inverted, and writes the product.

    The product is taken in the order given, first ``im``, then the inverses of ``iim``; the command
    takes the two in any order. It reads tkregister's ``.dat`` and ``.reg``, MINC's ``.xfm``, FSL's
    matrices (``fsl``) and MATLAB's files. FreeSurfer's scripts of the Talairach transform run it.

    Parameters
    ----------
    output
        ``-om``. The product, a ``.dat`` or a ``.xfm`` (any name with ``fsl``).
    im
        ``-im``. The matrices. As many as wanted.
    iim
        ``-iim``. The matrices whose inverses follow them. As many as wanted.
    fsl
        ``-fsl``. Every file is one of FSL's.
    bin
        ``-bin``. The product's directions as 1, 0 and -1.
    subject
        ``-s``. The subject's name in a ``.dat``.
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
    MriMatrixMultiplyResult
        The product (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriMatrixMultiplyResult, locals())
