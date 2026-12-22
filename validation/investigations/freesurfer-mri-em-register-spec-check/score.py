# SPDX-License-Identifier: Apache-2.0
"""The registration criterion of transforms, by the spec's model (``model.py``): run by the open comparison
tool (``../freesurfer-mri-em-register-compare/emreg.py``), read by nobody of the clean room.

    python -P score.py <skull|brain> <nu.mgz> --scale <wm>/<peak> [--mask <brainmask.mgz>] <name>=<lta> ...

Per transform the mean log probability of FreeSurfer's thinned samples (the search's criterion) and of all
samples (the final alignment's), as JSON. ``--scale``: the intensity scale FreeSurfer used on these inputs
(its two printed whole numbers).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "freesurfer-mri-ca-register-compare")]

from compare import fs_home, read_mgz, ws  # noqa: E402
from model import Atlas, Scorer, read_lta  # noqa: E402

#: recon-all's two calls: the atlas and the unknown samples' neighbourhood.
CALLS = {"skull": ("RB_all_withskull_2020_01_02.gca", 5), "brain": ("RB_all_2020-01-02.gca", 3)}


def atlas(call: str) -> Atlas:
    name, _ = CALLS[call]
    a = Atlas(
        fs_home() / "average" / name,
        ws() / "oracles" / "inputs" / "fs-em-register" / "atlas" / f"{call}.npz",
    )
    a.regularise()
    return a


def scaled(nu: Path, scale: float, mask: Path | None) -> np.ndarray:
    """The input as the search sees it: scaled (cut to 0..255, truncated), 0 where the mask is below 5."""
    v, _, _ = read_mgz(nu)
    v = np.clip(v.astype(np.float32) * np.float32(scale), 0, 255).astype(np.uint8)
    if mask is not None:
        m, _, _ = read_mgz(mask)
        v[m < 5] = 0
    return v


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("call", choices=list(CALLS))
    ap.add_argument("nu", type=Path)
    ap.add_argument("--scale", default="1/1")
    ap.add_argument("--mask", type=Path)
    ap.add_argument("transforms", nargs="+")
    args = ap.parse_args()
    wm, peak = (int(x) for x in args.scale.split("/"))
    a, un = atlas(args.call), CALLS[args.call][1]
    v = scaled(args.nu, wm / peak, args.mask)
    thin, every = Scorer(a, a.stable_samples(8, un), v), Scorer(a, a.all_samples(un), v)
    out = {}
    for item in args.transforms:
        name, path = item.split("=", 1)
        m = read_lta(Path(path))
        out[name] = {"thinned": thin(m), "all": every(m)}
    print(json.dumps(out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
