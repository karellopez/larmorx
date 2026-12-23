# SPDX-License-Identifier: Apache-2.0
"""``mris_place_surface`` as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the specs are ``specs/freesurfer-mris-place-surface.md`` and ``specs/mris_place_surface.md``). It holds
no FreeSurfer code: the official program is run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``).

- ``job``: recon-all's three placements of one hemisphere of a recorded head, each on what the one before it left (white.preaparc, white,
  pial), and the thickness, by FreeSurfer's program or by any command that takes the same arguments;
- ``queue``: the band's jobs, one a line;
- ``band``: every finished run beside the recorded surfaces, vertex by vertex (``band.json`` with ``--write``); ``tables``: summed up.

Variants: ``r``: the recorded input; ``e<k>``: one last bit in 1 % of the first surface's vertices; ``v<k>``: a quarter of the volume's voxels changed
by 1. The labels and the parcellation are the recorded ones (the mesh is the same, so vertex by vertex). No call sets a diagnostic level:
FreeSurfer's licence check would print the licence file.
"""

from __future__ import annotations

import argparse
import json
import re
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-inflate-compare"))

import inflate as inf  # noqa: E402  (its folder; it puts the sphere tool's folder on the path)
import sphere as sp  # noqa: E402
from compare import HEADS, official_env, perturb_mgz, ws  # noqa: E402

BAND_FILE = HERE / "band.json"
SHARED = ["--adgws-in", "../surf/autodet.gw.stats.{h}.dat", "--seg", "aseg.presurf.mgz", "--threads", "{n}", "--wm", "wm.mgz", "--invol", "brain.finalsurfs.mgz", "--{h}"]  # fmt: skip
#: recon-all's calls, made in the subject's ``mri`` folder
CALLS = {
    "white.preaparc": [*SHARED, "--i", "../surf/{h}.orig", "--o", "../surf/{h}.white.preaparc", "--white", "--nsmooth", "5"],
    "white": [*SHARED, "--i", "../surf/{h}.white.preaparc", "--o", "../surf/{h}.white", "--white", "--nsmooth", "0", "--rip-label", "../label/{h}.cortex.label",
              "--rip-bg", "--rip-surf", "../surf/{h}.white.preaparc", "--aparc", "../label/{h}.aparc.annot"],
    "pial.T1": [*SHARED, "--i", "../surf/{h}.white", "--o", "../surf/{h}.pial.T1", "--pial", "--nsmooth", "0", "--rip-label", "../label/{h}.cortex+hipamyg.label",
                "--pin-medial-wall", "../label/{h}.cortex.label", "--aparc", "../label/{h}.aparc.annot", "--repulse-surf", "../surf/{h}.white", "--white-surf", "../surf/{h}.white"],
    "thickness": ["--thickness", "../surf/{h}.white", "../surf/{h}.pial.T1", "20", "5", "../surf/{h}.thickness"],
}  # fmt: skip
NEEDS = {"surf": ("{h}.orig", "autodet.gw.stats.{h}.dat"), "mri": ("brain.finalsurfs.mgz", "wm.mgz", "aseg.presurf.mgz"),
         "label": ("{h}.cortex.label", "{h}.cortex+hipamyg.label", "{h}.aparc.annot")}  # fmt: skip


def folder(head: str, hemi: str, variant: str, who: str) -> Path:
    return ws() / "oracles" / "inputs" / "fs-place-surface-compare" / head / f"{hemi}-{variant}-{who}"  # fmt: skip


def job(args: argparse.Namespace) -> int:
    head, h, variant = args.head, args.hemi, args.variant
    home = folder(head, h, variant, args.who)
    if (home / "DONE").is_file():
        return 0
    sub = inf.fresh(home) / HEADS[head]
    for kind, names in NEEDS.items():
        (sub / kind).mkdir(parents=True)
        for name in names:
            file = name.replace("{h}", h)
            shutil.copyfile(sp.recorded(head) / kind / file, sub / kind / file)
    k = int(re.sub(r"\D", "", variant) or 0)
    if variant.startswith("e"):
        sp.nudge(sub / "surf" / f"{h}.orig", k)
    if variant.startswith("v"):
        perturb_mgz(sp.recorded(head) / "mri" / "brain.finalsurfs.mgz", sub / "mri" / "brain.finalsurfs.mgz", k)  # fmt: skip
    log = home / "run.log"
    for call, given in CALLS.items():
        argv = [a.replace("{h}", h).replace("{n}", str(args.threads)) for a in given]
        if args.who == "fs":
            sp.official(sub, "mri", ["mris_place_surface", *argv], args.threads, log)
            continue
        env = {**official_env(args.threads, home), "SUBJECTS_DIR": str(home)}
        t0 = time.monotonic()
        with log.open("a") as fh:
            done = subprocess.run([*shlex.split(args.command), *argv], cwd=sub / "mri", env=env, stdout=fh, stderr=subprocess.STDOUT, timeout=2 * 3600)  # fmt: skip
            fh.write(f"== {call}: status {done.returncode}, {time.monotonic() - t0:.1f} s\n")
        if done.returncode != 0:
            raise SystemExit(f"{call}: status {done.returncode} ({log})")
    shutil.rmtree(sub / "mri")
    (home / "DONE").write_text(time.strftime("%Y-%m-%dT%H:%M:%S\n"))
    return 0


