# SPDX-License-Identifier: Apache-2.0
"""What the wrappers of :mod:`larmorx.freesurfer` share: the choice of the implementation, the run
of a clean room in this process or of the replica's program, the data it needs, and volumes written
for it and read back."""

from __future__ import annotations

import logging
import os
import warnings
from collections.abc import Mapping, Sequence

import numpy as np

from larmorx import _core, _defects, _fetch, _replica
from larmorx._replica import Implementation, RoundingName, Selected
from larmorx.image import Image, as_image
from larmorx.io import load, mgh

__all__ = [
    "check_implementation",
    "choose",
    "environment",
    "messages",
    "read_volume",
    "run",
    "run_chosen",
    "volume",
]

#: The variables of this process that say where data are, where a temporary file goes (a Windows drive has no ``/tmp``, the
#: programs' last choice) and which time zone the log's dates are in; no other reaches a run (CLAUDE.md rule 6).
_ENVIRONMENT = (
    "FREESURFER_HOME",
    "LARMORX_DATA_DIR",
    "LARMORX_OFFLINE",
    "XDG_CACHE_HOME",
    "HOME",
    "LOCALAPPDATA",
    "FS_TMPDIR",
    "TMPDIR",
    "TMP",
    "TEMP",
    "TEMPDIR",
    "TZ",
)

#: The variables of this process that the replica's program gets besides: what a program needs to
#: start and to name its user, its home and its temporary folder.
_SYSTEM = frozenset(
    {
        "PATH", "PATHEXT", "SYSTEMROOT", "SYSTEMDRIVE", "WINDIR", "COMSPEC", "LD_LIBRARY_PATH",
        "DYLD_LIBRARY_PATH", "USER", "USERNAME", "LOGNAME", "USERPROFILE", "HOMEDRIVE", "HOMEPATH",
        "APPDATA", "TMPDIR", "TMP", "TEMP", "LANG", "LC_ALL", "LC_CTYPE",
    }
)  # fmt: skip

#: The scripts that start ``tkregister2_cmdl``, a program of its own package (CorTechs Labs' terms).
_WITH_TKREGISTER2 = frozenset({"bbregister", "longmc", "recon-all"})

_log = logging.getLogger("larmorx")


def choose(tool: str, implementation: str) -> Selected | None:
    """The replica of ``tool`` to run, or ``None`` to run its clean room (:func:`._replica.select`).
    ``NotImplementedError`` for ``"replica"`` when it has a clean room only, and for
    ``"clean-room"`` when it has a replica only."""
    name = _replica.implementation_name(implementation)
    if name not in _replica.IMPLEMENTATIONS:
        raise ValueError(f"implementation must be 'auto', 'replica' or 'clean-room', not {name!r}")
    why = _core.freesurfer_no_replica(tool)
    if why is None:
        return _replica.select("freesurfer", tool, name)
    if name == "replica":
        raise NotImplementedError(
            f"freesurfer {tool} has no replica: {why}. larmorx has its clean room: "
            "implementation='auto' or 'clean-room'"
        )
    return None


def check_implementation(tool: str, implementation: str) -> None:
    """The errors of :func:`choose`, before anything is written."""
    choose(tool, implementation)


def environment(upstream_defects: str, variables: Sequence[str] = ()) -> list[tuple[str, str]]:
    """What a run reads for its environment: this process's :data:`_ENVIRONMENT` and ``variables``,
    and D13's mode."""
    env = [(k, os.environ[k]) for k in (*_ENVIRONMENT, *variables) if k in os.environ]
    return [*env, (_defects.ENV, upstream_defects)]


class ProgramError(RuntimeError):
    """A clean room that exited with another status than 0: its ``returncode``, ``stdout`` and ``stderr`` (without the
    defects' notices), as :class:`larmorx._replica.ReplicaError` has them of a replica."""

    def __init__(self, message: str, *, returncode: int, stdout: str, stderr: str) -> None:
        super().__init__(message)
        self.returncode, self.stdout, self.stderr = returncode, stdout, stderr


def messages(tool: str, code: int, out: str, err: str, *, above: int = 0) -> str:
    """A run's defect notices as warnings of the wrapper's caller (``above``: the functions between
    the wrapper and this one); the other lines of its standard error. :class:`RuntimeError` with its
    messages unless it exited with 0."""
    said = []
    for line in err.splitlines():
        notice = _defects.parse_line(line)
        if notice is not None:
            warnings.warn(notice, stacklevel=3 + above)
        else:
            said.append(line)
    if code != 0:
        text = "\n".join([*out.splitlines(), *said]).strip()
        raise ProgramError(
            f"larmorx freesurfer {tool} failed with exit code {code}:\n{text}",
            returncode=code,
            stdout=out,
            stderr="".join(f"{line}\n" for line in said),
        )
    return "".join(f"{line}\n" for line in said)


def run(
    tool: str,
    args: Sequence[str],
    *,
    upstream_defects: str,
    implementation: str = "clean-room",
    rounding: RoundingName = "auto",
    cwd: str | None = None,
    n_threads: int = 1,
    variables: Sequence[str] = (),
    settings: Mapping[str, str] | None = None,
    atlas_dir: str | None = None,
    download: bool = True,
) -> str:
    """Runs ``tool`` with FreeSurfer's arguments: its standard output. The clean room runs in this
    process (without the GIL), the replica as its program (:func:`choose`). ``variables`` name this
    process's variables that the tool reads besides :data:`_ENVIRONMENT`; ``settings`` are
    variables given to it. The data a clean room needs are fetched first (``download``). Its defect
    notices become warnings; :class:`RuntimeError` with its messages unless it exits with 0."""
    out, _, _ = run_chosen(
        tool,
        args,
        choose(tool, implementation),
        upstream_defects=upstream_defects,
        rounding=rounding,
        cwd=cwd,
        n_threads=n_threads,
        variables=variables,
        settings=settings,
        atlas_dir=atlas_dir,
        download=download,
        above=2,
    )
    return out


