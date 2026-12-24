# SPDX-License-Identifier: Apache-2.0
"""A stand-in for a clean room (README.md): another ``wb_command``, whose files' numbers are then shaken a little.

``shaken.py <share> <program> <arguments ...>``: every float array of a GIFTI file or volume the program writes gets
noise of at most ``share`` of its largest value (or, for a surface, coordinate); zeros and regions of 0 and 1 stay."""

import base64
import gzip
import re
import subprocess
import sys
import time
import zlib
from pathlib import Path

import numpy as np


def noise(v: np.ndarray, share: float, rng: np.random.Generator) -> np.ndarray:
    """The values shaken."""
    finite = v[np.isfinite(v)]
    if not len(finite) or np.isin(finite, (0, 1)).all():
        return v
    return np.where(v == 0, v, v + rng.uniform(-share, share, v.shape) * np.abs(finite).max()).astype("<f4")  # fmt: skip


def shaken(content: bytes, share: float, rng: np.random.Generator) -> bytes:
    """A file with its numbers shaken."""
    if b"<GIFTI" in content:

        def one(m: re.Match[bytes]) -> bytes:
            if b"NIFTI_TYPE_FLOAT32" not in m[1]:
                return m[0]
            v = noise(np.frombuffer(zlib.decompress(base64.b64decode(m[2])), "<f4"), share, rng)
            return m[1] + base64.b64encode(zlib.compress(v.tobytes(), 1)) + b"</Data>"

        return re.sub(rb"(?s)(<DataArray.*?<Data>)([^<]*)</Data>", one, content)
    if content[:2] == b"\x1f\x8b":
        content = gzip.decompress(content)
    if content[344:348] == b"n+1\0" and content[70:72] == b"\x10\0":
        start = int(np.frombuffer(content[108:112], "<f4")[0])
        v = noise(np.frombuffer(content[start:], "<f4"), share, rng)
        return gzip.compress(content[:start] + v.tobytes(), 1)
    return content


def main() -> None:
    share, argv = float(sys.argv[1]), sys.argv[2:]
    start = time.time_ns() - 10_000_000
    p = subprocess.run(argv, check=False)
    rng = np.random.default_rng(sum(map(len, argv)))
    for f in Path.cwd().iterdir():
        if not f.is_symlink() and f.is_file() and f.stat().st_mtime_ns >= start:
            f.write_bytes(shaken(f.read_bytes(), share, rng))
    raise SystemExit(p.returncode)


if __name__ == "__main__":
    main()
