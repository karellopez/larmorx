# SPDX-License-Identifier: Apache-2.0
"""The Python functions of FreeSurfer's programs and their pages, written from one description a
program (``validation/wrappers/freesurfer/<program>.toml``; ``validation/wrappers/README.md`` says
what each field is):

- ``python/larmorx/freesurfer/_programs/<function>.py``: the function, its result and what its
  arguments are on the command line, which ``larmorx/freesurfer/_engine.py`` runs;
- ``python/larmorx/freesurfer/_programs/__init__.py``: every function;
- ``docs/api/freesurfer-<program>.md``: the program's page.

``--draft <program>`` begins a description from the program's specification. ``python -m
larmorx_validation wrappers`` writes the files; ``--check`` writes nothing and fails when one
differs from its description (``validation/tests/test_wrappers.py`` runs it, and compares each
description with the program's specification, ``specs/<program>.md``).
"""

from __future__ import annotations

import keyword
import re
import sys
import textwrap
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
DESCRIPTIONS = "validation/wrappers/freesurfer"
PACKAGE = "python/larmorx/freesurfer/_programs"
PAGES = "docs/api"
COMMAND = "python -m larmorx_validation wrappers"

#: The kinds of an argument's values: the Python type of an input, and of an output read into memory.
KINDS = {
    "int": ("int", None),
    "float": ("float", None),
    "str": ("str", None),
    "file": ("PathLike", None),
    "folder": ("PathLike", None),
    "volume": ("VolumeLike", "Image"),
    "surface": ("SurfaceLike", "Surface"),
    "values": ("ValuesLike", "np.ndarray"),
    "overlay": ("OverlayLike", "np.ndarray"),
    "label": ("LabelLike", "Label"),
    "annotation": ("AnnotationLike", "Annotation"),
    "transform": ("TransformLike", "LinearTransform"),
    "stats": (None, "StatsTable"),
    "text": (None, "str"),
}
#: Where the generated module takes each type from.
_IMPORTS = {
    "Image": "from larmorx.image import Image",
    "Annotation": "from larmorx.freesurfer.formats import Annotation",
    "Label": "from larmorx.freesurfer.formats import Label",
    "Surface": "from larmorx.freesurfer.formats import Surface",
    "StatsTable": "from larmorx.freesurfer.formats import StatsTable",
    "LinearTransform": "from larmorx.freesurfer.transforms import LinearTransform",
}
#: The names that every function has.
COMMON = ("n_threads", "implementation", "rounding", "upstream_defects")
_FIELDS = {
    "is",
    "name",
    "off",
    "out",
    "main",
    "many",
    "choices",
    "optional",
    "place",
    "instead",
    "absent",
}


class DescriptionError(ValueError):
    """A description that says something wrong."""


def function_name(program: str) -> str:
    """The Python name of a program: its own in lower case, words joined by ``_``
    (``mri_nu_correct.mni``: ``mri_nu_correct_mni``; ``AntsDenoiseImageFs``:
    ``ants_denoise_image_fs``)."""
    name = re.sub(r"[^0-9A-Za-z]+", "_", program)
    name = re.sub(r"(?<=[a-z0-9])(?=[A-Z][a-z])", "_", name)
    return name.lower()


def argument_name(option: str) -> str:
    """The rule of the arguments' names: the option's own name in lower case without its dashes, the
    words joined by ``_`` (``--ref-mask``: ``ref_mask``); a word of Python's gets a ``_`` after it
    (``--lambda``: ``lambda_``). A name of one letter, or one that starts with a digit, says nothing:
    the description gives another (``-g``: ``max_gradient``)."""
    name = re.sub(r"[^0-9A-Za-z]+", "_", option.lstrip("-")).strip("_").lower()
    return f"{name}_" if keyword.iskeyword(name) else name


