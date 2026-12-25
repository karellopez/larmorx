# SPDX-License-Identifier: Apache-2.0
"""``mris_place_surface`` with the options recon-all does not give, on one recorded head: FreeSurfer's official program beside a candidate, every
line and every file. The head's files are copied first; FreeSurfer's run goes through the oracle-output cache, never with a diagnostic level
or ``--debug-vertex`` (its licence check would print the licence file).

    python -P real.py --candidate '<command line>' [--only <name>] [--head ds005454-sub-16] [--hemi lh] [--threads 4] [--fs-only]
"""

from __future__ import annotations

import argparse
import difflib
import json
import re
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path

import nibabel as nib
import nibabel.freesurfer as nf
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-place-surface-compare"))

import placement as pl  # noqa: E402
from compare import official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer import files as fsfiles  # noqa: E402
from larmorx_validation.parity.freesurfer_place import mask  # noqa: E402

HOME = ws() / "oracles" / "inputs" / "fs-place-cleanroom-real"
#: name: (recon-all's call it adds to, the options more)
CALLS = {
    "volume": ("white.preaparc", "--restore-255 --fill-lat-vents 2 1 3 --outvol ../mri/x.mgh --rip-wmsa --rip-lesion --white_border_low_factor 0.9 --subiters 2 --adgws-out ../surf/x.dat --ripflag-out ../surf/x.rip.mgh"),
    "search": ("white.preaparc", "--stopmask stop.mgz --alt-border-low ../label/{h}.cortex.label 0.6 --max-cbv-dist 3 --rip-overlay ../surf/{h}.overlay.mgz --local-max ../surf/x.max.mgh --target ../surf/{h}.x.target"),
    "first-peak": ("white.preaparc", "--first-peak-d1 --first-peak-d2 --local-max ../surf/x.max.mgh --target ../surf/{h}.x.target"),
    "regions": ("white", "--rip-midline --rip-bg-lof --rip-projection -3 3 0.4 --blend-surf 0.25 ../surf/{h}.orig --nsmooth 2 --smooth-after-rip --ripflag-out ../surf/x.rip.mgh"),
    "pial-peak": ("pial.T1", "--first-peak-d1 --rip-midline --blend-surf 0.25 ../surf/{h}.orig --target ../surf/{h}.x.target"),
    "places": ("pial.T1", "--location 0.3 --n_averages 3 --curv 0.7"),
    "flair": ("pial.T1", "--mmvol flair.mgz FLAIR --target ../surf/{h}.x.target"),
    "t2": ("pial.T1", "--mmvol t2.mgz T2 --mm_min_inside 90 --mm_max_inside 220 --mm_min_outside 100 --mm_max_outside 180"),
    "fit": ("", "--fit ../surf/{h}.orig brain.finalsurfs.mgz ../surf/{h}.white 0.3 1000 5000 0.5 1 ../surf/{h}.x.fit"),
    "forces": ("white", "--hinge 100000 --spring_nzr 200000 --n_averages 2"),
    "spring": ("white", "--spring 0.3 --n_averages 2"),
    "both": ("pial.T1", "--mmvol t2.mgz T2 --mm_min_inside 90 --mm_max_inside 220 --mm_min_outside 100 --mm_max_outside 180 --intensity 0.1"),
    "midline": ("pial.T1", "--rip-midline --n_averages 4"),
    "points": ("white", "--tps 0.5 points.json 3 1 1 60 1 0.3 --tps-targetpointset ../surf/x.json --tps-vertexpointset ../surf/x.v.json --tps-mask ../surf/x.mgz --tps-vector ../surf/x.trk --tps-patch ../surf/x.patch"),
    "refine": ("pial.T1", "--mm-refine 2 T1 brain.finalsurfs.mgz T2 t2.mgz --i ../surf/{h}.start"),
    "shrink": ("white", "--shrink 0.7"),
    "cover": ("pial.T1", "--cover-seg aseg.presurf.mgz"),
    "darkest": ("white", "--cbv-zero --n_averages 2"),
    "weights": ("pial.T1", "--mm-weights --n_averages 2"),
    "subject": ("", "--s {subject} {h} orig x --white --nsmooth 5 --adgws-out ../surf/x.dat"),
    "turned": ("white", "--neg-sign --no-intensity-proc --n_averages 1"),
}  # fmt: skip


