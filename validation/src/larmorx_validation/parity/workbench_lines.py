# SPDX-License-Identifier: Apache-2.0
"""The command lines of the Workbench suites and the small files they run on (``workbench.py``).
Open to clean-room implementers: it holds nothing of Workbench's."""

from __future__ import annotations

import gzip
from pathlib import Path

import numpy as np

from larmorx_validation.parity.workbench import Command
from larmorx_validation.parity.workbench_files import (
    DOCTYPE,
    HEAD,
    array,
    ball,
    gifti,
    meta,
    nifti,
    surface,
    write,
)

N = 38
LEFT = {"AnatomicalStructurePrimary": "CortexLeft"}


def palette(**change: str) -> str:
    """A palette's XML with every setting away from its default; ``change``: other texts."""
    values = {
        "ScaleMode": "MODE_USER_SCALE", "AutoScalePercentageValues": "97.5 1 3 99", "AutoScaleAbsolutePercentageValues": "4 96.25",
        "UserScaleValues": "-1e3 -0.5 0.25 7", "PaletteName": "videen_style", "InterpolatePalette": "false", "InvertPalette": "POSITIVE_WITH_NEGATIVE",
        "DisplayPositiveData": "0", "DisplayZeroData": "T", "DisplayNegativeData": "FALSE", "ThresholdTest": "THRESHOLD_TEST_SHOW_ABOVE",
        "ThresholdType": "THRESHOLD_TYPE_FILE", "ThresholdFailureInGreen": "true", "ThresholdNormalValues": "-3 4", "ThresholdMappedValues": "1 2",
        "ThresholdMappedAvgAreaValues": "5 6", "ThresholdDataName": "a &amp;&lt; 'b'", "ThresholdRangeMode": "PALETTE_THRESHOLD_RANGE_MODE_UNLIMITED",
        "ThresholdLowHighLinked": "1", "ThresholdOutlineDrawingMode": "OUTLINE", "ThresholdOutlineDrawingColor": "TEAL", "HistogramRangeMode": "PALETTE_HISTOGRAM_RANGE_MATCH_PALETTE",
        "HistogramBarsVisible": "no", "HistogramEnvelopeVisible": "true", "HistogramBarsColor": "NAVY", "HistogramEnvelopeColor": "LIME",
        "HistogramEnvelopeLineWidthPercentage": "1.25", "HistogramNumberOfBuckets": "50", "NumericFormatMode": "SCIENTIFIC", "PrecisionDigits": "4",
        "NumericSubivisions": "3", "ColorBarValuesMode": "PERCENTILE", "ShowTickMarksSelected": "true",
    } | change  # fmt: skip
    return '<PaletteColorMapping Version="1">' + "".join(f"<{k}>{v}</{k}>" for k, v in values.items() if v != "-") + "</PaletteColorMapping>"  # fmt: skip


PALETTES = {
    "full": palette(),
    "old": palette(ThresholdType="THRESHOLD_TYPE_OFF", InvertPalette="true", HistogramColor="AQUA", HistogramBarsColor="-"),
    "separate": palette(InvertPalette="POSITIVE_NEGATIVE_SEPARATE NONE", ThresholdTest="THRESHOLD_TEST_SHOW_BELOW"),
    "invert": palette(InvertPalette="sideways"),
    "colour": palette(ThresholdOutlineDrawingColor="BEIGE", ThresholdOutlineDrawingMode="DOTTED"),
    "mapped": palette(ThresholdType="THRESHOLD_TYPE_MAPPED"),
    "short": palette(UserScaleValues="1 2 3"),
    "blank": palette(ThresholdNormalValues=" 1  2 "),
    "text": palette(ThresholdNormalValues="1 x", HistogramNumberOfBuckets="many", PrecisionDigits="2.5"),
    "one": palette(ThresholdNormalValues="1"),
    "none": palette(AutoScaleAbsolutePercentageValues="", PaletteName=""),
    "extra": palette(NewElement="7", ScaleMode="-"),
    "version": palette().replace('Version="1"', 'Version="2"'),
    "version-text": palette().replace('Version="1"', 'Version="one"'),
    "no-version": palette().replace(' Version="1"', ""),
    "cut": palette()[:900],
    "cut-tag": palette()[:907],
    "broken": palette().replace("</ScaleMode>", "</Scale>"),
    "root": "<Palette/>",
    "words": "no palette",
    "nested": palette(PaletteName="<b>x</b>y"),
    "nan": palette(UserScaleValues="nan 1 2 3"),
}  # fmt: skip

