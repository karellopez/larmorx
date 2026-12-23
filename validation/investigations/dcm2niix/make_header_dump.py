# SPDX-License-Identifier: Apache-2.0
"""Write the C++ harness that prints everything dcm2niix's header reader found in a DICOM file.

    python -P make_header_dump.py <dcm2niix>/console/nii_dicom.h <header_dump.cpp>

The reader (``readDICOMx``) returns a structure of some 260 fields (``TDICOMdata``, with ``TCSAdata``
inside) and fills a second one for the volumes of a multi-frame file (``TDTI4D``). The field names
come from the header file itself, so none can be forgotten. Per file on its standard input the
harness prints ``=== path`` on both streams, then the reader's own messages, then ``--- fields`` and
one line per field: whole numbers as they are, floats and doubles by their bits, text with every byte
outside the printable ASCII range escaped.

``scripts/build_dcm2niix_oracle.sh`` compiles it four times: the release's own build and the build
FreeSurfer uses, each with the stack's uninitialised variables set to zeros and to a pattern: a field
that differs between the two is one the program never set.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

KINDS = {"int", "long", "float", "double", "bool", "char", "uint32_t"}


def members(text: str, name: str) -> list[tuple[str, str, bool]]:
    """(type, name, is an array) of every plain member of ``struct name``."""
    body = re.search(rf"struct {name} {{(.*?)\n}};", text, re.S).group(1)
    body = re.sub(r"//[^\n]*|/\*.*?\*/", "", body, flags=re.S)
    found = []
    for line in body.split(";"):
        words = line.split(None, 1)
        if len(words) < 2 or words[0] not in KINDS:
            continue
        found += [
            (words[0], item.split("[")[0].strip(), "[" in item) for item in re.split(r",", words[1])
        ]
    return found


def show(kind: str, access: str, name: str, array: bool) -> str:
    if kind == "char" and array:
        return f'text("{name}", {access}, sizeof({access}));'
    call = {"float": "real32", "double": "real64"}.get(kind, "whole")
    if not array:
        return f'{call}("{name}", -1, {access});'
    size = f"(int)(sizeof({access}) / sizeof({access}[0]))"
    return f'for (int i = 0; i < {size}; i++) {call}("{name}", i, {access}[i]);'


HEAD = r"""// Written by validation/investigations/dcm2niix/make_header_dump.py; not kept in git.
#include "nii_dicom.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <string>
#include <iostream>
static void label(const char *name, int i) {
	if (i < 0) printf("%s ", name);
	else printf("%s[%d] ", name, i);
}
static void whole(const char *name, int i, long v) { label(name, i); printf("%ld\n", v); }
static void real32(const char *name, int i, float v) {
	uint32_t b; memcpy(&b, &v, 4); label(name, i);
	if (v != v) printf("nan\n"); else printf("%08x %.9g\n", b, v);
}
static void real64(const char *name, int i, double v) {
	uint64_t b; memcpy(&b, &v, 8); label(name, i);
	if (v != v) printf("nan\n"); else printf("%016llx %.17g\n", (unsigned long long)b, v);
}
static void text(const char *name, const char *v, size_t room) {
	printf("%s \"", name);
	for (size_t i = 0; i < room && v[i]; i++) {
		unsigned char c = v[i];
		if (c < 32 || c > 126 || c == '"' || c == '\\') printf("\\x%02x", c);
		else putchar(c);
	}
	printf("\"\n");
}
"""

MAIN = r"""
int main(int argc, char **argv) {
	struct TDCMprefs prefs;
	setDefaultPrefs(&prefs);
	int fill = 0;
	for (int i = 1; i + 1 < argc; i += 2) {
		if (!strcmp(argv[i], "--verbose")) prefs.isVerbose = atoi(argv[i + 1]);
		if (!strcmp(argv[i], "--compress")) prefs.compressFlag = atoi(argv[i + 1]);
		if (!strcmp(argv[i], "--ignore-trigger-times")) prefs.isIgnoreTriggerTimes = atoi(argv[i + 1]);
		if (!strcmp(argv[i], "--fill")) fill = atoi(argv[i + 1]);
	}
	struct TDTI4D *v = (struct TDTI4D *)malloc(sizeof(struct TDTI4D));
	std::string line;
	while (std::getline(std::cin, line)) {
		printf("=== %s\n", line.c_str()); fflush(stdout);
		fprintf(stderr, "=== %s\n", line.c_str());
		memset((void *)v, fill, sizeof(struct TDTI4D));
		struct TDICOMdata d = readDICOMx((char *)line.c_str(), &prefs, v);
		printf("--- fields\n");
		dicom(d);
		volumes(d, *v);
		fflush(stdout);
	}
	free(v);
	return 0;
}
"""


def main() -> int:
    source, target = Path(sys.argv[1]), Path(sys.argv[2])
    text = source.read_text("latin-1")
    out = [HEAD, "static void dicom(const struct TDICOMdata &d) {"]
    out += ["\t" + show(k, f"d.{n}", n, a) for k, n, a in members(text, "TDICOMdata")]
    out += ["\t" + show(k, f"d.CSA.{n}", f"CSA.{n}", a) for k, n, a in members(text, "TCSAdata")]
    out += ["}", "static void volumes(const struct TDICOMdata &d, const struct TDTI4D &v) {"]
    # The parts of TDTI4D the reader sets: every directions' entry it wrote, the frames' order and
    # scaling where it sorted frames, the volumes' own values where there are several volumes.
    out += [
        "\tfor (int i = 0; i < kMaxDTI4D; i++)",
        "\t\tif (v.S[i].V[0] != -1.0f)",
        '\t\t\tfor (int k = 0; k < 4; k++) real32("S.V", i * 4 + k, v.S[i].V[k]);',
        "\tfor (int i = 0; i < kMaxDTI4D; i++)",
        '\t\tif (v.TE[i] != -1.0f) real32("TE4D", i, v.TE[i]);',
        '\twhole("sliceOrder", 0, v.sliceOrder[0]);',
        "\tif (v.sliceOrder[0] >= 0) {",
        "\t\tint n = d.xyzDim[0] > 1 ? d.xyzDim[0] : d.xyzDim[3] * d.xyzDim[4];",
        "\t\tif (n > kMaxSlice2D) n = kMaxSlice2D;",
        "\t\tfor (int i = 0; i < n; i++) {",
        '\t\t\twhole("sliceOrder", i, v.sliceOrder[i]);',
    ]
    for name in "intenScale intenIntercept intenScalePhilips RWVIntercept RWVScale".split():
        out.append(f'\t\t\treal32("{name}4D", i, v.{name}[i]);')
    out += [
        "\t\t}",
        "\t\tif (d.xyzDim[4] > 1 && d.xyzDim[4] < kMaxDTI4D)",
        "\t\t\tfor (int i = 0; i < d.xyzDim[4]; i++) {",
        '\t\t\t\treal32("TR4D", i, v.TR[i]);',
        '\t\t\t\treal32("triggerDelayTime4D", i, v.triggerDelayTime[i]);',
        '\t\t\t\twhole("isPhase4D", i, v.isPhase[i]);',
        '\t\t\t\twhole("isReal4D", i, v.isReal[i]);',
        '\t\t\t\twhole("isImaginary4D", i, v.isImaginary[i]);',
        "\t\t\t}",
        "\t}",
        "\tfor (int i = 0; i < MAX_DEID_CS; i++) {",
    ]
    for name in "CodeValue CodeMeaning CodingSchemeDesignator CodingSchemeVersion".split():
        out.append(f"\t\tif (v.deID_CS[i].{name}[0]) {{")
        out.append(f'\t\t\tchar label[64]; snprintf(label, 64, "deID_CS[%d].{name}", i);')
        out.append(f"\t\t\ttext(label, v.deID_CS[i].{name}, sizeof(v.deID_CS[i].{name}));")
        out.append("\t\t}")
    out += ["\t}"]
    for name in "volumeOnsetTime decayFactor frameDuration frameReferenceTime".split():
        out.append(f'\treal32("{name}4D", 0, v.{name}[0]);')
    out += ["}", MAIN]
    target.write_text("\n".join(out), "utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