@dataclass
class Argument:
    name: str
    spellings: tuple[str, ...]  # none: by its place
    kind: str
    text: str
    off: str | None = None
    out: bool = False
    main: bool = False
    many: bool = False
    choices: tuple[str, ...] = ()
    optional: bool = False
    place: bool = False
    instead: bool = False
    absent: bool = False

    @property
    def required(self) -> bool:
        """An input the program does not run without."""
        return not self.out and (self.main or (not self.spellings and not self.optional))

    @property
    def written(self) -> str:
        """The kind of the file an output is: its last word (before it, what it is made from)."""
        return self.kind.split()[-1]

    def python_type(self) -> str:
        if self.out and len(self.kind.split()) > 1:
            before = ", ".join(str(KINDS[w][0]) for w in self.kind.split()[:-1])
            return f"tuple[{before}] | tuple[{before}, PathLike] | None"
        if self.out:
            return "PathLike | None" if self.main else "PathLike | bool"
        if self.kind == "flag":
            return "bool | None" if self.off else "bool"
        words = self.kind.split()
        if self.choices:
            one = f"Literal[{', '.join(repr(c).replace(chr(39), chr(34)) for c in self.choices)}]"
        elif words[0].endswith("*"):
            one = f"Sequence[{KINDS[words[0][:-1]][0]}]"
        elif len(words) > 1:
            one = f"tuple[{', '.join(str(KINDS[w][0]) for w in words)}]"
        else:
            one = str(KINDS[words[0]][0])
        if self.many:
            return f"Sequence[{one}]"
        return one if self.required else f"{one} | None"

    def default(self) -> str:
        if self.required:
            return ""
        if self.many:
            return " = ()"
        return " = False" if self.python_type().endswith("bool") else " = None"

    def result_type(self) -> str:
        read = KINDS[self.written][1]
        types = [read, "Path"] if read else ["Path"]
        return " | ".join(types if self.main and not self.absent else [*types, "None"])


@dataclass
class Also:
    name: str
    kind: str
    text: str
    path: str

    def result_type(self) -> str:
        read = KINDS[self.kind][1]
        return " | ".join([read, "Path", "None"] if read else ["Path", "None"])


@dataclass
class Description:
    path: Path
    program: str
    title: str
    does: str
    about: str
    returns: str
    spec: str
    records: tuple[str, ...]
    example: str
    subjects: bool
    #: the exit statuses besides 0 that are answers, and what the result's ``status`` says
    answers: tuple[int, ...] = ()
    status: str = ""
    arguments: list[Argument] = field(default_factory=list)  # on the command line's order
    also: list[Also] = field(default_factory=list)
    left_out: dict[str, str] = field(default_factory=dict)
    #: its clean room: ``crate``, ``record`` and ``about`` (what it gives, its speed, what it lacks)
    clean_room: dict[str, str] = field(default_factory=dict)

    @property
    def function(self) -> str:
        return function_name(self.program)

    @property
    def result(self) -> str:
        return "".join(w[:1].upper() + w[1:] for w in self.function.split("_")) + "Result"

    @property
    def page(self) -> str:
        return f"{PAGES}/freesurfer-{re.sub(r'[^0-9a-z]+', '-', self.function)}.md"

    @property
    def module(self) -> str:
        return f"{PACKAGE}/{self.function}.py"

    def signature(self) -> tuple[list[Argument], list[Argument]]:
        """The arguments a call may give by their place (the inputs the program needs, then the main
        output), and those by their name only."""
        first = [a for a in self.arguments if a.required]
        first += [a for a in self.arguments if a.place and not a.required]
        first += [a for a in self.arguments if a.out and a.main]
        return first, [a for a in self.arguments if a not in first]


def _is(where: str, value: object) -> tuple[str, str, dict]:
    """A field's kind, text and other fields: ``"<kind>: <text>"``, or a table whose ``is`` says so."""
    table = {"is": value} if isinstance(value, str) else value
    if not isinstance(table, dict) or not isinstance(table.get("is"), str):
        raise DescriptionError(f"{where}: not '<kind>: <text>', nor a table with `is`")
    kind, colon, text = table["is"].partition(": ")
    words = kind.split()
    known = kind == "flag" or all(w.removesuffix("*") in KINDS for w in words)
    if not colon or not words or not known or (len(words) > 1 and any("*" in w for w in words)):
        raise DescriptionError(f"{where}: {kind!r} is no kind")
    if not text.endswith((".", ").")):
        raise DescriptionError(f"{where}: its text does not end with a full stop")
    return kind, text.strip(), {k: v for k, v in table.items() if k != "is"}