#: What the program prints that is the run's own: its hour, memory and threads.
OWN = (r"VMPeak = \d+", r"VmPeak +\d+", r"finished in \S+ min", r"took \S+ minutes", r"#ET# mris_place_surface +\S+", r"vno start=\d+, stop=\d+", r"thread:\d+", r"\bt ?= ?[-+.e\d]+")  # fmt: skip


def points(surface: Path, out: Path) -> None:
    """Places 1 to 2.5 mm outside a surface around three spots, in scanner coordinates."""
    at, _, meta = nf.read_geometry(surface, read_metadata=True)
    rng = np.random.default_rng(3)
    near = [np.argsort(((at - at[v]) ** 2).sum(1))[:400] for v in rng.choice(len(at), 3)]
    middle = at.mean(0)
    places = []
    for spot in near:
        for v in rng.choice(spot, 40, replace=False):
            way = (at[v] - middle) / np.linalg.norm(at[v] - middle)
            places.append(at[v] + way * rng.uniform(1.0, 2.5) + meta["cras"])
    listed = [{"coordinates": dict(zip("xyz", map(float, q), strict=True))} for q in places]
    out.write_text(json.dumps({"points": listed, "vox2ras": "scanner_ras"}))


def policy(threads: int) -> oracle_cache.Policy:
    return oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=OWN
    )


def subject(args: argparse.Namespace, name: str, call: str) -> Path:
    """A copy of the head's files the call reads, and the made ones."""
    head, h = args.head, args.hemi
    sub = HOME / name / pl.HEADS[head]
    shutil.rmtree(sub.parent, ignore_errors=True)
    needs = dict(pl.NEEDS)
    needs["surf"] = [*needs["surf"], "{h}.white.preaparc", "{h}.white", "{h}.sulc"]
    for kind, names in needs.items():
        (sub / kind).mkdir(parents=True)
        for n in names:
            f = n.replace("{h}", h)
            shutil.copyfile(pl.sp.recorded(head) / kind / f, sub / kind / f)
    if call:
        (sub / "surf" / f"{h}.{call}").unlink(missing_ok=True)
    sulc = nf.read_morph_data(sub / "surf" / f"{h}.sulc")
    overlay = (sulc > np.percentile(sulc, 97)).astype(np.float32).reshape(-1, 1, 1)
    nib.save(nib.MGHImage(overlay, np.eye(4)), sub / "surf" / f"{h}.overlay.mgz")
    brain = nib.load(sub / "mri" / "brain.finalsurfs.mgz")
    t1 = np.asarray(brain.dataobj).astype(np.float32)
    # contrasts like a FLAIR's and a T2's, from the T1; a mask: fluid and what is darker
    flair = np.where(t1 > 5, np.clip(118 - 1.1 * np.abs(t1 - 68), 4, 200), 0)
    # (some bright voxels everywhere: where cortex is the brightest there is, a fit that nothing reads can run past FreeSurfer's
    # histogram and never end, FS-1876)
    flair[(t1 > 5) & (np.random.default_rng(1).random(t1.shape) < 0.02)] = 230
    t2 = np.where(t1 > 5, np.clip(330 - 2.0 * t1, 60, 320), 0)
    for file, data, kind in (("flair", flair, np.uint8), ("t2", t2, np.int16), ("stop", t1 < 45, np.uint8)):  # fmt: skip
        image = nib.MGHImage(np.asarray(data).astype(kind), brain.affine, brain.header)
        image.set_data_dtype(kind)
        nib.save(image, sub / "mri" / f"{file}.mgz")
    points(sub / "surf" / f"{h}.white.preaparc", sub / "mri" / "points.json")
    # (what several volumes refine: recon-all's own pial surface)
    shutil.copyfile(pl.sp.recorded(head) / "surf" / f"{h}.pial.T1", sub / "surf" / f"{h}.start")
    return sub


