# SPDX-License-Identifier: Apache-2.0
"""mk.py <folder>: the timing batches of fs.io's clean room, one large call each (the probe's
commands, README.md of ../../freesurfer-io-probe): b1 a table of 100,000 rows of 3 numbers read
(TSV::read), b2 the 4-byte swaps of a 4 MiB buffer, b3 100,000 freadInt calls on a C stream,
b4 100,000 znzreadInt calls on a compressed file; part 2: b5 a binary colour table of 50,000
entries read on a C stream and b6 on a compressed file (CTABreadFromBinary), b7 20,000 tags written
(FStagsIO, `.mgz` form, compressed), b8 20,000 tags read back (read_tagid_len and read_dof), b9
the labels of a 64 x 64 x 64 morph read (read_gcamorph_labels). Seeded; written as the batch files
b<i>.txt."""

import random
import struct
import sys
from pathlib import Path


def xs(b: bytes) -> str:
    return "x" + b.hex()


def be32(v: int) -> bytes:
    return struct.pack(">i", v)


def be64(v: int) -> bytes:
    return struct.pack(">q", v)


def colour_table(r: random.Random, n: int) -> bytes:
    """A second-version binary colour table of n entries (§13's layout)."""
    b = be32(-2) + be32(n) + be32(8) + b"lut.txt\x00" + be32(n)
    for i in range(n):
        name = f"structure-{i}".encode()
        b += be32(i) + be32(len(name) + 1) + name + b"\x00"
        b += b"".join(be32(r.randint(0, 255)) for _ in range(4))
    return b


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
    ct = colour_table(r, 50_000)
    (out / "b5.txt").write_text(f"@120 ctr 0 {xs(ct)}\n")
    (out / "b6.txt").write_text(f"@120 ctr 1 1 {xs(ct)}\n")
    dofs = [r.randint(-1000, 1000) for _ in range(20_000)]
    (out / "b7.txt").write_text("@120 fsw 1 0 " + " ".join(f"dof {d}" for d in dofs) + "\n")
    tags = b"".join(be32(7) + be64(4) + be32(d) for d in dofs)
    (out / "b8.txt").write_text(f"@120 fsr 0 {xs(tags)} 0 " + " ".join(["t 0 o"] * 20_000) + "\n")
    labels = b"".join(be32(r.randint(0, 255)) for _ in range(64**3))
    (out / "b9.txt").write_text(f"@120 fsr 0 {xs(be32(12) + labels)} 0 t 0 l 64 64 64\n")


if __name__ == "__main__":
    main()