def read(path: Path) -> Description:
    """A program's description, checked."""
    d = tomllib.loads(path.read_text(encoding="utf-8"))
    where = path.name
    unknown = set(d) - {"program", "title", "does", "about", "returns", "spec", "records", "example",
                        "subjects", "answers", "status", "arguments", "options", "also", "left_out", "clean_room"}  # fmt: skip
    if unknown:
        raise DescriptionError(f"{where}: unknown fields {sorted(unknown)}")
    if path.name != f"{d['program']}.toml":
        raise DescriptionError(f"{where}: the program is {d['program']!r}")
    desc = Description(
        path=path,
        program=d["program"],
        title=d["title"],
        does=" ".join(d["does"].split()),
        about=d.get("about", "").strip(),
        returns=" ".join(d["returns"].split()),
        spec=d["spec"],
        records=tuple(d["records"]),
        example=d["example"].strip("\n"),
        subjects=d.get("subjects", False),
        answers=tuple(d.get("answers", ())),
        status=" ".join(d.get("status", "").split()),
        left_out=d.get("left_out", {}),
        clean_room=d.get("clean_room", {}),
    )
    if bool(desc.answers) != bool(desc.status):
        raise DescriptionError(f"{where}: `answers` are statuses, and `status` says what they mean")
    if desc.clean_room and set(desc.clean_room) != {"crate", "record", "about"}:
        raise DescriptionError(f"{where}: clean_room has the fields crate, record and about")
    #: the function's arguments, and the fields of its result
    names: set[str] = {*COMMON, *(["subjects_dir"] if desc.subjects else [])}
    fields: set[str] = {"log", "messages", "implementation", *(["status"] if desc.answers else [])}

    def add(name: str, names: set[str] = names) -> str:
        if name in names:
            raise DescriptionError(f"{where}: the name {name!r} twice")
        if not re.fullmatch(r"[a-z][a-z0-9_]+", name) or keyword.iskeyword(name):
            raise DescriptionError(f"{where}: {name!r} is no name for an argument: give a `name`")
        names.add(name)
        return name

    for group in ("options", "arguments"):
        for key, value in d.get(group, {}).items():
            kind, text, more = _is(f"{where}: {key}", value)
            if set(more) - _FIELDS:
                raise DescriptionError(f"{where}: {key}: unknown {sorted(set(more) - _FIELDS)}")
            spellings = tuple(key.split(", ")) if group == "options" else ()
            if group == "options" and not all(s.startswith("-") for s in spellings):
                raise DescriptionError(f"{where}: {key!r} is no option")
            name = more.pop("name", None) or (argument_name(spellings[0]) if spellings else key)
            a = Argument(add(name), spellings, kind, text, **{**more, "choices": tuple(more.get("choices", ()))})  # fmt: skip
            if a.instead and group != "options":
                raise DescriptionError(f"{where}: {key}: only an option is done `instead`")
            if a.out and KINDS.get(a.written, (None, None))[1] is None and a.written not in ("file", "folder"):  # fmt: skip
                raise DescriptionError(f"{where}: {key}: a program writes no {a.kind}")
            if not a.out and a.kind in ("stats", "text"):
                raise DescriptionError(f"{where}: {key}: no input is a {a.kind}")
            if a.kind == "flag" and (a.many or a.choices or not a.spellings):
                raise DescriptionError(f"{where}: {key}: a flag is an option without values")
            if a.off and a.kind != "flag":
                raise DescriptionError(f"{where}: {key}: only a flag has an `off`")
            if a.out:
                add(name, fields)
            desc.arguments.append(a)
    for name, value in d.get("also", {}).items():
        kind, text, more = _is(f"{where}: {name}", value)
        desc.also.append(Also(add(name, fields), kind, text, **more))
        for place in re.findall(r"\{(\w+):(?:folder|file)\}", desc.also[-1].path):
            if not any(a.name == place and not a.out for a in desc.arguments):
                raise DescriptionError(f"{where}: {name}: {place!r} is no input")
    if not desc.arguments:
        raise DescriptionError(f"{where}: no arguments")
    seen: set[str] = set()
    for s in desc_spellings(desc):
        if s in seen:
            raise DescriptionError(f"{where}: {s} twice")
        seen.add(s)
    return desc


