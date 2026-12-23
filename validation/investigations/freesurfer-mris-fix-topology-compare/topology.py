# SPDX-License-Identifier: Apache-2.0
"""``mris_fix_topology`` as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the specs are ``specs/freesurfer-mris-fix-topology.md`` and ``specs/mris_fix_topology.md``). It holds
no FreeSurfer code: the official program is run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``).

- ``job``: recon-all's call on one hemisphere of a recorded head, with another seed or a noise in the input, by FreeSurfer's program or by any
  command that takes the same arguments;
- ``white``: recon-all's next steps on a finished run (``LATER``: an even mesh, no crossings, the intensities, the first white surface);
- ``queue``: the band's jobs, one a line (``--white``: those of ``white``);
- ``same``: a run's files against the recorded ones or another run's, byte for byte (the surface's provenance aside);
- ``fitness``: the program's own measure of each kept patch, computed again from the finished surface by a prebuilt program (``PROGRAM``), beside
  what the run said;
- ``tables``: the same, summed up as the spec prints it;
- ``band``: what the runs of each hemisphere differ by, defect by defect (``band.json`` with ``--write``).

Variants: ``r``: the recorded input and seed; ``s<k>``: the seed ``k``; ``e<k>``: one last bit in 1 % of the original surface's vertices; and
other searches than recon-all's, to try the judging rule with (``rule.py``): ``w<k>``: three generations only, ``b<k>``: thirty patches a
generation instead of ten, both with the seed ``k``; ``n0``: ``-int`` (the program's last step left out).
Every run adds ``-verbose_low``: each defect's lines then say what the program's own measure of a patch is (the option changes no number: ``same``).
No call sets a diagnostic level: FreeSurfer's licence check would print the licence file.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy import sparse
from scipy.sparse import csgraph
from scipy.spatial import cKDTree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-inflate-compare"))

import inflate as inf  # noqa: E402  (its folder; it puts the sphere tool's folder on the path)
import sphere as sp  # noqa: E402
from compare import HEADS, official_env, ws  # noqa: E402

#: recon-all's call, made in the subject's ``scripts`` folder
ARGS = ["-threads", "{n}", "-mgz", "-sphere", "qsphere.nofix", "-inflated", "inflated.nofix", "-orig", "orig.nofix", "-out", "orig.premesh", "-ga", "-seed", "{seed}"]  # fmt: skip
OTHER = {"w": ["-niters", "3"], "b": ["-patches", "30"], "n": ["-int"]}
NEEDS = {"surf": ("qsphere.nofix", "inflated.nofix", "orig.nofix"), "mri": ("brain.mgz", "wm.mgz")}
BAND_FILE = HERE / "band.json"
#: The program that measures a finished surface's patches (closed source, prebuilt: README.md)
PROGRAM = ws() / "oracles" / "freesurfer-8.2.0-unit" / "probes" / "fs_topology_fitness"
#: recon-all's steps from the corrected surface to the first white one: where, the call
LATER = (
    ("scripts", ["mris_remesh", "--remesh", "--iters", "3", "--input", "{surf}/{h}.orig.premesh", "--output", "{surf}/{h}.orig"]),
    ("scripts", ["mris_remove_intersection", "../surf/{h}.orig", "../surf/{h}.orig"]),
    ("mri", ["mris_autodet_gwstats", "--o", "../surf/autodet.gw.stats.{h}.dat", "--i", "brain.finalsurfs.mgz", "--wm", "wm.mgz", "--surf", "../surf/{h}.orig.premesh"]),
    ("mri", ["mris_place_surface", "--adgws-in", "../surf/autodet.gw.stats.{h}.dat", "--wm", "wm.mgz", "--threads", "{n}", "--invol", "brain.finalsurfs.mgz", "--{h}", "--i", "../surf/{h}.orig", "--o", "../surf/{h}.white.preaparc", "--white", "--seg", "aseg.presurf.mgz", "--nsmooth", "5"]),
)  # fmt: skip
VOLUMES = ("brain.finalsurfs.mgz", "wm.mgz", "aseg.presurf.mgz")
LEFT = ("orig.premesh", "defect_labels", "defect_borders", "defect_chull")


def folder(head: str, hemi: str, variant: str, who: str) -> Path:
    """The run's folder (its ``SUBJECTS_DIR``); the subject keeps its recorded name."""
    return ws() / "oracles" / "inputs" / "fs-topology-compare" / head / f"{hemi}-{variant}-{who}"


