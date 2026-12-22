# SPDX-License-Identifier: Apache-2.0
"""mri_watershed's golden value: FreeSurfer 8.2.0's code on the port's golden inputs.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The golden cases (``crates-freesurfer/larmorx-freesurfer-classic/tests/mri_watershed_golden/``) are a
head of 96^3 voxels, which the program would conform to 256^3 first: the harness ``ws_unit``
(``build_unit.sh``: FreeSurfer's ``mri_watershed.cpp`` with the official build's flags and libraries)
with ``WS_NOCONFORM=1`` takes it as it is, and ``WS_QUIET=1`` leaves the program's own output alone.
Each case's status, streams (masked as the test masks them) and outputs' digests make the text whose
SHA-256 is ``OFFICIAL_SHA256``; the port's own text beside it, case by case.

    python -P validation/probes/fs-watershed/golden.py <fs_watershed_golden>

Run it boxed. ``GOLDEN-PASS`` when the port's ``reproduce`` text is FreeSurfer's.
"""

from __future__ import annotations

import hashlib
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer_unit import freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402


def main() -> int:
    ex = Path(sys.argv[1]).resolve()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    unit = ws / "oracles/freesurfer-8.2.0-probes/fs-watershed/ws_unit"

    def tool(*a: object) -> str:
        return subprocess.run(
            [ex, *map(str, a)], check=True, capture_output=True, text=True
        ).stdout  # fmt: skip

    text = ""
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        tool("inputs", d)
        env = {k: v for k, v in os.environ.items() if not k.startswith(("DIAG", "FS_"))}
        env.update(freesurfer_env())
        env.update({"FREESURFER_HOME": str(d / "home"), "WS_NOCONFORM": "1", "WS_QUIET": "1",
                    "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1"})  # fmt: skip
        for line in tool("cases").splitlines():
            k, args, outs = line.split("\t")
            p = subprocess.run(
                [unit, *args.split()], cwd=d, env=env, capture_output=True, text=True
            )
            rc = 128 - p.returncode if p.returncode < 0 else p.returncode
            (d / "out.txt").write_text(p.stdout, encoding="utf-8")
            (d / "err.txt").write_text(p.stderr, encoding="utf-8")
            masked = tool("mask", d / "out.txt", d / "err.txt").rstrip("\n")
            text += f"case {k} {rc}\n{masked}\n".replace(str(d / "home"), "@HOME@")
            for name in outs.split():
                text += f"{name} {tool('digest', d / name).strip()}\n"
                (d / name).unlink(missing_ok=True)
        port = {m: tool("run", d, m, n) for m, n in (("reproduce", 1), ("fix", 1))}
        threads = {m: tool("run", d, m, 4) for m in port}
    for m in port:
        if threads[m] != port[m]:
            print(f"{m}: the text at 4 threads differs from one thread's")
            return 1
    a, b = text.splitlines(), port["reproduce"].splitlines()
    if a != b:
        n = next(
            (i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y), min(len(a), len(b))
        )
        print(f"DIFFERS at line {n}: {a[n : n + 2]} vs {b[n : n + 2]}")
    if len(sys.argv) > 2:
        Path(sys.argv[2]).write_text(text, encoding="utf-8")
    print(f"OFFICIAL_SHA256 {hashlib.sha256(text.encode()).hexdigest()}")
    print(f"FIX_SHA256 {hashlib.sha256(port['fix'].encode()).hexdigest()}")
    print("GOLDEN-PASS" if a == b else "GOLDEN-FAIL")
    return 0 if a == b else 1


if __name__ == "__main__":
    sys.exit(main())