def desc_spellings(d: Description) -> list[str]:
    """Every option a description names: those of the function's arguments and those left out."""
    out = [s for a in d.arguments for s in (*a.spellings, *([a.off] if a.off else []))]
    return out + [s for key in d.left_out for s in key.split(", ")]


def descriptions(repo: Path = REPO) -> list[Description]:
    return [read(p) for p in sorted((repo / DESCRIPTIONS).glob("*.toml"))]


# ------------------------------------------------------------------------------------------------
# The functions


def _doc(text: str) -> str:
    """Markdown's code marks as a docstring's."""
    return re.sub(r"`([^`]+)`", r"``\1``", " ".join(text.split()))


def _wrap(text: str, indent: int) -> str:
    pad = " " * indent
    return textwrap.fill(text, 100, initial_indent=pad, subsequent_indent=pad,
                         break_long_words=False, break_on_hyphens=False)  # fmt: skip


def _option_note(a: Argument) -> str:
    if not a.spellings:
        return ""
    return f"``{a.spellings[0]}``" + (f", ``{a.off}``" if a.off else "") + ". "


def _parameter(name: str, text: str) -> str:
    return f"    {name}\n{_wrap(text, 8)}\n"


def _sentence(a: Argument, note: bool = True) -> str:
    """An argument's text, its option first (``note``)."""
    text = (_option_note(a) if note else "") + _doc(a.text)
    if a.out and len(a.kind.split()) > 1:
        text += " With a file's name as one value more it is written there, else it comes back in memory."
    elif a.out and a.main and KINDS[a.kind][1]:
        text += " Without a name it comes back in memory."
    elif a.out and KINDS[a.kind][1]:
        text += " ``True``: in memory."
    if a.many:
        text += " As many as wanted."
    return text


_COMMON_TEXT = {
    "subjects_dir": "The folder of the subjects; this process's ``SUBJECTS_DIR`` without it.",
    "n_threads": "The threads, 0 every processor. The result does not depend on it.",
    "implementation": '``"replica"``, FreeSurfer\'s program translated, which the package '
    '``larmorx-freesurfer`` brings; the only one there is (``"auto"`` runs it).',
    "rounding": '``"auto"``, ``"exact"`` or ``"original"``: whose last bits the exponentials, '
    "sines and the like have (``docs/architecture.md``).",
    "upstream_defects": '``"fix"``, or ``"reproduce"`` for FreeSurfer\'s result bit for bit '
    "where a defect of its is corrected.",
}


def _literal(d: Description) -> str:
    """The program's arguments as :class:`larmorx.freesurfer._engine.Program`."""
    lines = [f'    "{d.program}",', "    ("]
    for a in d.arguments:
        more = ""
        if a.off:
            more += f', off="{a.off}"'
        for name in ("out", "main", "many", "instead", "absent"):
            if getattr(a, name):
                more += f", {name}=True"
        if a.choices:
            inner = ", ".join(f'"{c}"' for c in a.choices)
            more += f", choices=({inner}{',' if len(a.choices) == 1 else ''})"
        option = f'"{a.spellings[0]}"' if a.spellings else "None"
        lines.append(f'        Argument("{a.name}", {option}, "{a.kind}"{more}),')
    lines.append("    ),")
    if d.also:
        inner = " ".join(f'Also("{x.name}", "{x.kind}", "{x.path}"),' for x in d.also)
        lines.append(f"    also=({inner}),")
    if d.subjects:
        lines.append("    subjects=True,")
    if d.answers:
        lines.append(f"    answers={d.answers},")
    return "\n".join(lines)


