# SPDX-License-Identifier: Apache-2.0
"""The open probe (``../freesurfer-mri-ca-normalize-probe/compare.py``) for the clean room, in a work folder of its own.

python -P probe.py --candidate '<program> --upstream-defects {mode}' [--seed 1] [--n 30] [--heads] [--only 1,2]
    [--jobs 2] [--keep] [--json <file>] < /dev/null
"""

from __future__ import annotations

import argparse
import functools
import importlib.util
import sys
from pathlib import Path

from larmorx_validation.parity import freesurfer_words


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0], add_help=False)
    ap.add_argument("--tag", default="cleanroom")
    own, rest = ap.parse_known_args()
    path = Path(__file__).resolve().parents[1] / "freesurfer-mri-ca-normalize-probe" / "compare.py"
    spec = importlib.util.spec_from_file_location("canorm_probe", path)
    probe = importlib.util.module_from_spec(spec)
    sys.modules["canorm_probe"] = probe
    spec.loader.exec_module(probe)
    probe.DIAG_ARG = freesurfer_words.WATCHING  # (what no official program is given)
    drawn = probe.cases
    # (such cases of the open probe become the call without arguments: the others keep their numbers)
    probe.cases = lambda *a: [
        probe.Case([]) if freesurfer_words.watching(c.args) else c for c in drawn(*a)
    ]
    every = probe.heads
    probe.heads = lambda ws: (
        every(ws)[0],
        [c for c in every(ws)[1] if not freesurfer_words.watching(c.args)],
    )
    probe.run = functools.partial(probe.run, tag=own.tag)
    return probe.main(rest)


if __name__ == "__main__":
    raise SystemExit(main())