#: Files that are no valid GIFTI file, or hardly one: by what is wrong with them.
_ONE = array(np.arange(N), names={"Name": "one"})
_MARK = gifti(_ONE, entries=LEFT)
BROKEN: dict[str, str | bytes] = {
    "empty": "", "words": "hello\n", "blank": "  \n\n", "cut": _MARK[:-40], "cut-early": _MARK[:30], "cut-tag": _MARK[:150], "cut-data": _MARK[: _MARK.index("<Data>") + 20],
    "root": _MARK.replace("GIFTI", "GIFTY"), "version-2": gifti(_ONE, version="2"), "version-0": gifti(_ONE, version="0.5"), "version-text": gifti(_ONE, version="x"),
    "no-version": _MARK.replace(' Version="1.0"', ""), "version-1.0": gifti(_ONE, version=" 1.00 "), "version-nan": gifti(_ONE, version="nan"), "version-1.5e3": gifti(_ONE, version="1.5e3"),
    "tag-mismatch": _MARK.replace("</LabelTable>", "").replace("<LabelTable/>", "<LabelTable></Labels>"), "ampersand": _MARK.replace("CortexLeft", "]]>a & b<![CDATA["),
    "child": _MARK.replace("<LabelTable/>", "<Labels/>"), "child-meta": _MARK.replace("<MD>", "<ME>").replace("</MD>", "</ME>"), "child-md": _MARK.replace("Name>", "Nome>"),
    "child-name": _MARK.replace("<![CDATA[CortexLeft]]>", "<b>x</b>"), "child-data": _MARK.replace("<Data>", "<Data><b/>"), "child-array": _MARK.replace("<Data>", "<c/><Data>"),
    "child-label": _MARK.replace("<LabelTable/>", "<LabelTable><Label Key='1'><b/></Label></LabelTable>"), "child-table": _MARK.replace("<LabelTable/>", "<LabelTable><Lobel/></LabelTable>"),
    "label-no-key": _MARK.replace("<LabelTable/>", "<LabelTable><Label Red='1'>a</Label></LabelTable>"), "label-x": _MARK.replace("<LabelTable/>", "<LabelTable><Label Key='1' X='left'>a</Label></LabelTable>"),
    "no-intent": gifti(array(np.arange(N), drop="Intent")), "intent": gifti(array(np.arange(N), intent="SHOPE")), "no-type": gifti(array(np.arange(N), drop="DataType")),
    "type": gifti(array(np.arange(N), DataType="float")), "no-encoding": gifti(array(np.arange(N), drop="Encoding")), "encoding": gifti(array(np.arange(N), Encoding="Base32")),
    "no-endian": gifti(array(np.arange(N), drop="Endian")), "endian": gifti(array(np.arange(N), Endian="Middle")), "no-dims": gifti(array(np.arange(N), drop="Dimensionality")),
    "dims-text": gifti(array(np.arange(N), Dimensionality="one")), "dims-0": gifti(array(np.arange(N), Dimensionality="0")), "no-dim": gifti(array(np.arange(N), drop="Dim0")), "dim-text": gifti(array(np.arange(N), Dim0="many")),
    "dim-more": gifti(array(np.arange(N), Dim0="39")), "dim-less": gifti(array(np.arange(N), Dim0="37")), "dim-0": gifti(array(np.arange(N), Dim0="0")), "dim-minus": gifti(array(np.arange(N), Dim0="-38")),
    "no-order": gifti(array(np.arange(N), drop="ArrayIndexingOrder")), "order": gifti(array(np.arange(N), ArrayIndexingOrder="Any")), "offset-text": gifti(array(np.arange(N), Encoding="ExternalFileBinary", ExternalFileOffset="x")),
    "float64": gifti(array(np.arange(N), kind="f8")), "float64-ascii": gifti(array(np.arange(N), kind="f8", encoding="ASCII")), "int16": gifti(array(np.arange(N), kind="i2")),
    "base64-more": gifti(array(np.arange(N), encoding="Base64Binary", Dim0="30")), "base64-less": gifti(array(np.arange(N), encoding="Base64Binary", Dim0="50")), "base64-odd": gifti(array(np.arange(N), encoding="Base64Binary", data="AAAA*AAA")),
    "ascii-less": gifti(array(np.arange(N), encoding="ASCII", data="1 2 3")), "ascii-word": gifti(array(np.arange(N), encoding="ASCII", data="1 2 three" + " 4" * N)), "ascii-nan": gifti(array(np.arange(N), encoding="ASCII", data="nan " * N)),
    "gz-empty": gifti(array(np.arange(N), data="")), "gz-words": gifti(array(np.arange(N), data="hello")), "gz-raw": gifti(array(np.arange(N), data="AAAAAAAAAAAAAAAA")),
    "external-missing": gifti(array(np.arange(N), encoding="ExternalFileBinary", data="", ExternalFileName="nosuch.dat", ExternalFileOffset="0")),
    "external-short": gifti(array(np.arange(N), encoding="ExternalFileBinary", data="", ExternalFileName="values.dat", ExternalFileOffset="160")),
    "three-dims": gifti(array(np.arange(N * 6).reshape(N, 2, 3))), "three-dims-column": gifti(array(np.arange(N * 6).reshape(N, 2, 3), ArrayIndexingOrder="ColumnMajorOrder")),
    "rows": gifti(array(np.arange(N)), array(np.arange(N + 1))), "columns": gifti(array(np.arange(N * 2).reshape(N, 2)), array(np.arange(N))), "three-of-two": gifti(array(np.arange(N * 6).reshape(N, 2, 3)), array(np.arange(N))),
    "no-data": gifti(_ONE.replace("<Data>", "<!--").replace("</Data>", "-->")), "two-roots": _MARK + "<GIFTI/>", "pi-xml": _MARK.replace("<LabelTable/>", "<?xml version='1.0'?><LabelTable/>"),
    "xml-1.1": _MARK.replace('version="1.0" encoding', 'version="1.1" encoding'), "no-quotes": _MARK.replace('Version="1.0"', "Version=1.0"), "same-attribute": _MARK.replace('Version="1.0"', 'Version="1.0" Version="2.0"'),
    "standalone": _MARK.replace(' encoding="UTF-8"', ' standalone="maybe"'), "comment": _MARK.replace("<LabelTable/>", "<!-- a -- b --><LabelTable/>"), "lt": _MARK.replace("<LabelTable/>", "< LabelTable/>"),
    "binary": bytes(range(256)) * 3, "utf8-bad": _MARK.replace("CortexLeft", "Cort\x00ex").encode(), "koi8": _MARK.replace("UTF-8", "ISO-8859-9"),
    "cdata-end": _MARK.replace("<LabelTable/>", "]]><LabelTable/>"), "entity": _MARK.replace("<LabelTable/>", "&nosuch;<LabelTable/>"), "entity-char": _MARK.replace("<LabelTable/>", "&#xZ;<LabelTable/>"),
    "entity-loop": _MARK.replace(DOCTYPE, "<!DOCTYPE GIFTI [<!ENTITY a '&b;'><!ENTITY b '&a;'>]>").replace("<LabelTable/>", "&a;<LabelTable/>"),
    "doctype-cut": _MARK.replace(DOCTYPE, "<!DOCTYPE GIFTI SYSTEM>"), "doctype-word": _MARK.replace(DOCTYPE, "<!DOCTIPE GIFTI>"), "two-doctypes": _MARK.replace(DOCTYPE, DOCTYPE * 2),
}  # fmt: skip

_ENTITIES = (
    '<!DOCTYPE GIFTI [<!-- c --><?pi x?><!ELEMENT GIFTI (MetaData?,(A|B)*)><!ATTLIST GIFTI Version CDATA #REQUIRED x (a|b) "a">'
    '<!NOTATION n SYSTEM "n"><!ENTITY left "CortexLeft"><!ENTITY % p "<!ENTITY q \'Q&#38;&#x41;\'>">%p;<!ENTITY ext SYSTEM "ext.txt">]>'
)