def module_source(d: Description) -> str:
    """The Python module of a program."""
    first, rest = d.signature()
    outs = [a for a in d.arguments if a.out]
    outs.sort(key=lambda a: not a.main)
    fields = [(o.name, o.result_type(), o.text) for o in outs]
    fields += [(x.name, x.result_type(), x.text) for x in d.also]
    if d.answers:
        fields.append(("status", "int", d.status))

    parameters = [f"    {a.name}: {a.python_type()}{a.default()}," for a in first]
    parameters.append("    *,")
    parameters += [f"    {a.name}: {a.python_type()}{a.default()}," for a in rest]
    if d.subjects:
        parameters.append("    subjects_dir: PathLike | None = None,")
    parameters += [
        "    n_threads: int = 1,",
        '    implementation: ImplementationName = "auto",',
        '    rounding: RoundingName = "auto",',
        '    upstream_defects: UpstreamDefectsName = "fix",',
    ]
    text = "\n".join([*parameters, *(t for _, t, _ in fields)])
    imports = ["from __future__ import annotations", ""]
    std = []
    if "Sequence[" in text:
        std.append("from collections.abc import Sequence")
    std.append("from dataclasses import dataclass")
    if re.search(r"\bPath\b", text):
        std.append("from pathlib import Path")
    if "Literal[" in text:
        std.append("from typing import Literal")
    imports += [*std, ""]
    if "np." in text:
        imports += ["import numpy as np", ""]
    own = ["from larmorx._defects import UpstreamDefectsName",
           "from larmorx._replica import ImplementationName, RoundingName",
           "from larmorx.freesurfer import _engine"]  # fmt: skip
    likes = [n for n in ("AnnotationLike", "LabelLike", "OverlayLike", "PathLike", "SurfaceLike", "TransformLike", "ValuesLike", "VolumeLike") if re.search(rf"\b{n}\b", text)]  # fmt: skip
    names = [*(["Also"] if d.also else []), "Argument", *likes, "Program", "ProgramResult"]
    own.append(f"from larmorx.freesurfer._engine import {', '.join(sorted(names))}")
    own += [line for n, line in _IMPORTS.items() if re.search(rf"\b{n}\b", text)]
    imports += sorted(own, key=lambda s: s.split()[1].lower())

    does = _doc(d.does)
    head = f"FreeSurfer's ``{d.program}``: {does[0].lower() + does[1:]}"
    about = "\n\n".join(_wrap(_doc(p), 4) for p in d.about.split("\n\n") if p)
    docs = [_wrap(head, 4).lstrip(), "", *([about, ""] if about else []), "    Parameters", "    ----------"]  # fmt: skip
    docs += [_parameter(a.name, _sentence(a)).rstrip("\n") for a in [*first, *rest]]
    common = [*(["subjects_dir"] if d.subjects else []), *COMMON]
    docs += [_parameter(n, _COMMON_TEXT[n]).rstrip("\n") for n in common]
    docs += ["", "    Returns", "    -------", f"    {d.result}"]
    docs.append(_wrap(_doc(d.returns) + " A failure raises :class:`RuntimeError` with the program's messages.", 8))  # fmt: skip
    attributes = "\n".join(_parameter(n, _doc(t)).rstrip("\n") for n, _, t in fields)
    fields_source = "\n".join(f"    {n}: {t}" for n, t, _ in fields)
    body = [
        "# SPDX-License-Identifier: Apache-2.0",
        f"# Written by `{COMMAND}` from {DESCRIPTIONS}/{d.path.name}: edit that.",
        f'"""``lx.freesurfer.{d.function}``: FreeSurfer 8.2.0\'s ``{d.program}``."""',
        "",
        *imports,
        "",
        f'__all__ = ["{d.result}", "{d.function}"]',
        "",
        "PROGRAM = Program(",
        _literal(d),
        ")",
        "",
        "",
        "@dataclass(frozen=True, eq=False, kw_only=True)",
        f"class {d.result}(ProgramResult):",
        f'    """What :func:`{d.function}` gives. An output that was given a name is its file\'s ``Path``.',
        "",
        "    Attributes",
        "    ----------",
        attributes,
        "    log, messages, implementation",
        "        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.",
        '    """',
        "",
        fields_source,
        "",
        "",
        f"def {d.function}(",
        *parameters,
        f") -> {d.result}:",
        f'    """{docs[0]}',
        *docs[1:],
        '    """',
        f"    return _engine.call(PROGRAM, {d.result}, locals())",
        "",
    ]
    return _format("\n".join(body))


