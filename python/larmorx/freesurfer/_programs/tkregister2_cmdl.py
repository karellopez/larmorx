# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/tkregister2_cmdl.toml: edit that.
"""``lx.freesurfer.tkregister2_cmdl``: FreeSurfer 8.2.0's ``tkregister2_cmdl``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Argument,
    PathLike,
    Program,
    ProgramResult,
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.transforms import LinearTransform

__all__ = ["Tkregister2CmdlResult", "tkregister2_cmdl"]

PROGRAM = Program(
    "tkregister2_cmdl",
    (
        Argument("moving", "--mov", "volume", main=True),
        Argument("target", "--targ", "volume"),
        Argument("fstarg", "--fstarg", "flag", off="--nofstarg"),
        Argument("subject", "--s", "str"),
        Argument("output", "--reg", "transform", out=True, main=True),
        Argument("voxel_lta", "--ltaout", "file"),
        Argument("inverted", "--ltaout-inv", "flag"),
        Argument("fsl_matrix", "--fslregout", "text", out=True),
        Argument("xfm_out", "--xfmout", "text", out=True),
        Argument("freeview", "--freeview", "text", out=True),
        Argument("determinant", "--det", "text", out=True),
        Argument("regheader", "--regheader", "flag"),
        Argument("regheader_center", "--regheader-center", "flag"),
        Argument("identity", "--identity", "flag"),
        Argument("fsl", "--fsl", "file"),
        Argument("xfm", "--xfm", "file"),
        Argument("ixfm", "--ixfm", "file"),
        Argument("lta", "--lta", "transform"),
        Argument("lta_inv", "--lta-inv", "transform"),
        Argument("vox2vox", "--vox2vox", "file"),
        Argument("intermediate", "--int", "volume file"),
        Argument("rotate", "--rot", "float float float"),
        Argument("translate", "--trans", "float float float"),
        Argument("nofix", "--nofix", "flag"),
        Argument("targ_orientation", "--targ-orientation", "str"),
        Argument("mov_orientation", "--mov-orientation", "str"),
        Argument("conf_targ", "--conf-targ", "flag"),
        Argument("fmov", "--fmov", "float"),
        Argument("gca", "--gca", "str"),
        Argument("gca_skull", "--gca-skull", "str"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class Tkregister2CmdlResult(ProgramResult):
    """What :func:`tkregister2_cmdl` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The registration, as an array of transforms or, by its ending, a ``register.dat``. A file of
        this name that is there is read when nothing else gives a registration, and written again.
    fsl_matrix
        The registration as FSL's matrix.
    xfm_out
        The registration as an MNI transform.
    freeview
        The registration for ``freeview``.
    determinant
        The determinant of the registration.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: LinearTransform | Path
    fsl_matrix: str | Path | None
    xfm_out: str | Path | None
    freeview: str | Path | None
    determinant: str | Path | None


def tkregister2_cmdl(
    moving: VolumeLike,
    output: PathLike | None = None,
    *,
    target: VolumeLike | None = None,
    fstarg: bool | None = None,
    subject: str | None = None,
    voxel_lta: PathLike | None = None,
    inverted: bool = False,
    fsl_matrix: PathLike | bool = False,
    xfm_out: PathLike | bool = False,
    freeview: PathLike | bool = False,
    determinant: PathLike | bool = False,
    regheader: bool = False,
    regheader_center: bool = False,
    identity: bool = False,
    fsl: PathLike | None = None,
    xfm: PathLike | None = None,
    ixfm: PathLike | None = None,
    lta: TransformLike | None = None,
    lta_inv: TransformLike | None = None,
    vox2vox: PathLike | None = None,
    intermediate: tuple[VolumeLike, PathLike] | None = None,
    rotate: tuple[float, float, float] | None = None,
    translate: tuple[float, float, float] | None = None,
    nofix: bool = False,
    targ_orientation: str | None = None,
    mov_orientation: str | None = None,
    conf_targ: bool = False,
    fmov: float | None = None,
    gca: str | None = None,
    gca_skull: str | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Tkregister2CmdlResult:
    """FreeSurfer's ``tkregister2_cmdl``: reads the registration of a volume to a subject's anatomy, or
    makes one from the volumes' headers or another program's matrix, and writes it in the forms of
    FreeSurfer, FSL and MNI.

    A registration leads from the anatomical volume (the target) to a moving one, a functional image
    for instance. It comes from one place: a registration file, the scanner coordinates of the two
    headers, FSL's matrix, an MNI transform, an array of transforms, a matrix between voxels, or a
    third volume that both are registered to. It can be turned and shifted, and is written in every
    form asked for. No voxel is read: the two headers are enough. For a subject's own transform to
    MNI space there is the mode ``fstal``.

    ``bbregister`` runs it to begin with the scanner coordinates and to write its result as an LTA
    file and for FSL.

    Parameters
    ----------
    moving
        ``--mov``. The moving volume; its header is read.
    output
        ``--reg``. The registration, as an array of transforms or, by its ending, a
        ``register.dat``. A file of this name that is there is read when nothing else gives a
        registration, and written again. Without a name it comes back in memory.
    target
        ``--targ``. The volume it is registered to; the subject's ``orig`` when there is none.
    fstarg
        ``--fstarg``, ``--nofstarg``. ``target`` is the name of one of the subject's volumes.
    subject
        ``--s``. The subject, by the name of its folder; it goes into the files written.
    voxel_lta
        ``--ltaout``. The registration as an array of transforms between the voxels, from the moving
        volume to the target, too.
    inverted
        ``--ltaout-inv``. ``voxel_lta`` leads from the target to the moving volume.
    fsl_matrix
        ``--fslregout``. The registration as FSL's matrix. ``True``: in memory.
    xfm_out
        ``--xfmout``. The registration as an MNI transform. ``True``: in memory.
    freeview
        ``--freeview``. The registration for ``freeview``. ``True``: in memory.
    determinant
        ``--det``. The determinant of the registration. ``True``: in memory.
    regheader
        ``--regheader``. From the scanner coordinates of the two headers.
    regheader_center
        ``--regheader-center``. The same with the two centres laid on each other.
    identity
        ``--identity``. The identity.
    fsl
        ``--fsl``. From FSL's matrix, which leads from the moving volume to the target.
    xfm
        ``--xfm``. From an MNI transform between the scanner coordinates.
    ixfm
        ``--ixfm``. From the inverse of one.
    lta
        ``--lta``. From an array of transforms, which may name the subject.
    lta_inv
        ``--lta-inv``. From the inverse of one.
    vox2vox
        ``--vox2vox``. From a matrix that leads from the target's voxels to the moving volume's, as
        text.
    intermediate
        ``--int``. Through a third volume and its registration.
    rotate
        ``--rot``. Turns the registration by so many degrees about x, y and z.
    translate
        ``--trans``. Shifts it by so many mm.
    nofix
        ``--nofix``. A registration of the old kind (``tkregister``) is taken as it stands.
    targ_orientation
        ``--targ-orientation``. Three letters for the target's orientation, in place of its
        header's.
    mov_orientation
        ``--mov-orientation``. The same for the moving volume.
    conf_targ
        ``--conf-targ``. Takes the target as a conformed volume at the same centre.
    fmov
        ``--fmov``. The brightness that the files keep for viewers.
    gca
        ``--gca``. The registration of this subject to its atlas (``talairach.lta``).
    gca_skull
        ``--gca-skull``. The same with the skull (``talairach_with_skull.lta``).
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
    Tkregister2CmdlResult
        The registration (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, Tkregister2CmdlResult, locals())
