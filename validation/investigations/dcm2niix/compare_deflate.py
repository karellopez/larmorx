# SPDX-License-Identifier: Apache-2.0
"""Compare larmorx's port of miniz's compressor with miniz itself, byte for byte.

    python -P validation/investigations/dcm2niix/compare_deflate.py [--count N] [--seed S] [--files FILE ...]

miniz is the copy in dcm2niix's own release, built here with a few lines around it that feed it as
dcm2niix does (a head of 352 bytes, then the rest); larmorx is ``cargo build --release -p larmorx-core
--example miniz_deflate``, fed in pieces of any size. Data: noise, runs, ramps, texts, few and many
different bytes, smooth images of 16 bits, repeats at every distance, mixtures; 0 to 3 million bytes;
levels 1 to 10. ``--files``: whole files at every level instead, and of each the size and CRC-32 of miniz's ten
answers one after the other (the constants of ``crates/larmorx-core/src/miniz/deflate.rs``). Exit status 1
when any differs.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import os
import random
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import numpy as np

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
SOURCE = WORKSPACE / "tags/dcm2niix-v1.0.20241211/console"
HARNESS = r"""
#include "miniz.c"
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {
  size_t n = 0, room = 1 << 20, r, head, out;
  unsigned char *b = malloc(room), *o;
  mz_stream s;
  while ((r = fread(b + n, 1, room - n, stdin)) > 0) {
    n += r;
    if (n == room) { room *= 2; b = realloc(b, room); }
  }
  head = n < 352 ? n : 352;
  memset(&s, 0, sizeof s);
  out = mz_compressBound(n);
  o = malloc(out);
  s.next_out = o; s.avail_out = out;
  if (mz_deflateInit(&s, atoi(argv[1])) != MZ_OK) return 1;
  s.next_in = b; s.avail_in = head; mz_deflate(&s, MZ_NO_FLUSH);
  s.next_in = b + head; s.avail_in = n - head; mz_deflate(&s, MZ_FINISH);
  fwrite(o + 2, 1, s.total_out - 6, stdout); /* without zlib's own frame */
  return 0;
}
"""


def made(seed: int, large: bool = False) -> bytes:
    r, rng = random.Random(seed), np.random.default_rng(seed)
    n = r.choice([0, 1, 2, 3, 4, 40, 47, 48, 300, 352, 5000, 32768, 33000, 70000, 300000, 3000000])
    if large:  # 128 KiB is the least that is shared
        n = r.choice([131072, 131330, 196608, r.randint(130_000, 4_000_000)])
    n = max(0, n + r.randint(-3, 3))

    def piece(n: int) -> bytes:
        kind = r.randrange(9)
        if kind == 0:
            return rng.integers(0, 256, n, "u1").tobytes()
        if kind == 1:
            return bytes([r.randrange(256)]) * n
        if kind == 2:
            return (
                (np.arange(n) * r.choice([1, 3, 257]) >> r.choice([0, 3, 8])).astype("u1").tobytes()
            )
        if kind == 3:
            return rng.choice(rng.integers(0, 256, r.choice([2, 3, 17]), "u1"), n).tobytes()
        if kind == 4:  # an image: smooth, with noise
            x = np.cumsum(rng.normal(0, r.choice([0.3, 3, 40]), n // 2 + 1)) + 900
            return x.astype("<i2").tobytes()[:n]
        if kind == 5:  # repeats at one distance
            part = rng.integers(
                0, 256, r.choice([1, 2, 5, 258, 8191, 8193, 32767, 32768, 32769]), "u1"
            )
            return np.resize(part, n).tobytes()
        if kind == 6:
            words = [bytes(rng.integers(97, 123, r.randint(1, 12), "u1")) for _ in range(300)]
            return b" ".join(r.choices(words, k=n // 4 + 1))[:n]
        if kind == 7:  # skewed: long codes
            return np.minimum(rng.geometric(r.choice([0.5, 0.05]), n), 255).astype("u1").tobytes()
        return (rng.integers(0, 256, n, "u1") * (rng.random(n) < 0.02)).astype("u1").tobytes()

    if r.random() < 0.5:
        return piece(n)
    cuts = sorted(r.randint(0, n) for _ in range(r.randint(1, 5)))
    return b"".join(piece(b - a) for a, b in zip([0, *cuts], [*cuts, n], strict=True))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--count", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--files", nargs="+", type=Path)
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--large", action="store_true", help="data that is worth several threads only")
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/miniz_deflate")
    args = ap.parse_args()
    with tempfile.TemporaryDirectory() as scratch:
        program = Path(scratch, "miniz")
        build = ["gcc", "-O2", "-w", f"-I{SOURCE}", "-x", "c", "-", "-o", str(program)]
        subprocess.run(build, input=HARNESS.encode(), check=True)

        answers: dict[tuple[Path, int], bytes] = {}

        def one(case: tuple) -> tuple[bool, str, int, int]:
            source, level, piece = case
            data = source.read_bytes() if isinstance(source, Path) else made(source, args.large)
            theirs = subprocess.run([program, str(level)], input=data, capture_output=True).stdout
            command = [args.port, str(level), str(piece), str(args.threads)]
            ours = subprocess.run(command, input=data, capture_output=True).stdout
            whole = zlib.decompress(ours, -15) == data if ours else False
            if isinstance(source, Path):
                answers[source, level] = theirs
            return (
                ours == theirs and whole,
                f"{source} level {level} piece {piece}",
                len(data),
                len(ours),
            )

        r = random.Random(args.seed)
        if args.files:
            cases = [(f, level, 1 << 20) for f in args.files for level in range(1, 11)]
        else:
            pieces = [1 << 20, 352, 1000, 7919]
            its = range(args.seed * 1_000_000, args.seed * 1_000_000 + args.count)
            cases = [(i, r.randint(1, 10), r.choice(pieces)) for i in its]
        same = total = small = 0
        with concurrent.futures.ThreadPoolExecutor(3) as pool:
            for ok, name, n, packed in pool.map(one, cases):
                same += ok
                total += n
                small += packed
                if not ok:
                    print("different:", name, n)
        for file in args.files or []:
            its = b"".join(answers[file, level] for level in range(1, 11))
            print(file.stem.replace("-", " "), len(its), f"{zlib.crc32(its):08x}")
    print(f"{len(cases)} cases, {total} bytes to {small}, the same {same}")
    return int(same != len(cases))


if __name__ == "__main__":
    sys.exit(main())