#: Files that are read, each in its own way.
METRICS: dict[str, str | bytes] = {
    "plain": gifti(array(np.arange(N) - 5.5)), "ascii": gifti(array(np.arange(N) / 7, encoding="ASCII", names={"Name": "text"}), entries=LEFT), "base64": gifti(array(np.arange(N) / 7, encoding="Base64Binary")),
    "big": gifti(array(np.arange(N) / 7, big=True), array(np.arange(N) / 9, big=True, encoding="Base64Binary")), "ascii-big": gifti(array(np.arange(N) / 7, encoding="ASCII", Endian="BigEndian")),
    "int": gifti(array(np.arange(N) * 1000003, kind="i4", intent="SHAPE")), "byte": gifti(array(np.arange(N), kind="u1")), "int-ascii": gifti(array(np.arange(N) - 9, kind="i4", encoding="ASCII")), "byte-ascii": gifti(array(np.arange(N), kind="u1", encoding="ASCII", data="300 -1 " * 19)),
    "table": gifti(array(np.arange(N * 4).reshape(N, 4) / 3, names={"Name": "lost", "k": "v"}), entries=LEFT), "table-column": gifti(array(np.arange(N * 4).reshape(N, 4) / 3, column=True)), "table-ascii": gifti(array(np.arange(N * 3).reshape(N, 3), encoding="ASCII")),
    "square": gifti(array(np.arange(N * N).reshape(N, N) / 3, column=True)), "row": gifti(array(np.arange(N).reshape(1, N))), "ones": gifti(array(np.arange(N).reshape(N, 1)), array(np.arange(N).reshape(N, 1), column=True)),
    "external": gifti(array(np.arange(N), encoding="ExternalFileBinary", data="", ExternalFileName="values.dat", ExternalFileOffset="0"), array(np.arange(N), encoding="ExternalFileBinary", data="", ExternalFileName="./sub/../values.dat", ExternalFileOffset="8", Endian="BigEndian")),
    "labels": gifti(array(np.arange(N) % 4, kind="i4", intent="LABEL", names={"Name": "areas"}), labels="<LabelTable><Label Key='0' Red='1' Green='1' Blue='1' Alpha='0'>???</Label><Label Key='1' Red='0.1' Alpha='1'>V1</Label></LabelTable>", entries=LEFT),
    "labels-float": gifti(array(np.arange(N) - 7.9, intent="LABEL")), "special": gifti(array(np.where(np.arange(N) % 5, np.arange(N) - 9.0, np.nan)), array(np.where(np.arange(N) % 5, -np.inf, np.inf)), array(np.where(np.arange(N) % 5, 1e-42, -0.0)), array(np.where(np.arange(N) % 7, 3e38, -2.5e37))),
    "blanks": gifti(array(np.arange(N) / 7, data="\n  " + "\n".join(array(np.arange(N) / 7).split("<Data>")[1].split("</Data>")[0][i : i + 60] for i in range(0, 300, 60)) + "\n")), "blank-end": gifti(array(np.arange(N) / 7, encoding="Base64Binary", data=array(np.arange(N) / 7, encoding="Base64Binary").split("<Data>")[1].split("</Data>")[0] + "\n  ")),
    "no-head": gifti(array(np.arange(N)), head=""), "no-doctype": gifti(array(np.arange(N)), head=HEAD), "mark": b"\xef\xbb\xbf" + gifti(array(np.arange(N)), entries={"n": "é€"}).encode(), "utf16": gifti(array(np.arange(N)), entries={"n": "é€𝄞"}, head='<?xml version="1.0" encoding="UTF-16"?>').encode("utf-16"),
    "utf16-le": gifti(array(np.arange(N)), head='<?xml version="1.0"?>', entries=LEFT).encode("utf-16-le"), "latin1": gifti(array(np.arange(N), names={"Name": "é"}), head='<?xml version="1.0" encoding="ISO-8859-1"?>').encode("latin-1"), "crlf": gifti(array(np.arange(N), names={"Name": "a\nb"}), entries=LEFT).replace("\n", "\r\n"),
    "entities": gifti(array(np.arange(N), names={}), head=HEAD + _ENTITIES).replace("<LabelTable/>", "<MetaData><MD><Name>AnatomicalStructurePrimary</Name><Value>&left;</Value></MD><MD><Name>x&lt;y</Name><Value>&q; &#65;&#x1D11E; &amp;&quot;&apos;&gt;</Value></MD></MetaData><LabelTable/>"),
    "names": gifti(*[array(np.arange(N) + k, names={"Name": n}) for k, n in enumerate(["b", "", "a", "3", "-1", "b", " 2", "x y"])], entries=LEFT), "unicode": gifti(array(np.arange(N), names={"Name": "épaisseur"}), array(np.arange(N), names={"Name": "tab\tand \x7f"})),
    "cdata": gifti(array(np.arange(N), names={}), entries=LEFT).replace("<Data>", "<Data>").replace("<MetaData></MetaData>", "<MetaData><MD><Name>Name</Name><Value>a]]&gt;b</Value></MD></MetaData>"),
    "structure": gifti(array(np.arange(N)), entries={"AnatomicalStructurePrimary": "CORTEX_LEFT"}), "structure-other": gifti(array(np.arange(N)), entries={"AnatomicalStructurePrimary": "HippocampusDentateRight", "Provenance": "made by hand", "Other": "x"}),
    "parent": gifti(array(np.arange(N)), entries={"Provenance": "tool -a 'b' <c>", "ParentProvenance": "older"}), "comments": gifti(array(np.arange(N), extra="<!-- here -->"), entries=LEFT, tail="<!-- end -->\n<?end?>\n").replace("<LabelTable/>", "<!-- a - b --><?pi some text?><LabelTable/>"),
    "empty-tags": gifti(array(np.arange(N))).replace("<MetaData></MetaData>", "<MetaData/>"), "md-half": gifti(array(np.arange(N))).replace("<MetaData></MetaData>", "<MetaData><MD><Name>a</Name></MD><MD><Value>b</Value><Name>c</Name></MD></MetaData>"), "matrix": gifti(array(np.arange(N), extra="<CoordinateSystemTransformMatrix><DataSpace>x</DataSpace></CoordinateSystemTransformMatrix>")),
    "zero-arrays": gifti(entries=LEFT), "zero-rows": gifti(array(np.zeros(0), encoding="ASCII", data="")), "zero-rows-2": gifti(array(np.zeros(0), encoding="ASCII", data=""), array(np.zeros(0), encoding="ASCII", data="")), "long": gifti(array(np.arange(N))).replace("<LabelTable/>", "<LabelTable/>" + " " * 3000),
    "nul": gifti(array(np.arange(N))).replace("<MetaData></MetaData>", "<MetaData><MD><Name>Name</Name><Value>ab&#0;cd</Value></MD></MetaData>", 2),
}  # fmt: skip


#: A label table's hierarchy, as XML in a file's metadata: read ones and wrong ones.
_ITEMS = '<Item Name="A &amp; B"><Info><InfoItem Key="k" Value="v"/><InfoItem Key="k" Value="w &lt;"/><InfoItem Key="z" Value=""/></Info><Item Name="V1"/><Item Name="V2"><Item Name="deep"/></Item></Item><Item Name="last"></Item>'
HIERARCHIES: dict[str, str] = {
    "full": f'<?xml version="1.0"?>\n<CaretHierarchy Version="1">{_ITEMS}</CaretHierarchy>', "none": '<CaretHierarchy Version="1"/>', "version": '<CaretHierarchy Version="2"/>', "no-version": "<CaretHierarchy/>", "twice": f'<CaretHierarchy Version="1">{_ITEMS}{_ITEMS}</CaretHierarchy>', "unnamed": '<CaretHierarchy Version="1"><Item/></CaretHierarchy>',
    "no-root": '<Item Name="x"/>', "root-again": '<CaretHierarchy Version="1"><CaretHierarchy Version="1"/></CaretHierarchy>', "other": '<CaretHierarchy Version="1"><Itam/></CaretHierarchy>', "info": '<CaretHierarchy Version="1"><Info/></CaretHierarchy>', "info-other": '<CaretHierarchy Version="1"><Item Name="x"><Info><b/></Info></Item></CaretHierarchy>', "info-late": '<CaretHierarchy Version="1"><Item Name="x"><Item Name="y"/><Info><InfoItem Key="a" Value="b"/></Info></Item></CaretHierarchy>',
    "empty": "", "blank": "  ", "words": "a hierarchy", "cut": f'<CaretHierarchy Version="1">{_ITEMS}', "cut-tag": '<CaretHierarchy Version="1"><Item Name="x', "mismatch": '<CaretHierarchy Version="1"><Item Name="x"></Itom></CaretHierarchy>', "after": '<CaretHierarchy Version="1"/><more/>', "after-text": '<CaretHierarchy Version="1"/>more', "text": '<CaretHierarchy Version="1">a<!-- b --><Item Name="x">c</Item><?d e?></CaretHierarchy>\n', "same": '<CaretHierarchy Version="1" Version="1"/>',
}  # fmt: skip
HIERARCHY_FILES: dict[str, str] = {
    f"hierarchy-{k}": gifti(array(np.arange(N) % 3, kind="i4", intent="LABEL"), entries={"CaretHierarchy": h, "x": "y"}, labels="<LabelTable><Label Key='1'>V1</Label></LabelTable>")
    for k, h in HIERARCHIES.items()
}  # fmt: skip


def metric_files(where: Path) -> None:
    """The metric files of every suite that takes one."""
    rng = np.random.default_rng(7)
    v = rng.normal(size=(3, N))
    write(where, {
        "in.func.gii": gifti(*[array(x, intent="SHAPE", names={"Name": n}) for x, n in zip(v, ["one", "two", "three"], strict=True)], entries=LEFT),
        "roi.shape.gii": gifti(array(rng.random(N) > 0.4, intent="SHAPE")), "roi2.func.gii": gifti(array(np.where(rng.random(N) > 0.5, 1e-30, -1)), array(np.ones(N))),
        "small.func.gii": gifti(array(np.arange(N - 1))), "readonly.func.gii": "kept", "closed.func.gii": _MARK, "dir/x": "", "values.dat": (np.arange(2 * N) / 3).astype("<f4").tobytes(),
        "a b.func.gii": gifti(array(v[0])), "caf\u00e9.func.gii": gifti(array(v[1])), "cafe\u0301 2.func.gii": gifti(array(v[1])), "dash\u2013ed.func.gii": gifti(array(v[2])), "-minus.func.gii": gifti(array(v[2])), "it's.func.gii": gifti(array(v[0])),
        **{f"m/{k}.func.gii": c for k, c in (METRICS | HIERARCHY_FILES).items()}, **{f"bad/{k}.func.gii": c for k, c in BROKEN.items()},
        **{f"p/{k}.func.gii": gifti(array(v[0], names={"Name": k}).replace("</MetaData>", f"<MD><Name>PaletteColorMapping</Name><Value><![CDATA[{p}]]></Value></MD></MetaData>", 1)) for k, p in PALETTES.items()},
    })  # fmt: skip
    (where / "bad/values.dat").write_bytes((where / "values.dat").read_bytes())
    (where / "m/values.dat").write_bytes((where / "values.dat").read_bytes())


