# SPDX-License-Identifier: Apache-2.0
"""One table holds every address that larmorx fetches a file from (``crates/larmorx-core/src/assets/``):
an address in the code elsewhere is a file that ``larmorx fetch`` does not know, that no checksum guards and
that nobody sees go away. This test reads the main package's Rust and Python and fails on each web address
in a string that is neither the table's nor a name that is only written or read (an XML namespace, a page a
message points to), which :data:`NOT_FETCHED` lists."""

from __future__ import annotations

import io
import re
import tokenize
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TABLE = "crates/larmorx-core/src/assets/"

#: Addresses that no program asks: what file formats and reports carry in their text, and what messages tell a
#: person to read. Each is matched from its start.
NOT_FETCHED = (
    # names that file formats carry: GIFTI's, NRRD's, JNIfTI's, XML's
    "http://gifti.projects.nitrc.org/gifti.dtd",
    "http://www.nitrc.org/frs/download.php/115/gifti.dtd",
    "http://brainvis.wustl.edu/caret6/xml_schemas/",
    "http://www.w3.org/",
    "http://teem.sourceforge.net/nrrd/format.html",
    "http://json.org",
    "http://neurojson.org",
    # papers, manuals and pages that a message or a report points to
    "https://doi.org/",
    "http://dx.doi.org/",
    "http://reuter.mit.edu/papers/",
    "http://surfer.nmr.mgh.harvard.edu/fswiki/",
    "https://surfer.nmr.mgh.harvard.edu/fswiki/",
    "https://bids-standard.github.io/bids-validator/",
    "https://scikit-learn.org/",
    "https://www.cognitiveatlas.org/task/",
    "https://groups.google.com/g/",
    "https://pypi.org/project/",
    # larmorprepx's, until the table has their rows (2026-12-28): the HCP pipelines' files come by the one service already
    # (`larmorx._fetch.fetch`, size and SHA-256 beside each); TemplateFlow's address stands in a JSON file's words
    "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases",
    "https://templateflow.s3.amazonaws.com",
)

#: A page of a GitHub project (its front, a file as the site shows it, its issues, its releases): a file that
#: is fetched has another form (``raw``, ``archive``, ``releases/download``).
GITHUB_PAGE = re.compile(
    r"https://github\.com/[\w.-]+/[\w.-]+(/(blob/.*|issues(/\d+)?|releases)\.?)?$"
)

ADDRESS = re.compile(r"https?://[^\s\"'<>)\\`]*")


def rust_strings(text: str) -> list[str]:
    """The string literals of a Rust file: comments, characters and lifetimes left out."""
    pattern = re.compile(
        r"//[^\n]*"
        r"|/\*.*?\*/"
        r"|b?r(?P<h>#*)\"(?P<raw>.*?)\"(?P=h)"
        r"|b?\"(?P<plain>(?:\\.|[^\"\\])*)\""
        r"|'(?:\\.[^']*|[^\\'])'",
        re.S,
    )
    found = []
    for m in pattern.finditer(text):
        s = m["raw"] if m["raw"] is not None else m["plain"]
        if s is not None:
            # (a line that goes on: the backslash and the blanks after it)
            found.append(re.sub(r"\\\n\s*", "", s))
    return found


def python_strings(text: str) -> list[str]:
    """The string literals of a Python file that are values: docstrings and comments left out."""
    found = []
    before = tokenize.NEWLINE
    blank = (tokenize.NL, tokenize.COMMENT, tokenize.INDENT, tokenize.DEDENT, tokenize.ENCODING)
    middle = getattr(tokenize, "FSTRING_MIDDLE", None)
    for t in tokenize.generate_tokens(io.StringIO(text).readline):
        if t.type in blank:
            continue
        if (t.type == tokenize.STRING and before != tokenize.NEWLINE) or t.type == middle:
            found.append(t.string)
        before = t.type
    return found


def addresses() -> dict[str, list[str]]:
    """Each file of the main package with the addresses in its strings."""
    out = {}
    for path in sorted([*ROOT.glob("crates/*/src/**/*.rs"), *ROOT.glob("python/larmorx/**/*.py")]):
        name = path.relative_to(ROOT).as_posix()
        # (the unit tests at a Rust file's end, or in a file of their own, ask servers of their own)
        text = path.read_text(encoding="utf-8").split("\n#[cfg(test)]\nmod tests {")[0]
        if name.startswith(TABLE) or name.endswith("/tests.rs") or "://" not in text:
            continue
        strings = rust_strings(text) if path.suffix == ".rs" else python_strings(text)
        found = [a for s in strings for a in ADDRESS.findall(s) if len(a) > len("https://")]
        if found:
            out[name] = found
    return out


def test_every_address_is_in_the_table() -> None:
    wrong = [
        f"{name}: {address}"
        for name, found in addresses().items()
        for address in found
        if not address.startswith(NOT_FETCHED) and not GITHUB_PAGE.match(address)
    ]
    assert not wrong, (
        "addresses outside the table of the files larmorx fetches (put the file into "
        f"{TABLE}table.rs, or the address into NOT_FETCHED if nothing is fetched from it):\n"
        + "\n".join(wrong)
    )


def test_a_file_of_github_s_is_no_page() -> None:
    project = "https://github.com/a/b"
    assert all(GITHUB_PAGE.match(project + end) for end in ("", "/issues/3.", "/blob/main/x.md"))
    files = ("/raw/main/x", "/archive/v1.tar.gz", "/releases/download/v1/x")
    assert not any(GITHUB_PAGE.match(project + end) for end in files)


def test_the_reader_of_strings() -> None:
    rust = """// "http://a"\n/* "http://b" */ let c = '"'; let s = "http://c\\\n   /d"; r#"x "http://e" y"#"""
    assert rust_strings(rust) == ["http://c/d", 'x "http://e" y']
    python = (
        '"""http://a"""\nx = ["http://b", f"http://c/{x}"]  # http://d\ndef f():\n    "http://e"\n'
    )
    got = " ".join(python_strings(python))
    assert "http://b" in got and "http://c/" in got
    assert not any(a in got for a in ("http://a", "http://d", "http://e"))
