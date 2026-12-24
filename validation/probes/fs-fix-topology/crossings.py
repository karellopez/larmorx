# SPDX-License-Identifier: Apache-2.0
"""FS-1756 on the recorded heads: the faces that cut each other in mris_fix_topology's file, and what the default does with them.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

FreeSurfer's file keeps the crossings that its own program ``mris_remove_intersection`` takes out of a surface. So for each
surface the port's default wrote (``--kept``: a folder of ``<run>-<step>.premesh``, kept by the replays), FreeSurfer's
``mris_remove_intersection`` (through the oracle-output cache) is run on the recording's file of the same step: its result is
what ``mris_fix_topology`` would have written had it worked on the positions it writes. The default's surface must be that one: the
same faces, and every position within 0.0001 mm (not to the last bit: a vertex's neighbours stand in another order in a surface read
from a file than in one that has just been mended, and so are summed). The vertices it moved, and how far, are printed.

    python -P validation/probes/fs-fix-topology/crossings.py --kept <folder> [--json <file>]
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer.cli import _recording
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
from larmorx_validation.oracle_cache.store import workspace

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")


def crossing(text: str) -> tuple[int, int]:
    """The crossing faces the removal found first, and those it left."""
    first = re.search(r"^000: (\d+) intersecting", text, re.M)
    last = re.search(r"terminating search with (\d+) intersecting", text)
    return int(first[1]) if first else 0, int(last[1]) if last else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--kept", type=Path, required=True)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "USER": "golden",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1"} | freesurfer_env()  # fmt: skip
    rows = []
    for kept in sorted(a.kept.glob("*.premesh")):
        run, _, number = kept.stem.rpartition("-")
        step = _recording(run).step(int(number))
        name = next(k for k in step.after() if k.endswith(".orig.premesh"))
        d = ws / "oracles" / "inputs" / "fs-fix-topology-crossings" / f"{run}-{number}"
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
        given = d / Path(name).name
        shutil.copyfile(_recording(run).blob(step.after()[name]), given)
        done = oracle_cache.run(
            ["mris_remove_intersection", given.name, "removed"], env=env, cwd=d, outputs=[d], policy=POLICY,
            timeout=3600, runner="fs-fix-topology-crossings", inputs=[given],
        )  # fmt: skip
        found, left = crossing(done.stdout)
        v0, _ = nib.freesurfer.read_geometry(given)
        v1, f1 = nib.freesurfer.read_geometry(d / "removed")
        v2, f2 = nib.freesurfer.read_geometry(kept)
        apart = float(np.abs(v1 - v2).max()) if v1.shape == v2.shape else np.inf
        same = done.returncode == 0 and apart < 1e-4 and np.array_equal(f1, f2)
        moved = np.sqrt(((v2 - v0) ** 2).sum(1)) if v0.shape == v2.shape else np.array([np.nan])
        row = {
            "run": run, "step": int(number), "file": Path(name).name, "crossing_faces": found, "left": left,
            "same_as_mris_remove_intersection": same, "apart_mm": apart, "vertices": len(v0), "moved": int((moved > 0).sum()),
            "median_mm": round(float(np.median(moved[moved > 0])), 3) if (moved > 0).any() else 0.0,
            "largest_mm": round(float(moved.max()), 3),
        }  # fmt: skip
        rows.append(row)
        print(f"{run} {number} {row['file']}: {found} faces of FreeSurfer's file cut others, {left} left; the default's file "
              f"{'SAME' if same else 'DIFFERENT'} (within {apart:.1e} mm); {row['moved']} of {len(v0)} vertices moved, by {row['median_mm']} mm in the "
              f"middle, {row['largest_mm']} at most", flush=True)  # fmt: skip
    print(
        f"CROSSINGS {sum(r['same_as_mris_remove_intersection'] for r in rows)} of {len(rows)} the same"
    )
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    return 0 if all(r["same_as_mris_remove_intersection"] for r in rows) else 1


if __name__ == "__main__":
    sys.exit(main())
