# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: B023 (the small functions are used only inside the turn of the loop that makes them)
"""recordings_check.py [run ...]: every file of the recorded FreeSurfer subjects against the recording's own list (size and SHA-256); files the recording does not know, named. Reads only."""

import hashlib
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

# the workspace beside this repository (from a worktree: LARMORX_WORKSPACE)
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE") or Path(__file__).resolve().parents[4])
R = WORKSPACE / "oracles" / "freesurfer-8.2.0" / "runs"


def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while b := f.read(1 << 20):
            h.update(b)
    return h.hexdigest()


bad = 0
for run in sys.argv[1:] or sorted(
    p.name for p in R.iterdir() if (p / "record/state.json").is_file()
):
    st = json.loads((R / run / "record/state.json").read_text())["files"]
    # (the longitudinal runs have links to the subjects they read beside their own)
    own = (p for p in (R / run / "subjects").glob("sub-*") if not p.is_symlink())
    sub = next(own, None)

    def one(k):
        p = sub / k[0]
        return (
            None
            if p.is_symlink()
            else f"missing {k[0]}"
            if not p.is_file()
            else None
            if p.stat().st_size == k[1][0] and sha(p) == k[1][2]
            else f"CHANGED {k[0]}"
        )

    with ThreadPoolExecutor(4) as ex:
        r = [x for x in ex.map(one, st.items()) if x]
    extra = [
        str(p.relative_to(sub))
        for p in sub.rglob("*")
        if p.is_file() and not p.is_symlink() and str(p.relative_to(sub)) not in st
    ]
    bad += len([x for x in r if x.startswith("CHANGED")])
    print(
        f"{run}: {len(st)} recorded, {len(r)} not the same {r[:4]}, {len(extra)} unknown {extra[:4]}",
        flush=True,
    )
print("CHANGED in all:", bad)
