# SPDX-License-Identifier: Apache-2.0
"""The golden cases of ``crates/larmorx-fs-surfaces/tests/smooth.rs`` beside FreeSurfer's official program (run, never opened, through the
oracle-output cache): the numbers of each surface the test left, and the maps byte for byte.

    FS_SMOOTH_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test smooth
    python -P golden.py <folder>
"""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-curvature-compare"))

import curvature as cv  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

GIVEN = ("lh.a", "lh.smoothwm", "lh.sphere")


def numbers(b: bytes) -> bytes:
    """A surface from its counts to the end of its faces; another file whole."""
    if b[:3] != b"\xff\xff\xfe":
        return b
    at = b.index(b"\n\n") + 2
    count = [int.from_bytes(b[at + k : at + k + 4], "big") for k in (0, 4)]
    return b[at : at + 8 + 12 * sum(count)]


def main() -> int:
    dump = Path(sys.argv[1])
    good = total = 0
    for k, call in enumerate((dump / "calls").read_text().splitlines()):
        d = cv.inf.fresh(cv.top() / "golden-smooth" / str(k))
        for name in GIVEN:
            shutil.copyfile(dump / name, d / name)
        run = oracle_cache.run(["mris_smooth", *call.split()], env=cv.official_env(1, d), cwd=d, outputs=[d], policy=cv.sp.policy(1), timeout=600,
                               runner="fs-smooth-golden", inputs=[d / n for n in GIVEN])  # fmt: skip
        theirs = {p.name: numbers(p.read_bytes()) for p in d.iterdir() if p.name not in GIVEN}
        mine = {
            p.name.split(".", 1)[1]: p.read_bytes()
            for p in dump.iterdir()
            if p.name.startswith(f"{k}.")
        }
        same = run.returncode == 0 and mine == theirs
        good, total = good + same, total + 1
        print(f"{call}: {'the same' if same else 'OTHER'} ({len(theirs)} files)")
    print(f"{good} of {total} the same")
    return 0 if good == total else 1


if __name__ == "__main__":
    sys.exit(main())
