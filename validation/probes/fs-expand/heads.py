# SPDX-License-Identifier: Apache-2.0
"""sMRIPrep's mris_expand on the recorded heads: the port against FreeSurfer's official program.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each head and hemisphere: ``mris_expand -thickness <h>.white 0.5 <h>.midthickness`` on copies of the recorded
surfaces: FreeSurfer's (through the oracle-output cache, one thread; 15 to 20 minutes each), the port's with
``reproduce`` on one thread and with the default on ``--threads``. Compared: the surface (byte for byte but the
provenance; how far apart the vertices are) and the standard output (but the time and the memory). With ``--omp <n>`` also
FreeSurfer's own program on ``n`` threads against itself on one.

    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-expand/heads.py \\
        --bin <larmorx-freesurfer> --json <heads.json> [--jobs 2] [--threads 4] [--only <head:hemi,...>] [--omp 4]
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer.blackbox import RUNS
from larmorx_validation.freesurfer.files import same_result
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
from larmorx_validation.oracle_cache.store import workspace

HEADS = (
    "ds000005-sub-01:lh",
    "ds000005-sub-01:rh",
    "ds000228-sub-pixar008:lh",
    "ds002422-sub-02:rh",
    "ds004173-sub-603309:lh",
    "ds005003-sub-RS001:rh",
    "ds005454-sub-16:lh",
)
VOLATILE = (r"VmPeak \d+", r"surface expansion took \d+ minutes and \d+ seconds")


def clean(text: str) -> str:
    for p in VOLATILE:
        text = re.sub(p, "T", text)
    return text


def apart(a: Path, b: Path) -> dict:
    """How far apart two surfaces put each vertex (mm)."""
    va, vb = (nb.freesurfer.read_geometry(str(p))[0] for p in (a, b))
    d = np.linalg.norm(va - vb, axis=1)
    return {"moved": int((d > 0).sum()), "mean": float(d.mean()), "largest": float(d.max())}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", required=True)
    ap.add_argument("--json", required=True)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--only", default="")
    ap.add_argument("--omp", type=int, default=0)
    a = ap.parse_args()
    ws = workspace()
    home = ws / FS_HOME
    root = ws / "oracles/inputs/fs-expand-heads"
    shutil.rmtree(root, ignore_errors=True)
    env = {"PATH": f"{home / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".", "USER": "probe",
           "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip

    def one(name: str) -> dict:
        head, hemi = name.split(":")
        src = ws / RUNS / f"{head}-classic" / "subjects"
        subject = next(p for p in sorted(src.iterdir()) if p.name != "fsaverage")
        words = ["-thickness", f"{hemi}.white", "0.5", f"{hemi}.midthickness"]
        out: dict = {"head": head, "hemi": hemi}
        got = {}
        sides = [("official", 1), ("reproduce", 1), ("fix", a.threads)]
        if a.omp:
            sides.append(("official-threads", a.omp))
        for side, threads in sides:
            d = root / head / hemi / side
            d.mkdir(parents=True)
            for f in ("white", "pial", "sphere", "thickness"):
                shutil.copyfile(subject / "surf" / f"{hemi}.{f}", d / f"{hemi}.{f}")
            start = time.monotonic()
            if side.startswith("official"):
                p = oracle_cache.run(
                    ["mris_expand", *words], env={**env, "OMP_NUM_THREADS": str(threads)}, cwd=d, outputs=[d],
                    policy=oracle_cache.Policy(threads=threads, family="freesurfer", formats="freesurfer", volatile=VOLATILE),
                    timeout=7200, inputs=sorted(d.iterdir()),
                )  # fmt: skip
            else:
                p = subprocess.run(
                    [a.bin, "--n-threads", str(threads), "--upstream-defects", side, "freesurfer", "mris_expand", *words],
                    env=env, cwd=d, capture_output=True, text=True, timeout=7200,
                )  # fmt: skip
            got[side] = (d / f"{hemi}.midthickness", p, time.monotonic() - start)
        white = nb.freesurfer.read_geometry(str(root / head / hemi / "official" / f"{hemi}.white"))
        out["vertices"] = len(white[0])
        ref, p0, _ = got["official"]
        for side in list(got)[1:]:
            f, p, seconds = got[side]
            same, why = same_result(ref, f)
            out[side] = {"status": p.returncode, "same surface": same, "same output": clean(p0.stdout) == clean(p.stdout),
                         "seconds": round(seconds, 1), **apart(ref, f)}  # fmt: skip
            if not same:
                out[side]["why"] = why[:200]
        shutil.rmtree(root / head / hemi)
        print(json.dumps(out), flush=True)
        return out

    names = a.only.split(",") if a.only else list(HEADS)
    with ThreadPoolExecutor(a.jobs) as pool:
        rows = list(pool.map(one, names))
    Path(a.json).write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    bad = sum(not (r["reproduce"]["same surface"] and r["reproduce"]["same output"]) for r in rows)
    print("HEADS-PASS" if bad == 0 else f"HEADS-FAIL {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
