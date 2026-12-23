# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's macros that multiply or divide by an argument without parentheses, and the calls that give such an
argument more than one term or factor.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads FreeSurfer's source).

``V3_SCALAR_MUL(v, delta / len, v)`` computes ``(x * delta) / len``, not ``x * (delta / len)``: a port that reads the call
alone rounds otherwise. This lists every macro of that kind in the C and C++ files of a source tree and, for each, the calls
whose argument holds an operator outside parentheses.

    python -P validation/investigations/freesurfer-macro-args/list.py <freesurfer source> [<folder> ...]
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

DEFINE = re.compile(r"^[ \t]*#[ \t]*define[ \t]+(\w+)\(([^)]*)\)((?:.*\\\n)*.*)$", re.M)


def split(text: str) -> list[str]:
    """The arguments of a call: the text after its opening parenthesis up to the closing one, cut at its own commas."""
    out, depth, word = [], 0, ""
    for c in text:
        if c in "([{":
            depth += 1
        elif c in ")]}":
            if depth == 0:
                return [*out, word.strip()]
            depth -= 1
        if c == "," and depth == 0:
            out.append(word.strip())
            word = ""
        else:
            word += c
    return []


def bare(arg: str) -> bool:
    """Whether an operator stands outside parentheses and brackets."""
    depth = 0
    for i, c in enumerate(arg):
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif depth == 0 and i > 0 and c in "+-*/" and arg[i - 1 : i + 2].strip("->"):
            if arg[i : i + 2] == "->" or (c == ">" and arg[i - 1] == "-"):
                continue
            if re.match(r"[\w)\]. ]", arg[i - 1]):
                return True
    return False


def main() -> int:
    root = Path(sys.argv[1])
    folders = sys.argv[2:] or ["include", "utils", *sorted(p.name for p in root.glob("mri*"))]
    files = [
        p
        for d in folders
        for p in sorted((root / d).rglob("*"))
        if p.suffix in (".c", ".cpp", ".h")
    ]
    texts = {p: p.read_text(encoding="utf-8", errors="replace") for p in files}
    macros: dict[str, list[tuple[int, Path]]] = {}
    for p, text in texts.items():
        for name, params, body in DEFINE.findall(text):
            for k, a in enumerate(x.strip() for x in params.split(",")):
                if a and re.search(
                    rf"(?:[*/]\s*{a}\b(?!\s*[(\[.]|->))|(?:(?<![\w.>]){a}\s*[*/])", body
                ):
                    macros.setdefault(name, []).append((k, p))
    for name, places in sorted(macros.items()):
        calls = []
        for p, text in texts.items():
            for m in re.finditer(rf"\b{name}\s*\(", text):
                line = text.count("\n", 0, m.start()) + 1
                if re.search(r"#\s*define[^\n]*$", text[: m.start()].rsplit("\n", 1)[-1]):
                    continue
                args = split(text[m.end() :])
                for k in sorted({k for k, _ in places}):
                    if k < len(args) and bare(args[k]):
                        calls.append(
                            f"    {p.relative_to(root)}:{line}: argument {k + 1} = {args[k]}"
                        )
        where = ", ".join(sorted({str(p.relative_to(root)) for _, p in places}))
        print(f"{name} ({where}): {len(calls)} calls with a compound argument")
        print("\n".join(sorted(set(calls))[:60]) + ("\n" if calls else ""), end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
