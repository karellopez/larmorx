# SPDX-License-Identifier: Apache-2.0
"""larmorx's ``recon-all`` with its commands side by side, beside itself with one command after the other:

    python -m larmorx_validation.recon_all.together <stand-in> <candidate> [--lines <calls.txt>] [--drawn 200] [--seed 1] [--threads 4] [--mode fix]

The stand-ins take a time of their own for every call (``STAND_SLOW``), so that they end in another order than they began. Compared: the exit
status, both streams, the log and every other file, line by line; the calls of the programs as a set, as their order is what differs. A run that
fails leaves what was begun beside the program that failed: there the files of later steps are not compared."""

import argparse
import re
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

from larmorx_validation.recon_all import ask, compare, draw, recon

HERE = Path(__file__).parent


def difference(one: dict, side: dict) -> list[str]:
    failed = one["status"] != 0
    found = compare.difference(one, side, 6)
    # (what the machine says of itself in this moment)
    found = [f for f in found if not re.match(r"\S*/scripts/(cpuinfo|proc\.status|meminfo)", f)]
    if failed:
        # (what ran beside the program that failed is there, and its calls are in the list)
        found = [
            f
            for f in found
            if not re.match(r"calls \+|files more|calls \.\.\.|[^/ ]+/(?!scripts/recon-all)", f)
        ]
    return found


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("stand", type=Path)
    p.add_argument("candidate")
    p.add_argument("--lines", type=Path, default=HERE / "calls.txt")
    p.add_argument("--only", default="")
    p.add_argument("--drawn", type=int, default=0)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--threads", default="4")
    p.add_argument("--slow", default="60", help="milliseconds that a call takes at the most")
    p.add_argument("--mode", default="fix")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--show", type=int, default=12)
    a = p.parse_args()
    if a.drawn:
        rng = np.random.default_rng(a.seed)
        lines = [draw.draw(rng, k % 4 == 3) for k in range(a.drawn)]
    else:
        text = a.lines.read_text().splitlines()
        lines = [x for x in text if x.strip() and not x.startswith("#")]
    # (with -dontrun nothing runs)
    lines = [x for x in lines if a.only in x and "-dontrun" not in x]
    r = recon.Recon(a.stand, [a.candidate])

    count = [0, 0, 0]

    def one(line: str) -> list[str]:
        answers = []
        for threads, slow in (("1", "0"), (a.threads, a.slow)):
            words = f"{line} @env=LARMORX_RECON_ALL_AT_ONCE={threads} @env=STAND_SLOW={slow}"
            answers.append(ask.ask(r, "larmorx", a.mode, words))
        pairs = list(zip(*answers, strict=True))
        for x, y in pairs:
            count[0] += len(x["calls"])
            count[1] += x["calls"] != y["calls"]
            count[2] += x["status"] != 0
        return [d for x, y in pairs for d in difference(x, y)]

    same = shown = 0
    with ThreadPoolExecutor(a.jobs) as pool:
        for line, found in zip(lines, pool.map(one, lines), strict=True):
            same += not found
            if found and shown < a.show:
                shown += 1
                print("##", line, *(f"\n   {x[:260]}" for x in found[:8]))
    print(f"{same} of {len(lines)} the same, one after the other and on {a.threads} threads")
    print(f"{count[0]} programs called; {count[1]} runs called them in another order; {count[2]} runs failed")
    # (a check in which nothing ran, or nothing beside anything, says nothing)
    return int(same < len(lines) or not count[1])


if __name__ == "__main__":
    raise SystemExit(main())
