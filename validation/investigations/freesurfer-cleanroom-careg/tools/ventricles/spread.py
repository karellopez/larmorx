# SPDX-License-Identifier: Apache-2.0
"""Whether larmorx's morphs lie inside FreeSurfer's own spread: every run of ``runs.py`` in ``WORK`` of one head and call.

    python -P spread.py <head> '<options>' [--labeller <mri_ca_label>] [--json <file> --name '<the head in words>']

The mean distance of the nodes between each two runs (the affine's seventh digit changed), within FreeSurfer's runs,
within larmorx's, and between them; the energy distance ``2 between - FreeSurfer's - ours`` and how many of all ways to
call so many of the runs FreeSurfer's give as large a one. With ``--labeller`` the labels larmorx's ``mri_ca_label``
gives on each morph, their dice the same way. With ``--json`` every pair's distance goes into the file's row of the head (the evidence
page's curves: ``results/ventricles-pairs.json``).
"""

from __future__ import annotations

import argparse
import itertools
import json
import os
import re
import shlex
import shutil
import subprocess
from pathlib import Path

import numpy as np
from runs import WORK, make, tool


def told(name: str, m: np.ndarray, official: np.ndarray, far: bool = True) -> None:
    count = len(official)

    def three(g: np.ndarray) -> tuple[float, float, float]:
        a, b = np.flatnonzero(g), np.flatnonzero(~g)
        own = [m[np.ix_(s, s)].sum() / max(1, len(s) * (len(s) - 1)) for s in (a, b)]
        return own[0], own[1], m[np.ix_(a, b)].mean()

    a, b, c = three(official)
    sign = 1 if far else -1
    size = sign * (2 * c - a - b)
    ways = [three(np.isin(np.arange(count), z)) for z in itertools.combinations(range(count), int(official.sum()))]  # fmt: skip
    share = np.mean([sign * (2 * z[2] - z[0] - z[1]) >= size - 1e-12 for z in ways])
    print(f"{name}: FreeSurfer with itself {a:.4f}, larmorx with itself {b:.4f}, between {c:.4f}; energy distance {size:.4f}, as large in {share:.3f} of {len(ways)}")  # fmt: skip


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("head")
    ap.add_argument("options")
    ap.add_argument("--labeller")
    ap.add_argument("--json", type=Path)
    ap.add_argument("--name", default="")
    args = ap.parse_args()
    tag = re.sub(r"[^A-Za-z0-9.]+", "_", args.options).strip("_")
    files = sorted(WORK.glob(f"*-{args.head}-*-{tag}.npz"))
    runs = {f.name[: -len(tag) - 5]: np.load(f)["pos"].astype(float) for f in files}
    names = list(runs)
    official = np.array([n.startswith("fs") for n in names])
    mask = tool.read_mgz(tool.subject_mri(args.head.split("+")[0]) / "brainmask.mgz")[0] > 0
    at = np.clip(np.rint(runs[names[0]]).astype(int), 0, np.array(mask.shape) - 1)
    inside = mask[tuple(at.T)]
    whole = np.zeros((len(names),) * 2)
    brain = whole.copy()
    for i, j in itertools.combinations(range(len(names)), 2):
        e = np.linalg.norm(runs[names[i]] - runs[names[j]], axis=1)
        whole[i, j] = whole[j, i] = e.mean()
        brain[i, j] = brain[j, i] = e[inside].mean()
        print(f"{names[i]} - {names[j]}: {e.mean():.4f} voxel, in the brain {e[inside].mean():.4f}, farthest {e.max():.3f}")  # fmt: skip
    told("every node", whole, official)
    told("nodes in the brain", brain, official)
    if args.json:
        of = {(True, True): "freesurfer", (False, False): "larmorx"}
        pairs: dict[str, list[float]] = {"freesurfer": [], "larmorx": [], "between": []}
        for i, j in itertools.combinations(range(len(names)), 2):
            pairs[of.get((bool(official[i]), bool(official[j])), "between")].append(round(float(whole[i, j]), 5))  # fmt: skip
        doc = json.loads(args.json.read_text(encoding="utf-8")) if args.json.exists() else {"options": args.options, "heads": []}  # fmt: skip
        rows = [h for h in doc["heads"] if h["head"] != args.head]
        row = {"head": args.head, "name": args.name or args.head, "pairs": pairs}
        doc["heads"] = sorted([*rows, row], key=lambda h: h["head"])
        args.json.write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    if args.labeller:
        labels = {}
        for name in names:
            folder = Path(WORK / "tmp" / f"label-{name}")
            make(folder, args.head, 0)
            (folder / "transforms").mkdir()
            shutil.copyfile(WORK / f"{name}-{tag}.m3z", folder / "transforms/talairach.m3z")
            shutil.move(folder / "bm.mgz", folder / "brainmask.mgz")
            env = tool.official_env(4, folder) | {"PATH": os.environ["PATH"]}
            subprocess.run([*shlex.split(args.labeller), *tool.fill(tool.LABEL_ARGS)], cwd=folder, env=env, check=True, capture_output=True)  # fmt: skip
            labels[name] = tool.read_mgz(folder / "aseg.auto_noCCseg.mgz")[0]
            shutil.rmtree(folder)
        known = [v for v in np.unique(np.concatenate([np.unique(v) for v in labels.values()])) if v and max((q == v).sum() for q in labels.values()) >= 100]  # fmt: skip
        dice = np.zeros((len(names), len(names), len(known)))
        for i, j in itertools.combinations(range(len(names)), 2):
            x, y = labels[names[i]], labels[names[j]]
            dice[i, j] = dice[j, i] = [2 * ((x == v) & (y == v)).sum() / max(1, (x == v).sum() + (y == v).sum()) for v in known]  # fmt: skip
        told(f"dice of {len(known)} structures", dice.mean(-1), official, far=False)
        for v in (4, 43, 5, 44):
            told(f"dice of label {v}", dice[:, :, known.index(v)], official, far=False)


if __name__ == "__main__":
    main()