def mutated(rng: np.random.Generator, text: bytes) -> bytes:
    """A file with a few of its bytes changed, taken out, doubled or put elsewhere."""
    b = bytearray(text)
    for _ in range(int(rng.integers(1, 4))):
        i = int(rng.integers(0, len(b)))
        n = int(rng.integers(1, 12))
        how = rng.integers(0, 6)
        if how == 0:
            b[i] = int(rng.choice(list(b"<>&;/?!-[]='\" \n\tAx0.\xe9")))
        elif how == 1:
            del b[i : i + n]
        elif how == 2:
            b[i:i] = b[i : i + n]
        elif how == 3:
            b[i:i] = bytes(rng.choice(list(b"<>&;/?!-[]='\" \nAx0"), n).tolist())
        elif how == 4:
            j = int(rng.integers(0, len(b)))
            b[j:j] = b[i : i + 5 * n]
        else:
            b[i:i] = str(rng.choice(["<!--", "-->", "<![CDATA[", "]]>", "<?x y?>", "&amp;", "&#66;", "</", "/>", "<a>", "</a>", "<!DOCTYPE x>", "&left;"])).encode()  # fmt: skip
    return bytes(b)


IN, OUT = "in.func.gii", "out.func.gii"
MASK: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's call, the option, its places", [
        f"{IN} roi.shape.gii {OUT}", f"{IN} roi.shape.gii {OUT} -column 2", f"{IN} roi.shape.gii {OUT} -column two", f"-column three {IN} roi.shape.gii {OUT}", f"{IN} -column 1 roi.shape.gii {OUT}", f"{IN} roi.shape.gii -column 1 {OUT}",
        f"{IN} roi2.func.gii {OUT}", f"{IN} {IN} {OUT}", f"{IN} roi.shape.gii {IN}", f"{IN} roi.shape.gii roi.shape.gii", "<DIR>/in.func.gii <DIR>/roi.shape.gii <DIR>/dir/out.func.gii", f"{IN} roi.shape.gii dir/../o.shape.gii",
        f"{IN} m/zero-arrays.func.gii {OUT}", f"m/zero-arrays.func.gii m/zero-arrays.func.gii {OUT}", f"m/zero-rows.func.gii m/zero-rows.func.gii {OUT}", f"m/zero-rows-2.func.gii m/zero-rows.func.gii {OUT} -column 2"]),
    "column": ("the column's number or name", [
        *[f"m/names.func.gii roi.shape.gii {OUT} -column {c}" for c in ("b", "a", "''", "3", "-1", "' 2'", "'x y'", "8", "9", "0", "+4", "2.0", "'#2'", "B", "99999999999", "'\u22121'")]]),
    "arguments": ("wrong arguments", [
        "", IN, f"{IN} roi.shape.gii", f"{IN} roi.shape.gii {OUT} extra", f"{IN} roi.shape.gii {OUT} -col 1", f"{IN} roi.shape.gii {OUT} -column", f"{IN} roi.shape.gii {OUT} -column 1 -column 2", f"-x {IN} roi.shape.gii {OUT}", f"{IN} -x roi.shape.gii {OUT}",
        f"{IN} roi.shape.gii -out", f"-minus.func.gii roi.shape.gii {OUT}", f"./-minus.func.gii roi.shape.gii {OUT}", f"'' roi.shape.gii {OUT}", f"{IN} roi.shape.gii ''", f"{IN} roi.shape.gii {OUT} -column 7", f"{IN} roi.shape.gii {OUT} -column none", f"small.func.gii roi.shape.gii {OUT}"]),
    "files": ("missing, closed and wrong files", [
        f"nosuch.func.gii roi.shape.gii {OUT}", f"dir/nosuch.func.gii roi.shape.gii {OUT}", f"dir roi.shape.gii {OUT}", f"closed.func.gii roi.shape.gii {OUT}", f"{IN} nosuch.gii {OUT}", f"{IN} roi.shape.gii readonly.func.gii", f"{IN} roi.shape.gii dir", f"{IN} roi.shape.gii nosuch/{OUT}", f"/nosuch roi.shape.gii {OUT}",
        f"{IN} roi.shape.gii out.gii", f"{IN} roi.shape.gii out.label.gii", f"{IN} roi.shape.gii out", f"nosuch.func.gii {IN} {IN} extra"]),
    "names": ("file names with blanks, quotes, accents and dashes", [
        "'a b.func.gii' roi.shape.gii 'o ut.func.gii'", "\"it's.func.gii\" roi.shape.gii \"o't.func.gii\"", f"caf\u00e9.func.gii roi.shape.gii {OUT}", f"{IN} roi.shape.gii sorti\u00e9.func.gii", f"{IN} roi.shape.gii out.func.gii\u00e9", f"{IN} roi.shape.gii caf\u00e9.func.gii",
        f"'cafe\u0301 2.func.gii' roi.shape.gii {OUT}", f"dash\u2013ed.func.gii roi.shape.gii {OUT}", f"{IN} roi.shape.gii o\u2013ut.func.gii", f"{IN} roi.shape.gii {OUT} \u2013column 1", f"{IN} roi.shape.gii {OUT} -column \u2013x", f"{IN} roi.shape.gii 'o$u(t).func.gii'"]),
    "metrics": ("metric files of every encoding, type and shape", [f"m/{k}.func.gii {'roi.shape.gii' if k not in ('row', 'zero-arrays', 'zero-rows', 'zero-rows-2') else f'm/{k}.func.gii'} {OUT}" for k in METRICS]),
    "masks": ("the same as masks", [f"{IN} m/{k}.func.gii {OUT}" for k in ("ascii", "big", "int", "table", "labels", "special", "square", "external", "entities", "row")]),
    "palettes": ("the colour settings of the input", [f"p/{k}.func.gii roi.shape.gii {OUT}" for k in PALETTES]),
    "hierarchy": ("a hierarchy of labels in the metadata", [f"m/{k}.func.gii roi.shape.gii {OUT}" for k in HIERARCHY_FILES]),
    "broken": ("files that are no GIFTI file", [f"bad/{k}.func.gii roi.shape.gii {OUT}" for k in BROKEN]),
    "information": ("wb_command's own texts and the completion hints", [
        "!", "!-help", "!-arguments-help", "!-global-options", "!-cifti-help", "!-gifti-help", "!-volume-help", "!-parallel-help", "!-help more", "!-logging OFF", "!-logging", "!-metric-mask", "!-metric-mas", "!-metric-mask -disable-provenance", "!–metric-mask", "!-métric", "!-nosuch", "!-nosuch x", "!metric-mask",
        "!-completion -metric-mask", "!-completion -metric-mask a", "!-completion -metric-mask a b", "!-completion -metric-mask a b c", "!-completion -metric-mask -column", "!-completion -metric-mask -column 1", "!-completion -metric-mask a b c -column", "!-completion -metric-mask a b c -column 1", "!-completion -metric-mask a b c d", "!-completion -metric-mask a -x", "!-completion -metric-mask a b c -x",
        "!-completion -noextglob -metric-mask", "!-completion -logging", "!-completion -metric-mask a -simd", "!-completion -nifti-output-range 1", "!-completion -cifti-output-datatype", "!-completion -nosuch", "!-completion -surface-apply-affine a b c -flirt", "!-completion -surface-apply-affine a b -flirt x y", "!-completion -noextglob -surface-apply-affine a"]),
    "global": ("wb_command's own options", [
        f"-disable-provenance {IN} roi.shape.gii {OUT}", f"{IN} roi.shape.gii {OUT} -disable-provenance", f"!-disable-provenance -metric-mask {IN} roi.shape.gii {OUT}", f"m/parent.func.gii m/structure-other.func.gii {OUT}", f"m/parent.func.gii m/structure-other.func.gii {OUT} -disable-provenance",
        *[f"{IN} roi.shape.gii out.gii -logging {x}" for x in ("OFF", "SEVERE", "WARNING", "INFO", "ALLES", "")], f"{IN} roi.shape.gii out.gii -logging OFF -logging INFO", "p/mapped.func.gii roi.shape.gii out.gii -logging SEVERE", f"{IN} roi.shape.gii {OUT} -logging",
        f"{IN} roi.shape.gii {OUT} -simd NAIVE", f"{IN} roi.shape.gii {OUT} -simd BEST", f"{IN} roi.shape.gii {OUT} -nifti-output-datatype INT8", f"{IN} roi.shape.gii {OUT} -nifti-output-datatype int8", f"{IN} roi.shape.gii {OUT} -nifti-output-range 0 1", f"{IN} roi.shape.gii {OUT} -nifti-output-range 0", f"{IN} roi.shape.gii {OUT} -nifti-output-range 0 x",
        f"{IN} roi.shape.gii {OUT} -cifti-output-datatype FLOAT", f"{IN} roi.shape.gii {OUT} -cifti-output-range a 1", f"{IN} roi.shape.gii {OUT} -cifti-read-memory", f"{IN} roi.shape.gii {OUT} \u2013disable-provenance"]),
}  # fmt: skip


