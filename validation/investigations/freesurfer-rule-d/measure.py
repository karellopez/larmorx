# SPDX-License-Identifier: Apache-2.0
"""FS-558 and FS-1297 measured on the six recorded heads (rule D): does the correction help?

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica with a correction).

``--bin``: the ``larmorx-freesurfer`` that ``patch.py`` beside this file switches. For each head
(``<run>-classic``), with the correction and without:

- **FS-558** (``mri_segment``): recon-all's call on ``antsdn.brain.mgz``; the voxels whose class changes, and in
  how many of them the new class is that of the final surfaces (``ribbon.mgz``: white matter or not) and that of the
  atlas (``aseg.presurf.mgz``);
- **FS-1297** (``mri_fill`` without a segmentation, the only way to it): the fill of the recorded ``wm.mgz``;
  the voxels that change; for each hemisphere the surface made of it (``mri_pretess``, ``mri_tessellate``,
  ``mris_extract_main_component``) and its Euler number: 2 less twice the holes and handles left for
  ``mris_fix_topology``.

Nothing is written into the recordings: the inputs are copied. Prints a table and writes ``--json``.

    boxed.sh 12 python -P validation/investigations/freesurfer-rule-d/measure.py --bin <patched> --work <folder> \\
        --json <results.json> [--jobs 2]
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import re
import shutil
import subprocess
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace

HEADS = ("ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16")  # fmt: skip
#: White matter of the ribbon (left, right) and of the segmentation (with the callosum, ventricles and deep
#: gray left out of the count: the surfaces' own rules decide there).
WHITE = {"ribbon.mgz": (2, 41), "aseg.presurf.mgz": (2, 41, 77, 251, 252, 253, 254, 255)}
CORTEX = {"ribbon.mgz": (3, 42), "aseg.presurf.mgz": (3, 42)}


def run(a: argparse.Namespace, d: Path, on: str, *words: str) -> str:
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1", "USER": "probe",
           "FS_DISABLE_LANG": "1", "LARMORX_RULE_D": on, **freesurfer_env()}  # fmt: skip
    p = subprocess.run([str(a.bin), "--n-threads", "1", "freesurfer", *words], cwd=d, env=env,
                       capture_output=True, text=True, errors="replace")  # fmt: skip
    if p.returncode:
        raise SystemExit(f"{d.name}: {' '.join(words)}: status {p.returncode}: {p.stderr[-300:]}")
    return p.stdout + p.stderr


def volume(p: Path) -> np.ndarray:
    return np.asarray(nb.load(str(p)).dataobj)


def fills(a: argparse.Namespace, d: Path) -> dict:
    """FS-1297: the fill and the surfaces made of it, without and with the correction."""
    got: dict = {}
    for on, out in (("", "fill0"), ("FS-1297", "fill1")):
        run(a, d, on, "mri_fill", "-xform", "transforms/talairach.lta", "wm.mgz", f"{out}.mgz")
        for side, v in (("lh", 255), ("rh", 127)):
            run(a, d, on, "mri_pretess", f"{out}.mgz", str(v), "norm.mgz", f"{out}.{side}.mgz")
            run(a, d, on, "mri_tessellate", f"{out}.{side}.mgz", str(v), f"{side}.{out}")
            run(a, d, on, "mris_extract_main_component", f"{side}.{out}", f"{side}.{out}")
            t = run(a, d, on, "mris_euler_number", f"{side}.{out}")
            m = re.search(r"= (-?\d+) --> (-?\d+) holes", t)
            if m is None:
                raise SystemExit(f"{d.name}: no Euler number in {t[-300:]!r}")
            got[f"{side} {'after' if on else 'before'}"] = {
                "euler": int(m[1]),
                "holes": int(m[2]),
            }
    f0, f1 = volume(d / "fill0.mgz"), volume(d / "fill1.mgz")
    got["changed"] = int((f0 != f1).sum())
    got["filled"] = int((f0 > 0).sum())
    return got


def head(a: argparse.Namespace, ws: Path, name: str) -> dict:
    subjects = ws / "oracles/freesurfer-8.2.0/runs" / f"{name}-classic" / "subjects"
    mri = next(p for p in sorted(subjects.iterdir()) if p.name != "fsaverage") / "mri"
    d = a.work / name
    shutil.rmtree(d, ignore_errors=True)
    (d / "transforms").mkdir(parents=True)
    for f in ("antsdn.brain.mgz", "wm.mgz", "norm.mgz", "transforms/talairach.lta"):
        shutil.copyfile(mri / f, d / f)
    row: dict = {"head": name}
    # FS-558
    for on, out in (("", "seg0.mgz"), ("FS-558", "seg1.mgz")):
        run(a, d, on, "mri_segment", "-wsizemm", "13", "-mprage", "antsdn.brain.mgz", out)
    s0, s1 = volume(d / "seg0.mgz") > 0, volume(d / "seg1.mgz") > 0
    if not np.array_equal(volume(d / "seg0.mgz"), volume(mri / "wm.seg.mgz")):
        row["warning"] = "the uncorrected wm.seg.mgz is not the recorded one"
    ch = s0 != s1
    row["FS-558"] = {
        "white": int(s0.sum()),
        "changed": int(ch.sum()),
        "to_white": int((ch & s1).sum()),
    }
    for ref in WHITE:
        lab = volume(mri / ref)
        w, c = np.isin(lab, WHITE[ref]), np.isin(lab, CORTEX[ref])
        known = ch & (w | c)
        both = w | c
        row["FS-558"][ref] = {
            "judged": int(known.sum()), "right": int((s1 == w)[known].sum()),
            "agree_before": round(float((s0 == w)[both].mean()), 6),
            "agree_after": round(float((s1 == w)[both].mean()), 6),
        }  # fmt: skip
    # FS-1297
    try:
        row["FS-1297"] = fills(a, d)
    except SystemExit as e:
        # (FreeSurfer fails there too: no pons found)
        row["FS-1297"] = {"fails": str(e)[-200:]}
    shutil.rmtree(d)
    print(json.dumps(row), flush=True)
    return row


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--heads", nargs="+", default=list(HEADS))
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    os.environ.pop("FSLDIR", None)
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        rows = list(pool.map(lambda h: head(a, ws, h), a.heads))
    a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
