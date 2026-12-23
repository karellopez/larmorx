# SPDX-License-Identifier: Apache-2.0
"""What each correction of mri_watershed's default does to the brain, one at a time.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each recorded classic head: FreeSurfer's ``brainmask.auto.mgz`` (recorded), the port's with
``reproduce`` (the same bytes), with FS-1661, FS-1663 or FS-1664 alone corrected (the example
``fs_watershed_unit`` with ``LARMORX_UPSTREAM_DEFECTS=reproduce WS_CORRECTED=<id>``), with the three
together and the default, each compared with FreeSurfer's and with the ``brainmask.mgz`` of the same
head's v8 run (SynthStrip's mask with the later steps' edits: another method, the same grid) and
with the mask that run's ``synthstrip.mgz`` holds: Dice, and the voxels on each side only.

    python -P validation/probes/fs-watershed/corrections.py <fs_watershed_unit> [--heads <head,...>]
        [--json <file>]

Run it boxed; one line per head and mask; ``CORRECTIONS-END``.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip
ALONE = ["FS-1661", "FS-1663", "FS-1664"]
LTA = "transforms/talairach_with_skull.lta"


def compare(a: np.ndarray, b: np.ndarray) -> dict:
    both = int((a & b).sum())
    return {"dice": 2 * both / (int(a.sum()) + int(b.sum())), "more": int((a & ~b).sum()),
            "less": int((b & ~a).sum())}  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("example", type=Path)
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    runs = ws / "oracles/freesurfer-8.2.0/runs"
    gca = ws / FS_HOME / "average/RB_all_withskull_2020_01_02.gca"
    rows = []

    def brain(mri: Path, corrected: str | None) -> tuple[np.ndarray, list[str]]:
        """The port's brain (``corrected``: the IDs corrected in ``reproduce``; ``None``: the default)."""
        env = {**os.environ, **freesurfer_env(), "WS_TIME": "1", "WS_THREADS": "4"}
        for k in ("LARMORX_UPSTREAM_DEFECTS", "WS_CORRECTED", "WS_OWN_MARKS"):
            env.pop(k, None)
        if corrected is not None:
            env |= {"LARMORX_UPSTREAM_DEFECTS": "reproduce", "WS_CORRECTED": corrected}
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "transforms").mkdir()
            for f in ("T1.mgz", LTA):
                shutil.copyfile(mri / f, Path(d) / f)
            p = subprocess.run([a.example.resolve(), "-T1", "-brain_atlas", gca, LTA, "T1.mgz", "o.mgz"],
                               cwd=d, env=env, capture_output=True, text=True)  # fmt: skip
            if "status 0" not in p.stderr:
                raise SystemExit(p.stderr[-400:])
            ids = sorted({w for w in p.stderr.split() if w.startswith("FS-1")})
            return np.asarray(nb.load(Path(d) / "o.mgz").dataobj) > 0, ids

    for head in a.heads.split(","):
        mri = next((runs / f"{head}-classic/subjects").glob("sub*/mri"))
        v8 = next((runs / f"{head}-v8/subjects").glob("sub*/mri"))
        ref = nb.load(mri / "brainmask.auto.mgz")
        fs = np.asarray(ref.dataobj) > 0
        others = {}
        for name in ("brainmask.mgz", "synthstrip.mgz"):
            im = nb.load(v8 / name)
            if im.shape != ref.shape or not np.allclose(im.affine, ref.affine):
                raise SystemExit(f"{head}: the v8 stream's {name} is on another grid")
            others[name] = np.asarray(im.dataobj) > 0
        masks = [("FreeSurfer", fs, []), ("reproduce", *brain(mri, ""))]
        masks += [(f"{k} alone", *brain(mri, k)) for k in ALONE]
        masks += [("the three", *brain(mri, ",".join(ALONE))), ("the default", *brain(mri, None))]
        for name, m, ids in masks:
            row = {"head": head, "mask": name, "voxels": int(m.sum()), "notices": ids,
                   "against_freesurfer": compare(m, fs),
                   **{f"against_v8_{k.split('.')[0]}": compare(m, o) for k, o in others.items()}}  # fmt: skip
            rows.append(row)
            f = row["against_freesurfer"]
            v, s = row["against_v8_brainmask"], row["against_v8_synthstrip"]
            print(f"{head} {name}: FreeSurfer's {f['dice']:.4f} (+{f['more']} -{f['less']}); v8 brainmask "
                  f"{v['dice']:.4f} (+{v['more']} -{v['less']}); synthstrip {s['dice']:.4f}", flush=True)  # fmt: skip
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    print("CORRECTIONS-END")
    return 0


if __name__ == "__main__":
    sys.exit(main())
