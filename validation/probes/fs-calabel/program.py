# SPDX-License-Identifier: Apache-2.0
"""The whole program: FreeSurfer 8.2.0's ``mri_ca_label`` against ``larmorx-freesurfer freesurfer
mri_ca_label``, case by case on small synthetic inputs, in both modes.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it follows the program's source).

The inputs are fs-careg's (``careg_probe small | renorm | mapren``, written once by its
``program.py --cases small``): an atlas of 10 x 8 x 8 prior points with a 24 x 20 x 18 image; an
atlas and image whose structures have histograms (32^3); the same with a morph (``prev.mgz``). The
official program runs at one thread through the oracle-output cache, the port at ``--threads``,
each in a folder of its own under ``<workspace>/oracles/inputs/fs-calabel-program/``. Compared: the
exit status, both streams (times, peak memory, the thread count and the folder masked; the port's
notices taken apart) and every file written (FreeSurfer's provenance records masked).

    python -P validation/probes/fs-calabel/program.py [--only default,align] [--threads N]
        [--modes reproduce,fix] [--port <larmorx-freesurfer>] [--json out.json]

No case sets a diagnostic level (``-v <n>``) or flag (``-debug``): the licence check would print
the licence file. Run it inside ``scripts/orchestration/boxed.sh`` (6 GiB).
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer.files import same_result  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

EXAMPLE = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "calabel_probe"
PORT = REPO / "crates-freesurfer" / "target" / "release" / "larmorx-freesurfer"
TIMES = (
    (re.compile(r"^(mri_ca_label (?:utimesec|stimesec|ru_\w+)\s+)\S+$"), r"\1<X>"),
    (re.compile(r"^((?:utimesec|stimesec|ru_\w+)\s+)\S+$"), r"\1<X>"),
    (re.compile(r"^(mri_ca_label took ).*$"), r"\1<T>"),
    (re.compile(r"^(== Number of threads available to for OpenMP = )\d+( == )$"), r"\1<N>\2"),
)
S = ["small.mgh", "small.lta", "small.gca", "out.mgz"]
R = ["renorm.mgh", "renorm.lta", "renorm.gca", "out.mgz"]
M = ["mapren.mgh", "prev.mgz", "mapren.gca", "out.mgz"]
# -align with a linear transform aligns each structure to the image: on renorm.lta FreeSurfer reads
# past the volume there (FS-53: another result at every run), on this one it does not
MM = ["mapren.mgh", "mapren_mid.lta", "mapren.gca", "out.mgz"]
RECON = ["-relabel_unlikely", "9", ".3", "-prior", "0.5", "-align"]
#: Each case: the inputs' set, the arguments, the environment beside the harness's.
CASES: dict[str, tuple[str, list[str], dict[str, str]]] = {
    "default": ("small", S, {}),
    "none": ("small", ["small.mgh", "none", *S[2:]], {}),
    "recon-small": ("small", [*RECON, *S], {}),
    "recon": ("mapren", [*RECON, *MM], {}),
    "recon-morph": ("mapren", [*RECON, *M], {}),
    "morph": ("mapren", M, {}),
    "renorm-default": ("renorm", R, {}),
    "align": ("mapren", ["-align", *MM], {}),
    "align-after": ("mapren", ["-ALIGN-after", *MM], {}),
    "align-subfolder": ("mapren", ["-align-cross-sequence", *MM[:3], "sub/out.x.mgz"], {}),
    "relabel-alone": ("renorm", ["-relabel_unlikely", "5", "0.4", *R], {}),
    "relabel-even": ("mapren", ["-relabel_unlikely", "4", ".6", "-align", *MM], {}),
    "prior": ("small", ["-prior", "2.25", *S], {}),
    "nogibbs": ("small", ["-nogibbs", *S], {}),
    "pregibbs": ("small", ["-pregibbs", "pre.mgz", *S], {}),
    "pregibbs-bad": ("small", ["-pregibbs", "nowhere/pre.mgz", *S], {}),
    "lh": ("renorm", ["-lh", *R], {}),
    "rh": ("renorm", ["-rh", *R], {}),
    "nocerebellum": ("renorm", ["-nocerebellum", *R], {}),
    "nowmsa": ("renorm", ["-nowmsa", *R], {}),
    "vent": ("renorm", ["-vent_topo_dist", "1.5", "-vent_topo_volume_thresh1", "5",
                        "-vent_topo_volume_thresh2", "20.5", *R], {}),
    "sd": ("small", ["-sd", "/tmp/subjects", *S], {}),
    "subjects-dir": ("small", S, {"SUBJECTS_DIR": "/some/where"}),
    "rusage": ("small", ["-rusage", "usage.txt", *S], {}),
    "save-gca": ("mapren", ["-save_gca", "saved.gca", "-align", *MM], {}),
    "write-renorm": ("mapren", ["-write_renorm", "w.gca", "-align", *MM], {}),
    "read-renorm": ("mapren", ["-read_renorm", "mapren.gca", "-align", *MM], {}),
    "read-renorm-missing": ("mapren", ["-read_renorm", "no.gca", "-align", *MM], {}),
    "tr-te-alpha": ("small", ["-tr", "20", "-te", "3.5", "-alpha", "30", *S], {}),
    "example": ("renorm", ["-example", "renorm.mgh", "seg.mgz", *R], {}),
    "novar": ("small", ["-novar", *S], {}),
    "gsmooth": ("small", ["-gsmooth", "1.5", *S], {}),
    "lscale": ("renorm", ["-lscale", "2", "1.3", "-lscale", "41", "0.8", *R], {}),
    "regularize": ("small", ["-regularize", ".25", *S], {}),
    "regularize-mean": ("small", ["-regularize_mean", ".25", *S], {}),
    "cross-sequence": ("renorm", ["-cross-sequence", *R], {}),
    "cross-sequence-new": ("renorm", ["-cross_sequence-new", *R], {}),
    "cross-sequence-morph": ("mapren", ["-cross_sequence", *M], {}),
    "renormalize-iter": ("renorm", ["-renormalize_iter", "9", "2", *R], {}),
    "nohippo": ("renorm", ["-nohippo", *R], {}),
    "mri": ("small", ["-mri", "likely.mgz", *S], {}),
    "heq": ("renorm", ["-heq", "renorm.mgh", *R], {}),
    "heq-missing": ("small", ["-heq", "no.mgh", *S], {}),
    "renorm-file": ("small", ["-RENORM", "labels.txt", *S], {}),
    "renorm-file-align": ("mapren", ["-renormalize", "labels.txt", "-align", *MM], {}),
    "renorm-missing": ("small", ["-renormalize", "no.txt", *S], {}),
    "ri": ("small", ["-ri", "ri1.txt", "-read_intensities", "ri2.txt", *S], {}),
    "ri-missing": ("small", ["-ri", "no.txt", *S], {}),
    "average": ("small", ["-a", "3", *S], {}),
    "average-renorm": ("renorm", ["-A", "1", *R], {}),
    "write": ("renorm", ["-w", "1", "snap", *R], {}),
    "write-recon": ("mapren", ["-w", "2", "snap", *RECON, *MM], {}),
    # recon-all's options without the renormalization (its atlas read instead) and with a smaller
    # window, every snapshot
    "write-read": ("mapren", ["-w", "2", "snap", "-read_renorm", "mapren.gca", "-relabel_unlikely", "5",
                              *RECON[2:], *MM], {}),
    "write-negative": ("small", ["-w", "-1", "snap", *S], {}),
    "mask": ("small", ["-m", "small.mgh", *S], {}),
    "mask-missing": ("small", ["-m", "no.mgz", *S], {}),
    "previous": ("renorm", ["-r", "seg.mgz", *R], {}),
    "previous-mean": ("renorm", ["-r", "seg.mgz", "-regularize_mean", "0.5", *R], {}),
    "previous-missing": ("renorm", ["-r", "no.mgz", *R], {}),
    "longitudinal": ("small", ["-l", "seg.mgz", "a.lta", *S], {}),
    "iterations": ("renorm", ["-n", "0", *R], {}),
    "histogram": ("renorm", ["-h", *R], {}),
    "conform": ("small", ["-conform", "-nogibbs", *S], {}),
    "unused": ("small", ["-pthresh", ".5", "-niter", "3", "-no_old_renormalize", "-surf", "a", "b",
                         "-debug_node", "1", "2", "3", "-debug_prior", "4", "5", "6",
                         "-debug_label", "2", "-nobigventricles", "-e", "0", *S], {}),
    "help": ("small", ["--help"], {}),
    "usage": ("small", ["-u"], {}),
    "unknown": ("small", ["-zz", *S], {}),
    "no-arguments": ("small", [], {}),
    "few-arguments": ("small", S[1:], {}),
    "version": ("small", ["--version"], {}),
    "no-value": ("small", ["-pregibbs"], {}),
    "no-number": ("small", ["-prior"], {}),
    "input-missing": ("small", ["no.mgh", *S[1:]], {}),
    "transform-missing": ("small", [S[0], "no.lta", *S[2:]], {}),
    "atlas-missing": ("small", [*S[:2], "no.gca", S[3]], {}),
    "output-folder-missing": ("small", [*S[:3], "nowhere/out.mgz"], {}),
    "two-inputs": ("small", ["small.mgh", *S], {}),
}  # fmt: skip
# the same with an atlas that has neighbour statistics (FreeSurfer's -align crashes without them:
# FS-1425), every -align case and the paths the statistics change
for _n, (_w, _a, _e) in list(CASES.items()):
    if any("align" in x.lower() for x in _a) or _n in (
        "default", "renorm-default", "morph", "nogibbs", "prior", "write", "previous", "nowmsa",
        "iterations", "cross-sequence", "lh", "rh", "vent", "nohippo", "regularize-mean", "mask", "average-renorm",
    ):  # fmt: skip
        CASES[f"s-{_n}"] = (_w, [x.replace(".", "_s.") if x in (S[0], S[2], R[0], R[2], M[0], M[2]) else x
                                 for x in _a], _e)  # fmt: skip
CASES["s-debug-voxel"] = (
    "renorm",
    ["-debug_voxel", "9", "12", "14", "renorm_s.mgh", R[1], "renorm_s.gca", R[3]],
    {},
)
#: Cases whose folder holds more than the set's files (made by :func:`inputs`).
SUBFOLDER = {"align-subfolder": "sub"}


def inputs(ws: Path, port: Path) -> dict[str, dict[str, Path]]:
    """The three sets of inputs (fs-careg's) and a segmentation for ``-r`` and ``-example``: the
    port's own labels of the 32^3 image, made a byte volume (kept once made)."""
    root = ws / "oracles" / "inputs" / "fs-careg"
    sets = {
        "small": {
            k: root / "small" / k
            for k in ("small.mgh", "small.gca", "small.lta", "labels.txt", "ri1.txt", "ri2.txt")
        },
        "renorm": {k: root / "renorm" / k for k in ("renorm.mgh", "renorm.gca", "renorm.lta")},
        "mapren": {
            k: root / "mapren" / k
            for k in ("mapren.mgh", "mapren.gca", "mapren_mid.lta", "prev.mgz")
        },
    }
    for which in ("renorm", "mapren"):
        sets[which]["labels.txt"] = root / "small" / "labels.txt"
    for s in sets.values():
        for p in s.values():
            if not p.is_file():
                raise SystemExit(f"no {p}: run fs-careg/program.py --cases small first")
    own = ws / "oracles" / "inputs" / "fs-calabel-program"
    own.mkdir(parents=True, exist_ok=True)
    for which in sets:
        for op, ext in (("statistics", "gca"), ("noise", "mgh")):
            name = f"{which}_s.{ext}"
            if not (own / name).is_file():
                src = str(sets[which][f"{which}.{ext}"])
                subprocess.run([str(EXAMPLE), op, src, str(own / name)], check=True)
            sets[which][name] = own / name
    seg = own / "seg.mgz"
    if not seg.is_file():
        import nibabel as nib
        import numpy as np

        seg.parent.mkdir(parents=True, exist_ok=True)
        d = prepare(seg.parent, "make-seg", sets["renorm"])
        r = run_port(port, d, R, {}, "reproduce", 1)
        if r["status"] != 0:
            raise SystemExit(f"the segmentation: {r}")
        im = nib.load(d / "out.mgz")
        a = np.asarray(im.dataobj).astype(np.uint8)
        nib.save(nib.MGHImage(a, im.affine), seg)
        shutil.rmtree(d)
    sets["renorm"]["seg.mgz"] = seg
    return sets


def prepare(root: Path, name: str, files: dict[str, Path], sub: str | None = None) -> Path:
    d = root / name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    for k, src in files.items():
        shutil.copyfile(src, d / k)
    if sub:
        (d / sub).mkdir()
    return d


def mask(s: str, d: Path) -> str:
    lines = []
    for line in s.replace(str(d), "<DIR>").split("\n"):
        for t, rep in TIMES:
            line = t.sub(rep, line)
        lines.append(line)
    return "\n".join(lines)


def outcome(rc: int | None) -> int | str:
    if rc is None:
        return "TIMEOUT"
    return rc & 0xFF if rc >= 0 else f"CRASH {-rc}"


def run_official(ws: Path, d: Path, args: list[str], extra: dict[str, str]) -> dict:
    exe = ws / FS_HOME / "bin" / "mri_ca_label"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "HOSTNAME": "h",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", "USER": "larmorx", "TZ": "UTC0",
           **freesurfer_env(), **extra}  # fmt: skip
    if any(a.lower() in ("-v", "-debug") for a in args) or any("DIAG" in k for k in env):
        raise SystemExit("a diagnostic option would print the licence file")
    done = oracle_cache.run([exe.name, *args], env=env, cwd=d, outputs=[d],
                            policy=oracle_cache.Policy(
                                threads=1, family="freesurfer", formats="freesurfer",
                                volatile=tuple(t.pattern for t, _ in TIMES)),
                            timeout=3600, runner="fs-calabel-program",
                            inputs=[p for p in sorted(d.iterdir()) if p.is_file()])  # fmt: skip
    text = [x if isinstance(x, str) else (x or b"").decode("utf-8", "surrogateescape")
            for x in (done.stdout, done.stderr)]  # fmt: skip
    return {
        "status": outcome(done.returncode),
        "stdout": mask(text[0], d),
        "stderr": mask(text[1], d),
    }


