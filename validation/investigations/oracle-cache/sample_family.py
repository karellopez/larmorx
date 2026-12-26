# SPDX-License-Identifier: Apache-2.0
"""Copies some entries of every program of a family into another oracle cache, to try ``oracle-cache verify`` on them
without touching the workspace's: ``python -P sample_family.py <into> [--family freesurfer] [--each 6] [--seconds 2.5]
[--seed 1] [--nested]`` (``--nested``: only runs with a folder inside, or beside, their working folder). Then
``python -m larmorx_validation oracle-cache --cache <into> verify --sample 5000 --jobs 3``.

Every entry is read once (some minutes: 60,000 on 2026-12-24)."""

from __future__ import annotations

import argparse
import random
from collections import defaultdict
from pathlib import Path

from copy_entries import copy
from larmorx_validation.oracle_cache.rerun import _relative_places
from larmorx_validation.oracle_cache.store import Store


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split(":")[0])
    ap.add_argument("into", type=Path)
    ap.add_argument("--from", dest="source", type=Path)
    ap.add_argument("--family", default="freesurfer")
    ap.add_argument("--each", type=int, default=6)
    ap.add_argument("--seconds", type=float, default=2.5)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--nested", action="store_true")
    a = ap.parse_args()
    src, dst = Store(a.source), Store(a.into)
    dst.ensure()
    found: dict[str, list[str]] = defaultdict(list)
    for e in src.entries():
        if (
            e.get("policy", {}).get("family") == a.family
            and not e.get("disputed")
            and e.get("seconds", 0) <= a.seconds
            and (not a.nested or _relative_places(e))
        ):
            found[e["parts"]["oracle"].get("program", "")].append(e["key"])
    rng = random.Random(a.seed)
    n = 0
    for program in sorted(found):
        for key in rng.sample(sorted(found[program]), min(a.each, len(found[program]))):
            copy(src, dst, src.read(key))
            n += 1
    print(f"{n} entries of {len(found)} programs into {a.into}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