def draw_mask(rng: np.random.Generator, where: Path) -> str:
    """A mask command with a file changed at random, or with two files made at random."""
    if rng.random() < 0.7:
        name = str(
            rng.choice(
                ["plain", "entities", "comments", "labels", "ascii", "names", "table", "matrix"]
            )
        )
        write(
            where,
            {"drawn.func.gii": mutated(rng, METRICS[name].encode()), "roi.gii": METRICS["plain"]},
        )  # type: ignore[union-attr]
        return "drawn.func.gii roi.gii out.func.gii"
    n, columns = int(rng.integers(1, 400)), int(rng.integers(1, 5))
    values = rng.normal(size=(columns, n)) * 10.0 ** rng.integers(-30, 30, (columns, 1))
    values[rng.random((columns, n)) < 0.1] = rng.choice([0.0, -0.0, np.nan, np.inf, -np.inf])
    encodings = ["ASCII", "Base64Binary", "GZipBase64Binary"] if np.isfinite(values).all() else ["Base64Binary", "GZipBase64Binary"]  # fmt: skip
    arrays = [
        array(v, encoding=str(rng.choice(encodings)), big=False, names={"Name": f"c{k % 3}"})
        for k, v in enumerate(values)
    ]
    name = (
        "drawn-base64.func.gii" if any('="Base64Binary' in a for a in arrays) else "drawn.func.gii"
    )
    write(where, {name: gifti(*arrays, entries=LEFT), "roi.gii": gifti(array(rng.integers(-1, 2, n), kind=str(rng.choice(["f4", "i4", "f4"]))))})  # fmt: skip
    column = rng.choice(
        ["", f"-column {rng.integers(0, columns + 2)}", f"-column c{rng.integers(0, 3)}"]
    )
    return f"{name} roi.gii out.func.gii {column}"


