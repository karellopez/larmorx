# SPDX-License-Identifier: Apache-2.0
"""`--rounding` reaches every C library function FreeSurfer's exact replicas call.

A replica asks its run for the functions (`Globals::libm`, `libm_quiet`, `libm_original`,
`original_rounding`) and makes its globals from its settings (`Globals::of`,
`Globals::of_original_rounding`). A site that chooses by the defects' mode alone would leave the
user's `--rounding exact` or `original` without effect there: this test names it."""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CRATES = [
    *(ROOT / "crates-freesurfer").glob("*/src"),
    ROOT / "crates-nc/larmorx-nc-tkregister2/src",
]

#: What a site must not write, and what it writes instead.
WRONG = {
    r"\bLibm::(?:new|quiet)\(\s*(?:\w+\.)*g\.(?:notices\.)?mode\(\)": "g.libm() or g.libm_quiet()",
    r"\bGlobals::new\(\s*settings\.mode\s*\)": "Globals::of(settings)",
    r"\bif\s+(?:\w+\.)*(?:notices\.|mode\.)?reproduce\(\)\s*\{\s*(?:\w+::)*\w+_glibc\b": (
        "g.libm_quiet() or g.original_rounding()"
    ),
}

#: The programs that take the C library's own functions by default (the user, 2026-12-23), as
#: `larmorx-freesurfer --help` lists them.
ORIGINAL = {"mri_watershed", "mris_fix_topology", "mris_register"}


def _code(path: Path) -> str:
    """The file without its unit tests (the module `tests` at its end)."""
    return re.split(r"^#\[cfg\(test\)\]\nmod \w+ \{", path.read_text("utf-8"), flags=re.M)[0]


def test_every_site_asks_the_run():
    wrong = []
    for src in CRATES:
        for path in sorted(src.rglob("*.rs")):
            if path.match("larmorx-freesurfer-core/src/globals.rs"):
                continue
            text = _code(path)
            for pattern, instead in WRONG.items():
                for m in re.finditer(pattern, text):
                    line = text.count("\n", 0, m.start()) + 1
                    wrong.append(f"{path.relative_to(ROOT).as_posix()}:{line}: write {instead}")
    assert not wrong, "\n".join(wrong)


def test_the_programs_with_the_original_functions_by_default():
    """The three programs' code, the help's list and nothing else."""
    found = set()
    for src in CRATES:
        for path in src.rglob("*.rs"):
            if "Globals::of_original_rounding(settings)" in _code(path):
                found.add(path.parent.name)
    assert found == ORIGINAL
    cli = (ROOT / "crates-freesurfer/larmorx-freesurfer-cli/src/main.rs").read_text("utf-8")
    listed = re.search(r"const ORIGINAL_ROUNDING: \[&str; \d+\] = \[([^\]]*)\]", cli)
    assert listed is not None
    assert set(re.findall(r'"(\w+)"', listed[1])) == ORIGINAL
