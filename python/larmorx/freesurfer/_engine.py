# SPDX-License-Identifier: Apache-2.0
"""How the functions made from a program's description run (``_programs/``, one module a program,
written by ``python -m larmorx_validation wrappers`` from ``validation/wrappers/freesurfer/``).

A function says what its program's arguments are (:class:`Program`); :func:`call` turns the values it
was given into the program's command line, with images, surfaces and arrays in memory as files of a
temporary folder, runs the implementation chosen, and gives back the function's result: what the
program wrote, read into memory where the caller named no file for it.
"""

from __future__ import annotations

import operator
import os
import re
import shutil
import tempfile
import warnings
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Protocol

import numpy as np

from larmorx import _defects
from larmorx._replica import CLEAN_ROOM, Implementation, ReplicaError
from larmorx.freesurfer import _run, formats
from larmorx.freesurfer.formats import Annotation, Label, Surface
from larmorx.freesurfer.transforms import LinearTransform, _lta, lta_convert
from larmorx.image import Image

__all__ = ["Also", "Argument", "Program", "ProgramResult", "call"]


class SpatialImage(Protocol):
    """An image of nibabel's."""

    affine: Any
    dataobj: Any


type PathLike = str | os.PathLike[str]
#: A volume: a file, or an image in memory.
type VolumeLike = PathLike | Image | SpatialImage | tuple[np.ndarray, np.ndarray]
#: A surface: a file, or one in memory.
type SurfaceLike = PathLike | Surface
#: One value a vertex: a file, or an array.
type ValuesLike = PathLike | np.ndarray
#: One value a vertex or several (frames): a file, or an array ``(n,)`` or ``(n, frames)``.
type OverlayLike = PathLike | np.ndarray
#: A label: a file, its name in the subject's folder, or one in memory.
type LabelLike = PathLike | Label
#: An annotation: a file, its name in the subject's folder, or one in memory.
type AnnotationLike = PathLike | Annotation
#: A linear transform: a file, a 4 × 4 matrix between scanner coordinates (from the moving volume's
#: to the other's), or what :func:`~larmorx.freesurfer.lta_convert` gave.
type TransformLike = PathLike | np.ndarray | LinearTransform


@dataclass(frozen=True)
class Argument:
    """An argument of a program.

    ``option`` is its spelling (``None``: by its place); ``kind`` the kinds of its values, one a word
    (``"volume float"``; ``"int*"`` as many as given; ``"flag"`` none). ``off`` is the option that
    turns a flag off, ``out`` says that the program writes the file (with several kinds: the last one,
    from the values before it), ``main`` that it always does (without a name it comes back in memory),
    ``many`` that the option may be given many times, ``instead`` that the program then does this alone,
    and makes no main output, ``absent`` that a run may have nothing to write into it.
    """

    name: str
    option: str | None
    kind: str
    off: str | None = None
    out: bool = False
    main: bool = False
    many: bool = False
    choices: tuple[str, ...] = ()
    instead: bool = False
    absent: bool = False


@dataclass(frozen=True)
class Also:
    """A file that a program writes without being asked by an option: ``path`` with ``{folder}``
    (the main output's), ``{hemi}``, ``{subjects_dir}``, ``{name}`` or ``{name|default}`` for an
    argument's value, and ``{name:folder}`` and ``{name:file}`` for the folder and the whole name of an
    input's file: with the main output in memory the program gets a copy of that input, and nothing is
    written beside the original."""

    name: str
    kind: str
    path: str


@dataclass(frozen=True)
class Program:
    """A program: its name and arguments, in the order of its command line; ``subjects`` says that
    it reads the folder of the subjects; ``answers``: the exit statuses besides 0 that are an answer and no
    failure (that two volumes differ), which the result then has as its ``status``."""

    tool: str
    arguments: tuple[Argument, ...]
    also: tuple[Also, ...] = ()
    subjects: bool = False
    answers: tuple[int, ...] = ()


@dataclass(frozen=True, eq=False, kw_only=True)
class ProgramResult:
    """What every program's result has.

    Attributes
    ----------
    log
        What the program printed on its standard output.
    messages
        What it printed on its standard error (a corrected defect's notice is a warning instead).
    implementation
        Which implementation ran (:class:`larmorx.Implementation`).
    """

    log: str = field(repr=False)
    messages: str = field(repr=False)
    implementation: Implementation


