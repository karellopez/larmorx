# SPDX-License-Identifier: Apache-2.0
"""``specs/freesurfer-mris-place-surface.md`` §9 to §12 and §14, the calls recon-all's three placements do not make: the model beside FreeSurfer
8.2.0's own program (closed: README.md).

    more.py --model <binary> --work <folder> [recorded limits flair edges points fit longitudinal sick peaks peak myelin spring values shrink zero cover sign refine scanner]

``recorded``: the surfaces recon-all ``-T2pial`` left of ds000256-sub-CTS203, both hemispheres (the recordings are only read, a copy is
worked on). The others run the official program through the oracle cache, on one hemisphere of that copy (``FLAIR.mgz`` and the points
are made here from fixed seeds). Exit status 1 when a coordinate or a line differs. In a memory box of 6 GiB; the official second
contrasts take ten minutes and more each at one thread.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy import ndimage

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "freesurfer-mri-ca-register-compare")]
import compare as careg  # noqa: E402
import place  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

RUN = "freesurfer-8.2.0/runs/ds000256-sub-CTS203-classic-t2pial/subjects/sub-CTS203"
IN = careg.ws() / "oracles" / "inputs" / "fs-place-surface-more"
HEAD = IN / "head"
SICK = (
    IN / "sick"
)  # the same with lesions and hypointensities in its segmentation, a label and a mask
LINES = re.compile(r"^\d{3}: |^rms = |RMS incr|^mean border|maximum number|^#SI|intersect|^#@%|^#@#|surface locations|^\((?:box|region)|^Changed|^edge len|^Shrink |^MRISshrinkF|^iter = |^CBVplaceC")  # fmt: skip
VOLATILE = (
    *careg.VOLATILE,
    r"\bt ?= ?[0-9.e+-]+",
    r"[0-9.]+ min(?:utes)?\b",
    r"host=\S+",
    r"VmPeak +\d+",
)


def head() -> None:
    """The copy of the recorded head, the made FLAIR and the points."""
    if (IN / "DONE").is_file():
        return
    recorded = careg.ws() / "oracles" / RUN
    for d in ("mri", "surf", "label"):
        (HEAD / d).mkdir(parents=True, exist_ok=True)
    for h in ("lh", "rh"):
        names = [f"surf/{h}.{x}" for x in ("white.preaparc", "white", "pial.T1", "pial.T2")]
        names += [f"surf/autodet.gw.stats.{h}.dat", f"label/{h}.aparc.annot"]
        names += [f"label/{h}.cortex.label", f"label/{h}.cortex+hipamyg.label"]
        for n in names:
            shutil.copyfile(recorded / n, HEAD / n)
    for n in ("brain.finalsurfs", "wm", "aseg.presurf", "T2"):
        shutil.copyfile(recorded / "mri" / f"{n}.mgz", HEAD / "mri" / f"{n}.mgz")
    t = nib.load(HEAD / "mri" / "brain.finalsurfs.mgz")
    a = np.asarray(t.dataobj).astype(float)
    rng = np.random.default_rng(5)
    f = np.interp(a, [0, 30, 60, 78, 110, 255], [0, 15, 60, 100, 80, 80])
    f = np.clip(np.rint(f + rng.normal(0, 4, a.shape) * (a > 0)), 0, 255).astype(np.uint8)
    nib.save(nib.MGHImage(f, t.affine, t.header), HEAD / "mri" / "FLAIR.mgz")
    p, faces, _ = place.surface(HEAD / "surf" / "rh.white.preaparc")
    n = place.normals(p, faces)
    near: dict[int, set[int]] = {}
    for tri in faces.tolist():
        for k in range(3):
            near.setdefault(tri[k], set()).update((tri[k - 1], tri[k - 2]))
    label = (HEAD / "label" / "rh.cortex.label").read_text().splitlines()[2:]
    cortex = np.sort([int(x.split()[0]) for x in label])
    rng, points = np.random.default_rng(11), []
    for seed in rng.choice(cortex, 3, replace=False).tolist():
        ring, seen = {seed}, {seed}
        for _ in range(
            7
        ):  # points around a hole that the mapping fills, off the surface on one side
            ring = {w for v in ring for w in near[v]} - seen
            seen |= ring
        points += [p[v].astype(float) + (2 if seed % 2 else -1.5) * n[v] + rng.normal(0, 0.1, 3) for v in sorted(ring)]  # fmt: skip
        points += [points[-1] + [0.02, 0, 0.01], points[-3] + [0, 0.03, 0]]
    q = [[float(c) for c in x] for x in np.array(points).astype(np.float32)]
    (HEAD / "points.txt").write_text("\n".join(" ".join(f"{c:.9g}" for c in x) for x in q) + "\n")
    given = [{"coordinates": dict(zip("xyz", x, strict=True)), "legacy_stat": 1} for x in q]
    (HEAD / "points.json").write_text(json.dumps({"data_type": "fs_pointset", "points": given, "vox2ras": "tkreg", "version": 1}))  # fmt: skip
    lesions()
    (IN / "DONE").write_text("made by more.py\n")


def scanner() -> None:
    """The points in the scanner's coordinates."""
    if (HEAD / "points-scanner.json").is_file():
        return
    q = np.array([x.split() for x in (HEAD / "points.txt").read_text().splitlines()], np.float32)
    centre = place.surface(HEAD / "surf" / "rh.white.preaparc")[2][-3:]
    q = [[float(c) for c in x] for x in (q + np.float32(centre)).astype(np.float32)]
    given = [{"coordinates": dict(zip("xyz", x, strict=True)), "legacy_stat": 1} for x in q]
    (HEAD / "points-scanner.txt").write_text(
        "\n".join(" ".join(f"{c:.9g}" for c in x) for x in q) + "\n"
    )
    (HEAD / "points-scanner.json").write_text(
        json.dumps(
            {"data_type": "fs_pointset", "points": given, "vox2ras": "scanner_ras", "version": 1}
        )
    )


