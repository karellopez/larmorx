# SPDX-License-Identifier: Apache-2.0
"""What `mri_ca_label` printed of its own intensity fits (its `-align` lines `<name> (<label>): linear fit = <a> x
+ <b> (<n> voxels, peak = <p>), gca=<g>`, from each run's `label/label.log`), and where a structure's voxels differ
between runs (relay 36): a candidate's runs and FreeSurfer's on the same inputs.

On ds000228-sub-pixar008 the trial's large volume misses of the cerebral white matter come from these fits: FreeSurfer's
ten runs there print the same four cerebral fits, while a candidate run whose left cortex fit lands on 1.12 instead of
1.10 (a discrete choice on a 0.01 grid) gains about 2,000 mm3 of left white matter in small pieces all over the left
hemisphere.

    python -P label_fits.py peaks --tag <tag> [--heads <heads>]   # fits differing from FreeSurfer's same-input run
    python -P label_fits.py show  --head <head> --variants ref,p1,cand-r35b-p5 [--labels 2,3,41,42]
    python -P label_fits.py votes --head <head> --tag <tag> --label 2 --group p2,p5,p6 [--most 1]

It reads only the runs' `label.log` and labels through the open tool's readers (compare.py).
"""

import argparse
import re
import sys
from collections import Counter
from pathlib import Path

import numpy as np
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare

HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip
RUNS = ["recorded", "p1", "p2", "p3", "p4", "p5", "p6"]
FIT = re.compile(r"^(\S+) \((\d+)\): linear fit = ([0-9.]+) x .*peak = *(\d+)\), gca=([0-9.]+)")


def fits(variant_dir: Path) -> list[tuple[str, str, str, str]]:
    """(label, scale, peak, gca) per fit line, in the log's order (both passes)."""
    out = []
    for s in (variant_dir / "label" / "label.log").read_text(errors="replace").splitlines():
        m = FIT.match(s)
        if m:
            out.append((m.group(2), m.group(3), m.group(4), m.group(5)))
    return out


def fs_dir(head: str, run: str) -> Path:
    return compare.work(head, "ref" if run == "recorded" else run)


def peaks(a: argparse.Namespace) -> None:
    for h in a.heads.split(",") if a.heads else HEADS:
        fs = {r: fits(fs_dir(h, r)) for r in RUNS}
        ca = {r: fits(compare.work(h, compare.cand_variant(a.tag, r))) for r in RUNS}
        own = Counter()
        for r in RUNS[1:]:
            for x, y in zip(fs["recorded"], fs[r], strict=False):
                if x[:3] != y[:3]:
                    own[x[0]] += 1
        diff = {}
        for r in RUNS:
            d = [
                f"{x[0]}:{x[1]}>{y[1]}"
                for x, y in zip(fs[r], ca[r], strict=False)
                if x[:3] != y[:3]
            ]
            if len(fs[r]) != len(ca[r]):
                d.append(f"lines {len(fs[r])}/{len(ca[r])}")
            if d:
                diff[r] = d
        print(f"{h}: FreeSurfer's seven runs, distinct fit sets {len({tuple(v) for v in fs.values()})}; fits "
              f"differing from its recorded run's (structure: runs) {dict(own)}")  # fmt: skip
        print(
            f"    candidate runs with a fit differing from FreeSurfer's same-input run: {len(diff)} of 7"
        )
        for r, d in diff.items():
            print(f"      {r}: {' '.join(d)}")


def show(a: argparse.Namespace) -> None:
    want = set(a.labels.split(",")) if a.labels else None
    for v in a.variants.split(","):
        rows = [
            f"{x[0]}:{x[1]}/{x[2]}"
            for x in fits(compare.work(a.head, v))
            if want is None or x[0] in want
        ]
        print(f"{v}: " + " ".join(rows))


def votes(a: argparse.Namespace) -> None:
    lab = a.label
    grp = a.group.split(",")
    fs = {r: compare.read_mgz(compare.reference_files(a.head, r)[1])[0] for r in RUNS}
    cd = {
        r: compare.read_mgz(compare.work(a.head, compare.cand_variant(a.tag, r)) / "label" / "mri"
                            / "aseg.auto_noCCseg.mgz")[0]
        for r in RUNS
    }  # fmt: skip
    nfs = sum((fs[r] == lab).astype(np.int32) for r in RUNS)
    ng = sum((cd[r] == lab).astype(np.int32) for r in grp)
    no = sum((cd[r] == lab).astype(np.int32) for r in RUNS if r not in grp)
    sel = (ng == len(grp)) & (nfs <= a.most)
    print(f"{a.head} label {lab}: voxels all of {grp} hold and at most {a.most} of FreeSurfer's seven: "
          f"{int(sel.sum())}; of them held by the other candidate runs: "
          f"{dict(sorted(Counter(no[sel].tolist()).items()))}")  # fmt: skip
    print(
        f"  FreeSurfer's recorded labels there: {Counter(fs['recorded'][sel].tolist()).most_common(4)}"
    )
    comp, n = ndimage.label(sel, structure=np.ones((3, 3, 3)))
    sizes = np.bincount(comp.ravel())[1:]
    print(
        f"  {n} pieces; the largest: "
        + ", ".join(str(int(x)) for x in sorted(sizes, reverse=True)[:8])
    )
    xyz = np.array(np.nonzero(sel))
    for ax, name in enumerate("xyz"):
        print(
            f"  {name} (32-voxel bins): {np.histogram(xyz[ax], bins=8, range=(0, 256))[0].tolist()}"
        )


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("peaks")
    p.add_argument("--tag", required=True)
    p.add_argument("--heads", default="")
    p.set_defaults(fn=peaks)
    p = sub.add_parser("show")
    p.add_argument("--head", required=True)
    p.add_argument("--variants", required=True)
    p.add_argument("--labels", default="")
    p.set_defaults(fn=show)
    p = sub.add_parser("votes")
    p.add_argument("--head", required=True)
    p.add_argument("--tag", required=True)
    p.add_argument("--label", type=int, required=True)
    p.add_argument("--group", required=True)
    p.add_argument("--most", type=int, default=1)
    p.set_defaults(fn=votes)
    a = ap.parse_args()
    a.fn(a)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
