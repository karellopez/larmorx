# SPDX-License-Identifier: Apache-2.0
"""What the compiler made of the quick way's loops (``crates/larmorx-fs-atlas/src/quick/``): each innermost loop of a kernel's AVX-512 copy, its
instructions and how many of them work on 64, 32 or 16 bytes at once.

    cargo test --release -p larmorx-fs-atlas --lib --no-run
    python -P kernels.py <the test program that cargo names> [<kernel: Slab, Gap, Pull, Trials, Columns, ...>]

A kernel whose loops show ``xmm`` where ``zmm`` is expected was not made for wide vectors: a closure given to an array's ``map``, a comparison
gathered over the lanes. Their times: ``cargo test --release -p larmorx-fs-atlas --lib quick::tests::times -- --ignored --nocapture``.
"""

from __future__ import annotations

import collections
import re
import subprocess
import sys


def main() -> None:
    program, wanted = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else ""
    text = subprocess.run(["objdump", "-d", "--no-show-raw-insn", "-C", program], capture_output=True, text=True, check=True).stdout  # fmt: skip
    kernels, name = collections.defaultdict(list), None
    for line in text.splitlines():
        if head := re.match(r"[0-9a-f]+ <(.*)>:$", line):
            name = head[1] if "quick" in head[1] and "avx512" in head[1] else None
        elif name and "\t" in line:
            kernels[name.split("::")[-1].rstrip(">")].append(line.split("\t"))
    for kernel, code in kernels.items():
        if wanted and kernel != wanted:
            continue
        print(f"{kernel}: {len(code)} instructions")
        at = {int(c[0].strip(" :"), 16): i for i, c in enumerate(code)}
        jumps = ((i, re.match(r"j\w+\s+([0-9a-f]+)", c[1])) for i, c in enumerate(code))
        loops = [(at[int(m[1], 16)], i) for i, m in jumps if m and at.get(int(m[1], 16), i + 1) <= i]  # fmt: skip
        for a, b in sorted(loops):
            if any(a <= c and d <= b and (c, d) != (a, b) for c, d in loops):
                continue
            words = [c[1] for c in code[a : b + 1]]
            size = lambda w: next((r for r in ("zmm", "ymm", "xmm") if r in w), "other")  # noqa: E731
            print(f"  at {a}: {b - a + 1} instructions, {dict(collections.Counter(map(size, words)))}")  # fmt: skip


if __name__ == "__main__":
    main()
