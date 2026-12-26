# SPDX-License-Identifier: Apache-2.0
"""The program's own hashes for ``crates/larmorx-dcm2niix/tests/header_golden.rs``,
``image_golden.rs``, ``series_golden.rs`` and ``foreign.rs`` (each test into a folder of its own).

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
import re
import shutil
import subprocess
import sys
import tempfile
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

# The runs of series_golden.rs, with the program's own arguments.
SERIES = {
    "series": "-f %f_%p_%t_%s",
    "series stacked": "-m y -y n -v 1 -f %s_%4r_%d",
    "series apart": "-m o -x i -l y -p n -z 3 -f %s_%m_%z",
    "nrrd": "-e y -f %s_%d_%r",
    "nrrd packed": "-e y -z y -f %s_%d_%r",
    "mgh": "-e o -f %s_%d_%r",
    "mgh packed": "-e o -z y -1 -f %s_%d_%r",
    "jnifti": "-e j -f %s_%d_%r",
    "jnifti packed": "-e j -z y -9 -f %s_%d_%r",
    "bjnifti": "-e b -f %s_%d_%r",
    "bjnifti packed": "-e b -z y -11 -f %s_%d_%r",
    "big endian": "--big-endian y -z i -3 -f %s_%d_%r",
    "renamed": "-r y -v 1 -f %t/%s_%p/%4r_%u.dcm",
    "sidecars": "-b o -ba n -f %s_%r",
    "sidecars guessed": "-b y -y n -m y -c seen_twice -f %h",
    # (tests/foreign.rs: PAR/REC and ECAT files.)
    "foreign": "-b y -ba n -v 1 -f %p_%s_%i_%t_%d",
    "foreign nrrd": "-b y -ba n -v 1 -f %p_%s_%i_%t_%d -e y",
}

# What the command prints of itself.
OWN = re.compile(r"(Conversion required|Chris Rorden's|Advanced feature|NIfTI data will)[^\n]*\n")


def hashed(data: bytes) -> int:
    """The harness's hash."""
    mask = (1 << 64) - 1
    h = 0xCBF29CE484222325 ^ len(data)
    for i in range(0, len(data), 8):
        h = ((h ^ int.from_bytes(data[i : i + 8], "little")) * 0x9E3779B97F4A7C15) & mask
        h ^= h >> 29
    return h


def series(program: Path, options: str, folder: Path) -> str:
    """What the program prints of a folder's list of files and writes, as the test lists it."""
    with tempfile.TemporaryDirectory() as scratch:
        out = Path(scratch, "out")
        out.mkdir()
        # The list names the files where the test had them: they are read here.
        listed = (folder / "list.txt").exists()  # else the folder itself is read, by name (-r)
        names = [p.name for p in folder.iterdir()]
        if listed:
            names = [Path(x).name for x in (folder / "list.txt").read_text().splitlines()]
        at = Path(scratch, folder.name)
        at.mkdir()
        for name in names:
            shutil.copy(folder / name, at / name)
        if listed:
            (at / "list.txt").write_text("".join(f"{at / n}\n" for n in names))
        single = ["-s", "y"] if listed or "-r" in options.split() else []
        given = ["-b", "n", "-z", "n", *options.split(), *single, "-o", str(out)]
        given.append(str(at / "list.txt" if listed else at))
        env = dict(os.environ) | {"HOME": scratch}
        done = subprocess.run([str(program), *given], capture_output=True, env=env)
        text = f"=== {folder.name[2:]}\nstatus {done.returncode}\n"
        for printed in (done.stdout, done.stderr):
            shown = OWN.sub("", printed.decode("utf-8", "replace"))
            shown = shown.replace(str(out), "OUT").replace(str(at), "IN").replace("\\", "/")
            text += shown + "\n" * (bool(shown) and not shown.endswith("\n"))
        for path in sorted(p for p in out.rglob("*") if p.is_file()):
            data = path.read_bytes()
            text += f"{path.relative_to(out)} {len(data)} {hashed(data):016x}\n"
        return text


def listed_image(printed: bytes, errors: bytes, name: str, ours: str) -> str:
    """What the program prints of an image, the messages first, as the test lists it."""
    lines = printed.splitlines(True)
    text = b"".join(x for x in lines if not x.startswith(b"@ ")) + errors
    image = [x.decode() for x in lines if x.startswith(b"@ ")]
    if "@ varies" not in ours:  # colours scaled: memory the program never set
        image = [x for x in image if not x.startswith("@ varies")]
    return text.decode("utf-8", "replace").replace(name, "FILE") + "".join(image)


def told(name: str, listed: int, text: str, ours: str) -> bool:
    """Prints the program's hash and the first line that is another one here; whether there is one."""
    same = text == ours
    print(name, listed, hashlib.sha256(text.encode()).hexdigest(), "same" if same else "")
    if not same:
        pairs = itertools.zip_longest(text.splitlines(), ours.splitlines())
        at = next((i, a, b) for i, (a, b) in enumerate(pairs) if a != b)
        print("  first difference, line", *at)
    return not same


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    workspace = Path(os.environ.get("LARMORX_WORKSPACE", compare_headers.WORKSPACE))
    ap.add_argument("--oracle", type=Path, default=workspace / "oracles/dcm2niix-1.0.20241211")
    args = ap.parse_args()
    different = 0
    for name, options in SERIES.items():
        kept = args.folder / name
        if (kept / f"{name}.txt").exists():
            ours = (kept / f"{name}.txt").read_text("utf-8")
            listed = [line[4:] for line in ours.splitlines() if line.startswith("=== ")]
            program = args.oracle.with_name(f"{args.oracle.name}-codecs") / "bin/dcm2niix"
            text = "".join(series(program, options, kept / f"in{i}") for i in listed)
            different += told(name, len(listed), text, ours)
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
        different += told(name, len(listed), "".join(out), ours)
    return min(different, 1)


if __name__ == "__main__":
    sys.exit(main())