def run_port(port: Path, d: Path, args: list[str], extra: dict[str, str], mode: str,
             threads: int) -> dict:  # fmt: skip
    drop = ("FSLDIR", "OMP_NUM_THREADS", "SUBJECTS_DIR", "HOSTNAME", "USER")
    env = {k: v for k, v in os.environ.items() if k not in drop}
    env.update(freesurfer_env())
    env.update({"TZ": "UTC0", "USER": "larmorx", "HOSTNAME": "h", "FS_DISABLE_LANG": "1", **extra})
    cmd = [str(port), "--n-threads", str(threads), "--upstream-defects", mode, "freesurfer",
           "mri_ca_label", *args]  # fmt: skip
    p = subprocess.run(cmd, env=env, cwd=d, capture_output=True, timeout=3600, check=False)
    crash = {139: "CRASH 11", 134: "CRASH 6", 136: "CRASH 8"}
    err, notes = [], []
    for line in p.stderr.decode("utf-8", "surrogateescape").split("\n"):
        (notes if line.startswith("larmorx: upstream defect ") else err).append(line)
    return {
        "status": crash.get(p.returncode, outcome(p.returncode)),
        "stdout": mask(p.stdout.decode("utf-8", "surrogateescape"), d),
        "stderr": mask("\n".join(err), d),
        "notes": sorted({n.split()[3] for n in notes if len(n.split()) > 3}),
    }


