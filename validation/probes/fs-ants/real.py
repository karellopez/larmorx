# SPDX-License-Identifier: Apache-2.0
"""AntsN4BiasFieldCorrectionFs and AntsDenoiseImageFs on the recorded heads: FreeSurfer 8.2.0's
official programs against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica; the official programs are run as
black boxes).

``direct``: each head's ``orig.mgz`` (the v8 run's subject, ``<workspace>/oracles/freesurfer-8.2.0/
runs/<head>-v8/``) through ``mri_nu_correct.mni``'s call (``-i orig.mgz -o nu0.mgz --dtype uchar``)
and the same with a ``float`` output (every bit of the corrected values), and its ``brain.mgz``
through recon-all's denoiser call (``-i brain.mgz -o antsdn.brain.mgz``): the official program
(through the oracle-output cache, one thread) against the port (``--n-threads 1``) with
``reproduce`` and ``fix``; the exit status, both streams and every file written, byte for byte;
the times and peaks of both.

``replay``: every recorded step of the programs (the replay tool, ``larmorx_validation.freesurfer``:
the subject directory rebuilt as it was before the step): ``AntsDenoiseImageFs``'s steps run by
the port; ``mri_nu_correct.mni``'s steps run by FreeSurfer's own script with the port standing in
for ``AntsN4BiasFieldCorrectionFs`` (a launcher first on ``PATH``; the script's other programs are
FreeSurfer's): every file compared with the recorded one.

    python -P validation/probes/fs-ants/real.py direct [--heads a,b] [--json out.json]
    python -P validation/probes/fs-ants/real.py replay [--heads a,b] [--json out.json]
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

HEADS = {
    "ds000005-sub-01": "sub-01",
    "ds000228-sub-pixar008": "sub-pixar008",
    "ds002422-sub-02": "sub-02",
    "ds004173-sub-603309": "sub-603309",
    "ds005003-sub-RS001": "sub-RS001",
    "ds005454-sub-16": "sub-16",
}
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
CLI = REPO / "crates-freesurfer" / "target" / "release" / "larmorx-freesurfer"
N4 = "AntsN4BiasFieldCorrectionFs"
DN = "AntsDenoiseImageFs"
FIXED = {"LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1", "USER": "larmorx", "TZ": "UTC0"}
ADDRESS = re.compile(r"\(0x[0-9a-f]+\)")
RECIPES = {
    "n4-uchar": (N4, "orig.mgz", ["-i", "orig.mgz", "-o", "nu0.mgz", "--dtype", "uchar"]),
    "n4-float": (N4, "orig.mgz", ["-i", "orig.mgz", "-o", "nu0.mgz"]),
    "denoise": (DN, "brain.mgz", ["-i", "brain.mgz", "-o", "antsdn.brain.mgz"]),
}


def files(d: Path) -> dict[str, str]:
    return {
        p.name: hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(d.iterdir())
        if p.is_file()
    }


def official(ws: Path, program: str, args: list[str], d: Path) -> dict:
    env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "FS_DISABLE_LANG": "1", **FIXED,
           **freesurfer_env()}  # fmt: skip
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting would print the licence file")
    t0 = time.monotonic()
    done = oracle_cache.run(
        [program, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(
            threads=1, family="freesurfer", formats="freesurfer", volatile=(ADDRESS.pattern,)
        ),
        timeout=None,
        runner="fs-ants-real",
        peak=True,
    )
    return {
        "status": done.returncode,
        "stdout": done.stdout,
        "stderr": ADDRESS.sub("(<address>)", done.stderr),
        "files": files(d),
        "seconds": round(time.monotonic() - t0, 1),
        "served": done.cached,
        "peak_mib": getattr(done, "peak_mib", None),
    }


def port(program: str, args: list[str], d: Path, mode: str) -> dict:
    t0 = time.monotonic()
    done = subprocess.run(
        ["/usr/bin/time", "-f", "PEAK_KIB %M", str(CLI), "--n-threads", "1", "--upstream-defects",
         mode, "freesurfer", program, *args],
        env={"PATH": "/usr/bin:/bin", **FIXED}, cwd=d, capture_output=True, timeout=7200,
    )  # fmt: skip
    err = done.stderr.decode("utf-8", "surrogateescape")
    peak = re.search(r"PEAK_KIB (\d+)\n?$", err)
    err = err[: peak.start()] if peak else err
    notices = sorted(set(re.findall(r"^larmorx: upstream defect (\S+) ", err, re.M)))
    err = "".join(x for x in err.splitlines(True) if not x.startswith("larmorx: "))
    return {
        "status": done.returncode,
        "stdout": done.stdout.decode("utf-8", "surrogateescape"),
        "stderr": ADDRESS.sub("(<address>)", err),
        "files": files(d),
        "notices": notices,
        "seconds": round(time.monotonic() - t0, 1),
        "peak_mib": round(int(peak.group(1)) / 1024, 1) if peak else None,
    }


def direct(ws: Path, heads: list[str], recipes: list[str], parallel: int) -> dict:
    root = ws / "oracles" / "inputs" / "fs-ants" / "real"
    jobs = [(h, r) for h in heads for r in recipes]

    def one(job: tuple[str, str]) -> dict:
        head, recipe = job
        program, infile, args = RECIPES[recipe]
        src = ws / "oracles" / "freesurfer-8.2.0" / "runs" / f"{head}-v8" / "subjects"
        src = src / HEADS[head] / "mri" / infile
        base = root / head / recipe
        res = {}
        for side in ("official", "reproduce", "fix"):
            d = base / side
            if d.exists():
                shutil.rmtree(d)
            d.mkdir(parents=True)
            shutil.copyfile(src, d / infile)
            res[side] = (
                official(ws, program, args, d)
                if side == "official"
                else port(program, args, d, side)
            )
        o, r, f = res["official"], res["reproduce"], res["fix"]
        keys = ("status", "stdout", "stderr", "files")
        return {
            "head": head,
            "recipe": recipe,
            "reproduce_identical": all(o[k] == r[k] for k in keys),
            "fix_identical": all(o[k] == f[k] for k in keys),
            "fix_notices": f["notices"],
            "reproduce_notices": r["notices"],
            "seconds": {s: res[s]["seconds"] for s in res},
            "peak_mib": {s: res[s]["peak_mib"] for s in res},
            "served": o["served"],
            "differences": None
            if all(o[k] == r[k] for k in keys)
            else {k: [o[k], r[k]] for k in keys if o[k] != r[k]},
        }

    with concurrent.futures.ThreadPoolExecutor(parallel) as pool:
        rows = list(pool.map(one, jobs))
    return {
        "calls": len(rows),
        "reproduce_identical": sum(r["reproduce_identical"] for r in rows),
        "fix_identical": sum(r["fix_identical"] for r in rows),
        "rows": rows,
    }


def shim(d: Path, mode: str) -> Path:
    """A folder whose ``AntsN4BiasFieldCorrectionFs`` runs the port in ``mode``."""
    d.mkdir(parents=True, exist_ok=True)
    p = d / N4
    p.write_text(
        f'#!/bin/sh\nexec "{CLI}" --n-threads 1 --upstream-defects {mode} freesurfer {N4} "$@"\n',
        encoding="utf-8",
    )
    p.chmod(0o755)
    return d


def replay(ws: Path, heads: list[str], parallel: int) -> dict:
    from larmorx_validation.freesurfer import replay as rp
    from larmorx_validation.freesurfer.recording import Recording

    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    root = ws / "oracles" / "inputs" / "fs-ants" / "replay"
    jobs = []
    for head in heads:
        for stream in ("v8", "classic"):
            rec = Recording(runs / f"{head}-{stream}")
            for step in rec.steps:
                if step.program in (DN, "mri_nu_correct.mni"):
                    for mode in ("reproduce", "fix"):
                        jobs.append((rec, step, mode))

    def one(job) -> dict:
        rec, step, mode = job
        dest = root / rec.name / f"{step.label}-{mode}"
        rb = rp.rebuild(rec, step, dest, threads=1)
        t0 = time.monotonic()
        if step.program == DN:
            done = rp.run_command(
                rb,
                [
                    str(CLI),
                    "--n-threads",
                    "1",
                    "--upstream-defects",
                    mode,
                    "freesurfer",
                    "{program}",
                ],
            )
        else:
            rb.env["PATH"] = f"{shim(root / 'shims' / mode, mode)}:{rb.env.get('PATH', '')}"
            done = rp.run_command(rb, ["{program}"])
        report = rp.compare_step(rb, done)
        return {
            "run": rec.name,
            "step": step.label,
            "program": step.program,
            "mode": mode,
            "verdict": report.verdict,
            "counts": report.counts(),
            "exit": [step.exit, done.returncode],
            "seconds": round(time.monotonic() - t0, 1),
            "files": [
                (f.path or f.replay_path, f.comparison.verdict, f.comparison.detail)
                for f in report.files
                if f.comparison.verdict not in ("identical", "provenance")
            ],
        }

    with concurrent.futures.ThreadPoolExecutor(parallel) as pool:
        rows = list(pool.map(one, jobs))
    out: dict = {"steps": len(rows), "rows": rows}
    for mode in ("reproduce", "fix"):
        rs = [r for r in rows if r["mode"] == mode]
        out[mode] = {v: sum(r["verdict"] == v for r in rs) for v in {r["verdict"] for r in rs}}
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("what", choices=("direct", "replay"))
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--recipes", default=",".join(RECIPES))
    ap.add_argument("--parallel", type=int, default=3)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-cli", "-j", str(a.jobs),
         "--manifest-path", str(MANIFEST)],
        check=True, env=env,
    )  # fmt: skip
    heads = a.heads.split(",")
    if a.what == "direct":
        summary = direct(ws, heads, a.recipes.split(","), a.parallel)
        ok = summary["reproduce_identical"] == summary["calls"]
    else:
        summary = replay(ws, heads, a.parallel)
        ok = all(r["verdict"] != "differs" for r in summary["rows"] if r["mode"] == "reproduce")
    print(json.dumps({k: v for k, v in summary.items() if k != "rows"}, indent=1))
    for r in summary["rows"]:
        print(json.dumps(r)[:600])
    if a.json:
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
