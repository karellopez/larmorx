# SPDX-License-Identifier: Apache-2.0
"""An output folder of the ``larmorprepx`` command beside fMRIPrep's recorded one of the same participant:
which files each has, and how far apart they are.

    python -P outputs_check.py RUN OUTPUT_FOLDER
"""

import json
import sys
from pathlib import Path

from larmorx_validation.prep.measure import compare
from larmorx_validation.prep.record import Recorded


def main() -> None:
    run, out = Recorded(sys.argv[1]), Path(sys.argv[2])
    theirs = run.run.root / "out"
    a, b = (
        {p.relative_to(root) for p in root.rglob("*") if p.is_file() and p.parent.name == "anat"}
        for root in (theirs, out)
    )
    more = sorted(b - a)
    print(f"{len(a)} files of fMRIPrep's, {len(a - b)} missing here: {sorted(map(str, a - b))}")
    print(f"{len(more)} more here, all JSON files: {all(p.suffix == '.json' for p in more)}")
    for p in sorted(a & b):
        if p.suffix == ".json":
            x, y = (json.loads((root / p).read_text("utf-8")) for root in (theirs, out))
            differ = [k for k in sorted(set(x) | set(y)) if x.get(k) != y.get(k)]
            print(f"  {p.name}: fields that differ: {', '.join(differ) or 'none'}")
        elif p.suffix != ".h5":
            name = {"mask": "mask", "dseg": "segmentation"}.get(
                p.name.split(".")[0].split("_")[-1], "t1w"
            )
            d = compare(name, theirs / p, out / p)
            print(f"  {p.name}: {d.text}")


if __name__ == "__main__":
    main()