def surf(head: str, hemi: str, variant: str, who: str) -> Path:
    if variant == "recorded":
        return sp.recorded(head) / "surf"
    return folder(head, hemi, variant, who) / HEADS[head] / "surf"


def job(args: argparse.Namespace) -> int:
    head, h, variant = args.head, args.hemi, args.variant
    home = folder(head, h, variant, args.who)
    if (home / "DONE").is_file():
        return 0
    sub = inf.fresh(home) / HEADS[head]
    for d in ("surf", "mri", "label", "scripts"):
        (sub / d).mkdir(parents=True)
    for kind, names in NEEDS.items():
        for name in names:
            file = name if kind == "mri" else f"{h}.{name}"
            shutil.copyfile(sp.recorded(head) / kind / file, sub / kind / file)
    k = int(re.sub(r"\D", "", variant) or 0)
    if variant.startswith("e"):
        sp.nudge(sub / "surf" / f"{h}.orig.nofix", k)
    seed = str(k) if variant[0] in "swb" else "1234"
    argv = [a.replace("{n}", str(args.threads)).replace("{seed}", seed) for a in ARGS]
    argv += OTHER.get(variant[0], [])
    argv += [*(["-verbose_low"] if args.verbose else []), HEADS[head], h]
    log = home / "run.log"
    if args.who == "fs":
        sp.official(sub, "scripts", ["mris_fix_topology", *argv], args.threads, log)
    else:
        t0 = time.monotonic()
        env = {**official_env(args.threads, home), "SUBJECTS_DIR": str(home)}
        with log.open("w") as fh:
            done = subprocess.run([*shlex.split(args.command), *argv], cwd=sub / "scripts", env=env, stdout=fh, stderr=subprocess.STDOUT, timeout=4 * 3600)  # fmt: skip
            fh.write(f"== status {done.returncode}, {time.monotonic() - t0:.1f} s\n")
        if done.returncode != 0:
            raise SystemExit(f"status {done.returncode} ({log})")
    shutil.rmtree(sub / "mri")
    (home / "DONE").write_text(time.strftime("%Y-%m-%dT%H:%M:%S\n"))
    return 0


def white(args: argparse.Namespace) -> int:
    """The run's corrected surface as recon-all goes on with it, by FreeSurfer's programs or by ``--later``'s (a command each program's name follows)."""
    head, h = args.head, args.hemi
    home = folder(head, h, args.variant, args.who)
    if (home / "WHITE").is_file():
        return 0
    if not (home / "DONE").is_file():
        raise SystemExit(f"{home}: not finished")
    sub = home / HEADS[head]
    (sub / "mri").mkdir(exist_ok=True)
    for name in VOLUMES:
        shutil.copyfile(sp.recorded(head) / "mri" / name, sub / "mri" / name)
    log = home / "white.log"
    for where, call in LATER:
        argv = [a.replace("{surf}", str(sub / "surf")).replace("{h}", h).replace("{n}", str(args.threads)) for a in call]  # fmt: skip
        if not args.later:
            sp.official(sub, where, argv, args.threads, log)
            continue
        env = {**official_env(args.threads, home), "SUBJECTS_DIR": str(home)}
        with log.open("a") as fh:
            done = subprocess.run([*shlex.split(args.later), *argv], cwd=sub / where, env=env, stdout=fh, stderr=subprocess.STDOUT, timeout=3600)  # fmt: skip
        if done.returncode != 0:
            raise SystemExit(f"{argv[0]}: status {done.returncode} ({log})")
    shutil.rmtree(sub / "mri")
    (home / "WHITE").write_text(time.strftime("%Y-%m-%dT%H:%M:%S\n"))
    return 0


def queue(args: argparse.Namespace) -> int:
    for variant in args.variants.split(","):
        for head in args.heads.split(","):
            for h in sp.HEMIS:
                home = folder(head, h, variant, args.who)
                if not (home / ("WHITE" if args.white else "DONE")).is_file():
                    print(f"--head {head} --hemi {h} --variant {variant} --who {args.who}")
    return 0


