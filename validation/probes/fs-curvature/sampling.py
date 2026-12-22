# SPDX-License-Identifier: Apache-2.0
"""The long-range sampling of the surface library (``MRISsampleDistances``,
``MRISsampleAtEachDistance``) against FreeSurfer 8.2.0's official code, on many random cases.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions).

``mris_curvature -distances``, ``mris_sphere`` and ``mris_register`` draw each vertex's distant
neighbours at random and refuse a draw too close in angle to one taken. The port decides most of
those tests from the cosine alone (``larmorx-freesurfer-surf``'s ``sampdist.rs``); this check
keeps the fs.surfio probe's ``vls`` cases that sample (``validation/probes/fs-surfio/``: grids,
icosahedra and small meshes, with every vertex's neighbours and distances printed as bits), runs
them through the official build's probe by the oracle-output cache at one thread, and compares the
port's lines (``reproduce``, but the cases of the probe's ``SKIP`` list).

    python -P validation/probes/fs-curvature/sampling.py --seeds 101 102 103 --n 60000
"""

from __future__ import annotations

import argparse
import importlib.util
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent


def surfio():
    spec = importlib.util.spec_from_file_location("surfio", HERE.parent / "fs-surfio" / "check.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seeds", type=int, nargs="+", default=[101, 102, 103])
    ap.add_argument("--n", type=int, default=60000, help="cases of every command per seed")
    ap.add_argument("--jobs", type=int, default=3)
    a = ap.parse_args()
    s = surfio()
    ws = s.workspace()
    exe, port = s.probe_binary(ws), s.port_binary(a.jobs)
    inputs = ws / "oracles" / "inputs" / "fs-curvature-sampling"
    inputs.mkdir(parents=True, exist_ok=True)
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1"}
    cases = same = skipped = 0
    different = []
    for seed in a.seeds:
        text = subprocess.run([str(port), "cases", str(seed), str(a.n)],
                              check=True, capture_output=True, text=True).stdout  # fmt: skip
        keep = [c for c in text.splitlines()
                if c.startswith("vls ") and "MRISsample" in c]  # fmt: skip
        path = inputs / f"cases-{seed}-{a.n}.txt"
        path.write_text("".join(c + "\n" for c in keep), encoding="utf-8")
        done = s.oracle_cache.run(
            [exe, path], env=env, timeout=3600, runner="fs-curvature-sampling",
            policy=s.oracle_cache.Policy(threads=1, family="freesurfer"),
        )  # fmt: skip
        if done.returncode != 0:
            raise SystemExit(f"fssurfio failed ({done.returncode}): {done.stderr[-2000:]}")
        official = done.stdout.splitlines()
        out = subprocess.run([str(port), "run", str(path), "reproduce"],
                             check=True, capture_output=True, text=True).stdout  # fmt: skip
        rows = [line.partition("\t") for line in out.splitlines()]
        assert len(official) == len(rows) == len(keep), (len(official), len(rows), len(keep))
        for case, want, (got, _, ids) in zip(keep, official, rows, strict=True):
            cases += 1
            if any(x in s.SKIP for x in ids.split(",")):
                skipped += 1
            elif want == got:
                same += 1
            else:
                different.append((seed, case[:200], ids))
        print(f"seed {seed}: {len(keep)} cases that sample", flush=True)
    for d in different[:5]:
        print("DIFFERENT", *d)
    verdict = "PASS" if not different and same else "FAIL"
    print(f"SAMPLING-{verdict}: {cases} cases, {same} the same, {len(different)} different, "
          f"{skipped} skipped")  # fmt: skip
    return 0 if verdict == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
