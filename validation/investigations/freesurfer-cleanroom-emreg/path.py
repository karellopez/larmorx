# SPDX-License-Identifier: Apache-2.0
"""A candidate of `mri_em_register` against FreeSurfer's runs of the band (the spec's §6.4), step by step
of the search: is the path FreeSurfer's, and is the transform?

    python -P path.py --candidate '<command line>' [--threads 2] [--jobs 2] [--heads a,b] [--variants recorded,p1]
        [--calls skull,brain] [--out <folder>]

One line a run: the calls of the nine-parameter search on both sides and where their printed transforms
part, the lines of the translation search that differ, the displacement between the two files'
transforms in the brain (mm), the steps of the last alignment on both sides, the line forms, fixed
numbers and fields of the spec's §6.3 item 1, the seconds. FreeSurfer's runs are the band's own
(`emreg.py runs`): nothing of FreeSurfer runs here.
"""

from __future__ import annotations

import argparse
import re
import shlex
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-em-register-compare"))
import emreg  # noqa: E402

NUMBER = re.compile(r"[-+]?\d+\.\d+")


def path(log: str) -> tuple[list[str], list[np.ndarray]]:
    """The translation search's lines, and the transform printed after each call of the nine-parameter
    search."""
    lines = log.splitlines()
    moved = [s for s in lines if s.startswith("max log p =")]
    calls = [
        np.array([[float(v) for v in NUMBER.findall(lines[i + 1 + r])] for r in range(4)])
        for i, s in enumerate(lines)
        if s.startswith("Result so far")
    ]
    return moved, calls


def one(args: argparse.Namespace, head: str, variant: str, call: str) -> tuple[str, float | None]:
    ref, log = emreg.reference(head, call, variant)
    d = Path(args.out) / head / variant / call
    if d.exists():
        shutil.rmtree(d)
    (d / "transforms").mkdir(parents=True)
    src = emreg.subject_mri(head) if variant == "recorded" else emreg.work(head, variant, call)
    for name in emreg.CALLS[call]["files"]:
        shutil.copyfile(src / name, d / name)
    env = emreg.official_env(args.threads, d)
    env["PATH"] = "/usr/bin:/bin"
    since = time.monotonic()
    p = subprocess.run([*shlex.split(args.candidate), *emreg.fill(emreg.CALLS[call]["args"], call)],
                       cwd=d, env=env, capture_output=True, text=True)  # fmt: skip
    seconds = time.monotonic() - since
    mine = d / emreg.CALLS[call]["out"]
    if p.returncode or not mine.is_file():
        return f"NO TRANSFORM, status {p.returncode}: {p.stderr[-200:]}", None
    (a, b), (c, e) = path(log), path(p.stdout)
    apart = [float(abs(x - y).max()) for x, y in zip(b, e, strict=False)]
    parts = next((str(i) for i, v in enumerate(apart) if v > 0.002), "never")
    far = emreg.displacement(emreg.read_lta(ref), emreg.read_lta(mine), *emreg.brain_points(head))
    steps = [len(re.findall(r"^dfp_em_step", t, re.M)) for t in (log, p.stdout)]
    same = (
        emreg.compare_forms(log, p.stdout)[0]
        and emreg.fixed_lines(log, p.stdout)[0]
        and emreg.lta_rest(ref) == emreg.lta_rest(mine)
    )
    text = (
        f"calls {len(b)}/{len(e)} part {parts} (largest {max(apart):.0e}); translation lines apart "
        f"{sum(x != y for x, y in zip(a, c, strict=True))}; displacement mean {far['mean']:.1e} largest {far['max']:.1e} mm; "
        f"steps {steps[0]}/{steps[1]}; forms, numbers, fields {'same' if same else 'DIFFERENT'}; {seconds:.1f} s"
    )
    return text, far["max"]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--jobs", type=int, default=1)
    ap.add_argument("--heads", default=",".join(emreg.HEADS))
    ap.add_argument("--variants", default="recorded,p1,p2,p3,p4,p5,p6")
    ap.add_argument("--calls", default="skull,brain")
    ap.add_argument("--out", required=True, help="a scratch folder for the candidate's runs")
    args = ap.parse_args()
    runs = [
        (h, v, c)
        for h in args.heads.split(",")
        for v in args.variants.split(",")
        for c in args.calls.split(",")
    ]
    exact = 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for run, (text, far) in zip(runs, pool.map(lambda r: one(args, *r), runs), strict=True):
            print(*run, text, flush=True)
            exact += far is not None and far < 1e-9
    print(f"{exact} of {len(runs)} transforms are FreeSurfer's to the last digit")
    return 0 if exact == len(runs) else 1


if __name__ == "__main__":
    sys.exit(main())