def run(name: str, args: argparse.Namespace) -> bool:
    call, more = CALLS[name]
    argv = list(pl.recording(args.head, args.hemi, call)[0]) if call else ["--threads", "1"]
    argv[argv.index("--threads") + 1] = str(args.threads)
    argv += more.replace("{h}", args.hemi).replace("{subject}", pl.HEADS[args.head]).split()
    fs = subject(args, f"{name}-fs", call)
    given = [p for p in sorted(fs.rglob("*")) if p.is_file()]
    env = {**official_env(args.threads, fs.parent), "SUBJECTS_DIR": str(fs.parent)}
    t0 = time.monotonic()
    a = oracle_cache.run(["mris_place_surface", *argv], env=env, cwd=fs / "mri", outputs=[fs], policy=policy(args.threads), timeout=2 * 3600, runner="fs-place-cleanroom-real", inputs=given)  # fmt: skip
    t1 = time.monotonic()
    if args.fs_only:
        print(f"{name}: FreeSurfer's status {a.returncode}, {t1 - t0:.0f} s", flush=True)
        return True
    mine = subject(args, f"{name}-mine", call)
    argv[argv.index("--threads") + 1] = str(args.own_threads)
    env = {**official_env(args.own_threads, mine.parent), "SUBJECTS_DIR": str(mine.parent), "LARMORX_UPSTREAM_DEFECTS": args.mode}  # fmt: skip
    t2 = time.monotonic()
    b = subprocess.run([*shlex.split(args.candidate), *argv], cwd=mine / "mri", env=env, capture_output=True, text=True, errors="replace")  # fmt: skip
    t3 = time.monotonic()
    said = [] if a.returncode == b.returncode else [f"status {a.returncode} and {b.returncode}"]
    for what, x, y in (("output", a.stdout, b.stdout), ("error", a.stderr, b.stderr)):
        x, y = (
            pl.plain(re.sub(r"--threads \d+", "--threads <n>", mask(t)), d)
            for t, d in ((x, fs), (y, mine))
        )
        x, y = [*x[0], *x[1]], [*y[0], *y[1]]
        lines = list(difflib.unified_diff(x, y, "FreeSurfer", "candidate", lineterm="", n=0))[2:]
        if lines:
            said.append(f"standard {what}: {len([k for k in lines if k[0] == '-'])} lines")
            print("\n".join(lines[: args.lines]))
    names = [{str(p.relative_to(d)) for p in d.rglob("*") if p.is_file()} for d in (fs, mine)]
    if names[0] != names[1]:
        said.append(f"files {sorted(names[0] ^ names[1])}")
    known = {str(p.relative_to(fs)) for p in given}
    for file in sorted((names[0] & names[1]) - known):
        same = fsfiles.compare(fs / file, mine / file, fsfiles.Context(any_directory=True), name=Path(file).name)  # fmt: skip
        if not same.same:
            said.append(f"{file}: {same.verdict} {same.detail[:200]}")
    print(f"{name}: {'equal' if not said else '; '.join(said)} ({len(names[0] - known)} files; {t1 - t0:.0f} s and {t3 - t2:.0f} s)", flush=True)  # fmt: skip
    return not said


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--candidate", default="")
    ap.add_argument("--only", default="", help="names, with commas")
    ap.add_argument("--head", default="ds005454-sub-16")
    ap.add_argument("--hemi", default="lh")
    ap.add_argument(
        "--threads",
        type=int,
        default=1,
        help="FreeSurfer's: above one it runs twice before the cache keeps it",
    )
    ap.add_argument("--own-threads", type=int, default=4, help="the candidate's")
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--lines", type=int, default=12)
    ap.add_argument("--fs-only", action="store_true", help="only FreeSurfer's runs, for the cache")
    args = ap.parse_args()
    names = args.only.split(",") if args.only else list(CALLS)
    good = sum(run(n, args) for n in names)
    print(f"{good} of {len(names)} equal")
    return 0 if good == len(names) else 1


if __name__ == "__main__":
    sys.exit(main())
