# SPDX-License-Identifier: Apache-2.0
"""What the wrappers of :mod:`larmorx.freesurfer` share: the choice of the implementation, the run
of a clean room in this process, the data it needs, and volumes written for it and read back."""

from __future__ import annotations

import gzip
import logging
import os
import struct
import warnings
from collections.abc import Mapping, Sequence

import numpy as np

from larmorx import _core, _defects, _fetch, _replica
from larmorx.image import Image, as_image

__all__ = ["check_implementation", "environment", "messages", "read_volume", "run", "volume"]

#: The variables of this process that say where data are and which time zone the log's dates are in;
#: no other reaches a run (CLAUDE.md rule 6).
_ENVIRONMENT = (
    "FREESURFER_HOME",
    "LARMORX_DATA_DIR",
    "XDG_CACHE_HOME",
    "HOME",
    "LOCALAPPDATA",
    "TZ",
)

#: NumPy types that an MGH volume holds, with the format's codes; others are written as float32.
_MGH_TYPES = {"uint8": 0, "int32": 1, "float32": 3, "int16": 4, "uint16": 10}

_log = logging.getLogger("larmorx")


def check_implementation(tool: str, implementation: str) -> None:
    """``ValueError`` unless ``implementation`` is a known name; ``NotImplementedError`` for
    ``"replica"`` when ``tool`` has a clean room only."""
    name = _replica.implementation_name(implementation)
    if name not in _replica.IMPLEMENTATIONS:
        raise ValueError(f"implementation must be 'auto', 'replica' or 'clean-room', not {name!r}")
    why = _core.freesurfer_no_replica(tool)
    if name == "replica" and why is not None:
        raise NotImplementedError(
            f"freesurfer {tool} has no replica: {why}. larmorx has its clean room: "
            "implementation='auto' or 'clean-room'"
        )


def environment(upstream_defects: str, variables: Sequence[str] = ()) -> list[tuple[str, str]]:
    """What a run reads for its environment: this process's :data:`_ENVIRONMENT` and ``variables``,
    and D13's mode."""
    env = [(k, os.environ[k]) for k in (*_ENVIRONMENT, *variables) if k in os.environ]
    return [*env, (_defects.ENV, upstream_defects)]


def messages(tool: str, code: int, out: str, err: str, *, above: int = 0) -> None:
    """A run's defect notices as warnings of the wrapper's caller (``above``: the functions between
    the wrapper and this one); :class:`RuntimeError` with its messages unless it exited with 0."""
    said = []
    for line in err.splitlines():
        notice = _defects.parse_line(line)
        if notice is not None:
            warnings.warn(notice, stacklevel=3 + above)
        else:
            said.append(line)
    if code != 0:
        text = "\n".join([*out.splitlines(), *said]).strip()
        raise RuntimeError(f"larmorx freesurfer {tool} failed with exit code {code}:\n{text}")


def run(
    tool: str,
    args: Sequence[str],
    *,
    upstream_defects: str,
    cwd: str | None = None,
    n_threads: int = 1,
    variables: Sequence[str] = (),
    settings: Mapping[str, str] | None = None,
    atlas_dir: str | None = None,
    download: bool = True,
) -> str:
    """Runs the clean room of ``tool`` with FreeSurfer's arguments in this process (without the
    GIL): its standard output. ``variables`` name this process's variables that the tool reads
    besides :data:`_ENVIRONMENT`; ``settings`` are variables given to it. The data it needs are
    fetched first (``download``). Its defect notices become warnings; :class:`RuntimeError` with its
    messages unless it exits with 0."""
    env = [*environment(upstream_defects, variables), *(settings or {}).items()]
    if n_threads > 0:
        env.append(("OMP_NUM_THREADS", str(n_threads)))
    args = list(args)
    if download:
        needed = _core.freesurfer_data(tool, args, env, cwd, atlas_dir)
        if needed is not None:
            _fetch.fetch(*needed, say=_log.info)
    code, out, err = _core.freesurfer_run(tool, args, env, cwd, atlas_dir)
    messages(tool, code, out, err, above=1)
    return out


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
        if path.lower().endswith((".mgz", ".mgh", ".mgh.gz")):
            return path
        if nifti and (own := _nifti_name(path)):
            return own
        from larmorx.io import load

        image = load(path)
    path = os.path.join(folder, name)
    _write_mgh(as_image(image), path, frames=frames)
    return path


def read_volume(path: str) -> Image:
    """A volume a program wrote: ``.mgh`` and ``.mgz`` files, and NIfTI files."""
    if not path.lower().endswith((".mgh", ".mgz", ".mgh.gz")):
        from larmorx.io import load

        return load(path)
    with open(path, "rb") as f:
        content = f.read()
    if content[:2] == b"\x1f\x8b":
        content = gzip.decompress(content)
    _, *shape, kind, _ = struct.unpack(">7i", content[:28])
    good, *numbers = struct.unpack(">h15f", content[28:90])
    if good < 1:
        numbers = [1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0]
    names = {code: name for name, code in _MGH_TYPES.items()}
    kind = np.dtype(names[kind]).newbyteorder(">")
    count = int(np.prod(shape))
    data = np.frombuffer(content, kind, count, 284).astype(kind.newbyteorder("=")).reshape(shape, order="F")  # fmt: skip
    affine = np.eye(4)
    affine[:3, :3] = np.array(numbers[3:12]).reshape(3, 3).T * numbers[:3]
    affine[:3, 3] = numbers[12:] - affine[:3, :3] @ (np.array(shape[:3]) / 2)
    return Image(data[..., 0] if shape[3] == 1 else data, affine)


def _write_mgh(image: Image, path: str, *, frames: bool = False) -> None:
    """The first volume of ``image``, or every one, as an MGH file (FreeSurfer's public description
    of the format: a 284-byte big-endian header, then the voxels, first index fastest)."""
    data = image.data
    if data.ndim < 3 or 0 in data.shape:
        raise ValueError(f"a volume has three dimensions, not the shape {data.shape}")
    data = data.reshape(*data.shape[:3], -1, order="F")
    if not frames:
        data = data[..., :1]
    if data.dtype == bool:
        data = data.astype(np.uint8)
    kind = _MGH_TYPES.get(data.dtype.name, _MGH_TYPES["float32"])
    if data.dtype.name not in _MGH_TYPES:
        data = data.astype(np.float32)
    axes = [[float(v) for v in image.affine[:3, a]] for a in range(3)]
    sizes = [sum(v * v for v in axis) ** 0.5 for axis in axes]
    if not all(0 < s < float("inf") for s in sizes):
        raise ValueError(f"the image's affine gives voxel sizes {sizes}")
    centre = [
        float(image.affine[i, 3]) + sum(axes[a][i] * (data.shape[a] / 2) for a in range(3))
        for i in range(3)
    ]
    cosines = [v / s for axis, s in zip(axes, sizes, strict=True) for v in axis]
    header = struct.pack(">7i", 1, *data.shape, kind, 0)
    header += struct.pack(">h15f", 1, *sizes, *cosines, *centre)
    with open(path, "wb") as f:
        f.write(header.ljust(284, b"\0"))
        f.write(data.astype(data.dtype.newbyteorder(">")).tobytes(order="F"))
