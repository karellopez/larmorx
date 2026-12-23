# SPDX-License-Identifier: Apache-2.0
"""How far mris_register with the exactly rounded functions lies from FreeSurfer's result, beside FreeSurfer's own spread.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

recon-all's call (``mris_register -curv -threads 1 ?h.sphere <atlas> ?h.sphere.reg``) on recorded
hemispheres, each result compared with the recorded ``?h.sphere.reg`` (which the port's ``reproduce``
mode gives bit for bit, ``replay.py``):

- ``fix``: the port with ``--rounding exact`` (its default until 2026-12-23; the default gives
  FreeSurfer's file since, ``replay.py --mode fix``: no defect is corrected on this call);
- ``one-<seed>``: FreeSurfer's result with the three coordinates of ONE vertex of the input moved to
  the next ``float`` up or down;
- ``percent-<seed>``: the same for 1 % of the vertices;
- ``libm-<function>`` (with ``--flip-build``): FreeSurfer's result with ONE C library function correctly
  rounded. That build is a copy of the sources whose ``Libm`` (``larmorx_core::math::choice``) takes the
  other choice for the functions named in ``LXFLIP`` (``libm-flip.patch``; its head says how).

For each: the distance vertex by vertex (mean, 99 %, largest), and what reaches the user of
recon-all: the official ``mris_ca_label`` run on the sphere (recon-all's own call for ``aparc``), and
the share of the vertices whose label differs from the one it gives on FreeSurfer's sphere.

Results are added to a file of JSON lines; what is in it is not run again.

    boxed.sh 12 python -P validation/probes/fs-register/default_distance.py run <larmorx-freesurfer> --out <file.jsonl> --work <folder> --jobs 4
    python -P validation/probes/fs-register/default_distance.py table <file.jsonl>
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel.freesurfer as nfs
import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

ATLAS = "average/{h}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
CLASSES = "average/{h}.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs"
# the functions of `Libm` recon-all's call reaches
FUNCTIONS = ("atan2f", "sinf", "cosf", "sin", "exp")
NAMES = {
    "fix": "the exactly rounded functions",
    "one": "one vertex moved by a last bit",
    "percent": "1 % of the vertices moved by a last bit",
}


def moved(src: Path, dst: Path, seed: int, percent: float | None) -> None:
    """``src`` (a triangle file) with one vertex, or ``percent`` of them, moved by one last bit in
    each coordinate, up or down at random."""
    b = bytearray(src.read_bytes())
    at = b.index(b"\n\n") + 2
    n = int.from_bytes(b[at : at + 4], "big")
    xyz = np.frombuffer(bytes(b[at + 8 : at + 8 + 12 * n]), ">f4").astype(np.float32)
    xyz = xyz.reshape(n, 3).copy()
    rng = np.random.default_rng(seed)
    k = 1 if percent is None else round(n * percent / 100)
    which = rng.choice(n, k, replace=False)
    way = np.where(rng.integers(0, 2, (k, 3)) == 1, np.float32(np.inf), np.float32(-np.inf))
    xyz[which] = np.nextafter(xyz[which], way)
    b[at + 8 : at + 8 + 12 * n] = xyz.astype(">f4").tobytes()
    dst.write_bytes(bytes(b))


def environment() -> dict[str, str]:
    return {"PATH": "/usr/bin:/bin", "HOME": os.environ["HOME"], "LC_ALL": "C", "LANG": "C",
            "FS_DISABLE_LANG": "1", "OMP_NUM_THREADS": "1", **freesurfer_env()}  # fmt: skip


def labels(home: Path, subject: Path, h: str, sphere: Path, work: Path) -> np.ndarray:
    """The official ``mris_ca_label``'s aparc of the subject with ``sphere`` for its registration."""
    with tempfile.TemporaryDirectory(dir=work) as t:
        d = Path(t) / "sub"
        d.mkdir()
        (d / "mri").symlink_to(subject / "mri")
        (d / "label").symlink_to(subject / "label")
        (d / "surf").mkdir()
        for p in (subject / "surf").iterdir():
            if p.name != f"{h}.sphere.reg":
                (d / "surf" / p.name).symlink_to(p)
        shutil.copy(sphere, d / "surf" / f"{h}.sphere.reg")
        (d / "scripts").mkdir()
        out = Path(t) / f"{h}.annot"
        r = subprocess.run(
            [str(home / "bin" / "mris_ca_label"), "-l", f"../label/{h}.cortex.label", "-aseg",
             "../mri/aseg.presurf.mgz", "-seed", "1234", "sub", h, f"../surf/{h}.sphere.reg",
             str(home / CLASSES.format(h=h)), str(out)],
            cwd=d / "scripts", env={**environment(), "SUBJECTS_DIR": t}, capture_output=True, text=True,
            check=False,
        )  # fmt: skip
        if r.returncode:
            raise SystemExit(f"mris_ca_label: status {r.returncode} {r.stderr[-500:]}")
        return nfs.read_annot(str(out), orig_ids=True)[0]