def lesions() -> None:
    shutil.copytree(HEAD, SICK, dirs_exist_ok=True)
    im = nib.load(HEAD / "mri" / "aseg.presurf.mgz")
    seg = np.asarray(im.dataobj).astype(np.int32)
    p = place.surface(HEAD / "surf" / "rh.white.preaparc")[0]
    rng = np.random.default_rng(23)
    grid = np.indices(seg.shape).reshape(3, -1).T
    for k, v in enumerate(rng.choice(len(p), 40, replace=False).tolist()):
        at = np.array([128 - p[v, 0], 128 - p[v, 2], 128 + p[v, 1]]) + rng.normal(0, 2, 3)
        near = ((grid - at) ** 2).sum(1) <= rng.uniform(1.5, 5) ** 2
        seg[tuple(grid[near].T)] = (25, 57, 77, 78, 79)[k % 5]
    nib.save(nib.MGHImage(seg, im.affine, im.header), SICK / "mri" / "aseg.presurf.mgz")
    mask = ndimage.binary_dilation(np.isin(np.asarray(im.dataobj), (51, 49, 53)), iterations=6)
    nib.save(nib.MGHImage(mask.astype(np.uint8), im.affine), SICK / "mri" / "stop.mgz")
    some = np.flatnonzero((p[:, 1] > -30) & (p[:, 1] < 25))
    rows = "".join(f"{v} {p[v, 0]:.3f} {p[v, 1]:.3f} {p[v, 2]:.3f} 0\n" for v in some)
    (SICK / "label" / "rh.myelin.label").write_text(f"#!ascii label\n{len(some)}\n{rows}")


def official(case: str, args: list[str]) -> tuple[Path, str]:
    d = IN / "runs" / case
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    p = oracle_cache.run(
        ["mris_place_surface", *args],
        env=careg.official_env(1, d) | {"SUBJECTS_DIR": str(IN)},
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(
            threads=1, family="freesurfer", formats="freesurfer", volatile=VOLATILE
        ),
        timeout=7200,
        runner="fs-place-surface-more",
    )
    if p.returncode:
        raise SystemExit(f"{case}: status {p.returncode}\n{p.stderr[-400:]}")
    return d / "out.surf", p.stdout