POINTS, TRIANGLES = ball(2)
POINTS = POINTS * [40, 60, 50] + [-30, 5, 12]
_BAD_TRIANGLE = TRIANGLES.copy()
_BAD_TRIANGLE[3, 1] = 99
_MINUS_TRIANGLE = TRIANGLES.copy()
_MINUS_TRIANGLE[5, 2] = -1
_TWICE = TRIANGLES.copy()
_TWICE[4] = [2, 7, 2]
_NAN_TRIANGLE = TRIANGLES.astype(float)
_NAN_TRIANGLE[2, 0] = np.nan
_COORD = array(POINTS, intent="POINTSET")
_TRI = array(TRIANGLES, intent="TRIANGLE", kind="i4")
SURFACES: dict[str, str] = {
    "plain": surface(POINTS, TRIANGLES), "bare": gifti(_COORD, _TRI), "swapped": gifti(_TRI, _COORD), "meta": surface(POINTS, TRIANGLES, entries={"UserName": "x", "AnatomicalStructurePrimary": "Nowhere", "Provenance": "by hand"}, first={"names": {"AnatomicalStructurePrimary": "CortexRight", "Name": "pial", "a": "b"}}, second={"names": {"ClosedSurface": "Yes"}}),
    "ascii": surface(POINTS, TRIANGLES, first={"encoding": "ASCII"}, second={"encoding": "ASCII"}), "ascii-big": surface(POINTS, TRIANGLES, first={"encoding": "ASCII", "Endian": "BigEndian"}, second={"encoding": "ASCII", "Endian": "BigEndian"}), "big": surface(POINTS, TRIANGLES, first={"big": True}, second={"big": True, "encoding": "Base64Binary"}),
    "column": surface(POINTS, TRIANGLES, first={"column": True}, second={"column": True}), "double": surface(POINTS, TRIANGLES, first={"kind": "f8"}), "double-ascii": surface(POINTS, TRIANGLES, first={"kind": "f8", "encoding": "ASCII"}), "int-points": surface(np.rint(POINTS), TRIANGLES, first={"kind": "i4"}), "float-triangles": surface(POINTS, TRIANGLES, second={"kind": "f4"}), "byte-triangles": surface(POINTS, TRIANGLES, second={"kind": "u1"}),
    "nan-triangles": surface(POINTS, _NAN_TRIANGLE, second={"kind": "f4"}), "bad-triangle": surface(POINTS, _BAD_TRIANGLE), "minus-triangle": surface(POINTS, _MINUS_TRIANGLE), "twice": surface(POINTS, _TWICE), "one-array": gifti(_COORD), "three-arrays": gifti(_COORD, _TRI, array(np.arange(len(POINTS)))), "two-points": gifti(_COORD, _COORD), "two-triangles": gifti(_TRI, _TRI), "metric": METRICS["plain"],
    "flat": surface(POINTS[:, :2], TRIANGLES), "no-triangles": surface(POINTS, TRIANGLES[:0], second={"encoding": "ASCII"}), "labels": surface(POINTS, TRIANGLES, labels="<LabelTable><Label Key='3' Red='.5' Green='1e-7' Blue='-0' Alpha='1'>x</Label><Label Key='1'>é</Label><Label Key='0' Alpha='0'>unknown</Label><Label Index='7'>x</Label><Label Key='a' Alpha='0'>Unknown</Label></LabelTable>"),
    "nan-points": surface(np.where(np.arange(POINTS.size).reshape(POINTS.shape) % 11, POINTS, np.nan), TRIANGLES), "far": surface(POINTS * 1e36, TRIANGLES), "loose": surface(np.vstack([POINTS, [[1, 2, 3]]]), TRIANGLES), "accent": surface(POINTS, TRIANGLES, entries={"Unité": "Å ]]", "x": "1"}),
}  # fmt: skip
SURFACES |= {f"hierarchy-{k}": surface(POINTS, TRIANGLES, entries={"CaretHierarchy": h, "A": "b"}, labels="<LabelTable><Label Key='1'>V1</Label></LabelTable>") for k, h in HIERARCHIES.items()}  # fmt: skip
AFFINES: dict[str, str] = {
    "world": "0.9 0.1 -0.02 3\n-0.1 1.05 0.03 -7.5\n0.01 0.02 0.97 1e1\n0 0 0 1\n", "identity": "1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n", "three": "1 0 0 5 0 1 0 6 0 0 1 7", "fourth": "1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 2\n", "fourth-short": "1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0\n", "fourth-words": "1 0 0 0\n0 1 0 0\n0 0 1 0\nend\n", "fourth-half": "1 0 0 0\n0 1 0 0\n0 0 1 0\n0 end\n",
    "words": "an affine\n", "short": "1 0 0 0\n0 1 0 0\n0 0 1\n", "empty": "", "nan": "nan 0 0 0\n0 1 0 0\n0 0 1 0\n", "odd": "+1.  .5e0 -0 0x1 0 1 0 0 0 0 1 0", "glued": "1.5.5 0 0 0 1 0 0 0 0 1 0 0", "large": "1e39 0 0 0\n0 1 0 0\n0 0 1 0\n", "singular": "0 0 0 0\n0 0 0 0\n0 0 0 0\n", "more": "1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n5 6 7\n",
}  # fmt: skip
_RAS = np.array([[2, 0.1, 0, -40], [-0.1, 2, 0, -60], [0, 0, 3, -50], [0, 0, 0, 1.0]])
_LAS = _RAS * [[-1], [1], [1], [1]]
_SIZES = (2.0025, 2.0025, 3.0)
VOLUMES: dict[str, bytes] = {
    "ras.nii": nifti((40, 60, 35), sform=_RAS, sizes=_SIZES, data=False) + bytes(40 * 60 * 35 * 4), "ras.nii.gz": gzip.compress(nifti((40, 60, 35), sform=_RAS, sizes=_SIZES, data=False), mtime=0), "las.nii.gz": gzip.compress(nifti((40, 60, 35), sform=_LAS, sizes=_SIZES, data=False), mtime=0),
    "plumb.nii.gz": gzip.compress(nifti((9, 9, 9), sform=np.diag([-1.5, 1.5, 2, 1]), sizes=(1.5, 1.5, 2), data=False), mtime=0), "nifti2.nii.gz": gzip.compress(nifti((40, 60, 35), sform=_LAS, sizes=_SIZES, version=2, data=False), mtime=0), "big.nii.gz": gzip.compress(nifti((40, 60, 35), sform=_RAS, sizes=_SIZES, big=True, data=False), mtime=0), "big2.nii.gz": gzip.compress(nifti((4, 6, 5), sform=_RAS, sizes=_SIZES, big=True, version=2, data=False), mtime=0),
    "qform.nii.gz": gzip.compress(nifti((40, 60, 35), qform=(0.1, -0.2, 0.3, 5, 6, 7), sizes=(1.1, 1.2, 1.3), data=False), mtime=0), "qform-left.nii.gz": gzip.compress(nifti((40, 60, 35), qform=(0, 1, 0, 5, 6, 7), sizes=(1, 1, 2), qfac=-1.0, data=False), mtime=0), "both.nii.gz": gzip.compress(nifti((9, 9, 9), qform=(0, 0, 0, 1, 2, 3), sform=_LAS, sizes=(1, 1, 1), data=False), mtime=0),
    "qform-long.nii.gz": gzip.compress(nifti((9, 9, 9), qform=(0.9, 0.9, 0.9, 1, 2, 3), data=False), mtime=0), "qform-one.nii.gz": gzip.compress(nifti((9, 9, 9), qform=(0.8, 0.6, 0.05, 1, 2, 3), data=False), mtime=0), "none.nii.gz": gzip.compress(nifti((9, 9, 9), sizes=(1, 2, 3), data=False), mtime=0), "mismatch.nii.gz": gzip.compress(nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), sizes=(1, 1, 1.5), data=False), mtime=0), "nearly.nii.gz": gzip.compress(nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), sizes=(1, 1.00001, 1), data=False), mtime=0),
    "metres.nii.gz": gzip.compress(nifti((9, 9, 9), sform=np.diag([0.001, 0.001, 0.002, 1]), sizes=(0.001, 0.001, 0.002), units=1, data=False), mtime=0), "microns.nii.gz": gzip.compress(nifti((9, 9, 9), sform=np.diag([500, 500, 500, 1.0]), sizes=(500, 500, 500), units=3, data=False), mtime=0), "no-units.nii.gz": gzip.compress(nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), units=0, data=False), mtime=0), "units-5.nii.gz": gzip.compress(nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), units=5, data=False), mtime=0),
    "flat.nii.gz": gzip.compress(nifti((9, 9), sform=np.diag([1, 1, 1.0, 1]), data=False), mtime=0), "four.nii.gz": gzip.compress(nifti((9, 9, 9, 3), sform=np.diag([1, 1, 1.0, 1]), data=False), mtime=0), "plain-named.nii.gz": nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), data=False), "cut.nii": nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]))[:900], "cut-header.nii": nifti((9, 9, 9))[:200], "cut-header.nii.gz": gzip.compress(nifti((9, 9, 9))[:200], mtime=0), "cut-gz.nii.gz": gzip.compress(nifti((9, 9, 9), extension=bytes(np.random.default_rng(1).integers(0, 256, 4096).tolist())), mtime=0)[:300],
    "extension.nii": nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), extension=b"\x20\0\0\0\x06\0\0\0" + b"x" * 24), "extension-odd.nii": nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), extension=b"\xff\0\0\0\x06\0\0\0" + b"x" * 24), "extension-2.nii": nifti((9, 9, 9), version=2, sform=np.diag([1, 1, 1.0, 1]), extension=b"\x20\0\0\0\x06\0\0\0" + b"x" * 24),
    "offset-348.nii": nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), offset=348), "offset-350.nii": nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), offset=350.5), "offset-0.nii": nifti((9, 9, 9), offset=0), "offset-2.nii": nifti((9, 9, 9), version=2, offset=352), "bitpix.nii": nifti((9, 9, 9), sform=np.diag([1, 1, 1.0, 1]), bitpix=16), "type-0.nii": nifti((9, 9, 9), datatype=0), "type-1.nii": nifti((9, 9, 9), datatype=1, bitpix=1), "rgb.nii": nifti((9, 9, 9), datatype=128, bitpix=24, sform=np.diag([1, 1, 1.0, 1])), "complex.nii": nifti((9, 9, 9), datatype=32, bitpix=64, sform=np.diag([1, 1, 1.0, 1])),
    "magic.nii": nifti((9, 9, 9), magic=b"ni1\0"), "magic-2.nii": nifti((9, 9, 9), version=2, magic=b"n+2\0\r\n\n\n"), "dim-0.nii": nifti((9, 9, 9), dim0=0), "dim-8.nii": nifti((9, 9, 9), dim0=8), "dim-minus.nii": nifti((9, 0, 9)), "words.nii": b"hello " * 100, "short.nii": b"hello", "empty.nii": b"", "words.nii.gz": b"hello " * 100,
}  # fmt: skip


