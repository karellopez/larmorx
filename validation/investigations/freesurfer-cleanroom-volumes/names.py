# SPDX-License-Identifier: Apache-2.0
"""``getfullpath`` on names of your own: FreeSurfer 8.2.0's script (run, never opened) beside
larmorx's clean room, in the folder of the parity suite ``freesurfer-file-names``
(``specs/getfullpath.md`` §7). The clean-room implementer's way to ask the script a question.

    python -P names.py show NAME ...              # what FreeSurfer's script answers
    python -P names.py compare NAME ...           # and larmorx, with reproduce and by default
    python -P names.py random --n 2000 --seed 1   # names made of pieces: the differences
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "src"))

from larmorx_validation.parity import freesurfer_file_names as suite


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("what", choices=("show", "compare", "random"))
    ap.add_argument("names", nargs="*")
    ap.add_argument("--where", default=".", help="the folder inside the names' folder")
    ap.add_argument("--n", type=int, default=1000)
    ap.add_argument("--seed", type=int, default=1)
    args = ap.parse_args()
    with suite.names_folder() as folder:
        where, env = folder / args.where, {"HOME": str(folder / "real")}

        def say(*what: object) -> None:
            print(*(str(w).replace(str(folder), "<DIR>") for w in what))

        if args.what != "random":
            for name in args.names:
                say(repr(name), suite.official("getfullpath", [name], where, env))
                if args.what == "compare":
                    for mode in ("reproduce", "fix"):
                        say("   ", mode, *suite.larmorx("getfullpath", [name], where, env, mode))
            return 0
        rng = np.random.default_rng(args.seed)
        counts: dict[str, int] = {}
        for name in (suite.draw(rng) for _ in range(args.n)):
            problem, defect = suite.compare_name(name, where, env)
            if problem:
                say(repr(name), problem)
            key = "wrong" if problem else defect or "the name as given"
            counts[key] = counts.get(key, 0) + 1
        print(counts)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
