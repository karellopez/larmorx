# SPDX-License-Identifier: Apache-2.0
"""mk.py <folder>: the timing batches of fs.io's clean room, one large call each (the probe's
commands, README.md of ../../freesurfer-io-probe): b1 a table of 100,000 rows of 3 numbers read
(TSV::read), b2 the 4-byte swaps of a 4 MiB buffer, b3 100,000 freadInt calls on a C stream,
b4 100,000 znzreadInt calls on a compressed file. Seeded; written as the batch files b<i>.txt."""

import random
import sys
from pathlib import Path


def xs(b: bytes) -> str:
    return "x" + b.hex()


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    r = random.Random(24)
    rows = "".join(
        f"{r.randint(-9999, 9999)}.{r.randint(0, 999):03d}\t{r.uniform(-1e3, 1e3)!r}\t{r.randint(0, 10**6)}\n"
        for _ in range(100_000)
    )
    table = "a\tb\tc\n" + rows
    (out / "b1.txt").write_text(f"@120 tsvread {xs(b't.tsv')} {xs(table.encode())} 0\n")
    buf = bytes(r.getrandbits(8) for _ in range(4 << 20))
    (out / "b2.txt").write_text(f"@120 bswap 4 {len(buf)} {xs(buf)}\n")
    data = bytes(r.getrandbits(8) for _ in range(400_000))
    ops = " ".join(["ri"] * 100_000)
    (out / "b3.txt").write_text(f"@120 cread {xs(data)} {ops}\n")
    zops = " ".join(["zi"] * 100_000)
    (out / "b4.txt").write_text(f"@120 zread 1 {xs(data)} {zops}\n")


if __name__ == "__main__":
    main()
