# SPDX-License-Identifier: Apache-2.0
"""The scanner's DICOM files: ``lx.dcm2niix`` and ``lx.dicom``.

:func:`dcm2niix` turns a folder of DICOM files into images with their BIDS sidecars and gradient tables,
as files or in memory::

    import larmorx as lx

    done = lx.dcm2niix("dicom", "nifti", name="%p_%s", compress=True)   # files
    for one in lx.dcm2niix("dicom"):                                     # in memory
        print(one.name, one.image.shape, one.sidecar["RepetitionTime"])

It is a port of dcm2niix v1.0.20241211 (Chris Rorden and others), the program behind
``larmorx dcm2niix``: the same images, the same sidecars. The program's own arguments are the command's;
here every option has a name that says what it does (``docs/api/dcm2niix.md`` has the table).

- :func:`find_files`: the DICOM files of a folder.
- :func:`rename_files`: copies of them under names that say what they are.
"""

from __future__ import annotations

import json
import logging
import os
import warnings
from collections.abc import Iterator, Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import TYPE_CHECKING, Any, Literal

from larmorx import _core, _defects

if TYPE_CHECKING:
    import numpy as np

    from larmorx._defects import UpstreamDefectsName
    from larmorx.image import Image

__all__ = [
    "Conversion",
    "DicomError",
    "DicomSeries",
    "DicomWarning",
    "Gradients",
    "dcm2niix",
    "find_files",
    "rename_files",
]

logger = logging.getLogger(__name__)

PathLike = str | os.PathLike[str]

#: What the program's exit status says (``docs/api/dcm2niix.md``).
_STATUS = {
    1: "a series could not be converted",
    2: "no DICOM files were found",
    5: "there is no such folder",
    6: "there is no such folder for the images",
    7: "the folder for the images cannot be written",
    8: "some series could not be converted",
    9: "a file could not be copied",
    10: "an image is incomplete: files of it are missing",
}


class DicomError(RuntimeError):
    """Nothing was converted. ``status`` is the program's exit status, ``messages`` what it prints."""

    def __init__(self, status: int, messages: str, errors: str = ""):
        self.status = status
        self.messages = messages
        what = _STATUS.get(status, f"dcm2niix's status {status}")
        super().__init__(f"{what}: {errors}" if errors else what)

    def __reduce__(self):  # keep the attributes when pickled (multiprocessing)
        return (_error, (self.status, self.messages, str(self)))


def _error(status: int, messages: str, text: str) -> DicomError:
    e = DicomError(status, messages)
    e.args = (text,)
    return e


class DicomWarning(UserWarning):
    """Some series were converted and some not, or an image lacks files."""


@dataclass(frozen=True, eq=False)
class Gradients:
    """The diffusion weighting of a series' volumes.

    ``bvals`` holds a b-value for each volume (s/mm²); ``bvecs`` a direction for each, ``(volumes, 3)``,
    in the image's own axes as FSL's ``.bvec`` files have them; ``None`` where every weighted volume is a
    mean over directions.
    """

    bvals: np.ndarray
    bvecs: np.ndarray | None
    #: The files tell no gradient though they are a diffusion series: every value is 0.
    assumed: bool = False
    #: The directions come from a b-matrix, which does not tell their sign (the program's ``.mvec``).
    from_matrix: bool = False


