# SPDX-License-Identifier: Apache-2.0
"""The cases of ``crates/larmorx-fs-surfaces/tests/expand.rs`` beside FreeSurfer's official ``mris_expand`` (run, never opened): the
positions of each surface, byte for byte.

    FS_EXPAND_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test expand
    python -P golden.py <folder>
"""

from __future__ import annotations

import re
import shutil
import sys
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_lines as lines

#: Words with which FreeSurfer's programs may print their licence file: never given to them.
WATCHING = re.compile(r"-+(v|w|debug.*|diag.*|gdiag.*)", re.I)


def positions(b: bytes) -> np.ndarray:
    at = b.index(b"\n\n") + 2
    n = int.from_bytes(b[at : at + 4], "big")
    return np.frombuffer(b, ">f4", 3 * n, at + 8).reshape(-1, 3)


def main() -> int:
    def give(where: Path) -> None:
        for p in dump.iterdir():
            if p.suffix != ".out" and p.name != "calls":
                shutil.copyfile(p, where / p.name)

    dump = Path(sys.argv[1])
    good = total = 0
    with lines.folder(give) as at:
        for k, call in enumerate((dump / "calls").read_text().splitlines()):
            if any(WATCHING.fullmatch(w) for w in call.split()):
                raise SystemExit(f"never given to FreeSurfer's program: {call}")
            code, _, err = lines.official("mris_expand", call.split(), at.where, {}, 3000)  # fmt: skip
            if code:
                raise SystemExit(f"{call}: status {code}: {err[-300:]}")
            theirs = positions((at.where / "lh.out").read_bytes())
            mine = positions((dump / f"{k}.out").read_bytes())
            off = np.abs(theirs - mine).max()
            same = theirs.tobytes() == mine.tobytes()
            moved = np.linalg.norm(mine - positions((dump / "lh.a").read_bytes()), axis=1)  # fmt: skip
            good, total = good + same, total + 1
            print(flush=True, end="")
            print(f"{call}: {'the same' if same else 'OTHER'} (largest difference {off:.2g} mm; moved {moved.max():.2f} mm at most)")  # fmt: skip
    print(f"{good} of {total} the same")
    return 0 if good == total else 1


if __name__ == "__main__":
    sys.exit(main())