def queue(args: argparse.Namespace) -> int:
    for variant in args.variants.split(","):
        for head in args.heads.split(","):
            for h in sp.HEMIS:
                if not (folder(head, h, variant, args.who) / "DONE").is_file():
                    print(f"--head {head} --hemi {h} --variant {variant} --who {args.who}")
    return 0


def numbers(d: np.ndarray) -> list[float]:
    """The mean, the 95th and 99.9th percentiles, the largest; the share of zeros in percent."""
    return [round(float(x), 5) for x in (d.mean(), np.percentile(d, 95), np.percentile(d, 99.9), d.max(), 100 * (d == 0).mean())]  # fmt: skip


def measured(head: str, h: str, made: Path) -> dict:
    """The finished surfaces against the recorded ones: each vertex's distance, its part along the recorded surface's normal, the thickness."""
    given = sp.recorded(head) / "surf"
    inside = nf.read_label(sp.recorded(head) / "label" / f"{h}.cortex.label")
    out: dict[str, object] = {}
    for call in ("white.preaparc", "white", "pial.T1"):
        (x, f), (y, _) = sp.read_surface(given / f"{h}.{call}"), sp.read_surface(made / f"{h}.{call}")  # fmt: skip
        x, y = np.asarray(x, float), np.asarray(y, float)
        n = np.zeros_like(x)
        face = np.cross(x[f[:, 1]] - x[f[:, 0]], x[f[:, 2]] - x[f[:, 0]])
        for c in range(3):
            np.add.at(n, f[:, c], face)
        n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
        d = (y - x)[inside]
        out[call] = {"moved": numbers(np.linalg.norm(d, axis=1)), "across": numbers(np.abs((d * n[inside]).sum(1)))}  # fmt: skip
    a, b = (np.asarray(nf.read_morph_data(p / f"{h}.thickness"), float)[inside] for p in (given, made))  # fmt: skip
    out["thickness"] = {"differs": numbers(np.abs(a - b)), "mean": [round(float(a.mean()), 5), round(float(b.mean()), 5)], "r": round(float(np.corrcoef(a, b)[0, 1]), 5)}  # fmt: skip
    return out


def band(args: argparse.Namespace) -> int:
    got = json.loads(BAND_FILE.read_text()) if BAND_FILE.is_file() else {}
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            for variant in args.variants.split(","):
                home = folder(head, h, variant, args.who)
                key = f"{head} {h} {variant}" + ("" if args.who == args.own_who else f" {args.who}")
                if not (home / "DONE").is_file() or (key in got and not args.again):
                    continue
                got[key] = measured(head, h, home / HEADS[head] / "surf")
                print(f"{key}: " + ", ".join(f"{c} {got[key][c]['moved'][0]:.4f}" for c in ("white.preaparc", "white", "pial.T1")), flush=True)  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(got, separators=(",", ":"), sort_keys=True) + "\n")
    return 0


def tables(args: argparse.Namespace) -> int:
    got = json.loads(BAND_FILE.read_text())
    print("| what changed | surface | runs | moved, mm: mean (least to largest run) | 95 % within | 99.9 % within | the largest | across the surface: mean, 95 % |")  # fmt: skip
    print("|---|---|---|---|---|---|---|---|")
    for kind, what in (("e", "a last bit of `orig`"), ("v", "a quarter of the volume's voxels by 1")):  # fmt: skip
        runs = [r for k, r in got.items() if k.split()[2].startswith(kind) and len(k.split()) == 3]
        if not runs:
            continue
        for call in ("white.preaparc", "white", "pial.T1"):
            m = np.array([r[call]["moved"] for r in runs])
            a = np.array([r[call]["across"] for r in runs])
            print(f"| {what} | {call} | {len(runs)} | {m[:, 0].mean():.4f} ({m[:, 0].min():.4f} to {m[:, 0].max():.4f}) | {m[:, 1].mean():.4f} | {m[:, 2].mean():.3f} | {m[:, 3].max():.2f} | {a[:, 0].mean():.4f}, {a[:, 1].mean():.4f} |")  # fmt: skip
        t = np.array([r["thickness"]["differs"] for r in runs])
        s = np.array([r["thickness"]["mean"][1] - r["thickness"]["mean"][0] for r in runs])
        print(f"| {what} | thickness | {len(runs)} | {t[:, 0].mean():.4f} ({t[:, 0].min():.4f} to {t[:, 0].max():.4f}) | {t[:, 1].mean():.4f} | {t[:, 2].mean():.3f} | {t[:, 3].max():.2f} | a head's mean by {np.abs(s).mean():.5f}, at most {np.abs(s).max():.5f} |")  # fmt: skip
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    sub = ap.add_subparsers(required=True)
    j = sub.add_parser("job")
    j.add_argument("--head", required=True)
    j.add_argument("--hemi", required=True)
    j.add_argument("--variant", required=True)
    j.add_argument("--command")
    j.add_argument("--threads", type=int, default=1)
    j.set_defaults(run=job)
    q = sub.add_parser("queue")
    q.set_defaults(run=queue)
    b = sub.add_parser("band")
    b.add_argument("--own-who", default="replica")
    b.add_argument("--write", action="store_true")
    b.add_argument("--again", action="store_true")
    b.set_defaults(run=band)
    t = sub.add_parser("tables")
    t.set_defaults(run=tables)
    for p in (j, q, b):
        p.add_argument("--who", default="fs", help="fs, or a name for the runs of --command")
    for p in (q, b):
        p.add_argument("--variants", default="r,e1,e2,e3,v1,v2")
        p.add_argument("--heads", default=",".join(HEADS))
    args = ap.parse_args()
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
