# SPDX-License-Identifier: Apache-2.0
"""The recorded heads' lines of some Workbench commands, a clean room's answers judged by value (README.md)."""

import argparse
from collections import Counter

from larmorx_validation import oracle_cache
from larmorx_validation.parity import workbench, workbench_real


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("commands", nargs="+", help="metric-mask, ...")
    parser.add_argument("--heads", nargs="+", default=list(workbench_real.HEADS))
    args = parser.parse_args()
    for name in args.commands:
        command = workbench.commands()[f"workbench-{name}"]
        for head in args.heads:
            oracle_cache.begin_case(f"real-{head}")
            at = workbench.Folder(
                lambda where, head=head: workbench_real.fill(head, where), clean_room=True
            )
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
