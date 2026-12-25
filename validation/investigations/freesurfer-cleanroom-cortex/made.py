# SPDX-License-Identifier: Apache-2.0
"""The made subject of the suite ``freesurfer-segreg`` with 2,562 vertices a hemisphere, for questions asked by hand.

``PYTHONPATH=validation/src python -P made.py <folder>`` writes `<folder>/s1` (a subject; `s2` to `s4` lack something), `bold.mgz` (white
matter darker), `t1.mgz` (brighter), `four.mgz` (four frames), a shift map, registrations, masks, contrasts and labels.
"""

import sys
from pathlib import Path

from larmorx_validation.parity.freesurfer_segreg import fill

if __name__ == "__main__":
    fill(Path(sys.argv[1]), level=4)