def one(
    run: Path, h: str, what: str, port: Path, flip: Path | None, home: Path, work: Path
) -> dict:
    surf = next(s for s in run.glob("subjects/*/surf") if "fsaverage" not in str(s))
    rec = surf / f"{h}.sphere.reg"
    kind, _, seed = what.partition("-")
    with tempfile.TemporaryDirectory(dir=work) as t:
        d = Path(t)
        for name in ("sulc", "smoothwm"):
            (d / f"{h}.{name}").symlink_to(surf / f"{h}.{name}")
        sphere = d / f"{h}.sphere"
        if kind in ("one", "percent"):
            moved(surf / f"{h}.sphere", sphere, int(seed), None if kind == "one" else 1.0)
        else:
            shutil.copy(surf / f"{h}.sphere", sphere)
        out = d / f"{h}.sphere.reg"
        exe, env = port, environment()
        if kind == "libm":
            exe, env = flip, {**env, "LXFLIP": seed}
        options = ["--upstream-defects", "reproduce"]
        if kind == "fix":
            options = ["--upstream-defects", "fix", "--rounding", "exact"]
        r = subprocess.run(
            [str(exe), *options, "freesurfer", "mris_register", "-curv", "-threads", "1",
             str(sphere), str(home / ATLAS.format(h=h)), str(out)],
            env=env, capture_output=True, text=True, check=False,
        )  # fmt: skip
        if r.returncode:
            raise SystemExit(f"{run.name} {h} {what}: status {r.returncode} {r.stderr[-300:]}")
        far = np.linalg.norm(
            nfs.read_geometry(str(out))[0] - nfs.read_geometry(str(rec))[0], axis=1
        )
        mine = labels(home, surf.parent, h, out, work)
    base_file = work / f"{run.name}.{h}.labels.npy"
    base = np.load(base_file)
    return {
        "run": run.name, "hemi": h, "what": what, "vertices": len(far), "moved": int((far > 0).sum()),
        "mean": float(far.mean()), "p99": float(np.percentile(far, 99)), "max": float(far.max()),
        "labels": int((mine != base).sum()),
    }  # fmt: skip


