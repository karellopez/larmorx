# SPDX-License-Identifier: Apache-2.0
"""An output folder of the ``larmorprepx`` command beside fMRIPrep's recorded one of the same participant:
which files each has, and how far apart they are.

    python -P outputs_check.py RUN OUTPUT_FOLDER
"""

import sys
from pathlib import Path

from larmorx_validation.prep.measure import Transform, compare
from larmorx_validation.prep.record import Recorded

PARTS = ("anat", "fmap", "func")


def main() -> None:
    run, out = Recorded(sys.argv[1]), Path(sys.argv[2])
    theirs = run.run.root / "out"
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    a, b = (
        {p.relative_to(root) for p in root.rglob("*") if p.is_file() and p.parent.name in PARTS}
        for root in (theirs, out)
    )
    more = sorted(b - a)
    print(f"{len(a)} files of fMRIPrep's, {len(a - b)} missing here: {sorted(map(str, a - b))}")
    print(
        f"{len(more)} more here; but for JSON files: {[p.name for p in more if p.suffix != '.json']}"
    )
    for p in sorted(a & b):
        x, y = theirs / p, out / p
        if p.suffix == ".h5":
            x, y = (Transform((f,), mask) for f in (x, y))
        end = p.name.split(".")[0].split("_")[-1]
        d = compare({"mask": "mask", "dseg": "segmentation"}.get(end, end), x, y)
        print(f"  {p.name}: {d.verdict}: {d.text}")


if __name__ == "__main__":
    main()