#: The end of an output's name in the temporary folder, by its kind; a surface's and its values' name
#: starts with the hemisphere.
_ENDS = {
    "volume": ".mgh",
    "transform": ".lta",
    "stats": ".stats",
    "text": ".txt",
    "file": "",
    "label": ".label",
    "annotation": ".annot",
    "overlay": ".mgh",
}
_OF_A_SURFACE = ("surface", "values", "label", "annotation", "overlay")
#: The kinds whose files a program finds in the subject's folder by their names alone.
_NAMED = ("label", "annotation")


def _read_transform(path: str) -> LinearTransform:
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", _defects.UpstreamDefectWarning)
        return lta_convert(path, implementation="clean-room")


def _read_surface(path: str) -> Surface:
    """A surface; one of quadrangles, as ``mri_tessellate`` writes, through ``mris_convert``, which halves
    them as every program of FreeSurfer's does that reads such a file."""
    if not formats.is_of_triangles(path):
        tool, converted = "mris_convert", f"{path}.gii"
        chosen = _run.choose(tool, "auto")
        _run.run_chosen(tool, [path, converted], chosen, upstream_defects="reproduce")
        path = converted
    return formats.read_surface(path)


#: How an output is read into memory.
_READ: dict[str, Callable[[str], Any]] = {
    "volume": _run.read_volume,
    "surface": _read_surface,
    "values": formats.read_values,
    "overlay": formats.read_overlay,
    "label": formats.read_label,
    "annotation": formats.read_annotation,
    "stats": formats.read_stats,
    "transform": _read_transform,
    "text": lambda path: Path(path).read_text(encoding="utf-8", errors="replace"),
}

#: A transform's name that is no file.
_IDENTITY = "identity.nofile"


def _absolute(value: PathLike) -> str:
    return os.path.abspath(os.fspath(value))


def _is_path(value: object) -> bool:
    return isinstance(value, (str, os.PathLike))


class _Files:
    """A call's temporary folder: the inputs that were in memory, and the outputs no one named."""

    def __init__(self, folder: str, hemisphere: str):
        self.folder = folder
        self.hemisphere = hemisphere
        self.outputs = os.path.join(folder, "out")
        os.mkdir(self.outputs)

    def name(self, kind: str, name: str) -> str:
        if kind in _OF_A_SURFACE:
            return f"{self.hemisphere}.{name}{_ENDS.get(kind, '')}"
        return f"{name}{_ENDS.get(kind, '')}"

    def word(self, kind: str, value: Any, name: str) -> str:
        """An input's value as the program's command line says it."""
        if kind == "int":
            return str(operator.index(value))
        if kind == "float":
            return repr(float(value))
        if kind == "str":
            return str(value)
        if kind == "volume":
            return _run.volume(value, self.folder, nifti=True, name=self.name(kind, name), frames=True)  # fmt: skip
        if kind == "transform" and isinstance(value, LinearTransform):
            value = value.matrix
        if _is_path(value):
            whole = os.fspath(value)
            if kind in _NAMED and not os.path.dirname(whole) and not os.path.exists(whole):
                return whole  # (a name in the subject's folder)
            return whole if kind == "transform" and whole == _IDENTITY else _absolute(whole)
        path = os.path.join(self.folder, self.name(kind, name))
        if kind == "surface" and isinstance(value, Surface):
            formats.write_surface(value, path)
        elif kind == "values":
            formats.write_values(value, path)
        elif kind == "overlay":
            formats.write_overlay(value, path)
        elif kind == "label" and isinstance(value, Label):
            formats.write_label(value, path)
        elif kind == "annotation" and isinstance(value, Annotation):
            formats.write_annotation(value, path)
        elif kind == "transform":
            matrix = np.asarray(value, dtype=float)
            if matrix.shape != (4, 4):
                raise ValueError(f"{name}: a transform's matrix is 4 × 4, not {matrix.shape}")
            Path(path).write_text(_lta(matrix), encoding="utf-8")
        else:
            raise TypeError(f"{name}: a {kind} is a file's name, not {type(value).__name__}")
        return path