def _format(source: str) -> str:
    """The source as ``ruff format`` writes it, and its imports in ruff's order."""
    import subprocess

    out = source
    for args in (["check", "--select", "I", "--fix-only", "-q"], ["format", "-q"]):
        p = subprocess.run(
            [sys.executable, "-m", "ruff", *args, "--stdin-filename", f"{PACKAGE}/x.py", "-"],
            input=out, capture_output=True, text=True, encoding="utf-8", cwd=REPO, check=False,
        )  # fmt: skip
        if p.returncode != 0:
            raise RuntimeError(f"ruff {args[0]}: {p.stderr}\n{source}")
        out = p.stdout
    return out


def package_source(all_: list[Description]) -> str:
    """The package that gathers the functions."""
    lines = [
        "# SPDX-License-Identifier: Apache-2.0",
        f"# Written by `{COMMAND}` from {DESCRIPTIONS}/: a description there makes a line here.",
        '"""FreeSurfer\'s programs whose functions are written from their descriptions."""',
        "",
    ]
    names = []
    for d in all_:
        lines.append(f"from larmorx.freesurfer._programs.{d.function} import {d.result}, {d.function}")  # fmt: skip
        names += [d.result, d.function]
    lines += ["", "__all__ = [", *(f'    "{n}",' for n in sorted(names, key=lambda n: (n[0].islower(), n))), "]", ""]  # fmt: skip
    return _format("\n".join(lines))


# ------------------------------------------------------------------------------------------------
# The pages


def _defects(repo: Path, program: str) -> list[tuple[str, str]]:
    """The corrected defects whose text names the program (``larmorx_core::defects``)."""
    source = (repo / "crates/larmorx-core/src/defects.rs").read_text(encoding="utf-8")
    entry = re.compile(r'FS_\d+ = "(FS-\d+)", "FreeSurfer", (?:true|false),\s*"((?:[^"\\]|\\.)*)";')
    word = re.compile(rf"(?<![\w.-]){re.escape(program)}(?![\w-]|\.\w)")
    return [(m[1], re.sub(r"\\(.)", r"\1", m[2])) for m in entry.finditer(source) if word.search(m[2])]  # fmt: skip


def _cell(text: str) -> str:
    return " ".join(text.split()).replace("|", "\\|")


def _md(text: str) -> str:
    return text.replace("``", "`")


def _ports(d: Description, records: str) -> list[str]:
    """What the page says of the program's ports."""
    replica = [
        "It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research",
        "use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.",
    ]
    if not d.clean_room:
        return [
            f"{replica[0]}",
            f"{replica[1]} Without that package the function raises",
            "`larmorx.ReplicaNotFoundError` and the command ends with status 127; both say how to install it. A clean room is to be written from",
            f"[`{d.spec}`](../../{d.spec}). How the replica was compared with FreeSurfer's program: {records}.",
        ]
    room = d.clean_room
    if not records:
        # (a program whose replica is not written yet)
        return [
            f"It has **a clean room** (`crates/{room['crate']}`, Apache-2.0), in `pip install larmorx`, written from",
            f"[`{d.spec}`](../../{d.spec}) and runs of FreeSurfer's program only",
            f"([PROVENANCE](../../crates/{room['crate']}/PROVENANCE.md); [the record](../validation/{room['record']}.md)).",
            "A replica, FreeSurfer's program translated to Rust, is to be written for the package `larmorx-freesurfer`.",
            "",
            *room["about"].strip().splitlines(),
        ]
    return [
        *replica,
        f"How it was compared with FreeSurfer's program: {records}.",
        "",
        f"It has **a clean room** too (`crates/{room['crate']}`, Apache-2.0), in `pip install larmorx`, written from",
        f"[`{d.spec}`](../../{d.spec}) and runs of FreeSurfer's program only",
        f"([PROVENANCE](../../crates/{room['crate']}/PROVENANCE.md); [the record](../validation/{room['record']}.md)).",
        '`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.',
        "",
        *room["about"].strip().splitlines(),
    ]


