# SPDX-License-Identifier: Apache-2.0
"""The options of FreeSurfer's programs, read from their parsers (names, lines and kinds of values only).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads FreeSurfer's source for the names).

FreeSurfer's programs read their command lines in seven ways; each has one reader here, and
:func:`options_of` tries them all on the program's own source file:

- ``strcasecmp(option, "--name")`` and ``strcmp(argv[i], "--name")`` in a chain of ``if``;
- ``stricmp(option, "name")`` with ``option = argv[1] + 1`` (the name after the dash), then a
  ``switch`` on its first letter;
- ``case "--name":`` of a ``tcsh`` script;
- ``parser.addArgument("-n", "--name", count, kind)`` (``utils/argparse``);
- ``interface.AddOptionInt("name", ...)`` (``CommandLineInterface``);
- ``awk``, Python and ``tcsh`` scripts without a table: none (their calls are named by hand in
  ``freesurfer_calls.py``).

The words the source compares an option's value with are :func:`words_of`.
"""

from __future__ import annotations

import dataclasses
import re
from pathlib import Path

COMPARE = r"(?:str(?:n?case|n?i|n)?cmp|istringnmatch|stringmatch|istringmatch)"
VARIABLE = r"(?:option|argv\s*\[\s*\w+\s*\]|\*\s*argv|arg|StrLower\(argv\[\w+\]\))"


@dataclasses.dataclass(frozen=True)
class Option:
    """One branch of a parser: the names that reach it, as a user writes them, its line, the kinds of the values it
    takes (as far as the source shows them), and the variables a word of it goes to."""

    names: tuple[str, ...]
    line: int
    takes: tuple[str, ...] = ()
    variables: tuple[str, ...] = ()
    #: One letter of a ``switch``: any option that starts with it reaches it unless another branch took it.
    letter: bool = False


def without_comments(text: str) -> str:
    """The source with its comments and its ``#if 0`` parts blank, every line in its place."""

    def blank(m: re.Match[str]) -> str:
        t = m[0]
        return t if t[0] in "\"'" else re.sub(r"[^\n]", " ", t)

    text = re.sub(
        r'"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'|/\*.*?\*/|//[^\n]*', blank, text, flags=re.S
    )
    out, off = [], []
    for ln in text.split("\n"):
        d = ln.strip()
        if re.match(r"#\s*if", d):
            off.append("off" if re.match(r"#\s*if\s+0\b", d) else "on")
            out.append("")
            continue
        if off and re.match(r"#\s*(else|elif)", d):
            off[-1] = {"off": "on", "on": "on"}[off[-1]] if off[-1] == "off" else "on"
            out.append("")
            continue
        if off and re.match(r"#\s*endif", d):
            off.pop()
            out.append("")
            continue
        out.append("" if "off" in off else ln)
    return "\n".join(out)


def balanced(text: str, at: int, pair: str = "()") -> int:
    """The index past the bracket that closes the one at ``at``."""
    depth = 0
    for i in range(at, len(text)):
        if text[i] == pair[0]:
            depth += 1
        elif text[i] == pair[1]:
            depth -= 1
            if depth == 0:
                return i + 1
    return len(text)


def kinds(body: str, n: int) -> tuple[str, ...]:
    """The kinds of the ``n`` values a branch reads, from the conversions in it."""
    found = []
    for m in re.finditer(r'ato([ifl])\w*\s*\(|"((?:\s*%l?[dfgis])+)"|strto([dfl])', body):
        if m[1]:
            found.append("float" if m[1] == "f" else "int")
        elif m[3]:
            found.append("int" if m[3] == "l" else "float")
        else:
            for c in re.findall(r"%l?([dfgis])", m[2]):
                found.append({"d": "int", "i": "int", "s": "word"}.get(c, "float"))
    return tuple((found + ["word"] * n)[:n])


def _takes(body: str) -> tuple[str, ...]:
    if gets := re.findall(r"get_(int|float|string)s?\(argc, argv, &i, [^,)]+(?:, (\d+))?\)", body):
        return tuple("word" if k == "string" else k for k, n in gets for _ in range(int(n or 1)))
    m = re.search(r"\bnargs(?:used)?\s*=\s*(\d+)", body) or re.search(
        r"CMDargNErr\(\s*option\s*,\s*(\d+)", body
    )
    if m is None and re.search(r"\bargv\s*\[\s*i\s*\+\s*1\s*\]|\bargv\[\+\+i\]", body):
        return kinds(body, 1)
    return kinds(body, int(m[1])) if m else ()


