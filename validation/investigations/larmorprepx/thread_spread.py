# SPDX-License-Identifier: Apache-2.0
"""How far fMRIPrep's anatomy lies from itself when only the number of its threads changes, and
where larmorprepx's chains lie beside that.

    python -P thread_spread.py PARTICIPANT [--chain NAME=WORK ...] [--json FILE]

PARTICIPANT: ``ds000228-sub-pixar008``. Its recordings: the first one, its second where there is one, and those of
2026-12-25 with 8, 2 and 1 threads (``oracles/fmriprep-25.2.6-yardstick``), all of the same images with
the same seed. ``WORK``: a working folder of ``prep --steps chain --keep``. For every result of the
chain: the distances between any two recordings, and each chain's from each recording. A chain is *inside* when it
is no further from the recordings, on average, than the one of them that lies furthest from the others.
"""

import argparse
import itertools
import json
import os
from pathlib import Path

from larmorx_validation.environment import _git_commit
from larmorx_validation.prep import _gap, measure, steps
from larmorx_validation.prep.record import Recorded, again, yardstick

NAMES = ("reference", "t1w", "mask", "labels", "segmentation", "gm", "wm", "csf", "from_template",
         "to_template", "standard t1w", "standard mask", "standard segmentation", "standard gm")  # fmt: skip


def recorded(run: Recorded, like: Recorded) -> dict:
    """A recording's results, its transforms measured at the points of ``like``'s brain."""
    out = dict(steps._chain_recorded(run))
    same = steps._normalization_recorded(like)
    for k in ("from_template", "to_template"):
        out[k] = measure.Transform(out[k].files, same[k].mask)
    return out


def newest(work: Path, stage: str) -> Path:
    """The folder of a stage's last run."""
    return max(work.glob(f"{stage}-*[0-9a-f]"), key=lambda p: p.stat().st_mtime)


def chain(work: Path, like: Recorded) -> dict:
    """A kept chain's results, read back from its working folder."""
    out = {}
    for stage, names in (
        ("reference", {"reference": "reference"}),
        ("brain", {k: k for k in ("t1w", "mask", "labels")}),
        ("tissues", {k: k for k in ("segmentation", "gm", "wm", "csf")}),
        ("standard", {f"standard {k}": k for k in ("t1w", "mask", "segmentation", "gm")}),
    ):
        folder = newest(work, stage)
        out |= {name: folder / f"{file}.nii.gz" for name, file in names.items()}
    folder = newest(work, "normalization")
    same = steps._normalization_recorded(like)
    for k in ("from_template", "to_template"):
        out[k] = measure.Transform((folder / f"{k}.h5",), same[k].mask)
    return out


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("participant")
    p.add_argument("--chain", nargs="+", default=[])
    p.add_argument("--json", type=Path)
    a = p.parse_args()
    first = Recorded(a.participant)
    runs = {f"{first.threads} threads": first}
    if second := again(first.name):
        runs[f"{Recorded(second).threads} threads, again"] = Recorded(second)
    runs |= {f"{n} threads (anatomy only)": r for n, r in yardstick(a.participant).items()}
    theirs = {k: recorded(r, first) for k, r in runs.items()}
    chains = {}
    for word in a.chain:
        name, work = word.split("=", 1)
        chains[name] = chain(Path(work), first)
    rows = []
    print(f"{a.participant}: {len(theirs)} recordings ({', '.join(theirs)})")
    for name in NAMES:
        kind = name.removeprefix("standard ")
        gaps = {}
        for x, y in itertools.combinations(theirs, 2):
            gaps[x, y] = _gap(measure.compare(kind, theirs[x][name], theirs[y][name]).numbers)
        mean = {
            k: sum(v for pair, v in gaps.items() if k in pair) / (len(theirs) - 1) for k in theirs
        }
        row = {
            "participant": a.participant,
            "result": name,
            "pairs": {" | ".join(k): v for k, v in gaps.items()},
            "least": min(gaps.values()),
            "most": max(gaps.values()),
            "furthest": max(mean.values()),
            "chains": {},
        }
        text = (
            f"{name}: between recordings {row['least']:.3g} to {row['most']:.3g}, the one furthest "
        )
        text += f"from the others {row['furthest']:.3g}"
        for c, results in chains.items():
            far = {
                k: _gap(measure.compare(kind, theirs[k][name], results[name]).numbers)
                for k in theirs
            }
            average = sum(far.values()) / len(far)
            inside = average <= row["furthest"]
            row["chains"][c] = {"from": far, "mean": average, "inside": inside}
            text += f"; {c} {average:.3g} ({'inside' if inside else 'OUTSIDE'})"
        rows.append(row)
        print(text, flush=True)
    commit = os.environ.get("LARMORX_COMMIT") or _git_commit(Path(__file__).parents[3])
    if a.json:
        with open(a.json, "a", encoding="utf-8") as f:
            for r in rows:
                f.write(json.dumps({"larmorx": commit, **r}) + "\n")


if __name__ == "__main__":
    main()
