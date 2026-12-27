# SPDX-License-Identifier: Apache-2.0
"""One call's peak of memory with several builds of larmorx, and what it is made of (README.md).

    python -P peaks.py <name>=<checkout> [<name>=<checkout> ...]

Each checkout holds ``python/larmorx`` with a built ``_core.abi3.so``. Needs FreeSurfer 8.2.0's
programs (the memory tests' own search) and Linux's /proc."""

from __future__ import annotations

import importlib
import os
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(HERE / "validation/src"), str(HERE / "tests/parity")]
LINE = ["mri_convert", "bytes.mgz", "--fwhm", "2", "out.mgh"]
PAIRS = 9


def kinds(cmd: list[str], env: dict[str, str], where: Path) -> tuple[float, float]:
    """The program's own memory and the pages of files (MiB) when their sum is largest."""
    best = (0.0, 0.0)
    p = subprocess.Popen(
        cmd, env=env, cwd=where, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    while p.poll() is None:
        try:
            words = Path(f"/proc/{p.pid}/status").read_text(encoding="ascii").split()
        except OSError:
            break
        if "RssAnon:" in words:
            now = tuple(int(words[words.index(k) + 1]) / 1024 for k in ("RssAnon:", "RssFile:"))
            best = max(best, now, key=sum)
    return best


def main() -> None:
    heads = importlib.import_module("larmorx_validation.parity.freesurfer_make_uchar")
    memory = importlib.import_module("test_memory_peak")
    start = [sys.executable, "-m", "larmorx"]
    call = [*start, "--implementation", "clean-room", "freesurfer", *LINE]
    with tempfile.TemporaryDirectory() as folder:
        where = Path(folder)
        memory._made_heads(heads.mgh, where)
        theirs = statistics.median(memory._original_peak_of(LINE, where)[1] for _ in range(3))
        print(f"FreeSurfer {theirs:.1f} MiB: the call may need {memory.RATIO * theirs:.1f} more")
        for name, checkout in (x.split("=", 1) for x in sys.argv[1:]):
            env = dict(os.environ) | {"PYTHONPATH": f"{checkout}/python"}
            more = []
            for _ in range(PAIRS):
                entry = memory.entry_peak(env, where)
                more.append(memory._peak_run(call, env, where)[1] - entry)
            (a0, f0), (a1, f1) = (
                [
                    statistics.median(v)
                    for v in zip(*(kinds(c, env, where) for _ in range(PAIRS)), strict=True)
                ]
                for c in ([*start, "--version"], call)
            )
            print(
                f"{name}: {statistics.median(more):.2f} more than the entry point "
                f"[{min(more):.2f}, {max(more):.2f}]; own memory {a1 - a0:.2f}, "
                f"pages of files {f1 - f0:.2f}",
                flush=True,
            )


if __name__ == "__main__":
    main()
