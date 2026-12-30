# SPDX-License-Identifier: Apache-2.0
"""The functions a sampled run spent its CPU time in (``sampler.c``'s file): their shares, largest first.

python -P parts.py SAMPLES [--top 40]
"""

import argparse
import bisect
import collections
import re
import subprocess
from pathlib import Path


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("samples", type=Path)
    p.add_argument("--top", type=int, default=40)
    p.add_argument("--width", type=int, default=170)
    a = p.parse_args()
    maps, places = [], collections.Counter()
    bases: dict[str, int] = {}
    with open(a.samples, encoding="utf-8") as f:
        for line in f:
            if line.startswith("M "):
                words = line[2:].split()
                low, high = (int(v, 16) for v in words[0].split("-"))
                name = words[5] if len(words) > 5 else ""
                bases.setdefault(name, low - int(words[2], 16))
                maps.append((low, high, name))
            else:
                places[int(line, 16)] += 1
    maps.sort()
    lows = [m[0] for m in maps]
    tables: dict[str, tuple[list[int], list[str]]] = {}
    shares: collections.Counter = collections.Counter()
    for place, n in places.items():
        k = bisect.bisect_right(lows, place) - 1
        name = maps[k][2] if k >= 0 and place < maps[k][1] else ""
        if not name.startswith("/"):
            shares[f"[{name or '?'}]"] += n
            continue
        if name not in tables:
            both = ""
            for extra in ([], ["-D"]):
                both += subprocess.run(
                    ["nm", "-C", *extra, "--defined-only", name],
                    capture_output=True,
                    text=True,
                    check=False,
                ).stdout
            rows = sorted(
                (int(m[1], 16), m[2])
                for m in re.finditer(r"^([0-9a-f]+) [tTwWiuV] (.*)$", both, re.M)
            )
            tables[name] = [r[0] for r in rows], [r[1] for r in rows]
        starts, names = tables[name]
        at = bisect.bisect_right(starts, place - bases[name]) - 1
        shares[f"{Path(name).name}: {names[at] if at >= 0 else '?'}"] += n
    total = sum(shares.values())
    print(f"{total} samples")
    for name, n in shares.most_common(a.top):
        print(f"{100 * n / total:6.2f} %  {name[: a.width]}")


if __name__ == "__main__":
    main()