def same(args: argparse.Namespace) -> int:
    """Each finished run of ``--who`` against ``--against`` (``recorded``, or another ``who`` of the same variant)."""
    good = total = 0
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            for variant in args.variants.split(","):
                a = surf(head, h, variant, args.who)
                b = (
                    sp.recorded(head) / "surf"
                    if args.against == "recorded"
                    else surf(head, h, variant, args.against)
                )
                if (
                    not (a.parent.parent / "DONE").is_file()
                    or not (b / f"{h}.orig.premesh").is_file()
                ):
                    continue
                text = "; ".join(
                    f"{n}: {t}"
                    for n in LEFT
                    if (t := inf.compare_files(b / f"{h}.{n}", a / f"{h}.{n}"))
                    not in (
                        "",
                        "command lines",
                        "tags",
                        "command lines; tags",
                        "tags; command lines",
                    )
                )  # fmt: skip  (the tags hold the volume's path)
                print(f"{head} {h} {variant}: {text or 'equal'}")
                good += not text
                total += 1
    print(f"{good} of {total} equal")
    return 0 if good == total else 1


# ---------------------------------------------------------------- defects: the program's own measure of its patches


TERMS = ("fll", "vll", "cll", "qcll", "umll")
WEIGHTS = dict(zip(TERMS, (1.0, 1.0, 1.0, 1.0, 10.0), strict=True))


def spoken(log: Path) -> list[dict]:
    """Per defect what ``-verbose_low`` says: its size, its first patch's terms, the kept patch's, their weighted sums, the count of generations."""
    out: list[dict] = []
    for line in log.read_text(errors="replace").split("\n"):
        if m := re.search(r"CORRECTING DEFECT (\d+) \(vertices=(\d+), convex hull=(\d+), v0=(\d+)\)", line):  # fmt: skip
            out.append({"defect": int(m[1]), "vertices": int(m[2]), "hull": int(m[3]), "v0": int(m[4]), "generations": 0})  # fmt: skip
        elif not out:
            continue
        elif m := re.match(r"X=(-?\d+) \(v=(\d+),e=(\d+),f=(\d+)\)", line):
            out[-1]["patch"] = [int(x) for x in m.groups()]
        elif line.startswith("fll="):
            t = {k: float(v) for k, v in re.findall(r"(\w+)=(-?[\d.]+|-?nan)", line)}
            t = {k: t[k] for k in TERMS}
            t["fitness"] = round(sum(WEIGHTS[k] * t[k] for k in TERMS), 4)
            out[-1].setdefault("first", t)
            out[-1]["kept"] = t
        elif line.startswith("generation "):
            out[-1]["generations"] += 1
        elif line.startswith("After retessellation of defect"):
            out[-1]["euler"] = int(line.split("=")[-1])
    return out


# ---------------------------------------------------------------- patches: where the surfaces lie


