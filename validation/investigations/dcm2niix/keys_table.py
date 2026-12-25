# SPDX-License-Identifier: Apache-2.0
"""Which key of a file's header separates two halves of a series, dcm2niix and larmorx side by side.

    python -P validation/investigations/dcm2niix/keys_table.py [--scratch FOLDER]

``made_series.py --keys`` makes the folders: ten slices, of which the last five have another value of
one key. Printed, as a table in Markdown: how many images come of each (1: the key does not separate), for
three makers, with the usual options, with ``-m y`` (stack all) and with ``-m o`` (series numbers and coils
separate). A cell with two numbers is a difference between the two programs: dcm2niix / larmorx.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.append(str(Path(__file__).parent))
import made_series

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))


def images(command: list[str], folder: Path, options: str, scratch: Path) -> int:
    with tempfile.TemporaryDirectory(dir=scratch) as out:
        given = [*command, "-b", "n", "-z", "n", *options.split(), "-f", "%s_%r", "-o", out]
        subprocess.run([*given, str(folder)], capture_output=True)
        return len([p for p in Path(out).glob("*.nii") if "_Eq" not in p.name])


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument(
        "--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs"
    )
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    args = ap.parse_args()
    programs = [[str(args.oracle / "bin/dcm2niix")], [str(args.port)]]
    makers = [m.split()[0] for m in made_series.MAKERS[:3]]
    print("| Key | " + " | ".join(f"{m}: usual, `-m y`, `-m o`" for m in makers) + " |")
    print("|---|" + "---|" * len(makers))
    with tempfile.TemporaryDirectory(dir=args.scratch) as at:
        made_series.keys(Path(at))
        for key in made_series.KEYS:
            cells = []
            for maker in makers:
                folder = Path(at, f"{maker}, {key}")
                cell = []
                for options in ("", "-m y", "-m o"):
                    a, b = (images(p, folder, options, args.scratch) for p in programs)
                    cell.append(str(a) if a == b else f"{a} / {b}")
                cells.append(", ".join(cell))
            print(f"| {key} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
