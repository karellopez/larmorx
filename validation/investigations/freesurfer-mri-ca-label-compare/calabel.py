# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_label`` as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the spec is ``specs/mri_ca_label.md``). It holds no FreeSurfer code: the
official program is run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``). Inputs are
the six recorded heads' ``norm.mgz`` and ``transforms/talairach.m3z``
(``<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/<subject>/mri``), copied first; the heads,
the changed images and the label measures are ``../freesurfer-mri-ca-register-compare/compare.py``'s.

Variants of the inputs:

- ``recorded``: the recorded files;
- ``n<k>``: one unit of noise in the image: every nonzero voxel of ``norm.mgz`` moved by +1 with probability 1/8 and by
  -1 with probability 1/8, kept within 1 to 255 (seed ``k``), the recorded morph;
- ``b<k>``: one last bit in the morph: in 1 % of its nodes the three coordinates of the current position moved to the
  next larger or smaller 32-bit number (seed ``k``), the recorded image;
- ``steps``: the recorded files with ``STEPS`` before recon-all's arguments: the labels after each step of the method as
  volumes beside the output (the spec's section 6.3) and the renormalised atlas; the labels are the recorded ones;
- ``p<k>``: the recorded image with the morph FreeSurfer's ``mri_ca_register`` gives for the image ``n<k>``: runs of that
  program's own comparison tool, read where it left them.

Commands: ``heads``, ``queue``, ``job`` (one run), ``band`` (every finished run and pair measured: ``band.json`` with
``--write``), ``tables``.

    python -P calabel.py job --head ds005454-sub-16 --variant n1
"""

from __future__ import annotations

import argparse
import gzip
import itertools
import json
import re
import shutil
import statistics
import struct
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-register-compare"))

import compare as careg  # noqa: E402
from compare import HEADS, official_env, perturb_mgz, read_mgz, subject_mri, unzip, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

BAND_FILE = HERE / "band.json"
OUT = "aseg.auto_noCCseg.mgz"
INTENSITIES = "aseg.auto_noCCseg.label_intensities.txt"
#: The program's own options that write what each step leaves (the spec's sections 2.1 and 6.3).
STEPS = ["-w", "1", "step", "-write_renorm", "renorm.gca"]
#: The structures judged: those of at least this many voxels in FreeSurfer's labels on the recorded input.
MIN_VOXELS = 100


def work(head: str, variant: str) -> Path:
    return ws() / "oracles" / "inputs" / "fs-ca-label-compare" / head / variant


# ---------------------------------------------------------------- runs


def nudge_morph(src: Path, dst: Path, seed: int) -> int:
    """``src`` with the current position of 1 % of its nodes moved by one last bit per coordinate (up or down at
    random); written to ``dst``. The count of nodes changed."""
    raw = bytearray(unzip(src))
    w, h, d = struct.unpack(">3i", raw[4:16])
    n = w * h * d
    rec = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
    nodes = np.frombuffer(raw, dtype=rec, count=n, offset=24).copy()
    rng = np.random.default_rng(seed)
    at = np.flatnonzero(rng.random(n) < 0.01)
    old = nodes["pos"][at].astype(np.float32)
    towards = np.where(rng.random(old.shape) < 0.5, -np.inf, np.inf).astype(np.float32)
    nodes["pos"][at] = np.nextafter(old, towards)
    raw[24 : 24 + nodes.nbytes] = nodes.tobytes()
    dst.write_bytes(gzip.compress(bytes(raw), compresslevel=6, mtime=0))
    return len(at)


def prepare(head: str, variant: str) -> Path:
    """The run's folder: the image and the morph, copied or changed."""
    src, mri = subject_mri(head), work(head, variant) / "mri"
    if mri.exists():
        shutil.rmtree(mri)
    (mri / "transforms").mkdir(parents=True)
    kind, k = variant[0], int(re.sub(r"\D", "", variant) or 0)
    note = "nothing changed\n"
    if kind == "n":
        note = f"norm.mgz: seed {k}, {perturb_mgz(src / 'norm.mgz', mri / 'norm.mgz', k)} voxels moved by one unit\n"
    else:
        shutil.copyfile(src / "norm.mgz", mri / "norm.mgz")
    morph = mri / "transforms" / "talairach.m3z"
    if kind == "b":
        note = f"talairach.m3z: seed {k}, {nudge_morph(src / 'transforms' / 'talairach.m3z', morph, k)} nodes moved by one last bit\n"  # fmt: skip
    else:
        shutil.copyfile(src / "transforms" / "talairach.m3z", morph)
    (mri.parent / "CHANGED.txt").write_text(note)
    return mri


def policy(threads: int) -> oracle_cache.Policy:
    return oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=careg.VOLATILE
    )


def job(args: argparse.Namespace) -> int:
    home = work(args.head, args.variant)
    done = home / "DONE.json"
    if done.is_file():
        print(done.read_text().strip())
        return 0
    mri = prepare(args.head, args.variant)
    t0 = time.monotonic()
    p = oracle_cache.run(
        [
            "mri_ca_label",
            *(STEPS if args.variant == "steps" else []),
            *careg.fill(careg.LABEL_ARGS),
        ],
        env=official_env(args.threads, home),
        cwd=mri,
        outputs=[mri],
        policy=policy(args.threads),
        timeout=5 * 3600,
        runner="fs-ca-label-band",
        inputs=careg.xfm_input(args.head),
    )
    (home / "run.log").write_text(p.stdout + p.stderr)
    row = {"head": args.head, "variant": args.variant, "status": p.returncode, "served": p.cached,
           "seconds": round(time.monotonic() - t0, 1)}  # fmt: skip
    print(json.dumps(row), flush=True)
    if p.returncode == 0:
        done.write_text(json.dumps(row) + "\n")
    return 0 if p.returncode == 0 else 1