class Corrected:
    """A corrected surface cut into what the input gave and each defect's patch: the input's vertices outside the defects come first, in the input's
    order, then the defects' kept ones; the faces likewise, the patches' last, defect after defect."""

    def __init__(self, made: Path, given: Path, h: str) -> None:
        self.xyz, self.faces = sp.read_surface(made / f"{h}.orig.premesh")
        v0, f0 = sp.read_surface(given / f"{h}.orig.nofix")
        label, border = (np.round(np.frombuffer((made / f"{h}.{n}").read_bytes(), ">f4", len(v0), 15)).astype(int) for n in ("defect_labels", "defect_borders"))  # fmt: skip
        keep = label == 0
        self.outside = int(keep.sum())
        self.inside_faces = int(keep[f0].all(1).sum())
        self.count = int(label.max())
        # the defect a border vertex belongs to (the last that has it)
        owner = np.zeros(len(self.xyz), int)
        owner[: self.outside] = border[keep]
        self.patch = patch = self.faces[self.inside_faces :]
        inner = patch >= self.outside
        # the kept defect vertices of one patch hang together by its edges; the border vertices beside them name the defect
        e = np.concatenate([patch[:, [0, 1]], patch[:, [1, 2]], patch[:, [2, 0]]])
        both = e[(e >= self.outside).all(1)]
        n = len(self.xyz)
        part = csgraph.connected_components(sparse.coo_matrix((np.ones(len(both)), (both[:, 0], both[:, 1])), (n, n)), directed=False)[1]  # fmt: skip
        votes: dict[int, list[int]] = {}
        for f, i in zip(patch, inner, strict=True):
            for a in f[i]:
                votes.setdefault(int(part[a]), []).extend(int(owner[b]) for b in f[~i] if owner[b])
        belongs = {k: int(np.bincount(v).argmax()) for k, v in votes.items() if v}
        self.defect = np.zeros(len(patch), int)
        for k, (f, i) in enumerate(zip(patch, inner, strict=True)):
            if i.any():
                self.defect[k] = belongs.get(int(part[f[i][0]]), 0)
            elif (w := owner[f])[w > 0].size:
                self.defect[k] = np.bincount(w[w > 0]).argmax()

    def points(self, d: int, step: float = 0.1) -> tuple[np.ndarray, np.ndarray]:
        """Points spread evenly over defect ``d``'s patch and the area each stands for."""
        p = self.xyz[self.patch[self.defect == d]]
        if not len(p):
            return np.zeros((0, 3)), np.zeros(0)
        a, b = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
        area = 0.5 * np.linalg.norm(np.cross(a, b), axis=1)
        longest = np.sqrt(np.max([(x**2).sum(1) for x in (a, b, p[:, 2] - p[:, 1])], axis=0))
        cuts = np.maximum(1, np.ceil(longest / step)).astype(int)
        out, w = [], []
        for n in np.unique(
            cuts
        ):  # each side cut into n parts: n * n small triangles, one point in the middle of each
            f = cuts == n
            i, j = np.meshgrid(np.arange(n), np.arange(n), indexing="ij")
            low, high = i + j < n, i + j < n - 1
            u = np.concatenate([(i[low] + 1 / 3) / n, (i[high] + 2 / 3) / n])[None, :, None]
            v = np.concatenate([(j[low] + 1 / 3) / n, (j[high] + 2 / 3) / n])[None, :, None]
            out.append((p[f, 0][:, None] + u * a[f][:, None] + v * b[f][:, None]).reshape(-1, 3))
            w.append(np.repeat(area[f] / (n * n), n * n))
        return np.concatenate(out), np.concatenate(w)


def apart(a: Corrected, b: Corrected) -> list[dict]:
    """Per defect: both patches' areas, the mean distance between them (half over each), the distance 95 % of them stay within, the largest."""
    out: list[dict] = []
    for d in range(1, a.count + 1):
        (p, w), (q, x) = a.points(d), b.points(d)
        areas = [round(float(w.sum()), 2), round(float(x.sum()), 2)]
        if not len(p) or not len(q):
            out.append({"area": areas, "mean": None})
            continue
        r = np.concatenate([cKDTree(q).query(p)[0], cKDTree(p).query(q)[0]])
        s = np.concatenate([w / w.sum(), x / x.sum()]) / 2
        order = np.argsort(r)
        within = r[order][np.searchsorted(np.cumsum(s[order]), 0.95)]
        out.append({"area": areas, "mean": round(float((r * s).sum()), 4), "p95": round(float(within), 4), "largest": round(float(r.max()), 4)})  # fmt: skip
    return out


def scored(head: str, h: str, premesh: Path) -> list[dict]:
    """Per defect the terms of its patch in a finished surface, from the surface alone."""
    given = sp.recorded(head)
    raw = ws() / "oracles" / "inputs" / "fs-topology-compare" / head / "brain.raw"
    if not raw.is_file():
        brain = np.asarray(nib.load(given / "mri" / "brain.mgz").dataobj)
        if brain.shape != (256, 256, 256) or brain.dtype != np.uint8:
            raise SystemExit(f"{head}: brain.mgz is not a conformed volume of bytes")
        raw.parent.mkdir(parents=True, exist_ok=True)
        part = raw.with_suffix(f".{os.getpid()}")
        brain.ravel(order="F").tofile(part)
        part.replace(raw)
    said = subprocess.run([PROGRAM, given / "surf" / f"{h}.qsphere.nofix", given / "surf" / f"{h}.orig.nofix", raw, premesh], check=True, capture_output=True, text=True).stdout  # fmt: skip
    out = []
    for line in said.splitlines():
        w = line.split()
        t = dict(zip(TERMS, map(float, w[3:]), strict=True))
        t["fitness"] = round(sum(WEIGHTS[k] * t[k] for k in TERMS), 4)
        out.append({"defect": int(w[0]), "inner": int(w[1]), "faces": int(w[2]), **t})
    return out


