# SPDX-License-Identifier: Apache-2.0
"""How FreeSurfer's ``mri_binarize --fix-vol-topo`` ends on a volume that is one sphere already (FS-1021: the
volume it writes was freed), started as the suite starts it, many times.

    scripts/orchestration/boxed.sh 10 python -P \\
        validation/investigations/freesurfer-cleanroom-volumes/endless_outcomes.py [runs]
"""

from __future__ import annotations

import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_binarize as suite
from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_lines import capped, words_of

#: Which of the suite's seeded volumes (seed 2, counted from 0).
WHICH = 926
SECONDS = 20


def once(_: int) -> str:
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        where = Path(folder)
        rng = np.random.default_rng(suite.RANDOM["standard"][1])
        for _k in range(WHICH + 1):
            line = suite.draw(rng, where)
        words, env = words_of(line)
        code, _, _ = official(suite.PROGRAM, words, where, env, SECONDS)
    return f"no end in {SECONDS} s" if code is None else f"status {code}"


def main() -> int:
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 100
    with capped("1500G"), ThreadPoolExecutor(3) as pool:
        print(dict(Counter(pool.map(once, range(runs)))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