def surface_files(where: Path) -> None:
    """The surfaces, affines and volumes of ``-surface-apply-affine``."""
    write(where, {f"s/{k}.surf.gii": c for k, c in SURFACES.items()})
    write(
        where,
        {f"a/{k}.txt": c for k, c in AFFINES.items()} | {f"v/{k}": c for k, c in VOLUMES.items()},
    )
    write(where, {"dir/x": "", "readonly.surf.gii": "kept", "a/world 2.txt": AFFINES["world"], "v/dir.nii/x": "", "a/closed.txt": AFFINES["world"], "a/\u00e9.txt": AFFINES["world"]})  # fmt: skip


S, W, SURF = "s/plain.surf.gii", "a/world.txt", "out.surf.gii"
AFFINE: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's calls", [f"{S} {W} {SURF}", f"{S} {W} {S}", f"{S} a/identity.txt {SURF}", f"{S} {W} out.gii", f"{S} {W} dir/{SURF}", f"<DIR>/{S} <DIR>/{W} <DIR>/{SURF}", f"{S} 'a/world 2.txt' {SURF}", f"{S} a/\u00e9.txt {SURF}"]),
    "surfaces": ("surface files of every kind", [f"s/{k}.surf.gii {W} {SURF}" for k in SURFACES]),
    "affines": ("affine files of every kind", [f"{S} a/{k}.txt {SURF}" for k in AFFINES]),
    "arguments": ("wrong arguments and files", ["", S, f"{S} {W}", f"{S} {W} {SURF} more", f"{S} {W} {SURF} -flirt", f"{S} {W} {SURF} -flirt v/ras.nii", f"{S} {W} {SURF} -flirt v/ras.nii v/las.nii.gz x", f"{S} {W} {SURF} -x", f"-x {S} {W} {SURF}", f"{S} -x {SURF}", f"{S} {W} -x", f"nosuch.gii {W} {SURF}", f"{S} nosuch.txt {SURF}", f"{S} dir {SURF}", f"{S} a/closed.txt {SURF}", f"{S} '' {SURF}", f"{S} {W} readonly.surf.gii", f"{S} {W} dir", f"nosuch.gii nosuch.txt {SURF}"]),
    "flirt": ("FLIRT's matrices", [f"{S} {W} {SURF} -flirt v/{a} v/{b}" for a, b in (("ras.nii", "las.nii.gz"), ("las.nii.gz", "ras.nii"), ("las.nii.gz", "plumb.nii.gz"), ("ras.nii.gz", "ras.nii.gz"), ("qform.nii.gz", "nifti2.nii.gz"))] + [f"-flirt v/las.nii.gz v/ras.nii {S} a/fourth.txt {SURF}", f"{S} a/singular.txt {SURF} -flirt v/ras.nii v/ras.nii"]),
    "volumes": ("volumes of every kind", [f"{S} a/identity.txt {SURF} -flirt v/{k} v/plumb.nii.gz" for k in VOLUMES] + [f"{S} a/identity.txt {SURF} -flirt v/plumb.nii.gz v/{k}" for k in ("none.nii.gz", "words.nii", "metres.nii.gz", "flat.nii.gz")] + [f"{S} a/identity.txt {SURF} -flirt v/nosuch.nii v/ras.nii", f"{S} a/identity.txt {SURF} -flirt v/nosuch.nii.gz v/ras.nii", f"{S} a/identity.txt {SURF} -flirt v/dir.nii v/ras.nii", f"{S} nosuch.txt {SURF} -flirt v/nosuch.nii v/ras.nii"]),
}  # fmt: skip


def draw_affine(rng: np.random.Generator, where: Path) -> str:
    """A surface moved by a matrix drawn at random, sometimes FLIRT's between two volumes drawn at random."""
    points, triangles = ball(int(rng.integers(1, 6)))
    points = points * rng.uniform(1, 100, 3) + rng.normal(size=3) * 20
    kind = [str(rng.choice(["ASCII", "Base64Binary", "GZipBase64Binary"])) for _ in range(2)]
    matrix = np.eye(3, 4) + rng.normal(size=(3, 4)) * rng.choice([0.01, 0.3, 5.0])
    name = "drawn-base64.surf.gii" if "Base64Binary" in kind else "drawn.surf.gii"
    write(where, {name: surface(points, triangles, first={"encoding": kind[0]}, second={"encoding": kind[1]}),
                  "m.txt": "\n".join(" ".join(f"{x:.{rng.integers(3, 12)}g}" for x in r) for r in matrix) + "\n0 0 0 1\n"})  # fmt: skip
    line = f"{name} m.txt out.surf.gii"
    if rng.random() < 0.5:
        return line
    for volume in ("one.nii", "two.nii.gz"):
        sizes = np.round(rng.uniform(0.5, 4, 3), int(rng.integers(0, 6))) + 0.001
        turn = np.linalg.qr(rng.normal(size=(3, 3)))[0] if rng.random() < 0.6 else np.diag(rng.choice([-1.0, 1.0], 3))  # fmt: skip
        form = np.eye(4)
        form[:3, :3], form[:3, 3] = turn * sizes, rng.normal(size=3) * 50
        q = rng.normal(size=4)
        q /= np.sqrt((q**2).sum())
        which = rng.integers(0, 4)
        b = nifti(rng.integers(2, 60, 3).tolist(), sform=form if which != 1 else None, qform=(*(q[1:] * np.sign(q[0])), *form[:3, 3]) if which else None,
                  sizes=sizes.tolist(), qfac=float(rng.choice([-1, 1])), version=int(rng.choice([1, 1, 2])), units=int(rng.choice([2, 2, 2, 1, 3, 10])), big=bool(rng.random() < 0.3))  # fmt: skip
        (where / volume).write_bytes(gzip.compress(b, mtime=0) if volume.endswith(".gz") else b)
    return line + " -flirt one.nii two.nii.gz"


