# SPDX-License-Identifier: Apache-2.0
"""Send many (damaged) folders through a build of the port and count panics and runs without end.

panics.py PROGRAM FOLDERS SCRATCH [the program's options]

PROGRAM is a debug build of the crate's example ``convert``, which stops at any overflow; FOLDERS
holds one folder for each series (``made_series.py --damaged``).
"""

import collections
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def one(program: str, folder: Path, scratch: Path, options: list[str]) -> tuple[str, str, str]:
    """The folder's name, how the program ended, the panic."""
    out = scratch / f"out-{folder.name}"
    out.mkdir()
    try:
        command = [program, *options, "-o", str(out), str(folder)]
        run = subprocess.run(command, capture_output=True, timeout=60)
    except subprocess.TimeoutExpired:
        return folder.name, "no end in 60 s", "no end in 60 s"
    finally:
        shutil.rmtree(out, ignore_errors=True)
    lines = (run.stderr + run.stdout).decode(errors="replace").splitlines()
    at = next((i for i, line in enumerate(lines) if "panicked" in line), None)
    panic = "" if at is None else " | ".join(line[-120:] for line in lines[at : at + 2])
    return folder.name, str(run.returncode), panic


def main() -> None:
    program, folders, scratch, *options = sys.argv[1:]
    each = sorted(p for p in Path(folders).iterdir() if p.is_dir())
    with ThreadPoolExecutor(3) as pool:
        done = list(pool.map(lambda p: one(program, p, Path(scratch), options), each))
    print(len(done), "folders; exit", collections.Counter(d[1] for d in done).most_common())
    panics = collections.defaultdict(list)
    for name, _, panic in done:
        if panic:
            panics[panic].append(name)
    for panic, names in panics.items():
        print(len(names), names[:3], panic)


if __name__ == "__main__":
    main()