def _variables(body: str) -> tuple[str, ...]:
    return tuple(re.findall(r"([A-Za-z_]\w*)\s*=\s*(?:strcpyalloc\()?(?:StrLower\()?(?:pargv\[|argv\[|fio_fullpath\(pargv\[)", body)
                 + re.findall(r"strcpy\(\s*(\w+)\s*,\s*(?:pargv|argv)\[", body)
                 + re.findall(r'sscanf\(pargv\[\d\],\s*"%s",\s*(\w+)', body)
                 + re.findall(r"get_string\(argc, argv, &i, (\w+)", body))  # fmt: skip


def from_chain(raw: str) -> list[Option]:
    """The options of a chain of ``if (... cmp(option, "name"))`` and of a ``switch`` on the first letter."""
    text = without_comments(raw)
    after_dash = re.search(r"option\s*=\s*argv\s*\[\s*\w+\s*\]\s*\+\s*1", text) is not None
    both = re.search(r"\*?option(?:\[0\])?\s*==\s*'-'", text) is not None
    upper = re.search(r"StrUpper\(\s*option\s*\)", text) is not None
    one = re.compile(
        rf'{COMPARE}\s*\(\s*({VARIABLE})\s*,\s*"([^"]*)"|{COMPARE}\s*\(\s*"([^"]*)"\s*,\s*({VARIABLE})\s*'
        r"|toupper\(\s*\*option\s*\)\s*==\s*'(.)'"
    )
    found: list[tuple[int, int, tuple[str, ...]]] = []
    for m in re.finditer(r"\bif\s*\(", text):
        end = balanced(text, m.end() - 1)
        cond = text[m.end() - 1 : end]
        names = []
        for c in one.finditer(cond):
            var, name = c[1] or c[4] or "option", c[2] if c[2] is not None else c[3]
            if name is None:
                name = c[5].lower()
            if not name or " " in name:
                continue
            if var == "option" and after_dash:
                name = ("--" if both and upper else "-") + (name.lower() if upper else name)
            if name.startswith("-") and name not in names:
                names.append(name)
        if names:
            found.append((m.start(), end, tuple(names)))
    out = []
    for k, (start, end, names) in enumerate(found):
        stop = found[k + 1][0] if k + 1 < len(found) else min(len(text), end + 1500)
        body = text[end:stop]
        if (s := re.search(r"\bswitch\s*\(\s*toupper", body)) is not None:
            body = body[: s.start()]
        out.append(Option(names, text.count("\n", 0, start) + 1, _takes(body), _variables(body)))
    for m in re.finditer(
        r"switch\s*\(\s*(?:\(int\)\s*)?(?:toupper|tolower)?\s*\(?\s*\*?option", text
    ):
        a = text.index("{", m.end())
        body = text[a : balanced(text, a, "{}")]
        cases = list(re.finditer(r"((?:\s*case\s+'(?:.|\\.)'\s*:)+)", body))
        for k, c in enumerate(cases):
            part = body[c.end() : cases[k + 1].start() if k + 1 < len(cases) else len(body)]
            names = tuple("-" + x.lower() for x in re.findall(r"'(.)'", c[1]))
            line = text.count("\n", 0, a + c.start() + len(c[1]) - len(c[1].lstrip())) + 1
            out.append(Option(names, line, _takes(part), _variables(part), letter=True))
    # a name twice: the first branch of the chain takes it (the second is never reached)
    seen: set[str] = set()
    kept = []
    for o in out:
        left = tuple(n for n in o.names if n.lower() not in seen)
        seen.update(n.lower() for n in left)
        if left:
            kept.append(dataclasses.replace(o, names=left))
    return kept


def from_tcsh(raw: str) -> list[Option]:
    """The options of a ``tcsh`` script's ``switch ($flag)``."""
    lines = raw.split("\n")
    out, names, at, body = [], [], 0, []

    def close() -> None:
        nonlocal names, body
        if names:
            text = "\n".join(body)
            n = len(re.findall(r"\bshift\b", text))
            var = tuple(re.findall(r"set\s+(\w+)\s*=\s*\(?\$argv\[1\]", text))
            out.append(Option(tuple(names), at, ("word",) * n, var))
        names, body = [], []

    for i, ln in enumerate(lines, 1):
        code = ln.split("#", 1)[0] if ln.lstrip().startswith("#") else ln
        # (tcsh takes a case without its colon too: recon-all's "-threads")
        m = re.match(r"""\s*case\s+["']?(-[^"':\s]*)["']?\s*(?::(.*)|$)""", code)
        if m:
            if body and any(b.strip() for b in body):
                close()
            if not names:
                at = i
            names.append(m[1])
            if (m[2] or "").strip():
                body.append(m[2])
        elif re.match(r"\s*(breaksw|endsw)", code):
            close()
        elif names:
            body.append(code)
    return out