def _values(a: Argument, value: Any) -> list[Any]:
    """An option's values, one for each kind of ``a``."""
    kinds = a.kind.split()
    if len(kinds) == 1 and not kinds[0].endswith("*"):
        return [value]
    if isinstance(value, (str, bytes)) or not isinstance(value, (Sequence, np.ndarray)):
        raise TypeError(f"{a.name} takes {a.kind.replace('*', ' ...')}, not {value!r}")
    if not kinds[0].endswith("*") and len(value) != len(kinds):
        raise ValueError(f"{a.name} takes {len(kinds)} values ({a.kind}), not {len(value)}")
    return list(value)


def _words(a: Argument, value: Any, files: _Files, name: str) -> list[str]:
    """The words of one argument that is no flag, for one of its values."""
    given = _values(a, value)
    kinds = a.kind.split()
    if kinds[0].endswith("*"):
        kinds = [kinds[0][:-1]] * len(given)
    if a.choices and value not in a.choices:
        raise ValueError(f"{a.name} must be one of {', '.join(map(repr, a.choices))}, not {value!r}")  # fmt: skip
    several = len(kinds) > 1
    words = [
        files.word(k, v, f"{name}-{i}" if several else name)
        for i, (k, v) in enumerate(zip(kinds, given, strict=True))
    ]
    return [a.option, *words] if a.option else words


def _hemisphere(program: Program, given: Mapping[str, Any]) -> str | None:
    """The hemisphere a call is about: what an argument says, or a surface, or a file's name."""
    said = given.get("hemisphere")
    if said in ("lh", "rh"):
        return said
    # (FreeSurfer's own flags `-lh` and `-rh`, which count more than every name; the last one given)
    for h in ("rh", "lh"):
        if given.get(h) is True:
            return h
    for a in program.arguments:
        value, kinds = given.get(a.name), a.kind.split()
        several = len(kinds) > 1 and isinstance(value, (tuple, list))
        for kind, v in zip(kinds, value if several else [value], strict=False):
            if isinstance(v, Surface) and v.hemisphere:
                return v.hemisphere
            if kind in _OF_A_SURFACE and _is_path(v) and (h := formats.hemisphere_of(v)):
                return h
    return None


#: A place in :class:`Also`'s ``path``.
_PLACE = re.compile(r"\{(\w+(?::folder|:file)?)(?:\|([^}]*))?\}")


def _beside(program: Program) -> set[str]:
    """The inputs beside whose files ``program`` writes."""
    said = {m[1] for also in program.also for m in _PLACE.finditer(also.path)}
    return {name.partition(":")[0] for name in said if ":" in name}


def _place(path: str, given: Mapping[str, Any], known: Mapping[str, str]) -> str:
    """:class:`Also`'s ``path`` for a call."""

    def value(m: re.Match[str]) -> str:
        name, default = m[1], m[2]
        if name in known:
            return known[name]
        v = given.get(name)
        return str(default if v is None else v)

    return _PLACE.sub(value, path)