def _spheres() -> dict[str, str]:
    """Spheres for ``-surface-sphere-project-unproject``: two meshes, moved, turned and spoilt."""
    points, triangles = ball(3)
    other, other_triangles = ball(5)
    fine, fine_triangles = ball(14)
    rng = np.random.default_rng(31)

    def shaped(p: np.ndarray, size: float = 100.0) -> np.ndarray:
        return p / np.sqrt((p**2).sum(1, keepdims=True)) * size

    def meshed(p: np.ndarray, t: np.ndarray, **names: str) -> str:
        return surface(p, t, first={"names": {"AnatomicalStructurePrimary": "CortexLeft", **names}})

    moved = shaped(points + rng.normal(size=points.shape) * 0.05)
    shuffled = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
    joined = {f"joined-{i}{j}": shaped(np.where((np.arange(len(points)) == triangles[4][i])[:, None], points[triangles[4][j]], points)) for i, j in ((0, 1), (1, 2), (2, 0))}  # fmt: skip
    out = {
        "in": meshed(shaped(other), other_triangles), "to": meshed(shaped(points), triangles), "from": meshed(moved, triangles, AnatomicalStructurePrimary="CortexRight", x="y"), "small": meshed(shaped(points, 1.0), triangles), "tiny": meshed(shaped(points, 1e-18), triangles), "tinier": meshed(shaped(points, 1e-22), triangles), "huge": meshed(shaped(points, 1e18), triangles), "huger": meshed(shaped(points, 1e20), triangles), "zero": meshed(points * 0, triangles),
        "fine": meshed(shaped(fine), fine_triangles), "fine-from": meshed(shaped(fine + rng.normal(size=fine.shape) * 0.02), fine_triangles), "turned": meshed(shaped(points), triangles[:, ::-1]), "shuffled": meshed(moved, shuffled), "fewer": meshed(moved, triangles[1:]), "rewired": meshed(moved, np.vstack([triangles[1:], [[0, 5, 9]]])), "loose": meshed(np.vstack([shaped(points), [[0, 100, 0]]]), triangles), "loose-out": meshed(np.vstack([shaped(points), [[0, 101, 0]]]), triangles),
        "half": meshed(shaped(points)[:, :] * [1, 1, 1], triangles[: len(triangles) // 2]), "one": meshed(shaped(points), triangles[:1]), "nan": meshed(np.where(np.arange(points.size).reshape(points.shape) == 13, np.nan, shaped(points)), triangles), "nan-first": meshed(np.where(np.arange(points.size).reshape(points.shape) == 0, np.nan, shaped(points)), triangles), "inf": meshed(np.where(np.arange(points.size).reshape(points.shape) == 13, np.inf, shaped(points)), triangles), "off": meshed(shaped(points) + np.array([0.5, 0, 0]), triangles), "nearly": meshed(shaped(points) * np.where(np.arange(len(points)) % 3, 1, 1.00099)[:, None], triangles), "beyond": meshed(shaped(points) * np.where(np.arange(len(points)) % 3, 1, 1.0011)[:, None], triangles),
        "bare": gifti(array(moved, intent="POINTSET"), array(triangles, intent="TRIANGLE", kind="i4")), "nowhere": meshed(moved, triangles, AnatomicalStructurePrimary="Nowhere"), "egg": SURFACES["plain"], "metric": METRICS["plain"],
    }  # fmt: skip
    return out | {k: meshed(p, triangles) for k, p in joined.items()}


SPHERES = _spheres()


def sphere_files(where: Path) -> None:
    """The spheres."""
    write(
        where,
        {f"{k}.surf.gii": c for k, c in SPHERES.items()}
        | {"dir/x": "", "readonly.surf.gii": "kept"},
    )


def _sphere(a: str = "in", b: str = "to", c: str = "from", out: str = SURF) -> str:
    return f"{a}.surf.gii {b}.surf.gii {c}.surf.gii {out}"


PROJECT: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's kind of call", [_sphere(), _sphere("fine"), _sphere("in", "fine", "fine-from"), _sphere("to", "fine-from", "fine"), _sphere("fine", "fine", "fine-from"), _sphere(out="in.surf.gii"), _sphere(out="out.gii"), _sphere(out="dir/out.surf.gii"), _sphere() + " -disable-provenance"]),
    "same": ("points on vertices and edges", [_sphere("to"), _sphere("to", "to", "to"), _sphere("from", "to", "to"), _sphere("in", "in", "in"), _sphere("fine", "fine", "fine"), _sphere("in", "from", "to")]),
    "sizes": ("spheres of other sizes and without one", [_sphere(*x) for k in ("small", "tiny", "tinier", "huge", "huger", "zero", "off", "nearly", "beyond", "egg", "loose-out") for x in ((k, "to", "from"), ("in", k, "from"), ("in", "to", k))]),
    "values": ("values that are no numbers", [_sphere(*x) for k in ("nan", "nan-first", "inf") for x in ((k, "to", "from"), ("in", k, "from"), ("in", "to", k), (k, k, k))] + [_sphere("egg", "nan", "from"), _sphere("in", "egg", "nan")]),
    "meshes": ("meshes that match and that do not", [_sphere("in", "to", k) for k in ("turned", "shuffled", "fewer", "rewired", "loose", "in", "half")] + [_sphere("in", k, "from") for k in ("turned", "shuffled", "fewer", "rewired", "loose", "half")] + [_sphere("in", "half", "half"), _sphere("in", "one", "one"), _sphere("half"), _sphere("loose"), _sphere("in", "loose", "loose"), _sphere("in", "loose-out", "loose-out")]),
    "joined": ("vertices at one place", [_sphere(*x) for k in ("joined-01", "joined-12", "joined-20") for x in ((k, "to", "from"), ("in", k, "from"), ("fine", k, "from"), ("in", "to", k), ("fine", k, k))]),
    "structures": ("the structure of the output", [_sphere("in", "to", "bare"), _sphere("in", "to", "nowhere"), _sphere("bare"), _sphere("nowhere", "to", "bare")]),
    "arguments": ("wrong arguments and files", ["", "in.surf.gii", "in.surf.gii to.surf.gii from.surf.gii", _sphere() + " more", _sphere() + " -x", _sphere("nosuch"), _sphere("in", "nosuch"), _sphere("in", "to", "nosuch"), _sphere("nosuch", "metric", "nosuch"), _sphere("in", "metric"), _sphere(out="dir"), _sphere(out="readonly.surf.gii"), "!-completion -surface-sphere-project-unproject a b c", "!-surface-sphere-project-unproject"]),
}  # fmt: skip


def draw_spheres(rng: np.random.Generator, where: Path) -> str:
    """Two spheres of a mesh with its triangles in any order, and one of another mesh; sometimes with vertices
    brought together."""
    points, triangles = ball(int(rng.integers(1, 16)))
    triangles = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
    other, other_triangles = (
        ball(int(rng.integers(1, 10))) if rng.random() < 0.8 else (points, triangles)
    )

    def shaped(p: np.ndarray, much: float) -> np.ndarray:
        p = p + rng.normal(size=p.shape) * much
        return p / np.sqrt((p**2).sum(1, keepdims=True)) * float(rng.choice([100.0, 1.0, 37.5]))

    much = float(rng.choice([0, 0, 1e-6, 0.01, 0.1, 1.0]))
    three = [
        shaped(other, much),
        shaped(points, much),
        shaped(points, float(rng.choice([0, 0.02, 0.3]))),
    ]
    if rng.random() < 0.3:
        for t in triangles[rng.integers(0, len(triangles), int(rng.integers(1, 4)))]:
            three[1][t[rng.integers(0, 3)]] = three[1][t[rng.integers(0, 3)]]
    kind = str(rng.choice(["GZipBase64Binary", "ASCII"]))
    meshes = (other_triangles, triangles, triangles)
    write(where, {f"drawn-{k}.surf.gii": surface(p, t, first={"encoding": kind}) for k, p, t in zip("abc", three, meshes, strict=True)})  # fmt: skip
    return "drawn-a.surf.gii drawn-b.surf.gii drawn-c.surf.gii out.surf.gii"


#: Lines whose official run writes past the end of an array in base64.
_PAST_THE_END = {
    f"{a} {b} {OUT}": "WB-09"
    for a, b in (
        ("m/big.func.gii", "roi.shape.gii"),
        ("m/base64.func.gii", "roi.shape.gii"),
        ("m/blank-end.func.gii", "roi.shape.gii"),
        (IN, "m/big.func.gii"),
        ("bad/base64-more.func.gii", "roi.shape.gii"),
    )
}
COMMANDS = (
    Command("metric-mask", metric_files, MASK, draw_mask, {"smoke": (20, 11), "standard": (400, 12), "full": (4000, 13)}, _PAST_THE_END,
            {f"bad/koi8.func.gii roi.shape.gii {OUT}": "an encoding larmorx does not read"}, ("@.maps.shape.gii @.roi.shape.gii out.shape.gii", "@.maps.shape.gii @.roi.shape.gii out.shape.gii -column sulc")),
    Command("surface-apply-affine", surface_files, AFFINE, draw_affine, {"smoke": (10, 21), "standard": (200, 22), "full": (2000, 23)},
            real=("@.white.surf.gii affine.txt out.surf.gii",)),
    Command("surface-sphere-project-unproject", sphere_files, PROJECT, draw_spheres, {"smoke": (10, 31), "standard": (200, 32), "full": (2000, 33)},
            real=("@.sphere.reg.surf.gii @.fsaverage.surf.gii @.fsLR.surf.gii out.surf.gii",)),
)  # fmt: skip
assert meta({}) == "<MetaData></MetaData>"
