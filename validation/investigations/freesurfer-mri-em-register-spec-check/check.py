# SPDX-License-Identifier: Apache-2.0
"""``model.py`` (the spec's §4 as a model) against FreeSurfer's printed numbers on the recorded calls.

    python -P check.py [--calls skull,brain] [--heads <heads>] [--realisation p2] [--seeds 1,2,3] [--maxima]

``--seeds``: the thinned samples drawn with other seeds of the same stream, and how far the search's result
moves. ``--maxima``: from FreeSurfer's transform, the nearest maximum of the criterion (a pattern search over the
twelve numbers, steps from 1 mm to 0.03 mm at 80 mm from the origin) over the thinned set and over all samples.
"""

from __future__ import annotations

import argparse
import re
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "freesurfer-mri-em-register-compare")]

from emreg import (  # noqa: E402
    HEADS,
    brain_points,
    displacement,
    intensity_scale,
    reference,
    subject_mri,
)
from model import Scorer, Search, about, read_lta, rotation, shift  # noqa: E402
from score import CALLS, atlas, scaled  # noqa: E402


def show(d: dict) -> str:
    return f"{d['mean']:.3f} / {d['p95']:.3f} / {d['max']:.3f} mm"


def before_alignment(log: str) -> np.ndarray:
    """The search's result as printed (five decimals)."""
    rows = log.split("transform before final EM align:")[1].splitlines()[1:4]
    return np.array([[float(x) for x in r.rstrip(";").split()] for r in rows] + [[0, 0, 0, 1]])


def nearest_maximum(f, lta: np.ndarray, origin: np.ndarray) -> tuple[np.ndarray, float]:
    best, a = f(lta), 1.0
    moves = [(k, i) for k in "trs" for i in range(3)] + [
        ("h", ij) for ij in ((0, 1), (0, 2), (1, 2))
    ]
    while a >= 0.03:
        moved = False
        for kind, i in moves:
            for s in (a, -a):
                if kind == "t":
                    m = shift(s * np.eye(3)[i])
                elif kind == "r":
                    m = about(origin, rotation(i, s / 80))
                else:
                    m = np.eye(4)
                    m[(i, i) if kind == "s" else i] += s / 80
                    m = about(origin, m)
                v = f(m @ lta)
                if v > best:
                    best, lta, moved = v, m @ lta, True
                    break
        if not moved:
            a /= 2
    return lta, best


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--calls", default=",".join(CALLS))
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument(
        "--realisation", default="recorded", help="p1 to p6: FreeSurfer's run on that changed input"
    )
    ap.add_argument("--seeds", default="")
    ap.add_argument("--no-search", action="store_true")
    ap.add_argument("--maxima", action="store_true")
    args = ap.parse_args()
    seeds = [-1] + [int(s) for s in args.seeds.split(",") if s]
    bad = 0
    for call in args.calls.split(","):
        a, un = atlas(call), CALLS[call][1]
        origin = a.mean_volume_centre()
        sets = {s: a.stable_samples(8, un, seed=s) for s in seeds}
        every = a.all_samples(un) if args.maxima else None
        s = sets[-1]
        counts = (len(s["p"]), s["zeros"], f"{s['sample_mean']:.1f}")
        print(f"{call}: origin {np.round(origin, 4).tolist()}; samples {counts}", flush=True)
        for head in args.heads.split(","):
            made, log = reference(head, call, args.realisation)
            folder = subject_mri(head) if args.realisation == "recorded" else made.parents[1]
            told = (int(re.search(r"using (\d+) sample points", log)[1]), int(re.search(r"\((\d+) zeros", log)[1]),
                    re.search(r"total sample mean = (\S+)", log)[1])  # fmt: skip
            wm, peak = intensity_scale(log)
            mask = subject_mri(head) / "brainmask.mgz"
            v = scaled(folder / "nu.mgz", wm / peak, mask if call == "brain" else None)
            points, sizes = brain_points(head)
            fs, printed = (
                read_lta(made),
                before_alignment(log),
            )
            base = Scorer(a, s, v)
            print(f"{head} {call}: samples {'as printed' if told == counts else told}; criterion of FreeSurfer's "
                  f"transform {base(fs):.4f}, of its search's {base(printed):.4f}; the last alignment moved it "
                  f"{show(displacement(printed, fs, points, sizes))}", flush=True)  # fmt: skip
            bad += told != counts
            for seed in [] if args.no_search else seeds:
                t0, lines = time.time(), []
                sc = Scorer(a, sets[seed], v)
                search = Search(sc, origin)
                lta, best = search.translation(np.eye(4), lines.append)
                lta = search.run(lta, best, 8, lambda _t: None)
                text = f"  seed {seed}: {len(sets[seed]['p'])} samples, criterion {base(lta):.4f} on FreeSurfer's set"
                if seed == -1:
                    theirs = re.findall(r"max log p = +(\S+)", log)
                    mine = [re.search(r"max log p = +(\S+)", x)[1] for x in lines]
                    off = [abs(float(x) - float(y)) for x, y in zip(theirs, mine, strict=True)]
                    top = float(np.abs(lta[:3] - printed[:3]).max())
                    bad += (
                        displacement(printed, lta, points, sizes)["mean"] > 0.1 or max(off) > 2e-5
                    )
                    text += (f"; the rounds' values {sum(o == 0 for o in off)} of {len(off)} equal (largest difference "
                             f"{max(off):.6f}); the matrix against the printed one: {top:.6f}, "
                        f"{show(displacement(printed, lta, points, sizes))} away")  # fmt: skip
                else:
                    text += f"; from FreeSurfer's search {show(displacement(printed, lta, points, sizes))}"
                print(text + f" ({time.time() - t0:.0f} s)", flush=True)
            if every is not None:
                full = Scorer(a, every, v)
                for name, f in (("thinned", base), ("all", full)):
                    lta, best = nearest_maximum(f, fs, origin)
                    print(f"  nearest maximum, {name} samples: {f(fs):.4f} -> {best:.4f} (thinned {base(lta):.4f}), "
                          f"{show(displacement(fs, lta, points, sizes))} away", flush=True)  # fmt: skip
    print("CHECK " + ("FAILED" if bad else "passed"))
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
