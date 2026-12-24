# SPDX-License-Identifier: Apache-2.0
"""What of the person comes out in a sidecar, anonymous (``-ba y``, the default) and whole (``-ba n``)?

    python -P validation/investigations/dcm2niix/check_anonymous.py [--scratch FOLDER]

Files of every maker that hold each element DICOM's own profile for de-identification (PS3.15, table
E.1-1) names of the person, those who treated them, the visit and its dates, with a value found nowhere else (the table
``PERSON`` of ``crates/larmorx-dcm2niix/tests/truth.rs``, which holds larmorx to it on every platform).
Told for dcm2niix itself and for larmorx: which of these values stand in the sidecar, in the image's
header or in the names of the files. Exit status 1 when larmorx's anonymous ones hold any.
"""

from __future__ import annotations

import argparse
import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).parent))
from made_series import MAKERS, File

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
TEST = WORKTREE / "crates/larmorx-dcm2niix/tests/truth.rs"


def person() -> list[tuple[int, bytes, str]]:
    table = TEST.read_text("utf-8").partition("const PERSON")[2].partition("];")[0]
    found = re.findall(r'\((0x\w+), (0x\w+), b"(\w\w)", "([^"]*)"\),', table)
    return [(int(g, 16) << 16 | int(e, 16), vr.encode(), v) for g, e, vr, v in found]


def write(folder: Path, maker: str) -> None:
    for z in range(3):
        f = File(random.Random(z))
        for tag, vr, value in (
            (0x00080008, b"CS", "ORIGINAL\\PRIMARY\\M\\ND"),
            (0x00080032, b"TM", "101112.5"),
            (0x00080060, b"CS", "MR"),
            (0x00080070, b"LO", maker),
            (0x00180050, b"DS", "3"),
            (0x00180080, b"DS", "2000"),
            (0x00181030, b"LO", "bold"),
            (0x00185100, b"CS", "HFS"),
            (0x00200011, b"IS", "7"),
            (0x00200013, b"IS", str(z + 1)),
            (0x00200032, b"DS", f"0\\0\\{3 * z}"),
            (0x00200037, b"DS", "1\\0\\0\\0\\1\\0"),
            (0x00280002, b"US", 1),
            (0x00280010, b"US", 4),
            (0x00280011, b"US", 4),
            (0x00280030, b"DS", "3\\3"),
            (0x00280100, b"US", 16),
            (0x00280101, b"US", 16),
            (0x00280103, b"US", 0),
            (0x7FE00010, b"OW", np.full(16, z, "<u2").tobytes()),
            *person(),
        ):
            f.set(tag, vr, value)
        f.write(folder / f"{z}.dcm", f"1.2.{z}")


def seen(value: str, text: str) -> bool:
    day = f"{value[:4]}-{value[4:6]}-{value[6:8]}" if re.match(r"\d{8}", value) else value
    return value in text or day in text


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument(
        "--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs"
    )
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    args = ap.parse_args()
    programs = {"dcm2niix": [args.oracle / "bin/dcm2niix", "-z", "n"], "larmorx": [args.port]}
    bad = 0
    for who, command in programs.items():
        for form in "yn":
            found: dict[str, set[str]] = {}
            for maker in MAKERS:
                with tempfile.TemporaryDirectory(dir=args.scratch) as scratch:
                    folder, out = Path(scratch, "in"), Path(scratch, "out")
                    folder.mkdir()
                    out.mkdir()
                    write(folder, maker)
                    given = ["-b", "y", "-ba", form, "-f", "%s_%p", "-o", str(out), str(folder)]
                    subprocess.run([*map(str, command), *given], capture_output=True, check=False)
                    for path in out.iterdir():
                        data = path.read_bytes()
                        head = data if path.suffix == ".json" else data[:352]
                        text = path.name + head.decode("latin-1")
                        for tag, _, value in person():
                            told = value != "F" or path.suffix == ".json"  # one letter
                            if told and seen(value if value != "F" else '"F"', text):
                                name = f"({tag >> 16:04x},{tag & 0xFFFF:04x})"
                                found.setdefault(name, set()).add(path.suffix)
            print(f"{who} -ba {form}: {len(found)} of {len(person())}", " ".join(sorted(found)))
            bad += len(found) if (who, form) == ("larmorx", "y") else 0
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