@dataclass(frozen=True, eq=False)
class DicomSeries:
    """One image that was made of DICOM files, and what they told."""

    #: Its name, as the pattern gives it (with its folders, if the pattern has some), without extension.
    name: str
    #: The image, where no output folder was given. A colour image is ``uint8`` with the three colours
    #: along the last axis, and has no header.
    image: Image | None = None
    #: The image's file, where an output folder was given.
    path: Path | None = None
    #: Images made from this one, by the ending of their name: ``"_Eq"`` (even distances between slices),
    #: ``"_Tilt"`` (a tilted gantry set straight), ``"_Crop"`` (without the neck), ``"_ADC"`` (the volumes a
    #: scanner computed), ``"_ROI1"`` (a drawn region); with ``split_volumes`` one for each volume.
    #: Images, or their files where an output folder was given.
    others: Mapping[str, Image | Path] = field(default_factory=dict)
    #: The BIDS sidecar; ``None`` where none was asked for, or where it is no JSON (which only
    #: ``upstream_defects="reproduce"`` can give: ``sidecar_text`` has it).
    sidecar: dict[str, Any] | None = None
    sidecar_text: str | None = None
    #: The diffusion weighting, for a diffusion series.
    gradients: Gradients | None = None
    #: The DICOM files, in the order of the image's slices and volumes.
    files: tuple[Path, ...] = ()
    #: The series' number (0020,0011) and its UID (0020,000e).
    number: int | None = None
    uid: str | None = None
    #: What ``series=`` takes to convert this series alone.
    key: int | None = None

    def __repr__(self) -> str:
        what = self.path or (None if self.image is None else self.image.shape)
        return f"DicomSeries({self.name!r}, {what}, {len(self.files)} files)"

    def load(self, *, n_threads: int = 1) -> Image:
        """The image: the one in memory, or its NIfTI file read (:func:`larmorx.load`)."""
        if self.image is not None:
            return self.image
        if self.path is None:
            raise ValueError(f"{self.name}: no image was made")
        from larmorx.io import load

        return load(self.path, n_threads=n_threads)


@dataclass(frozen=True, eq=False)
class Conversion(Sequence[DicomSeries]):
    """What :func:`dcm2niix` made: a sequence of :class:`DicomSeries`."""

    series: tuple[DicomSeries, ...]
    #: Everything the program prints.
    messages: str
    #: The program's exit status: 0, or why some of it failed.
    status: int
    #: The DICOM files that were found, in the order they were read.
    files: tuple[Path, ...]

    def __len__(self) -> int:
        return len(self.series)

    def __getitem__(self, i):  # type: ignore[override]
        return self.series[i]

    def __iter__(self) -> Iterator[DicomSeries]:
        return iter(self.series)

    def __repr__(self) -> str:
        names = ", ".join(repr(s.name) for s in self.series)
        return f"Conversion([{names}], {len(self.files)} files, status {self.status})"


def _image(
    made: tuple[np.ndarray, np.ndarray, dict[str, Any], list[str], bool], name: str
) -> Image:
    """An image from its voxels' bytes, as :func:`larmorx.load` gives its file."""
    import numpy as np

    from larmorx.image import Image
    from larmorx.io.nifti import NiftiHeader

    raw, affine, fields, fixes, colour = made
    for fix in fixes:
        logger.warning("%s: %s", name, fix)
    header = NiftiHeader.from_dict(fields)
    if colour:  # three bytes a voxel
        data = raw.reshape((3, *header.shape), order="F")
        return Image(np.moveaxis(data, 0, -1), affine)
    dtype = header.data_dtype
    if dtype is None:
        raise TypeError(f"{name}: voxels of NIfTI's type {header.datatype}")
    data = raw.view(dtype).reshape(header.shape, order="F")
    if header.slope_inter not in (None, (1.0, 0.0)):
        slope, inter = header.slope_inter
        data = data.astype(np.float64)
        data *= slope
        data += inter
    return Image(data, affine, header)


def _sidecar(text: bytes | None) -> tuple[dict[str, Any] | None, str | None]:
    if text is None:
        return None, None
    whole = text.decode("utf-8", "replace")
    try:
        return json.loads(whole), whole
    except json.JSONDecodeError:
        return None, whole


def _name(path: str, output: str | None) -> str:
    if output is not None:
        path = os.path.relpath(path, output)
    return path.replace(os.sep, "/")