def page_source(d: Description, repo: Path = REPO) -> str:
    """The program's page."""
    first, rest = d.signature()
    does = d.does
    parameters = [f"{a.name}{a.default().replace(' ', '')}" for a in first] + ["*"]
    parameters += [f"{a.name}{a.default().replace(' ', '')}" for a in rest]
    if d.subjects:
        parameters.append("subjects_dir=None")
    parameters += ["n_threads=1", 'implementation="auto"', 'rounding="auto"', 'upstream_defects="fix"']  # fmt: skip
    rows = []
    for a in [*d.arguments]:
        option = ", ".join(f"`{s}`" for s in a.spellings) if a.spellings else f"`<{a.name}>`"
        python = f"`{a.name}`"
        if a.off:
            option += f"; `{a.off}`"
            python = f"`{a.name}=True`; `False`"
        elif a.kind == "flag":
            python = f"`{a.name}=True`"
        rows.append(f"| {_cell(option)} | {python} | {_cell(_md(_sentence(a, note=False)))} |")
    for key, why in d.left_out.items():
        option = ", ".join(f"`{s}`" for s in key.split(", "))
        if re.fullmatch(r"`[^`]+`", why):  # (another argument does it)
            rows.append(f"| {_cell(option)} | {why} | |")
        else:
            rows.append(f"| {_cell(option)} | | {_cell(why[0].upper() + why[1:])}. |")
    if d.subjects:
        rows.append("| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |")
    rows += [
        "| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |",
        f"| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | {'`auto`, `replica` or `clean-room`' if d.clean_room else '`auto` or `replica`'}. |",
        "| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |",
        "| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |",
    ]
    outs = sorted((a for a in d.arguments if a.out), key=lambda a: not a.main)
    results = [f"| `{o.name}` | {_cell(' or '.join(f'`{t}`' for t in o.result_type().split(' | ')))} | {_cell(o.text)} |" for o in [*outs, *d.also]]  # fmt: skip
    if d.answers:
        results.append(f"| `status` | `int` | {_cell(d.status)} |")
    records = ", ".join(f"[the record](../validation/{r}.md)" for r in d.records)
    defects = _defects(repo, d.program)
    places = " ".join(f"<{a.name}>" for a in d.arguments if not a.spellings)
    lines = [
        f"<!-- Written by `{COMMAND}` from {DESCRIPTIONS}/{d.path.name}: edit that. -->",
        f"# {d.program} ({d.title})",
        "",
        f"`lx.freesurfer.{d.function}` (command line `larmorx freesurfer {d.program}`) is FreeSurfer 8.2.0's `{d.program}`. {does}",
        "",
        *([d.about, ""] if d.about else []),
        "It is in `main` and comes with the next release: 0.1.0rc1 does not have it.",
        "",
        "## Ports",
        "",
        *_ports(d, records),
        "",
        "## Python",
        "",
        f"`lx.freesurfer.{d.function}({', '.join(parameters)})`",
        "",
        "```python",
        "import larmorx as lx",
        "",
        d.example,
        "```",
        "",
        "Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values",
        "of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write",
        "`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything",
        "that a file's header does.",
        "",
        f"It returns a `{d.result}`: an output that was given a name is its file's `Path`, one that was not is read into memory.",
        "",
        "| Result | Type | What it is |",
        "|---|---|---|",
        *results,
        "| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |",
        "| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |",
        "",
        "## Options",
        "",
        f"`{d.program} [options]{' ' + places if places else ''}`",
        "",
        "The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.",
        "",
        f"| `{d.program}` | Python | Meaning |",
        "|---|---|---|",
        *rows,
        "",
        f"## Defects of FreeSurfer's `{d.program}`",
        "",
    ]
    if defects:
        lines += ["What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects=\"reproduce\"`:", ""]  # fmt: skip
        lines += [f"- **{i}**: {' '.join(t.split())}." for i, t in defects]
    else:
        lines.append("None of its own is known.")
    lines += ["", "Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).", ""]  # fmt: skip
    return "\n".join(lines)


