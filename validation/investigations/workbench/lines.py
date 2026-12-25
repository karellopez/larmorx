# SPDX-License-Identifier: Apache-2.0
"""Some lines of a Workbench suite, printing only what is wrong (README.md)."""

import argparse
import shutil
from collections import Counter
from pathlib import Path

import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity import workbench


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=sorted(workbench.commands()))
    parser.add_argument("groups", nargs="*", help="groups of chosen lines (default: all)")
    parser.add_argument(
        "--random", nargs=2, type=int, metavar=("N", "SEED"), help="drawn lines instead"
    )
    parser.add_argument("--by-value", action="store_true", help="judged as a clean room is")
    parser.add_argument("--keep", type=Path, help="copies the files of a wrong drawn line here")
    args = parser.parse_args()
    command = workbench.commands()[args.suite]
    oracle_cache.begin_case("lines")
    wrong: list[str] = []
    how: Counter[str] = Counter()
    if args.random:
        n, seed = args.random
        rng = np.random.default_rng(seed)
        for i in range(n):
            drawn: list[str] = []
            at = workbench.Folder(lambda where, drawn=drawn: drawn.append(command.draw(rng, where)))
            found = workbench.compare_lines(command, drawn, at, how, by_value=args.by_value)
            if found and args.keep:
                shutil.copytree(at.given, args.keep / f"{seed}-{i}")
            wrong += [f"[{i}] {x}" for x in found]
            at.close()
    else:
        at = workbench.Folder(command.fill)
        for name in args.groups or command.groups:
            wrong += [
                f"{name}: {x}"
                for x in workbench.compare_lines(
                    command, command.groups[name][1], at, how, by_value=args.by_value
                )
            ]
        at.close()
    print("\n".join(x[:400] for x in wrong[:25]))
    print(f"{len(wrong)} wrong; {dict(how)}")


if __name__ == "__main__":
    main()
