# SPDX-License-Identifier: Apache-2.0
"""The program's own hashes for ``crates/larmorx-dcm2niix/tests/header_golden.rs`` and
``image_golden.rs`` (each test into a folder of its own).

    LARMORX_DCM_KEEP=<folder> cargo test --release -p larmorx-dcm2niix --test header_golden
    python -P validation/investigations/dcm2niix/golden.py <folder> [--oracle FOLDER]

The test keeps its files and what the port says of them in the folder; this reads the same files with
the harness built from dcm2niix's own release and prints the hash of each listing, and the first line
that differs.
"""

from __future__ import annotations

import argparse
import hashlib
import itertools
import os
import sys
from pathlib import Path

sys.path.append(str(Path(__file__).parent))
import compare_headers

OPTIONS = {
    "quiet": ("header_dump", ["--verbose", "0"]),
    "every element": ("header_dump", ["--verbose", "2", "--ignore-trigger-times", "1"]),
    "freesurfer": ("header_dump_fs", ["--verbose", "1"]),
    "images": ("header_dump", ["--verbose", "0", "--image", "1"]),
    "images freesurfer": ("header_dump_fs", ["--verbose", "1", "--image", "1"]),
}


def listed_image(printed: bytes, errors: bytes, name: str, ours: str) -> str:
    """What the program prints of an image, the messages first, as the test lists it."""
    lines = printed.splitlines(True)
    text = b"".join(x for x in lines if not x.startswith(b"@ ")) + errors
    image = [x.decode() for x in lines if x.startswith(b"@ ")]
    if "@ varies" not in ours:  # colours scaled: memory the program never set
        image = [x for x in image if not x.startswith("@ varies")]
    return text.decode("utf-8", "replace").replace(name, "FILE") + "".join(image)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    workspace = Path(os.environ.get("LARMORX_WORKSPACE", compare_headers.WORKSPACE))
    ap.add_argument("--oracle", type=Path, default=workspace / "oracles/dcm2niix-1.0.20241211")
    args = ap.parse_args()
    different = 0
    for name, (program, options) in OPTIONS.items():
        if not (args.folder / f"{name}.txt").exists():
            continue
        ours = (args.folder / f"{name}.txt").read_text("utf-8")
        parts = {p.partition("\n")[0]: p for p in ours.split("=== ")[1:]}
        listed = [line[4:] for line in ours.splitlines() if line.startswith("=== ")]
        paths = [args.folder / f for f in listed]
        found = compare_headers.run([str(args.oracle / "bin" / program), *options], paths)
        out = []
        for path in paths:
            printed, errors, _, fields = found[str(path)]
            if name.startswith("images"):
                shown = listed_image(printed, errors, str(path), parts[path.name])
                out.append(f"=== {path.name}\n{shown}")
                continue
            text = (printed + errors).decode("utf-8", "replace").replace(str(path), "FILE")
            out.append(f"=== {path.name}\n{text}" + "".join(f"{k} {v}\n" for k, v in fields))
        text = "".join(out)
        same = text == ours
        different += not same
        print(name, len(listed), hashlib.sha256(text.encode()).hexdigest(), "same" if same else "")
        if not same:
            pairs = itertools.zip_longest(text.splitlines(), ours.splitlines())
            at = next((i, a, b) for i, (a, b) in enumerate(pairs) if a != b)
            print("  first difference, line", *at)
    return min(different, 1)


if __name__ == "__main__":
    sys.exit(main())