def call(hemi: str, kind: str, head: Path) -> list[str]:
    """The options of recon-all's own calls."""
    h, s, m, a = hemi, head / "surf", head / "mri", head / "label"
    first = ["--adgws-in", s / f"autodet.gw.stats.{h}.dat", "--seg", m / "aseg.presurf.mgz", "--threads", "1", "--wm", m / "wm.mgz"]  # fmt: skip
    first += ["--invol", m / "brain.finalsurfs.mgz", f"--{h}", "--nsmooth", "0", "--o", "out.surf", "--aparc", a / f"{h}.aparc.annot"]  # fmt: skip
    if kind == "white":
        first += ["--i", s / f"{h}.white.preaparc", "--white", "--rip-label", a / f"{h}.cortex.label", "--rip-bg", "--rip-surf", s / f"{h}.white.preaparc"]  # fmt: skip
    else:
        first += ["--i", s / (f"{h}.white" if kind == "pial.T1" else f"{h}.pial.T1"), "--pial", "--rip-label", a / f"{h}.cortex+hipamyg.label", "--pin-medial-wall", a / f"{h}.cortex.label"]  # fmt: skip
        first += ["--white-surf", s / f"{h}.white", "--repulse-surf", s / f"{h}.white"]
    return [str(x) for x in first]


def lines(text: str) -> list[str]:
    return [x.rstrip() for x in text.splitlines() if LINES.search(x) and x != "Removing intersections"]  # fmt: skip