def call[R: ProgramResult](program: Program, result: type[R], given: dict[str, Any]) -> R:
    """Runs ``program`` with the arguments ``given`` to its function, and makes its ``result``."""
    options = {k: given.pop(k) for k in ("n_threads", "implementation", "rounding", "upstream_defects")}  # fmt: skip
    chosen = _run.choose(program.tool, options["implementation"])
    settings: dict[str, str] = {}
    subjects = given.pop("subjects_dir", None)
    if program.subjects:
        if subjects is None:
            subjects = os.environ.get("SUBJECTS_DIR")
        if subjects is not None:
            settings["SUBJECTS_DIR"] = _absolute(subjects)
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        said = _hemisphere(program, given)
        files = _Files(folder, said or "lh")
        mains = [given[a.name] for a in program.arguments if a.out and a.main]
        unnamed = any(v is None or v is True for v in mains)
        beside, kinds = _beside(program), {a.name: a.kind for a in program.arguments}
        for name in beside if unnamed else ():
            # (a program that writes beside its input, and a caller who named no file)
            if _is_path(given[name]):
                copy = os.path.join(folder, os.path.basename(os.fspath(given[name])))
                given[name] = shutil.copyfile(given[name], copy)
        instead = any(
            a.instead and given[a.name] is not None and given[a.name] is not False
            for a in program.arguments
        )
        words: list[str] = []
        outputs: dict[str, tuple[str, str, bool]] = {}  # name -> kind, file, in memory
        for a in program.arguments:
            value = given[a.name]
            if a.out:
                *before, kind = a.kind.split()
                memory = value is True or (value is None and a.main and not instead)
                if (value is None and not memory) or value is False:
                    continue
                from_: list[str] = []
                if before:
                    # (the values it is made from, and the file's name, or none)
                    if isinstance(value, (str, bytes)) or not isinstance(value, Sequence):
                        raise TypeError(f"{a.name} takes {', '.join(before)}, and a file's name or none, not {value!r}")  # fmt: skip
                    if len(value) not in (len(before), len(before) + 1):
                        raise ValueError(f"{a.name} takes {len(before)} values ({', '.join(before)}), and a file's name or none, not {len(value)} values")  # fmt: skip
                    from_ = [
                        files.word(k, v, f"{a.name}-{i}")
                        for i, (k, v) in enumerate(zip(before, value, strict=False))
                    ]
                    memory = len(value) == len(before) or value[-1] is None
                    value = value[-1]
                path = os.path.join(files.outputs, files.name(kind, a.name))
                if not memory:
                    path = _absolute(value)
                elif kind in ("file", "folder"):
                    raise ValueError(f"{a.name}: name the {kind}; it cannot come back in memory")
                outputs[a.name] = (kind, path, memory)
                words += [a.option, *from_, path] if a.option else [path]
            elif a.kind == "flag":
                if value is not None and value:
                    words.append(str(a.option))
                elif value is not None and a.off is not None:
                    words.append(a.off)
            elif value is not None:
                many = list(value) if a.many else [value]
                for k, v in enumerate(many):
                    words += _words(a, v, files, f"{a.name}-{k}" if len(many) > 1 else a.name)
        main = next(iter(outputs.values()), None)
        inputs = {
            n: _absolute(given[n]) if _is_path(given[n])
            else os.path.join(folder, files.name(kinds[n], n))
            for n in beside
        }  # fmt: skip
        known = {
            **{f"{n}:folder": os.path.dirname(path) for n, path in inputs.items()},
            **{f"{n}:file": path for n, path in inputs.items()},
            "folder": os.path.dirname(main[1]) if main else files.outputs,
            "hemi": files.hemisphere,
            "subjects_dir": settings.get("SUBJECTS_DIR", ""),
        }
        for also in program.also:
            # (in the temporary folder: beside a main output in memory, or beside such an input)
            path = os.path.normpath(_place(also.path, given, known))
            memory = path.startswith(os.path.join(os.path.normpath(folder), ""))
            outputs[also.name] = (also.kind, path, memory)
        status: dict[str, Any] = {"status": 0} if program.answers else {}
        try:
            out, err, implementation = _run.run_chosen(
                program.tool,
                words,
                chosen,
                # (a clean room runs in this process, in its folder: every name above is absolute)
                cwd=None if chosen is None else folder,
                settings=settings,
                n_threads=options["n_threads"],
                rounding=options["rounding"],
                upstream_defects=options["upstream_defects"],
                above=2,
            )
        except (_run.ProgramError, ReplicaError) as e:
            if e.returncode not in program.answers:
                raise
            out, err, status["status"] = e.stdout, e.stderr, e.returncode
            implementation = CLEAN_ROOM if chosen is None else chosen.implementation()
        if said is None and unnamed:
            # (a surface whose name says no hemisphere: the program names the one it takes it for)
            for also in program.also:
                other = os.path.normpath(_place(also.path, given, {**known, "hemi": "rh"}))
                # (a file whose name has no hemisphere is where it was)
                if other != outputs[also.name][1] and os.path.exists(other):
                    outputs[also.name] = (also.kind, other, True)
        named = {a.name for a in program.arguments if a.main and not instead and not a.absent}
        found: dict[str, Any] = {a.name: None for a in program.arguments if a.out}
        for name, (kind, path, memory) in outputs.items():
            if not os.path.exists(path):
                if name in named and not status.get("status"):
                    raise RuntimeError(
                        f"larmorx freesurfer {program.tool} ended without an error and without "
                        f"its output {path}:\n{out}{err}".rstrip()
                    )
                found[name] = None
            else:
                # (what no reader reads, beside an input that was in memory: nothing to give back)
                read = _READ.get(kind, lambda path: None)
                found[name] = read(path) if memory else Path(path)
    return result(**found, **status, log=out, messages=err, implementation=implementation)