def queue(args: argparse.Namespace) -> int:
    for v in args.variants.split(","):
        for h in args.heads.split(","):
            print(f"job --head {h} --variant {v} --threads {args.threads}")
    return 0


# ---------------------------------------------------------------- measures


def labels_of(head: str, variant: str) -> Path | None:
    """A run's label volume, where it is there."""
    if variant == "recorded":
        return subject_mri(head) / OUT
    if re.fullmatch(r"p\d+", variant):  # mri_ca_register's band: its morph, the recorded image
        p = careg.work(head, variant) / "label" / "mri" / OUT
        return p if p.is_file() else None
    p = work(head, variant)
    return p / "mri" / OUT if (p / "DONE.json").is_file() else None


def measures(ref: np.ndarray, other: np.ndarray, judged: list[int]) -> dict:
    """Two label volumes: the share of the labelled voxels (in either) that agree, and per judged structure the
    Dice and the volume's signed change in per cent of the reference's."""
    n = int(max(ref.max(), other.max())) + 1
    table = np.bincount(ref.ravel().astype(np.int64) * n + other.ravel(), minlength=n * n).reshape(
        n, n
    )
    a, b, both = table.sum(axis=1), table.sum(axis=0), np.diag(table)
    dice = [2 * int(both[k]) / int(a[k] + b[k]) for k in judged]
    change = [100 * (int(b[k]) - int(a[k])) / max(int(a[k]), 1) for k in judged]
    return {
        "agree": float((both.sum() - both[0]) / (table.sum() - both[0])),
        "changed": int(table.sum() - both.sum()),
        "dice_mean": float(np.mean(dice)),
        "dice_min": float(min(dice)),
        "volume_abs": float(np.mean(np.abs(change))),
        "dice": [round(v, 5) for v in dice],
        "volume": [round(v, 4) for v in change],
    }


def judged(ref: np.ndarray) -> list[int]:
    n = np.bincount(ref.ravel())
    return [int(k) for k in np.flatnonzero(n >= MIN_VOXELS) if k != 0]


def band(args: argparse.Namespace) -> int:
    data = json.loads(BAND_FILE.read_text()) if BAND_FILE.is_file() else {}
    for head in args.heads.split(","):
        found = ["recorded"] + [v for v in args.variants.split(",") if labels_of(head, v)]
        vols = {}
        for v in found:
            path = labels_of(head, v)
            assert path is not None
            vols[v] = read_mgz(path)[0].astype(np.int32)
        known = data.setdefault(head, {"judged": judged(vols["recorded"]), "runs": {}})
        for a, b in itertools.combinations(found, 2):
            if a != "recorded" and a[0] != b[0]:
                continue  # pairs of one kind only
            key = b if a == "recorded" else f"{b}~{a}"
            r = measures(vols[a], vols[b], known["judged"])
            known["runs"][key] = r
            print(f"{head:22s} {key:9s} agree {r['agree']:.5f} changed {r['changed']:6d} Dice mean {r['dice_mean']:.4f} least {r['dice_min']:.4f} "
                  f"volume {r['volume_abs']:.2f} %", flush=True)  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(data, sort_keys=True).replace('}, "', '},\n "') + "\n")
    return 0


def tables(_args: argparse.Namespace) -> int:
    data = json.loads(BAND_FILE.read_text())
    kinds = {"b": "one last bit in the morph", "n": "one unit of noise in the image",
             "p": "FreeSurfer's morph for that noise"}  # fmt: skip
    print(
        "| head | changed input | runs, pairs | voxels that agree | mean Dice | least Dice | volume change, % |"
    )
    print("|---|---|---|---|---|---|---|")
    for head, h in data.items():
        for k, text in kinds.items():
            rs = [r for name, r in h["runs"].items() if name[0] == k]
            if not rs:
                continue
            own = sum("~" not in name for name in h["runs"] if name[0] == k)
            mean = [statistics.mean(r[q] for r in rs) for q in ("agree", "dice_mean", "volume_abs")]
            print(f"| {head} | {text} | {own}, {len(rs)} | {mean[0]:.4f} | {mean[1]:.4f} | {min(r['dice_min'] for r in rs):.3f} | {mean[2]:.2f} |")  # fmt: skip
    return 0


def heads(_args: argparse.Namespace) -> int:
    for head in HEADS:
        need = [
            subject_mri(head) / f
            for f in ("norm.mgz", "transforms/talairach.m3z", OUT, INTENSITIES)
        ]
        missing = [p.name for p in need if not p.is_file()]
        print(head, "missing: " + ", ".join(missing) if missing else "complete")
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    s = p.add_subparsers(dest="command", required=True)
    s.add_parser("heads").set_defaults(run=heads)
    q = s.add_parser("queue")
    q.add_argument("--variants", required=True)
    q.add_argument("--heads", default=",".join(HEADS))
    q.add_argument("--threads", type=int, default=1)
    q.set_defaults(run=queue)
    j = s.add_parser("job")
    j.add_argument("--head", required=True, choices=list(HEADS))
    j.add_argument("--variant", required=True)
    j.add_argument("--threads", type=int, default=1)
    j.set_defaults(run=job)
    b = s.add_parser("band")
    b.add_argument("--heads", default=",".join(HEADS))
    b.add_argument("--variants", default="n1,n2,n3,b1,p1,p2,p3,p4,p5,p6")
    b.add_argument("--write", action="store_true")
    b.set_defaults(run=band)
    s.add_parser("tables").set_defaults(run=tables)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
