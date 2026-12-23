# SPDX-License-Identifier: Apache-2.0
"""The candidate made to follow FreeSurfer's path, so that what is left is the difference of the DIRECTIONS (relay 39).

FreeSurfer's step sizes hang on the last float digit of its RMS values (the parabola's fit), so two runs with the same
directions part by their step sizes alone. Here the candidate's run of a few steps is given sizes for its searched steps
(`LARMORX_CAREG_STEP_SIZES`), its positions after every step are kept, and the sizes are corrected by least squares on the
nodes' difference from FreeSurfer's final morph (step_sizes.py's fit), again and again. When the difference falls to the file's
float digits, every step's direction is FreeSurfer's: likelihood, smoothness, Jacobian and label terms, the blur, the
renormalisation between the registrations, in both halves of the brain. What it stops at otherwise, by half of the brain, is the
difference of the directions.

    python -P follow.py --binary <candidate with diagnostics> --head <head> --run <FreeSurfer's variant, e.g. fs-first-n2>
        [--rounds 6] [--threads 4] [--start <size>,<size>,...] [--extra '<options>'] [--scratch /dev/shm/<folder>]

`--rounds 1` is the plain comparison: the candidate's own step sizes against FreeSurfer's final morph, node by node.

The variant's options come from its folder (`EXTRA.txt`; `fs-first-n<k>`: `-levels 1 -N <k>`). No FreeSurfer run is made.
"""

import argparse
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import halves
import step_sizes

cmp = halves.cmp


def options(head: str, variant: str) -> tuple[list[str], list[str]]:
    d = cmp.work(head, variant)
    if variant.startswith("fs-first-n"):
        return list(cmp.first_extra(int(variant.removeprefix("fs-first-n").split("-")[0]))), []
    text = (d / "EXTRA.txt").read_text().splitlines()
    drop = [shlex.split(s.removeprefix("without ")) for s in text[1:] if s.startswith("without ")]
    return shlex.split(text[0]), [a for x in drop for a in x]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--binary", required=True)
    ap.add_argument("--head", required=True)
    ap.add_argument("--run", required=True)
    ap.add_argument("--rounds", type=int, default=6)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--start", default="")
    ap.add_argument(
        "--extra", default="", help="the variant's options, when its folder does not say them"
    )
    ap.add_argument("--scratch", default="/dev/shm/larmorx-follow")
    a = ap.parse_args()
    h = halves.Head(a.head)
    f = halves.morph(a.head, a.run)
    shape, target = f["pos"].shape, f["pos"].astype(float)
    extra, drop = (shlex.split(a.extra), []) if a.extra else options(a.head, a.run)
    d = Path(a.scratch) / f"{a.head}-{a.run}"
    shutil.rmtree(d, ignore_errors=True)
    (d / "steps").mkdir(parents=True)
    (d / "transforms").mkdir()
    src = cmp.work(a.head, a.run) / "mri"
    for n in ("norm.mgz", "brainmask.mgz", "transforms/talairach.lta"):
        shutil.copyfile(src / n, d / n)
    env = cmp.official_env(a.threads, d) | {"PATH": "/usr/bin:/bin", "LARMORX_CAREG_TRACE": "1",
                                            "LARMORX_CAREG_DUMP_STEPS": str(d / "steps")}  # fmt: skip
    cmd = [*shlex.split(a.binary), *extra, *(x for x in cmp.fill(cmp.ARGS) if x not in drop)]
    left = h.left[h.brain]
    sizes = a.start.split(",") if a.start else []
    try:
        for q in range(a.rounds):
            env["LARMORX_CAREG_STEP_SIZES"] = ",".join(sizes)
            for p in (d / "steps").iterdir():
                p.unlink()
            r = subprocess.run(cmd, cwd=d, env=env, capture_output=True, text=True, timeout=3600)
            if r.returncode:
                print(f"candidate: exit {r.returncode}")
                return 1
            (d / "run.err").write_text(r.stderr)
            st = step_sizes.trace(d / "run.err")
            prev = f["orig"].astype(float)
            moves, group = [], []
            for k, s in enumerate(st):
                x = np.fromfile(d / "steps" / f"step-{k + 1}.f64", "<f8").reshape(shape)
                m = ((x - prev)[h.brain] * h.sizes).ravel()
                prev = x
                if s["kind"] == "s":
                    moves.append(m)
                    group.append(k)
                elif moves:  # momentum steps have the last searched step's size: they grow with it
                    moves[-1] = moves[-1] + m
            diff = (target - prev)[h.brain] * h.sizes
            keep = [j for j, m in enumerate(moves) if np.abs(m).max() > 1e-6]
            c = np.zeros(1)  # (no searched step: fixed steps only)
            if keep:
                m = np.stack([moves[j] for j in keep], -1)
                c = np.linalg.lstsq(m.T @ m, m.T @ diff.ravel(), rcond=None)[0]
            n = np.linalg.norm(diff, axis=-1)
            move = np.linalg.norm((prev - f["orig"].astype(float))[h.brain] * h.sizes, axis=-1)
            print(f"round {q + 1}: {len(st)} steps ({''.join(s['kind'] for s in st)}), move {move.mean():.3f} mm; difference "
                  f"left {n[left].mean():.2e} (99 % {np.percentile(n[left], 99):.1e}) right {n[~left].mean():.2e} "
                  f"({np.percentile(n[~left], 99):.1e}); signed left "
                  + "/".join(f"{v:+.1e}" for v in h.directions(diff[left], True)) + " right "
                  + "/".join(f"{v:+.1e}" for v in h.directions(diff[~left], False))
                  + f"; sizes off by at most {100 * np.abs(c).max():.2g} %", flush=True)  # fmt: skip
            sizes = [repr(st[k]["dt"]) for k in group]
            if q == 0:
                own = [st[k]["dt"] for k in group]
            for j, x in zip(keep, c, strict=False):
                sizes[j] = repr(float(st[group[j]]["dt"] * (1.0 + x)))
            if np.abs(c).max() < 1e-7:
                break
        print("FreeSurfer's sizes: " + ",".join(f"{float(s):.9g}" for s in sizes))
        print("the candidate's own: " + ",".join(f"{s:.7g}" for s in own))
    finally:
        shutil.rmtree(d, ignore_errors=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
