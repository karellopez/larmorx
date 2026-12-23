# SPDX-License-Identifier: Apache-2.0
"""Rewrite what validation/tests/test_freesurfer_rounding.py names, after a merge of a branch written before
`--rounding` (2026-12-23): a site of FreeSurfer's replicas that chooses the C library's functions by the defects' mode
alone asks its run instead (`g.libm()`, `g.libm_quiet()`, `Globals::of(settings)`). A choice written as `if
g.notices.reproduce() { ..._glibc ... }` is left to a person (`g.original_rounding()`).

Run it in the repository's root, then `cargo fmt` and clippy (an import of `Libm` may have no use left: `cargo fix
--release --allow-dirty --allow-staged -p <crate>` in crates-freesurfer removes it), then the test."""

from __future__ import annotations

import re
from pathlib import Path

GLOBALS = r"((?:\w+\.)*g)\.(?:notices\.)?mode\(\)"
RULES = (
    (rf"(?<![\w.:])(?:larmorx_core::math::)?Libm::new\({GLOBALS}\)", r"\1.libm()"),
    (rf"(?<![\w.:])(?:larmorx_core::math::)?Libm::quiet\({GLOBALS}\)", r"\1.libm_quiet()"),
    (r"\bGlobals::new\(settings\.mode\)", "Globals::of(settings)"),
)


def main() -> int:
    sources = [
        *Path("crates-freesurfer").glob("*/src"),
        Path("crates-nc/larmorx-nc-tkregister2/src"),
    ]
    for path in sorted(p for s in sources for p in s.rglob("*.rs")):
        if path.match("larmorx-freesurfer-core/src/globals.rs"):
            continue
        text = new = path.read_text("utf-8")
        for pattern, by in RULES:
            new = re.sub(pattern, by, new)
        if new != text:
            path.write_bytes(new.encode("utf-8"))
            print(path.as_posix())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