def run_chosen(
    tool: str,
    args: Sequence[str],
    chosen: Selected | None,
    *,
    upstream_defects: str,
    rounding: str = "auto",
    cwd: str | None = None,
    n_threads: int = 1,
    variables: Sequence[str] = (),
    settings: Mapping[str, str] | None = None,
    atlas_dir: str | None = None,
    download: bool = True,
    above: int = 1,
) -> tuple[str, str, Implementation]:
    """:func:`run` with the implementation chosen: the standard output, the standard error without
    the defects' notices, and what ran."""
    _defects.check(upstream_defects)
    _replica.check_rounding(rounding)
    if n_threads < 0:
        raise ValueError(f"n_threads must be 0 (every processor) or positive, not {n_threads}")
    args = list(args)
    if chosen is None:
        if rounding != "auto":
            raise ValueError(
                f"rounding={rounding!r}: only FreeSurfer's exact replicas have this choice, and the "
                f"clean room of {tool} runs here (implementation='replica' runs the other)"
            )
        env = [*environment(upstream_defects, variables), *(settings or {}).items()]
        if n_threads > 0:
            env.append(("OMP_NUM_THREADS", str(n_threads)))
        if tool == "recon-all":
            from larmorx.cli import own_program

            env.append(("LARMORX_PROGRAM", own_program()))
        if download:
            needed = _core.freesurfer_data(tool, args, env, cwd, atlas_dir)
            if needed is not None:
                _fetch.fetch(*needed, say=_log.info)
        code, out, err = _core.freesurfer_run(tool, args, env, cwd, atlas_dir)
        said = messages(tool, code, out, err, above=above)
        return out, said, _replica.CLEAN_ROOM
    given = dict(settings or {})
    if tool in _WITH_TKREGISTER2:
        # (a package beside this Python is found here, and need not be on the PATH)
        registered = _replica.registry()["freesurfer", "tkregister2_cmdl"]
        program = _replica.find("freesurfer", "tkregister2_cmdl")
        if registered.env is not None and program is not None:
            given.setdefault(registered.env, program)
    kept = _SYSTEM | {n.upper() for n in (*_ENVIRONMENT, *variables)}
    try:
        process = _replica.run(
            chosen,
            args,
            cwd=cwd or os.getcwd(),
            n_threads=n_threads,
            upstream_defects=upstream_defects,
            rounding=rounding,
            env=given,
            exclude=lambda name: name.upper() not in kept,
        )
    except _replica.ReplicaError as e:
        # FreeSurfer's programs say what is wrong on either stream; the notices are warnings here too
        said = messages(tool, 0, e.stdout, e.stderr, above=above)
        text = "\n".join([*e.stdout.splitlines()[-20:], *said.splitlines()[-20:]]).strip()
        raise _replica.ReplicaError(
            f"larmorx freesurfer {tool} failed with exit code {e.returncode}:\n{text}",
            command=e.command,
            returncode=e.returncode,
            stderr=e.stderr,
            stdout=e.stdout,
        ) from None
    said = messages(tool, 0, process.stdout, process.stderr, above=above)
    return process.stdout, said, chosen.implementation()


def _nifti_name(path: str) -> str | None:
    """The name by which FreeSurfer's programs read a NIfTI file: its own, or the header's for the
    pair of ``.img`` and ``.hdr`` (``None`` for ANALYZE's pair and every other file)."""
    if path.endswith((".nii", ".nii.gz")):
        return path
    stem, extension = os.path.splitext(path)
    if extension not in (".img", ".hdr") or not os.path.exists(f"{stem}.hdr"):
        return None
    with open(f"{stem}.hdr", "rb") as f:
        return f"{stem}.hdr" if f.read(348)[344:] == b"ni1\0" else None


def volume(
    image: object,
    folder: str,
    *,
    nifti: bool = False,
    name: str = "input.mgh",
    frames: bool = False,
) -> str:
    """An input as the programs read it: the absolute path of an ``.mgh`` or ``.mgz`` file (with
    ``nifti``: of a NIfTI file too); any other image (another format's path, an
    :class:`~larmorx.image.Image`, a nibabel image, ``(array, affine)``) as the ``.mgh`` file ``name``
    written in ``folder``, its first volume (with ``frames``: every one)."""
    if isinstance(image, (str, os.PathLike)):
        path = os.path.abspath(os.fspath(image))
        if not os.path.exists(path):
            raise FileNotFoundError(f"input volume {os.fspath(image)} does not exist")
        if mgh.is_mgh(path):
            return path
        if nifti and (own := _nifti_name(path)):
            return own
        image = load(path)
    path = os.path.join(folder, name)
    _write_mgh(as_image(image), path, frames=frames)
    return path


def read_volume(path: str) -> Image:
    """A volume a program wrote: ``.mgh`` and ``.mgz`` files, and NIfTI files."""
    return load(path)


def _write_mgh(image: Image, path: str, *, frames: bool = False) -> None:
    """The first volume of ``image``, or every one, as an MGH file; a type the format does not have as
    float32."""
    data = np.asarray(image.data)
    if data.ndim < 3 or 0 in data.shape:
        raise ValueError(f"a volume has three dimensions, not the shape {data.shape}")
    data = data.reshape(*data.shape[:3], -1, order="F")
    if not frames:
        data = data[..., :1]
    if data.dtype != bool and data.dtype.name not in mgh.TYPES:
        data = data.astype(np.float32)
    mgh.write_mgh(Image(data, image.affine), path)