def difference(a: dict, b: dict, da: Path, db: Path) -> str | None:
    """The first difference of the official run (in ``da``) and the port's (in ``db``)."""
    if a["status"] != b["status"]:
        return f"status {a['status']} != {b['status']}: {b['stderr'][-300:]!r}"
    for k in ("stdout", "stderr"):
        la, lb = a[k].split("\n"), b[k].split("\n")
        for i, (x, y) in enumerate(zip(la, lb, strict=False)):
            if x != y:
                return f"{k} line {i + 1}: {x!r} != {y!r}"
        if len(la) != len(lb):
            return f"{k}: {len(la)} lines != {len(lb)}"
    fa, fb = ({str(p.relative_to(d)) for p in d.rglob("*") if p.is_file()} for d in (da, db))
    if fa != fb:
        return f"files: only FreeSurfer {sorted(fa - fb)}, only the port {sorted(fb - fa)}"
    for n in sorted(fa):
        if n.endswith("usage.txt"):
            continue  # times only
        same, why = same_result(da / n, db / n)
        if not same:
            return f"{n}: {why}"
    return None


#: The cases ``tests/mri_ca_label_official.rs`` (the atlas crate's) pins.
PINNED = ("default", "s-default", "s-write-recon", "s-write-read")


def pins(ws: Path, sets: dict[str, dict[str, Path]]) -> None:
    """The official SHA-256 values of :data:`PINNED`: standard output from the line after the command
    line on, up to the resources used (the folder, the machine and the times before and after);
    standard error; each volume written (decompressed: the header's first 284 bytes and the voxels)
    and each other file."""
    root = ws / "oracles" / "inputs" / "fs-calabel-program" / "pins"
    for name in PINNED:
        which, args, extra = CASES[name]
        d = prepare(root, name, sets[which])
        r = run_official(ws, d, args, extra)
        text = r["stdout"]
        text = text[text.index("== Number of threads") : text.index("mri_ca_label utimesec")]
        print(name, r["status"])
        print("  stdout", hashlib.sha256(text.encode()).hexdigest())
        print("  stderr", hashlib.sha256(r["stderr"].encode()).hexdigest())
        for p in sorted(d.rglob("*")):
            if p.is_dir() or p.name in sets[which]:
                continue
            b = p.read_bytes()
            if p.suffix == ".mgz":
                b = gzip.decompress(b)
                w, h, dd, nf, ty = struct.unpack(">5i", b[4:24])
                b = b[: 284 + w * h * dd * nf * {0: 1, 1: 4, 3: 4, 4: 2}[ty]]
            print(f"  {p.relative_to(d)}", hashlib.sha256(b).hexdigest())
        shutil.rmtree(d)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--only")
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--modes", default="reproduce,fix")
    ap.add_argument("--port", type=Path, default=PORT)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--pins", action="store_true", help="print the official values the test pins")
    a = ap.parse_args(argv)
    ws = workspace()
    root = ws / "oracles" / "inputs" / "fs-calabel-program"
    sets = inputs(ws, a.port)
    if a.pins:
        pins(ws, sets)
        return 0
    only = a.only.split(",") if a.only else None
    counts = {"cases": 0, "official_ok": 0}
    out = []
    for name, (which, args, extra) in CASES.items():
        if only and name not in only:
            continue
        counts["cases"] += 1
        sub = SUBFOLDER.get(name)
        do = prepare(root, f"{name}/official", sets[which], sub)
        off = run_official(ws, do, args, extra)
        row = {"case": name, "status": off["status"]}
        for mode in a.modes.split(","):
            dp = prepare(root, f"{name}/{mode}", sets[which], sub)
            r = run_port(a.port, dp, args, extra, mode, a.threads)
            diff = difference(off, r, do, dp)
            waiting = "is not ported yet" in r["stderr"]
            verdict = ("identical" if diff is None else "not ported" if waiting
                       else "noted" if mode == "fix" and r["notes"] else "DIFFERENT")  # fmt: skip
            row[mode] = {"verdict": verdict, "why": diff, "notes": r["notes"]}
            key = f"{mode}_{verdict.replace(' ', '_').lower()}"
            counts[key] = counts.get(key, 0) + 1
            print(f"{name} [{off['status']}] {mode}: {verdict}"
                  + (f" ({diff})" if diff else "") + (f" {r['notes']}" if r["notes"] else ""), flush=True)  # fmt: skip
            shutil.rmtree(dp)
        shutil.rmtree(do.parent)
        out.append(row)
    print(counts)
    if a.json:
        a.json.write_text(
            json.dumps({"summary": {**counts, "threads": a.threads}, "cases": out}, indent=1)
            + "\n",
            encoding="utf-8",
        )
    return 1 if any("different" in k and v for k, v in counts.items()) else 0


if __name__ == "__main__":
    sys.exit(main())
