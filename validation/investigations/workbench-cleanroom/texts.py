# SPDX-License-Identifier: Apache-2.0
"""What a ``wb_command`` makes of XML, metadata, label tables and colour settings, one small file a question
(README.md): the official program's answers beside larmorx's clean room's. The rules marked "(observed)" in
``crates/larmorx-workbench/src/{xml,gifti,labels,palette}.rs`` come from here."""

import argparse
import re
import subprocess
import tempfile
from collections.abc import Iterator
from pathlib import Path

import numpy as np
from larmorx_validation.parity import workbench
from larmorx_validation.parity.workbench_files import DOCTYPE, array, gifti

Answer = tuple[int, tuple[str, ...], str]
NAME = "<MD><Name>Name</Name><Value>{}</Value></MD>"


def text(name: str = "ok") -> str:
    return gifti(array(np.arange(3.0))).replace(
        "<MetaData></MetaData>", f"<MetaData>{NAME.format(name)}</MetaData>"
    )


def palette(inside: str) -> str:
    whole = f'<PaletteColorMapping Version="1">{inside}</PaletteColorMapping>'
    return gifti(array(np.arange(3.0), names={"PaletteColorMapping": whole}))


def questions() -> Iterator[tuple[str, str]]:
    """What is asked, and the metric file that asks it."""
    for raw in ("a\r\nb", "a\rb", "<![CDATA[a\r\nb]]>", "&#13;a&#10;", "&nosuch;x", "&#0;", "&#xD800;", "&#x110000;", "&#1;", "a\x01b", "a\x00b",
                "a]]>b", "a<!-- c -->b", "a<?x y?>b", "a<![CDATA[]]>b", "&#65", "& a", "&a b;", "&#X41;", "&#;", "&;", "&amp;amp;", "a\ufffeb"):  # fmt: skip
        yield f"a name written as {raw!r}", text(raw)
    version, table = 'Version="1.0"', "<LabelTable/>"
    changes = {
        "an attribute twice, the second one wrong": (version, version + ' Version="7"'), "an attribute twice, the first one wrong": (version, 'Version="7" ' + version),
        "'<' in a value": (version, version + ' x="a<b"'), "an unknown reference in a value": (version, version + ' x="&nosuch;"'), "no blank between attributes": (version, version + 'x="1"'),
        "a blank after a tag's name": ("<Data>", "<Data >"), "a blank before an end tag's name": ("</Data>", "</ Data>"), "a blank inside '/>'": (table, "<LabelTable / >"),
        "an instruction named XML": (table, "<?XML y?>" + table), "an instruction without a blank": (table, "<?a?>" + table), "a comment with '--'": (table, "<!-- a -- b -->" + table),
        "CDATA between elements": (table, "<![CDATA[x]]>" + table), "CDATA before the root": ("<GIFTI", "<![CDATA[x]]><GIFTI"), "text between elements": (table, "x &amp; y" + table),
        "a declaration without a version": ('version="1.0" ', ""), "version 2.0": ('version="1.0"', 'version="2.0"'), "'<' in the declaration": ('version="1.0"', 'version="1<0"'), "'encoding' first": ('version="1.0" encoding="UTF-8"', 'encoding="UTF-8" version="1.0"'),
        "'standalone' of another word": ('encoding="UTF-8"', 'standalone="maybe"'), "an encoding nobody knows": ("UTF-8", "nosuch"), "UTF-16 that is none": ("UTF-8", "UTF-16"),
        "two document types": (DOCTYPE, DOCTYPE * 2), "a document type inside": (table, "<!DOCTYPE GIFTI>" + table), "PUBLIC with one text": ("SYSTEM", "PUBLIC"), "a prefix": (table, "<a:LabelTable/>"),
        "blanks before base64": ("<Data>", "<Data> "), "a line end behind base64": ("</Data>", "\n</Data>"), "a comment in base64": ("<Data>e", "<Data>e<!-- x -->"),
    }  # fmt: skip
    for what, (a, b) in changes.items():
        yield what, text().replace(a, b, 1)
    yield "a comment before the declaration", "<!-- x -->" + text()
    yield "text behind the root", text() + "x"
    for name, values in {
        "ThresholdNormalValues": ("1 2", "1 x", "x 1", "1 2 3", "1", "", "1,2", "1e40 1", "nan 1", "1 nan", "0x10 1", "1 2x"), "UserScaleValues": ("1 2 3", "1 x 3 4", "1 2 3 nan", "1 2 3 4 5"),
        "AutoScaleAbsolutePercentageValues": ("", "5", "1 x"), "DisplayZeroData": ("1", "TRUE", "t", "yes", " true "), "HistogramEnvelopeColor": ("NONE", "ORANGE", "aqua"), "HistogramNumberOfBuckets": ("x", "1.5", "-3"),
        "HistogramColor": ("RED", "x"), "InvertPalette": ("true", "false", "sideways"), "ThresholdType": ("THRESHOLD_TYPE_NORMAL",), "ScaleMode": ("", "x"), "PaletteName": ("<b>x</b>y",), "Unknown": ("1",),
    }.items():  # fmt: skip
        for value in values:
            yield f"{name} written as {value!r}", palette(f"<{name}>{value}</{name}>")
    yield (
        "a palette that is cut",
        palette("<PaletteName>a</PaletteName>").replace("</PaletteColorMapping>", ""),
    )


def ask(argv: list[str], env: dict[str, str], content: str) -> Answer:
    """The status, the messages' first lines, and the output's metadata."""
    with tempfile.TemporaryDirectory() as folder:
        (Path(folder) / "in.func.gii").write_bytes(content.encode())
        words = [
            "-metric-mask",
            "in.func.gii",
            "in.func.gii",
            "out.func.gii",
            "-disable-provenance",
        ]
        p = subprocess.run([*argv, *words], cwd=folder, env=env, capture_output=True, check=False)
        out = Path(folder) / "out.func.gii"
        written = out.read_bytes().decode("utf-8", "replace") if out.exists() else ""
    said = re.findall(
        r"^(SEVERE|WARNING|Info|ERROR): (.*)$", p.stderr.decode("utf-8", "replace"), re.M
    )
    # (the words after these are each program's own)
    own = r"(Failed to parse Palette XML:|NAME OF FILE:).*"
    messages = tuple(f"{level}: {re.sub(own, chr(92) + '1', what)}" for level, what in said)
    entries = written.partition("<DataArray")[2].partition("<Data>")[0]
    return p.returncode, messages, re.sub(r"\s+", " ", entries)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--all", action="store_true", help="every answer, not only where the two differ"
    )
    args = parser.parse_args()
    program, env = workbench.official()  # type: ignore[misc]
    larmorx = workbench.candidate(clean_room=True)
    if larmorx is None:
        raise SystemExit("no larmorx program")
    mine = {"PATH": env["PATH"], "LARMORX_UPSTREAM_DEFECTS": "reproduce"}
    asked = differ = 0
    for what, content in questions():
        a, b = ask([str(program)], env, content), ask(larmorx, mine, content)
        asked += 1
        differ += a != b
        if args.all or a != b:
            name = re.search(r"CDATA\[Name\]\]></Name> <Value><!\[CDATA\[(.*?)\]\]>", a[2])
            print(
                f"{'  ' if a == b else '* '}{what}: {a[0]} {list(a[1])} {name[1] if name else ''!r}"
            )
            if a != b:
                print(f"    larmorx: {b[0]} {list(b[1])}")
    print(f"{asked} questions, {differ} answers differ")


if __name__ == "__main__":
    main()