def _series(told: dict[str, Any], output: str | None) -> DicomSeries:
    path = told["path"]
    name = _name(path, output)
    made: dict[str, Any] = {}
    for at, file, image in told["images"]:
        ending = at[len(path) :] if at.startswith(path) else at
        made[ending] = Path(file) if file is not None else _image(image, name + ending)
    first = made.pop("", None)
    gradients = None
    if told["gradients"] is not None:
        values, assumed, isotropic, from_matrix = told["gradients"]
        directions = None if isotropic else values[:, 1:].copy()
        gradients = Gradients(values[:, 0].copy(), directions, assumed, from_matrix)
    sidecar, text = _sidecar(told["sidecar"])
    return DicomSeries(
        name=name,
        image=None if output is not None else first,
        path=first if output is not None else None,
        others=made,
        sidecar=sidecar,
        sidecar_text=text,
        gradients=gradients,
        files=tuple(map(Path, told["files"])),
        number=told["number"],
        uid=told["uid"],
        key=told["key"],
    )


def _input(dicom: PathLike | Sequence[PathLike]) -> tuple[str, list[str] | None]:
    """The folder or file, or the files named one by one."""
    if isinstance(dicom, (str, os.PathLike)):
        path = os.fspath(dicom)
        if not os.path.exists(path):
            raise FileNotFoundError(f"no such file or folder: {path}")
        return path, None
    files = [os.fspath(f) for f in dicom]
    if not files:
        raise ValueError("no files were given")
    for f in files:
        if not os.path.isfile(f):
            raise FileNotFoundError(f"no such file: {f}")
    return "", files


def _output(output: PathLike | None) -> str | None:
    if output is None:
        return None
    folder = os.fspath(output)
    if not os.path.isdir(folder):
        raise FileNotFoundError(f"no such folder for the images: {folder}")
    return folder


def _messages(told: dict[str, Any]) -> tuple[str, str]:
    """Everything printed, and the errors among it on one line."""
    everything = "".join(text for _, text in told["messages"])
    errors = "".join(text for is_error, text in told["messages"] if is_error)
    return everything, " ".join(errors.split())


def _level(compress: bool | int) -> int | None:
    if isinstance(compress, bool):
        return 6 if compress else None
    if not 1 <= compress <= 9:
        raise ValueError(f"compress is True, False or a level from 1 to 9, not {compress}")
    return compress


_SIDECARS = {True: "beside", False: "none", "only": "only"}


