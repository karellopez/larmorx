# SPDX-License-Identifier: Apache-2.0
"""DCM-62: what the program and the port do with files whose study date reads as ``nan``.

nan_date.py FOLDERS SCRATCH PROGRAM PORT

FOLDERS: ``made_series.py --clean``'s; the first twelve that hold a date of 8 characters are used.
PROGRAM: dcm2niix; PORT: the crate's example ``convert``.
"""

import subprocess
import sys
import tempfile
from pathlib import Path


def dated_nan(data: bytes) -> bytes | None:
    """The file with ``nan`` as its study date (0008,0020)."""
    at = data.find(bytes([8, 0, 0x20, 0]))
    if at < 0:
        return None
    named = data[at + 4 : at + 6].isalpha()
    size = data[at + 6 : at + 8] if named else data[at + 4 : at + 8]
    if int.from_bytes(size, "little") != 8:
        return None
    return data[: at + 8] + b"nan     " + data[at + 16 :]


def main() -> None:
    folders, scratch, program, port = sys.argv[1:]
    used = 0
    for folder in sorted(p for p in Path(folders).iterdir() if p.is_dir()):
        files = {p.name: dated_nan(p.read_bytes()) for p in sorted(folder.glob("*.dcm"))}
        if not files or None in files.values():
            continue
        with tempfile.TemporaryDirectory(dir=scratch) as at:
            (Path(at) / "in").mkdir()
            for name, data in files.items():
                (Path(at) / "in" / name).write_bytes(data)
            print(folder.name, len(files), "files", end="")
            kinds = {"program": [program], "reproduce": [port, "--reproduce", "y"], "fix": [port]}
            for kind, command in kinds.items():
                out = Path(at) / kind
                out.mkdir()
                options = ["-z", "n", "-b", "n", "-f", "%s", "-o", str(out), str(Path(at) / "in")]
                run = subprocess.run([*command, *options], capture_output=True, timeout=60)
                images = len(list(out.glob("*.nii")))
                print(f"; {kind}: exit {run.returncode}, {images} images", end="")
            print()
        used += 1
        if used == 12:
            break


if __name__ == "__main__":
    main()