def from_argparse(raw: str) -> list[Option]:
    """The options of ``parser.addArgument`` (positional ones aside)."""
    text = without_comments(raw)
    out = []
    for m in re.finditer(r"parser\.addArgument\(([^;]*)\);", text):
        names = tuple(re.findall(r'"(-[^"]+)"', m[1]))
        if not names:
            continue
        rest = re.sub(r'"[^"]*"\s*,?', "", m[1])
        n = re.match(r"\s*(\d+|'[+*?]')", rest)
        count = 0 if n is None else 1 if n[1].startswith("'") else int(n[1])
        k = "int" if "Int" in rest else "float" if "Float" in rest else "word"
        out.append(Option(names, text.count("\n", 0, m.start()) + 1, (k,) * count))
    return out


def from_interface(raw: str) -> list[Option]:
    """The options of ``CommandLineInterface`` (``mris_volmask``)."""
    text = without_comments(raw)
    held = dict(re.findall(r'std::string\s+(\w+)\s*=\s*"([^"]*)"', text))
    out = []
    for m in re.finditer(r'AddOption(\w+)\s*\(\s*(?:"([^"]+)"|\(([^()]+)\)\.c_str\(\))', text):
        # (a name put together from strings: `(ssurf+"pial").c_str()`)
        name = m[2] or "".join(
            w.strip()[1:-1] if w.strip().startswith('"') else held.get(w.strip(), "?")
            for w in m[3].split("+")
        )
        k = {"Int": ("int",), "Float": ("float",), "Double": ("float",), "String": ("word",)}.get(
            m[1], ()
        )
        out.append(Option((f"--{name}",), text.count("\n", 0, m.start()) + 1, k))
    return out


def from_python(raw: str) -> list[Option]:
    """The options of a Python script's loop (``if(flag == "--csv")``)."""
    out = []
    for i, ln in enumerate(raw.split("\n"), 1):
        if re.match(r"\s*(?:el)?if\s*\(?\s*flag\s*==", ln) and (
            names := re.findall(r'"(-[^"]+)"', ln)
        ):
            body = "\n".join(raw.split("\n")[i : i + 2])
            out.append(Option(tuple(names), i, ("word",) if "argnerr" in body else ()))
    return out


def options_of(source: Path) -> list[Option]:
    """Every option of the program whose parser is in ``source``, in the source's order."""
    raw = source.read_text(encoding="utf-8", errors="replace")
    if source.suffix in (".cpp", ".c"):
        got = from_argparse(raw) or from_interface(raw) or from_chain(raw)
        got += version_options(raw, got)
    else:
        got = from_tcsh(raw) or from_python(raw)
    return sorted(got, key=lambda o: o.line)


def version_options(raw: str, got: list[Option]) -> list[Option]:
    """``--version`` and ``--all-info``, which the shared code reads before the program's own parser
    (``handleVersionOption``), where the parser does not name them itself."""
    m = re.search(r"\bhandleVersionOption\s*\(", without_comments(raw))
    if m is None:
        return []
    have = {n.lower() for o in got for n in o.names}
    line = raw.count("\n", 0, m.start()) + 1
    pairs = (("--version", "-version"), ("--all-info", "-all-info"))
    left = [tuple(n for n in names if n not in have) for names in pairs]
    # (`letter`: no value's word belongs to them)
    return [Option(names, line, letter=True) for names in left if names]


def words_of(source: Path, options: list[Option]) -> list[tuple[Option, str, int]]:
    """Every word the source compares an option's value with: the option, the word, the line."""
    raw = source.read_text(encoding="utf-8", errors="replace")
    text = without_comments(raw) if source.suffix in (".cpp", ".c") else raw
    owner = {}
    for o in options:
        for v in o.variables:
            owner.setdefault(v, o)
    own = {n.lstrip("-").lower() for o in options for n in o.names}
    out, seen = [], set()
    for m in re.finditer(rf'{COMPARE}\s*\(\s*(?:StrLower\()?(\w+)\)?\s*,\s*"([^"\s]+)"', text):
        o = owner.get(m[1])
        if (
            o is None
            or m[1] in ("option", "argv")
            or (o.names, m[2]) in seen
            or m[2] in ("./", "/")
        ):
            continue
        seen.add((o.names, m[2]))
        out.append((o, m[2], text.count("\n", 0, m.start()) + 1))
    # a value compared where it is read (`strcmp(pargv[0], "word")` in the option's own branch)
    lines = sorted(((o.line, o) for o in options if not o.letter), key=lambda x: x[0])
    for m in re.finditer(
        rf'{COMPARE}\s*\(\s*(?:pargv\[0\]|argv\[2\]|argv\[i\s*\+\s*1\])\s*,\s*"([^"\s]+)"', text
    ):
        line = text.count("\n", 0, m.start()) + 1
        before = [o for at, o in lines if at <= line]
        if (
            before
            and before[-1].takes
            and m[1].lower() not in own
            and (before[-1].names, m[1]) not in seen
        ):
            seen.add((before[-1].names, m[1]))
            out.append((before[-1], m[1], line))
    return out
