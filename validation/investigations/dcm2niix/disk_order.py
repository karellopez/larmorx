# SPDX-License-Identifier: Apache-2.0
"""How much of dcm2niix's answer hangs on the order in which the disk lists a folder's files (DCM-44)?

    python -P validation/investigations/dcm2niix/disk_order.py [--data FOLDER ...]

The program converts each set three times from a list of its files (``-s y list.txt``): by name, by name
backwards, and shuffled; larmorx converts the folder itself. Counted: images whose bytes are another set
of bytes from order to order whatever their names, and images whose name goes to other bytes.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))


def images(program: Path, files: list[Path], scratch: Path) -> dict[str, str]:
    with tempfile.TemporaryDirectory(dir=scratch) as at:
        out = Path(at, "out")
        out.mkdir()
        listed = Path(at, "list.txt")
        listed.write_text("".join(f"{p}\n" for p in files))
        command = [str(program), "-b", "n", "-z", "n", "-f", "%s_%p", "-s", "y", "-o", str(out)]
        subprocess.run([*command, str(listed)], capture_output=True, timeout=1800)
        return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in out.glob("*.nii")}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--data", nargs="+", type=Path)
    ap.add_argument(
        "--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs"
    )
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    args = ap.parse_args()
    qa = WORKSPACE / "oracles/inputs/dcm2niix/qa"
    program = args.oracle / "bin/dcm2niix"
    total, bytes_change, names_change, sets = 0, 0, 0, 0
    for folder in args.data or sorted(p for p in qa.iterdir() if p.is_dir()):
        files = sorted(p for p in folder.rglob("*") if p.is_file() and p.name[0] != ".")
        files = [p for p in files if p.stat().st_size > 300 and p.name != "DICOMDIR"]

        # As the program's own search: part 10 files, or a bare data set.
        def dicom(p: Path) -> bool:
            head = p.open("rb").read(256)
            return head[128:132] == b"DICM" or (head[0] == 8 and head[1] == 0 and head[3] == 0)

        files = [p for p in files if dicom(p)]
        shuffled = random.Random(1).sample(files, len(files))
        runs = [images(program, order, args.scratch) for order in (files, files[::-1], shuffled)]
        first = runs[0]
        other = set()
        moved = set()
        for run in runs[1:]:
            other |= set(first.values()) ^ set(run.values())
            moved |= {n for n in first if run.get(n) != first[n]}
        total += len(first)
        bytes_change += len(other & set(first.values()))
        names_change += len(moved)
        sets += bool(other or moved)
        if other or moved:
            print(
                f"{folder.name}: {len(first)} images, {len(other & set(first.values()))} with other bytes, {len(moved)} names with another image"
            )
    print(
        f"{total} images; {bytes_change} have other bytes, {names_change} names go to another image, in {sets} sets"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
