# SPDX-License-Identifier: Apache-2.0
"""How long `mris_expand` takes: FreeSurfer 8.2.0's program and the clean room in turns on the same files, for the evidence page.

    scripts/orchestration/boxed.sh 6 python -P expand_times.py --larmorx <larmorx> [--threads 1,4,8] [--rounds 3] [--quiet]

Two calls on ds000005 sub-01's left hemisphere (123,004 vertices, a copy of recon-all's files): sMRIPrep's, half of the thickness, and 2 mm outwards.
FreeSurfer's program runs once a call and thread count (ten minutes each), the clean room `--rounds` times: the least counts. Every surface has to
be FreeSurfer's, vertex by vertex, or the run ends. ``expand_times.json`` beside this file holds the seconds; ``--quiet`` says that nothing else ran.
``--keep`` takes FreeSurfer's seconds from that file (when only the clean room is another)."""

from __future__ import annotations

import argparse
import datetime
import json
import os
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

import numpy as np
from larmorx_validation.evidence.common import oracles
from larmorx_validation.evidence.freesurfer_page import finished
from larmorx_validation.evidence.freesurfer_step import surface
from larmorx_validation.parity import freesurfer_words

HERE = Path(__file__).parent
RUN = "ds000005-sub-01-classic"
CALLS = {
    "half of the thickness (sMRIPrep's call)": ["-thickness", "lh.white", "0.5", "lh.out"],
    "2 mm outwards": ["lh.white", "2", "lh.out"],
}


def seconds(argv: list[str], env: dict[str, str], where: Path) -> tuple[float, np.ndarray]:
    (where / "lh.out").unlink(missing_ok=True)
    began = time.monotonic()
    done = subprocess.run(argv, cwd=where, env=env, capture_output=True, check=False)
    took = time.monotonic() - began
    if done.returncode:
        raise SystemExit(f"{argv}: status {done.returncode}: {done.stderr[-300:]!r}")
    return took, surface(where / "lh.out")[0]


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    a.add_argument("--larmorx", required=True)
    a.add_argument("--threads", default="1,4,8")
    a.add_argument("--rounds", type=int, default=3)
    a.add_argument("--quiet", action="store_true")
    a.add_argument("--keep", action="store_true")
    o = a.parse_args()
    home = oracles() / "freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
    out = HERE / "expand_times.json"
    before = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {"calls": []}
    known = {(c["label"], n): t["official_s"] for c in before["calls"] for n, t in c["threads"].items()}  # fmt: skip
    rows = []
    load = os.getloadavg()[0]
    with tempfile.TemporaryDirectory() as folder:
        where = Path(folder)
        for name in ("white", "pial", "sphere", "thickness"):
            shutil.copyfile(finished(RUN, f"surf/lh.{name}"), where / f"lh.{name}")
        for label, words in CALLS.items():
            freesurfer_words.refuse(["mris_expand", *words])
            row = {"label": label, "threads": {}}
            for n in o.threads.split(","):
                env = {"PATH": f"{home}/bin:/usr/bin:/bin", "FREESURFER_HOME": str(home), "FS_LICENSE": "/usr/local/freesurfer/license.txt",
                       "SUBJECTS_DIR": folder, "HOME": folder, "OMP_NUM_THREADS": n}  # fmt: skip
                ours = [o.larmorx, "--n-threads", n, "--implementation", "clean-room", "freesurfer", "mris_expand", *words]  # fmt: skip
                mine = [seconds(ours, env, where) for _ in range(o.rounds)]
                if o.keep:
                    theirs = known[label, n]
                else:
                    theirs, there = seconds(["mris_expand", *words], env, where)
                    if not all(np.array_equal(there, m[1]) for m in mine):
                        raise SystemExit(f"{label}, {n} threads: another surface")
                row["threads"][n] = {"official_s": round(theirs, 2), "clean_s": round(min(m[0] for m in mine), 2)}  # fmt: skip
                print(label, n, row["threads"][n], flush=True)
            rows.append(row)
    result = {"date": datetime.date.today().isoformat(), "quiet": o.quiet, "load": round(load), "rounds": o.rounds, "calls": rows}  # fmt: skip
    out.write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
    print("written")


if __name__ == "__main__":
    main()