# ------------------------------------------------------------------------------------------------


def outputs(repo: Path = REPO) -> dict[str, str]:
    """Every file, by its name in the repository."""
    all_ = descriptions(repo)
    files = {f"{PACKAGE}/__init__.py": package_source(all_)}
    for d in all_:
        files[d.module] = module_source(d)
        files[d.page] = page_source(d, repo)
    return files


def stale(repo: Path = REPO) -> list[str]:
    """The files that differ from their descriptions, and modules that have none."""
    files = outputs(repo)
    wrong = [
        name
        for name, text in files.items()
        if not (repo / name).is_file() or (repo / name).read_text(encoding="utf-8") != text
    ]
    here = {f"{PACKAGE}/{p.name}" for p in (repo / PACKAGE).glob("*.py")}
    return sorted([*wrong, *(here - set(files))])


def draft(program: str, repo: Path = REPO) -> str:
    """The beginning of a description: the options of the specification's tables (their first column,
    under a head that starts with ``option``), a guess at each kind from its values, and the table's
    words to be written anew."""
    spec = f"specs/{program}.md"
    text = (repo / spec).read_text(encoding="utf-8")
    does = re.search(r"\n\n([A-Z].*?\.)\s", text, re.S)
    lines = [
        "# SPDX-License-Identifier: Apache-2.0",
        f"# The Python function lx.freesurfer.{function_name(program)} and its page, written by",
        f"# `{COMMAND}` (validation/wrappers/README.md says what each field is).",
        f'program = "{program}"',
        'title = "TODO"',
        'does = "TODO."',
        'about = """',
        f'TODO ({" ".join(does[1].split())[:200] if does else ""})"""',
        f'spec = "{spec}"',
        f'records = ["freesurfer-{function_name(program).replace("_", "-")}"]',
        'returns = "TODO (`output`)."',
        'example = """\nTODO\n"""\n',
        "[arguments]",
        'image = "volume: TODO."',
        'output = { is = "volume: TODO.", out = true, main = true }\n',
        "[options]",
    ]
    inside = False
    for line in text.splitlines():
        if not line.startswith("|"):
            inside = False
            continue
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", line)[1:-1]]
        if cells[0].lower().startswith("option"):
            inside = True
        elif inside and not set(cells[0]) <= {"-", ":", " "}:
            codes = re.findall(r"`([^`]+)`", cells[0])
            names = [c.split()[0] for c in codes]
            values = re.findall(r"<([^>]+)>", " ".join([*codes[:1], *cells[1:2]]))
            kinds = {
                "n": "int",
                "f": "float",
                "x": "float",
                "name": "file",
                "v": "volume",
                "vol": "volume",
            }
            kind = " ".join(kinds.get(v, "str") for v in values) or "flag"
            said = " ".join(cells[1:]).replace("\\", "").replace('"', "'")
            if names:
                lines.append(f'"{", ".join(names)}" = "{kind}: TODO {said[:160].rstrip(".")}."')
    lines += ["\n[left_out]", '"--help, --usage, --version" = "FreeSurfer\'s texts"', ""]
    return "\n".join(lines)


def main(args) -> int:
    if args.draft:
        path = REPO / DESCRIPTIONS / f"{args.draft}.toml"
        if path.exists():
            print(f"error: {path.name} is there", file=sys.stderr)
            return 1
        path.write_text(draft(args.draft), encoding="utf-8", newline="\n")
        print(f"written: {DESCRIPTIONS}/{path.name}; write its texts anew, then {COMMAND}")
        return 0
    try:
        return _main(args)
    except DescriptionError as e:
        print(f"error: {DESCRIPTIONS}/{e}", file=sys.stderr)
        return 1


def _main(args) -> int:
    if args.check:
        wrong = stale()
        for name in wrong:
            print(f"differs from its description: {name} (run {COMMAND})")
        return 1 if wrong else 0
    for name, text in outputs().items():
        path = REPO / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.is_file() or path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8", newline="\n")
            print(f"written: {name}")
    return 0
