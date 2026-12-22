# SPDX-License-Identifier: Apache-2.0
"""The names of FreeSurfer's structure labels, from the official ``mri_info``: its report of a volume
prints the name of each frame's label, so volumes whose frames hold every label from -200 to 20,000
(and some beyond) give the list, ``crates/larmorx-fs-volumes/src/label_names.txt``.

``python -P labels.py`` compares that file with the program's answers; ``--write`` writes it.
"""

from __future__ import annotations

import re
import sys
import tempfile
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_file_names as programs
from larmorx_validation.parity import freesurfer_mgh as mgh

NAMES = Path(__file__).resolve().parents[3] / "crates/larmorx-fs-volumes/src/label_names.txt"
LABELS = [*range(-200, 20_001), *range(20_001, 120_000, 997), 2**31 - 1, -(2**31)]


def ask(labels: list[int], where: Path) -> dict[int, str]:
    """The names the program prints for these labels (0 is never printed)."""
    tag = mgh.frames_tag([(label, "", 0.0) for label in labels])
    data = np.zeros((1, 1, 1, len(labels)))
    mgh.write(where / "labels.mgh", mgh.mgh(data, kind=mgh.UCHAR, tags=[tag]))
    code, out, err = programs.official("mri_info", ["labels.mgh"], where, {})
    assert code == 0, err
    found = re.findall(r"\tlabel = (.*) \((-?\d+)\)\n", out)
    assert [int(n) for _, n in found] == [label for label in labels if label]
    return {int(n): name for name, n in found if name}


def main() -> int:
    names: dict[int, str] = {}
    with tempfile.TemporaryDirectory() as folder:
        for k in range(0, len(LABELS), 4000):
            names |= ask(LABELS[k : k + 4000], Path(folder))
    text = "".join(f"{label} {name}\n" for label, name in sorted(names.items()))
    if "--write" in sys.argv:
        NAMES.write_text(text, encoding="utf-8")
    same = NAMES.read_text(encoding="utf-8") == text
    print(f"{len(names)} names, {'the same as' if same else 'NOT'} {NAMES.name}")
    return 0 if same else 1


if __name__ == "__main__":
    raise SystemExit(main())