def recorded_lines(hemi: str) -> str:
    log = (careg.ws() / "oracles" / RUN / "scripts" / "recon-all.log").read_text(errors="replace")
    for m in re.finditer(r"\nmris_place_surface ([^\n]*)\n", log):
        if f"--o ../surf/{hemi}.pial.T2 " in m.group(1) + " ":
            return log[m.end() : log.index("mris_place_surface done", m.end())]
    raise SystemExit("no recorded call")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("cases", nargs="*", default=["recorded", "limits", "flair", "edges", "points", "fit", "longitudinal", "sick", "peaks", "peak", "myelin", "spring", "values", "shrink", "zero", "cover", "sign", "refine", "scanner"])  # fmt: skip
    ap.add_argument("--model", required=True)
    ap.add_argument("--work", required=True)
    args = ap.parse_args()
    head()
    scanner()
    m, s = HEAD / "mri", HEAD / "surf"
    sharp = ["--spring_nzr", "200000", "--hinge", "100000"]
    fits = "fit=2 averages=0 intensity=0 surf_repulse=0 nspring=0 tspring=0 curv=0 location=0.4 hinge=50000 nzr=100000 repulse=2"  # fmt: skip
    cases = {
        "recorded-lh": ("lh", "pial.T2", [], []),
        "recorded-rh": ("rh", "pial.T2", [], []),
        "limits": ("rh", "pial.T2", ["mm_min_inside=90", "mm_max_inside=220", "mm_min_outside=100", "mm_max_outside=180"],
                   ["--mmvol", str(m / "T2.mgz"), "T2", "--mm_min_inside", "90", "--mm_max_inside", "220", "--mm_min_outside", "100", "--mm_max_outside", "180"]),
        "flair": ("lh", "pial.FLAIR", [], ["--mmvol", str(m / "FLAIR.mgz"), "FLAIR"]),
        "edges": ("rh", "white", ["nzr=200000", "hinge=100000"], sharp),
        "points": ("rh", "white", ["tps=0.5", "tps_hops=3", "tps_fill=1", "tps_by_angle=1", "tps_angle=60", "tps_by_distance=1", "tps_distance=0.5"],
                   ["--tps", "0.5", str(HEAD / "points.json"), "3", "1", "1", "60", "1", "0.5"]),
        "fit": ("rh", "white", fits.split(), []),
        "scanner": ("rh", "white", ["tps=0.5", "tps_hops=2", "tps_scanner=1"], ["--tps", "0.5", str(HEAD / "points-scanner.json"), "2", "0", "0", "0", "0", "0"]),
        "longitudinal": ("rh", "pial.T1", ["cbv=3.5"], ["--max-cbv-dist", "3.5", "--blend-surf", ".25", str(s / "rh.pial.T2")]),
        "sick": ("rh", "white", [], ["--rip-wmsa", "--rip-lesion"]),
        "peaks": ("rh", "white", ["first_peak=3"], ["--first-peak-d1", "--first-peak-d2"]),
        "peak": ("rh", "pial.T1", ["first_peak=1"], ["--first-peak-d1"]),
        "spring": ("rh", "white", ["spring=0.3"], ["--spring", "0.3"]),
        "shrink": ("rh", "white", ["shrink=0.7"], ["--shrink", "0.7"]),
        "zero": ("rh", "white", ["cbv_zero=1"], ["--cbv-zero"]),
        "cover": ("rh", "pial.T1", ["cover=1"], ["--cover-seg", str(m / "aseg.presurf.mgz")]),
        "refine": ("rh", "pial.T2", ["refine=1"], ["--mm-refine", "2", "T1", str(m / "brain.finalsurfs.mgz"), "T2", str(m / "T2.mgz")]),
        "sign": ("rh", "white", ["neg=1"], ["--neg-sign", "--rip-projection", "-1", "3", "0.4"]),
        "values": ("rh", "pial.T2", ["intensity=0.1"], ["--mmvol", str(m / "T2.mgz"), "T2", "--intensity", "0.1"]),
        "myelin": ("rh", "white", [], ["--alt-border-low", str(SICK / "label" / "rh.myelin.label"), "0.6", "--stopmask", str(SICK / "mri" / "stop.mgz")]),
    }  # fmt: skip
    extra = {
        "longitudinal": {"blend": (0.25, s / "rh.pial.T2")},
        "zero": {"raw": True},
        "sign": {"along": (-1, 3, 0.4)},
        "sick": {"numbers": (247, 77, 78, 79, 25, 57)},
        "myelin": {"low": (SICK / "label" / "rh.myelin.label", 0.6), "stop": SICK / "mri" / "stop.mgz"},
    }  # fmt: skip
    bad = 0
    for name, (hemi, which, changed, more) in cases.items():
        if name.split("-")[0] not in args.cases:
            continue
        out, folder = Path(args.work) / name, SICK if name == "sick" else HEAD
        place.prep(argparse.Namespace(subject=str(folder), hemi=hemi, which=which, out=str(out), set=changed, more=extra.get(name, {})))  # fmt: skip
        shutil.copyfile(
            HEAD / ("points-scanner.txt" if name == "scanner" else "points.txt"), out / "points.txt"
        )
        env = {**os.environ, **careg.freesurfer_env(), "OMP_NUM_THREADS": "1"}
        run = subprocess.run([args.model, str(out)], capture_output=True, text=True, env=env)
        if run.returncode:
            raise SystemExit(f"{name}: the model ended with {run.returncode}: {run.stdout[-300:]}")
        if name.startswith("recorded"):
            theirs, text = s / f"{hemi}.pial.T2", recorded_lines(hemi)
        elif name == "fit":
            white = s / "rh.white.preaparc"
            theirs, text = official(name, ["--threads", "1", "--fit", str(white), str(m / "brain.finalsurfs.mgz"), str(s / "rh.white"), "0.4", "50000", "100000", "2", "2", "out.surf"])  # fmt: skip
        else:
            theirs, text = official(name, call(hemi, which, folder) + more)
        p, q = place.surface(theirs)[0], np.fromfile(out / "out.f32", "<f4").reshape(-1, 3)
        a, b = lines(text), lines(run.stdout)
        wrong = sum(x != y for x, y in zip(a, b, strict=False)) + abs(len(a) - len(b))
        moved = int((p != q).any(1).sum())
        if (
            name == "refine"
        ):  # the targets of the last scale, which FreeSurfer writes beside the surface
            r = np.fromfile(out / "targ.f32", "<f4").reshape(-1, 3)
            aims = int((place.surface(Path(f"{theirs}.target"))[0] != r).any(1).sum())
            print(f"refine: {aims} targets differ")
            moved += aims
        bad += bool(wrong or moved)
        print(f"{name} {hemi}: {len(p)} vertices, {moved} differ; {len(a)} lines, {wrong} differ", flush=True)  # fmt: skip
    print("ALL THE SAME" if not bad else f"{bad} CASES DIFFER")
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