def fitness(args: argparse.Namespace) -> int:
    """The terms the program gives a finished run's patches beside those the run said."""
    worst = {k: 0.0 for k in (*TERMS, "fitness")}
    good = total = 0
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            for variant in args.variants.split(","):
                home = folder(head, h, variant, args.who)
                if not (home / "DONE").is_file():
                    continue
                ours = scored(head, h, surf(head, h, variant, args.who) / f"{h}.orig.premesh")
                said = spoken(home / "run.log")
                far = 0
                for a, b in zip(ours, said, strict=True):
                    d = {k: abs(a[k] - b["kept"][k]) for k in worst}
                    worst = {k: max(worst[k], d[k]) for k in worst}
                    same = max(d[k] for k in TERMS) < 1.5e-4
                    good += same
                    total += 1
                    far += not same
                    if not same and args.show:
                        print(f"  defect {a['defect']} ({b['vertices']} vertices): " + ", ".join(f"{k} {a[k]:.4f} / {b['kept'][k]:.4f}" for k in TERMS if d[k] >= 1.5e-4))  # fmt: skip
                print(f"{head} {h} {variant}: {len(ours) - far} of {len(ours)} defects as the run said", flush=True)  # fmt: skip
    print(f"{good} of {total} defects as said; the largest differences: " + ", ".join(f"{k} {v:.4f}" for k, v in worst.items()))  # fmt: skip
    return 0


def seconds(log: Path) -> float | None:
    m = re.findall(r"== status \d+, ([\d.]+) s", log.read_text(errors="replace"))
    return float(m[-1]) if m else None


def band(args: argparse.Namespace) -> int:
    """Every finished run beside the recorded surface: the defects' own numbers and the distances."""
    got = json.loads(BAND_FILE.read_text()) if BAND_FILE.is_file() else {}
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            given = sp.recorded(head) / "surf"
            ref = None
            for variant in args.variants.split(","):
                home = folder(head, h, variant, args.who)
                key = f"{head} {h} {variant}"
                if not (home / "DONE").is_file() or (key in got and not args.again):
                    continue
                ref = ref or Corrected(given, given, h)
                run = Corrected(surf(head, h, variant, args.who), given, h)
                same = run.outside == ref.outside and run.inside_faces == ref.inside_faces
                n = ref.outside
                moved = np.linalg.norm(run.xyz[:n] - ref.xyz[:n], axis=1) if same else np.array([np.nan])  # fmt: skip
                got[key] = {
                    "defects": spoken(home / "run.log"),
                    "counts": [len(run.xyz), len(run.faces)],
                    "outside": [int((moved > 0).sum()), round(float(moved.max()), 4)],
                    "apart": apart(ref, run) if same else None,
                    "seconds": seconds(home / "run.log"),
                }
                print(f"{key}: {len(got[key]['defects'])} defects, outside them {got[key]['outside']} moved", flush=True)  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(got, separators=(",", ":"), sort_keys=True) + "\n")
    else:
        print(json.dumps(got)[:4000])
    return 0


