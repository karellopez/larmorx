# SPDX-License-Identifier: Apache-2.0
"""The model of ``specs/mri_ca_label.md`` section 4 on the recorded heads (README.md; closed to the program's clean room).

    python -P orders.py prep --head <head>            # FreeSurfer's inverse map and renormalised atlas, as raw files
    python -P orders.py run --head <head> --seed -1    # the model; -1: FreeSurfer's own random orders: must be its labels
    python -P orders.py run --head <head> --seed 1     # other orders of the visits: the labels kept as variant o1 of
                                                       # ../freesurfer-mri-ca-label-compare/calabel.py

``prep`` needs that tool's ``steps`` run of the head (FreeSurfer's ``-write_renorm`` atlas) and three runs of FreeSurfer's
``mri_concat`` (the prior point of each voxel, ``specs/freesurfer-io.md`` section 142's frames 7 to 9), through the
oracle-output cache. The model is built with ``g++ -O2 -std=c++17 -o <scratch>/model model.cpp``.
"""

from __future__ import annotations

import argparse
import gzip
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-label-compare"))

import calabel as cal  # noqa: E402
from calabel import careg, oracle_cache, read_mgz, subject_mri, unzip  # noqa: E402


def prep(args: argparse.Namespace) -> int:
    d, steps = Path(args.scratch) / args.head, cal.work(args.head, "steps") / "mri"
    (d / "in").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(
        subject_mri(args.head) / "transforms" / "talairach.m3z", d / "in" / "talairach.m3z"
    )
    points = []
    for frame in (7, 8, 9):
        p = oracle_cache.run(
            ["mri_concat", f"in/talairach.m3z#{frame}", "--o", f"p{frame}.mgz"],
            env=cal.official_env(1, d),
            cwd=d,
            outputs=[d / f"p{frame}.mgz"],
            inputs=[d / "in" / "talairach.m3z"],
            policy=cal.policy(1),
            timeout=3600,
            runner="fs-ca-label-map",
        )
        if p.returncode:
            raise SystemExit(p.stderr)
        points.append(read_mgz(d / f"p{frame}.mgz")[0].transpose(2, 1, 0))
    np.stack(points, -1).astype("<i2").tofile(d / "prior.i16")
    image = read_mgz(subject_mri(args.head) / "norm.mgz")[0]
    image.transpose(2, 1, 0).astype("u1").tofile(d / "norm.u8")
    (d / "dims.txt").write_text(" ".join(map(str, image.shape)) + "\n")
    shutil.copyfile(steps / "renorm.gca", d / "renorm.gca")
    return 0


def run(args: argparse.Namespace) -> int:
    d = Path(args.scratch) / args.head
    out = d / f"seed{args.seed}"
    out.mkdir(exist_ok=True)
    if not (out / "m_post.i32").is_file():
        first = careg.fs_home() / "average" / careg.ATLAS
        with (out / "log.txt").open("w") as log:
            subprocess.run([str(Path(args.scratch) / "model"), str(d), str(args.seed), str(first), str(out)], stdout=log, check=True)  # fmt: skip
    recorded = subject_mri(args.head) / cal.OUT
    ref = read_mgz(recorded)[0].astype(np.int32)
    w, h, z = ref.shape
    mine = np.fromfile(out / "m_post.i32", "<i4").reshape(z, h, w).transpose(2, 1, 0)
    r = cal.measures(ref, mine, cal.judged(ref))
    print(
        f"{args.head} seed {args.seed}: {r['changed']} voxels differ from FreeSurfer's labels, agree {r['agree']:.5f}, Dice {r['dice_mean']:.4f}"
    )
    if args.seed == -1:
        return 0 if r["changed"] == 0 else 1
    home = cal.work(args.head, f"o{args.seed}")
    (home / "mri").mkdir(parents=True, exist_ok=True)
    raw = bytearray(unzip(recorded))
    raw[284 : 284 + 4 * w * h * z] = mine.transpose(2, 1, 0).astype(">i4").tobytes()
    (home / "mri" / cal.OUT).write_bytes(gzip.compress(bytes(raw), compresslevel=6, mtime=0))
    (home / "DONE.json").write_text(
        json.dumps({"head": args.head, "variant": f"o{args.seed}", "model": True}) + "\n"
    )
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    s = p.add_subparsers(dest="command", required=True)
    for name, f in (("prep", prep), ("run", run)):
        q = s.add_parser(name)
        q.add_argument("--head", required=True, choices=list(cal.HEADS))
        q.add_argument("--scratch", required=True)
        if name == "run":
            q.add_argument("--seed", type=int, required=True)
        q.set_defaults(run=f)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
