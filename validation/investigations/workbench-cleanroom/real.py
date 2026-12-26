# SPDX-License-Identifier: Apache-2.0
"""The recorded heads' lines of some Workbench commands (on a functional series where the command takes one), a
clean room's answers judged by value (README.md)."""

import argparse
import shutil
from collections import Counter
from pathlib import Path

from larmorx_validation import oracle_cache
from larmorx_validation.parity import workbench, workbench_real


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("commands", nargs="+", help="metric-mask, ...")
    parser.add_argument("--heads", nargs="+", help="some of the command's (default: all)")
    args = parser.parse_args()
    for name in args.commands:
        command = workbench.commands()[f"workbench-{name}"]
        volumes = command.series
        for head in args.heads or (workbench_real.SERIES if volumes else workbench_real.HEADS):
            oracle_cache.begin_case(f"real-{head}")

            def fill(where: Path, head: str = head, volumes: int = volumes) -> None:
                if volumes:
                    made = workbench_real.series(head, volumes)
                    shutil.copytree(made, where, dirs_exist_ok=True)
                else:
                    workbench_real.fill(head, where)

            at = workbench.Folder(fill, clean_room=True)
            lines = [x.replace("@", side) for x in command.real for side in "LR"]
            how: Counter[str] = Counter()
            wrong = workbench.compare_lines(command, lines, at, how, by_value=True)
            at.close()
            print(
                name,
                head,
                "wrong:" if wrong else "right:",
                dict(how),
                *(x[:400] for x in wrong),
                flush=True,
            )


if __name__ == "__main__":
    main()