def dcm2niix(
    dicom: PathLike | Sequence[PathLike],
    output: PathLike | None = None,
    *,
    name: str = "%f_%p_%t_%s",
    format: Literal["nifti", "nrrd", "mgh", "jnifti", "bjnifti"] = "nifti",
    compress: bool | int = False,
    split_volumes: bool = False,
    big_endian: bool = False,
    existing: Literal["letter", "overwrite", "skip"] = "letter",
    name_endings: bool = True,
    sidecar: bool | Literal["only"] = True,
    anonymous: bool = True,
    person_text: bool = False,
    subject: str = "",
    session: str = "",
    comment: str | None = None,
    depth: int = 5,
    folder_is_series: bool = False,
    single_file: bool = False,
    series: int | Sequence[int] | None = None,
    ignore_derived: bool = False,
    stack: Literal["auto", "always", "never", "series-number"] = "auto",
    stack_varying: bool = True,
    philips_precise: bool = True,
    range16: Literal["kept", "stretched", "signed"] = "kept",
    turn_3d: bool = True,
    crop: bool = False,
    turn_rows: bool = True,
    ignore_trigger_times: bool = False,
    compare_ge_times: bool = False,
    ge_gradient_cycling: int | None = None,
    verbose: int = 0,
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Conversion:
    """Convert DICOM files into images with BIDS sidecars and gradient tables.

    Parameters
    ----------
    dicom
        A folder (searched ``depth`` folders deep), one file (its folder is converted; the file alone
        with ``single_file``), or the files themselves.
    output
        The folder for the files, which must be there. ``None``: nothing is written, the images are in
        :attr:`DicomSeries.image`.
    name
        The images' names: text with codes, ``%p`` protocol, ``%s`` series number, ``%d`` series
        description, ``%t`` time, ``%f`` the DICOM folder's name, ``%e`` echo, ... (``larmorx dcm2niix -h``
        lists them); ``/`` makes folders. Letters with marks become plain ones. For names without the
        date of the examination leave ``%t`` out (``"%f_%p_%s"``).
    format
        The files' format: NIfTI, NRRD, FreeSurfer's MGH, JNIfTI as text or in binary form.
    compress
        ``True`` (level 6) or a level from 1 (fast) to 9 (small): ``.nii.gz``.
    split_volumes
        A NIfTI file for each volume.
    big_endian
        NIfTI files with the highest byte of a number first.
    existing
        When a name is taken: the new image's name gets a letter, or the old files go, or the new image
        is left out.
    name_endings
        Endings that keep a series' images apart (``_e2``, ``_ph``, ...).
    sidecar
        A BIDS sidecar for each image; ``"only"``: sidecars without images.
    anonymous
        Sidecars without the person's name, number, dates and size. The names of the files are the
        pattern's: ``%n`` is the person's name.
    person_text
        A text file with the person's details beside each image.
    subject, session
        The labels for BIDS names (``%h``).
    comment
        Kept in every image's header (24 letters); ``""``: none; ``None``: the DICOM files' own.
    depth
        How many folders deep files are looked for, 0 to 9.
    folder_is_series
        Every folder is converted by itself.
    single_file
        ``dicom`` is one file, and only it is converted.
    series
        Only the series of these keys (:attr:`DicomSeries.key`).
    ignore_derived
        Derived images, localizers and single slices are left out.
    stack
        Whether the slices of a series become one image whatever their echo, phase or coil: ``"auto"`` for
        X-ray scanners only; ``"series-number"`` as well, and files belong together by the series' number,
        not its UID.
    stack_varying
        Series whose numbers or coils differ belong together where the rest says so.
    philips_precise
        Philips' precise values; ``False``: the values the scanner shows.
    range16
        16-bit values as they are, stretched over the whole range (a smaller slope), or unsigned ones that
        fit stored as signed.
    turn_3d
        3D images are turned so that their axes run as the scanner's.
    crop
        A 3D image without the neck as well (``"_Crop"``).
    turn_rows
        Rows from the back to the front, as most programs expect.
    ignore_trigger_times, compare_ge_times, ge_gradient_cycling
        Trigger times are not used; GE's slice times are compared with the files' own clock; how GE's
        diffusion gradients take turns (0 off, 1 all, 2 or 3 repetitions).
    verbose
        0 to 2: how much :attr:`Conversion.messages` tells.
    n_threads
        Threads that read files and compress (0 = all logical CPUs). The results do not depend on it.
    upstream_defects
        ``"fix"`` corrects dcm2niix's defects; ``"reproduce"`` gives its results bit for bit.

    Returns
    -------
    Conversion
        A sequence of the images, each a :class:`DicomSeries`.

    Raises
    ------
    DicomError
        Nothing was converted (no DICOM files, for one). Where only some series fail, a
        :class:`DicomWarning` says so and :attr:`Conversion.status` is not 0.

    Notes
    -----
    The user's own defaults for the program (``~/.dcm2nii.ini``) are not read: a call gives the same
    result for everybody.
    """
    folder, files = _input(dicom)
    into = _output(output)
    if into is None:
        only_files = {
            "format": format != "nifti",
            "compress": compress is not False,
            "big_endian": big_endian,
            "existing": existing != "letter",
            "person_text": person_text,
        }
        if wrong := [option for option, given in only_files.items() if given]:
            raise ValueError(f"{wrong[0]} is for files: it needs an output folder")
    if sidecar not in _SIDECARS:
        raise ValueError(f"sidecar is True, False or 'only', not {sidecar!r}")
    if not 0 <= depth <= 9:
        raise ValueError(f"depth is a number from 0 to 9, not {depth}")
    options: dict[str, Any] = {
        "name": name,
        "format": format,
        "level": _level(compress),
        "split_volumes": split_volumes,
        "big_endian": big_endian,
        "existing": existing,
        "name_endings": name_endings,
        "sidecar": _SIDECARS[sidecar],
        "anonymous": anonymous,
        "person_text": person_text,
        "subject": subject,
        "session": session,
        "depth": depth,
        "folder_is_series": folder_is_series,
        "single_file": single_file,
        "ignore_derived": ignore_derived,
        "stack": stack,
        "stack_varying": stack_varying,
        "philips_precise": philips_precise,
        "range16": range16,
        "turn_3d": turn_3d,
        "crop": crop,
        "turn_rows": turn_rows,
        "ignore_trigger_times": ignore_trigger_times,
        "compare_ge_times": compare_ge_times,
        "verbose": verbose,
    }
    if comment is not None:
        options["comment"] = comment or "\t"  # (the program's sign for "none")
    if ge_gradient_cycling is not None:
        if ge_gradient_cycling not in range(4):
            raise ValueError(f"ge_gradient_cycling is 0, 1, 2 or 3, not {ge_gradient_cycling}")
        options["ge_gradient_cycling"] = ge_gradient_cycling
    if series is not None:
        options["series"] = [float(s) for s in ([series] if isinstance(series, int) else series)]
    told = _core.dcm2niix_convert(folder, files, into, options, n_threads, upstream_defects)
    _defects.warn(told["notices"])
    made = [_series(one, into) for one in told["series"]]
    for path, text in told["sidecars"]:
        its, whole = _sidecar(text)
        made.append(DicomSeries(name=_name(path, into), sidecar=its, sidecar_text=whole))
    messages, errors = _messages(told)
    status = told["status"]
    if status != 0:
        if not made:
            raise DicomError(status, messages, errors)
        what = _STATUS.get(status, f"dcm2niix's status {status}")
        warnings.warn(DicomWarning(f"{what}: {errors}" if errors else what), stacklevel=2)
    return Conversion(tuple(made), messages, status, tuple(map(Path, told["files"])))


def find_files(dicom: PathLike, *, depth: int = 5, n_threads: int = 1) -> tuple[Path, ...]:
    """The DICOM files of a folder, by name, looked for ``depth`` folders deep. Hidden files and
    ``DICOMDIR`` are left out, as :func:`dcm2niix` leaves them out."""
    folder, files = _input(dicom)
    told = _core.dcm2niix_convert(
        folder, files, None, {"find": True, "depth": depth}, n_threads, "fix"
    )
    return tuple(map(Path, told["files"]))


def rename_files(
    dicom: PathLike,
    output: PathLike,
    *,
    name: str = "%t/%s_%p/%4r_%o.dcm",
    depth: int = 5,
    existing: Literal["letter", "overwrite", "skip"] = "letter",
    subject: str = "",
    session: str = "",
    upstream_defects: UpstreamDefectsName = "fix",
) -> str:
    """Copy a folder's DICOM files into ``output`` under names that say what they are (the program's
    ``-r y``): by default a folder for each study's time and each series, the files by their number.
    Nothing is converted, and the files themselves stay where they are.

    ``name`` has :func:`dcm2niix`'s codes, and ``%4r`` the file's number in four digits, ``%o`` its UID.
    Returns what the program prints; :class:`DicomError` where a file could not be copied.
    """
    if not isinstance(dicom, (str, os.PathLike)):
        raise TypeError("rename_files takes a folder")
    folder, _ = _input(dicom)
    into = _output(output)
    options = {
        "rename": True,
        "name": name,
        "depth": depth,
        "existing": existing,
        "subject": subject,
        "session": session,
    }
    told = _core.dcm2niix_convert(folder, None, into, options, 1, upstream_defects)
    _defects.warn(told["notices"])
    messages, errors = _messages(told)
    if told["status"] != 0:
        raise DicomError(told["status"], messages, errors)
    return messages