def table(rows: list[dict]) -> str:
    """A line per hemisphere: the exactly rounded functions, the middle and the largest of each kind of draw."""
    kinds = ("fix", "one", "percent")
    lines = [
        "| Head | | Exactly rounded: mean (largest), mm | labels, % | One vertex: mean, mm | labels, % | 1 % of the vertices: mean, mm | labels, % |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for key in sorted({(r["run"], r["hemi"]) for r in rows}):
        mine = [r for r in rows if (r["run"], r["hemi"]) == key]
        cells = []
        for k in kinds:
            rs = [r for r in mine if r["what"].split("-")[0] == k]
            if not rs:
                cells += ["", ""]
                continue
            means = sorted(r["mean"] for r in rs)
            share = sorted(100 * r["labels"] / r["vertices"] for r in rs)
            if k == "fix":
                cells += [f"{means[0]:.3g} ({rs[0]['max']:.2g})", f"{share[0]:.2f}"]
            else:
                cells += [
                    ", ".join(f"{m:.3g}" for m in means),
                    ", ".join(f"{s:.2f}" for s in share),
                ]
        lines.append(f"| {key[0].split('-')[0]} | {key[1]} | " + " | ".join(cells) + " |")
    out = ["\n".join(lines), ""]
    for k in kinds:
        rs = [r for r in rows if r["what"].split("-")[0] == k]
        if rs:
            m = [r["mean"] for r in rs]
            s = [100 * r["labels"] / r["vertices"] for r in rs]
            out.append(f"- {NAMES[k]}: {len(rs)} results, mean distance median {statistics.median(m):.3g}, largest "
                       f"{max(m):.3g} mm; labels median {statistics.median(s):.2f}, largest {max(s):.2f} %")  # fmt: skip
    libm = [r for r in rows if r["what"].startswith("libm-")]
    if libm:
        names = sorted({r["what"][5:] for r in libm})
        out += [
            "",
            "FreeSurfer's result with ONE C library function correctly rounded: the mean distance, mm "
            "(0: no vertex moved):",
            "",
        ]
        out += ["| Head | | " + " | ".join(names) + " |", "|---|---|" + "---|" * len(names)]
        for key in sorted({(r["run"], r["hemi"]) for r in libm}):
            cells = []
            for n in names:
                r = [x for x in libm if (x["run"], x["hemi"], x["what"][5:]) == (*key, n)]
                cells.append(f"{r[0]['mean']:.3g}" if r and r[0]["moved"] else "0" if r else "")
            out.append(f"| {key[0].split('-')[0]} | {key[1]} | " + " | ".join(cells) + " |")
    return "\n".join(out)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="do", required=True)
    r = sub.add_parser("run")
    r.add_argument("port", type=Path)
    r.add_argument("--flip-build", type=Path, help="the build that reads LXFLIP")
    r.add_argument(
        "--flip-runs", default="", help="the runs (a part of the name, comma) for libm-*"
    )
    r.add_argument("--out", type=Path, required=True)
    r.add_argument("--work", type=Path, required=True)
    r.add_argument("--seeds", type=int, default=3)
    r.add_argument("--jobs", type=int, default=1)
    r.add_argument("--only", default="classic", help="runs whose name ends so")
    t = sub.add_parser("table")
    t.add_argument("file", type=Path)
    a = ap.parse_args()
    if a.do == "table":
        print(table([json.loads(x) for x in a.file.read_text().splitlines()]))
        return 0
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    home = ws / FS_HOME
    a.work.mkdir(parents=True, exist_ok=True)
    done = set()
    if a.out.exists():
        done = {(x["run"], x["hemi"], x["what"]) for x in map(json.loads, a.out.read_text().splitlines())}  # fmt: skip
    runs = [
        p
        for p in sorted((ws / "oracles/freesurfer-8.2.0/runs").iterdir())
        if p.name.endswith(a.only)
    ]
    heads = [(p, h) for p in runs for h in ("rh", "lh")]
    for p, h in heads:
        f = a.work / f"{p.name}.{h}.labels.npy"
        if not f.exists():
            surf = next(s for s in p.glob("subjects/*/surf") if "fsaverage" not in str(s))
            np.save(f, labels(home, surf.parent, h, surf / f"{h}.sphere.reg", a.work))
    whats = ["fix"] + [f"{k}-{s}" for s in range(1, a.seeds + 1) for k in ("one", "percent")]
    todo = [(p, h, w) for w in whats for p, h in heads]
    if a.flip_build:
        parts = [x for x in a.flip_runs.split(",") if x]
        flip = [(p, h, f"libm-{f}") for f in FUNCTIONS for p, h in heads
                if any(x in p.name for x in parts)]  # fmt: skip
        todo = todo[: len(heads)] + flip + todo[len(heads) :]
    todo = [t for t in todo if (t[0].name, t[1], t[2]) not in done]
    with ThreadPoolExecutor(a.jobs) as pool, a.out.open("a") as out:
        futures = [
            pool.submit(one, p, h, w, a.port.resolve(), a.flip_build and a.flip_build.resolve(), home, a.work)
            for p, h, w in todo
        ]  # fmt: skip
        for f in futures:
            row = f.result()
            out.write(json.dumps(row) + "\n")
            out.flush()
            print(
                f"{row['run']} {row['hemi']} {row['what']}: mean {row['mean']:.4g}, 99 % within {row['p99']:.4g}, "
                f"at most {row['max']:.4g} mm; labels {100 * row['labels'] / row['vertices']:.3f} %",
                flush=True,
            )
    print("DISTANCE-DONE")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