def tables(args: argparse.Namespace) -> int:
    """``band.json`` as the spec's section 5 prints it: per hemisphere, and pooled by the defects' sizes."""
    got = json.loads(BAND_FILE.read_text())
    want = args.variants.split(",")
    print("| hemisphere | runs | defects | fitness: first patch, kept | its spread between runs | patches apart, mm: mean, largest defect | vertices, most less fewest |")  # fmt: skip
    print("|---|---|---|---|---|---|---|")
    sizes, spread, gain, away = [], [], [], []
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            runs = [got[k] for v in want if (k := f"{head} {h} {v}") in got]
            if len(runs) < 2:
                continue
            kept = np.array([[d["kept"]["fitness"] for d in r["defects"]] for r in runs])
            first = np.array([[d["first"]["fitness"] for d in r["defects"]] for r in runs])
            size = np.array([d["vertices"] for d in runs[0]["defects"]])
            sd = kept.std(0, ddof=1)
            # a run of the recorded seed is the recorded surface itself
            far = np.array([[np.nan if a["mean"] is None else a["mean"] for a in r["apart"]] for r in runs])  # fmt: skip
            far = far[(np.nan_to_num(far) > 0).any(1)]
            mm = np.nanmean(far, 0)
            n = [r["counts"][0] for r in runs]
            print(f"| {head} {h} | {len(runs)} | {len(size)} | {first.mean():.1f}, {kept.mean():.1f} | {np.sqrt((sd**2).mean()):.2f} | {np.nanmean(mm):.3f}, {np.nanmax(mm):.2f} | {max(n) - min(n)} |")  # fmt: skip
            sizes += list(size)
            spread += list(sd)
            gain += list((kept - first).mean(0))
            away += list(mm)
    s, d, g, m = (np.array(x) for x in (sizes, spread, gain, away))
    print("\n| defects of | how many | fitness gained by the search | its spread between runs: median, root mean square | patches apart, mm: median, 90 % below |")  # fmt: skip
    print("|---|---|---|---|---|")
    for lo, hi in ((0, 20), (20, 50), (50, 200), (200, 1000), (1000, 10**9)):
        k = (s >= lo) & (s < hi)
        if k.any():
            name = f"{lo} to {hi - 1} vertices" if hi < 10**9 else f"{lo} vertices or more"
            print(f"| {name} | {int(k.sum())} | {g[k].mean():.2f} | {np.median(d[k]):.2f}, {np.sqrt((d[k] ** 2).mean()):.2f} | {np.nanmedian(m[k]):.3f}, {np.nanpercentile(m[k], 90):.3f} |")  # fmt: skip
    print(f"| all | {len(s)} | {g.mean():.2f} | {np.median(d):.2f}, {np.sqrt((d**2).mean()):.2f} | {np.nanmedian(m):.3f}, {np.nanpercentile(m, 90):.3f} |")  # fmt: skip
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    sub = ap.add_subparsers(required=True)
    j = sub.add_parser("job")
    j.add_argument("--head", required=True)
    j.add_argument("--hemi", required=True)
    j.add_argument("--variant", required=True)
    j.add_argument("--who", default="fs", help="fs, or a name for the runs of --command")
    j.add_argument("--command")
    j.add_argument("--threads", type=int, default=1)
    j.add_argument("--plain", dest="verbose", action="store_false", help="without -verbose_low")
    j.set_defaults(run=job)
    q = sub.add_parser("queue")
    q.add_argument("--variants", required=True)
    q.add_argument("--who", default="fs")
    q.add_argument("--heads", default=",".join(HEADS))
    q.add_argument("--white", action="store_true")
    q.set_defaults(run=queue)
    w = sub.add_parser("white")
    w.add_argument("--head", required=True)
    w.add_argument("--hemi", required=True)
    w.add_argument("--variant", required=True)
    w.add_argument("--who", default="fs")
    w.add_argument("--later", help="in place of FreeSurfer's programs: a command that takes a program's name and its arguments")  # fmt: skip
    w.add_argument("--threads", type=int, default=1)
    w.set_defaults(run=white)
    f = sub.add_parser("fitness")
    f.add_argument("--variants", required=True)
    f.add_argument("--who", default="fs")
    f.add_argument("--heads", default=",".join(HEADS))
    f.add_argument("--show", action="store_true", help="the defects that differ")
    f.set_defaults(run=fitness)
    b = sub.add_parser("band")
    b.add_argument("--variants", required=True)
    b.add_argument("--who", default="fs")
    b.add_argument("--heads", default=",".join(HEADS))
    b.add_argument("--write", action="store_true")
    b.add_argument("--again", action="store_true", help="also the runs measured before")
    b.set_defaults(run=band)
    t = sub.add_parser("tables")
    t.add_argument("--variants", default="r,s1,s2,s3,s4,s5,e1")
    t.add_argument("--heads", default=",".join(HEADS))
    t.set_defaults(run=tables)
    s = sub.add_parser("same")
    s.add_argument("--variants", required=True)
    s.add_argument("--who", default="fs")
    s.add_argument("--against", default="recorded")
    s.add_argument("--heads", default=",".join(HEADS))
    s.set_defaults(run=same)
    args = ap.parse_args()
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
