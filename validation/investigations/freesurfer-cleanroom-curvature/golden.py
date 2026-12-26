# SPDX-License-Identifier: Apache-2.0
"""The golden cases of ``crates/larmorx-fs-surfaces/tests/curvature.rs`` beside FreeSurfer's official program (run, never opened, through the
oracle-output cache): each file the test left, byte for byte.

    FS_CURVATURE_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test curvature
    python -P golden.py <folder>
"""

from __future__ import annotations

import gzip
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-curvature-compare"))

import curvature as cv  # noqa: E402


#: What the calls read.
GIVEN = ("lh.a", "lh.orig", "lh.smoothwm", "lh.sphere", "lh.patch", "lh.part.asc", "lh.map.mgh")


def content(p: Path) -> bytes:
    """A file's bytes, a compressed one's decompressed (zlib's own are free)."""
    b = p.read_bytes()
    return gzip.decompress(b) if p.suffix == ".mgz" else b


def main() -> int:
    dump = Path(sys.argv[1])
    good = total = 0
    for k, call in enumerate((dump / "calls").read_text().splitlines()):
        d = cv.inf.fresh(cv.top() / "golden" / str(k))
        for name in GIVEN:
            shutil.copyfile(dump / name, d / name)
        given = sorted(d.iterdir())
        run = cv.run_official(call.split(), d, given, [d], 1)
        theirs = {p.name: content(p) for p in d.iterdir() if p not in given}
        mine = {
            p.name.split(".", 1)[1]: content(p)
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
