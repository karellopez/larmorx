# SPDX-License-Identifier: Apache-2.0
"""AntsN4BiasFieldCorrectionFs and AntsDenoiseImageFs as whole programs: FreeSurfer 8.2.0's official
binaries against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica and names its defect handling).

``--seed s --n n``: n random cases of the two programs on small volumes made with numpy from the
seed (every type, voxel sizes, zero backgrounds, negative values, NaNs and infinities, constant
and empty images; masks of the same, a larger, a smaller and another grid; segmentations; one or
two frames) with random options (shrink factors, iteration levels including a first level of 0,
output types, the zero replacement, the rescale with and without its mask, ``--rescale-only``,
unreadable files, ``--rician``). The official program (``$FREESURFER_HOME/bin``, by name, through
the oracle-output cache at one thread, each case in a folder of its own, ``FS_DISABLE_LANG=1``,
no diagnostic level) against the port (``larmorx-freesurfer --n-threads 1 --upstream-defects
reproduce|fix freesurfer <program>``): the exit status, standard output, standard error (larmorx's
notices left out, ITK's object addresses masked) and every file written, byte for byte.
``reproduce`` must give FreeSurfer's on every case; ``fix`` may differ only with a notice, or in
its files' last bits without one (``fix-libm``: the default's correctly rounded ``logf``, ``expf``
and ``exp`` where FreeSurfer's C library's differ, GLIBC-07). Cases
the official program would not end are not generated (FS-1331: a negative iteration count);
``--threads-nondetermistic`` above 1 is left to ``threads.py`` (FS-1332).

``--golden``: the official programs on the golden cases' inputs (written by the port's example
``fs_ants_golden``), hashed as ``tests/ants_golden.rs`` hashes the port's run.

    python -P validation/probes/fs-ants/prog.py --seed 1 --n 200 [--json out.json]
    python -P validation/probes/fs-ants/prog.py --golden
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
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
TARGET = REPO / "crates-freesurfer" / "target" / "release"
N4 = "AntsN4BiasFieldCorrectionFs"
DN = "AntsDenoiseImageFs"
ADDRESS = re.compile(r"\(0x[0-9a-f]+\)")
POLICY = oracle_cache.Policy(
    threads=1, family="freesurfer", formats="freesurfer", volatile=(r"\(0x[0-9a-f]+\)",)
)
FIXED = {"LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1", "USER": "probe", "TZ": "UTC0"}
#: Notices of behaviours both modes keep (they explain no difference): FS-1335, ITK's ANTS-40 in
#: FreeSurfer's N4 (rule C until measured).
KEPT = ("FS-1335",)


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def mask(out: str, err: str, d: Path) -> str:
    t = out + "--\n" + "".join(x for x in err.splitlines(True) if not x.startswith("larmorx: "))
    return ADDRESS.sub("(<address>)", t.replace(str(d), "<DIR>"))


def build(jobs: int, *what: str) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", *what, "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )


def official_env(ws: Path) -> dict[str, str]:
    env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "FS_DISABLE_LANG": "1", **FIXED}
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting would print the licence file")
    return env


def run_official(env: dict[str, str], program: str, args: list[str], d: Path, runner: str):
    return oracle_cache.run(
        [program, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=POLICY,
        timeout=600,
        runner=runner,
    )


def golden(ws: Path, jobs: int) -> int:
    """The golden cases (``tests/ants_golden.rs``): the official programs on the port's 32^3
    inputs, hashed as the test hashes the port's run; prints the value to record."""
    build(jobs, "-p", "larmorx-freesurfer-volumes", "--example", "fs_ants_golden")
    ex = TARGET / "examples" / "fs_ants_golden"
    root = ws / "oracles" / "inputs" / "fs-ants" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([ex, "inputs", root / "in"], check=True)
    lines = subprocess.run([ex, "cases"], check=True, capture_output=True, text=True).stdout
    env = official_env(ws)
    h = hashlib.sha256()
    for line in lines.splitlines():
        k, program, args, outs = line.split("\t")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = run_official(env, program, args.split(), d, "fs-ants-golden")
        (root / f"stdout-{k}.txt").write_text(done.stdout, encoding="utf-8")
        (root / f"stderr-{k}.txt").write_text(done.stderr, encoding="utf-8")
        text = subprocess.run(
            [ex, "mask", root / f"stdout-{k}.txt", root / f"stderr-{k}.txt", d],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.rstrip("\n")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        for name in outs.split():
            dig = subprocess.run(
                [ex, "digest", d / name], check=True, capture_output=True, text=True
            )
            h.update(f"{name} {dig.stdout.strip()}\n".encode())
        print(f"case {k}: exit {status(done.returncode)}, {outs}", flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    return 0


# ------------------------------------------------------------------------------------------------
# Random cases


def _save(path: Path, data: np.ndarray, zooms) -> None:
    import nibabel as nib

    aff = np.diag([*zooms, 1.0])
    aff[:3, 3] = [-5.0, 3.0, 2.0]
    img = nib.MGHImage(data, aff)
    nib.save(img, str(path))


def _volume(rng: np.random.Generator, shape, dtype: str, kind: str) -> np.ndarray:
    x, y, z = np.meshgrid(*(np.arange(n) for n in shape[:3]), indexing="ij")
    c = [(n - 1) / 2 for n in shape[:3]]
    r2 = sum(((a - cc) / max(cc, 1)) ** 2 for a, cc in zip((x, y, z), c, strict=True))
    bias = 1.0 + 0.03 * x - 0.02 * y + 0.01 * z
    base = rng.uniform(40, 200, shape[:3]) * bias
    if kind == "head":
        base = np.where(r2 < 0.8, base, 0.0)
    elif kind == "constant":
        base = np.full(shape[:3], float(rng.integers(0, 3)) * 50.0)
    elif kind == "negative":
        base = base - 90.0
    elif kind == "zeros":
        base = np.zeros(shape[:3])
    if dtype != "float32":
        info = np.iinfo(dtype)
        base = np.clip(np.floor(base), info.min, info.max)
    vol = base.astype(dtype)
    if dtype == "float32" and kind == "nan":
        flat = vol.reshape(-1)
        idx = rng.choice(flat.size, size=max(1, flat.size // 40), replace=False)
        flat[idx[: len(idx) // 2]] = np.nan
        flat[idx[len(idx) // 2 :]] = np.inf
    if len(shape) == 4:
        vol = np.stack([vol, (vol * 0.5).astype(dtype)], -1)
    return vol


def make_case(rng: np.random.Generator, d: Path) -> tuple[str, list[str], list[str]]:
    """Writes one case's inputs into ``d``: its program, arguments and output names."""
    d.mkdir(parents=True)
    shape = tuple(int(v) for v in rng.integers(5, 21, 3))
    if rng.random() < 0.05:
        shape = (shape[0], shape[1], 1)
    zooms = tuple(float(v) for v in rng.choice([0.5, 1.0, 1.5, 2.0, 3.0], 3))
    dtype = str(rng.choice(["uint8", "int16", "int32", "float32"]))
    kind = str(rng.choice(["head", "head", "head", "uniform", "constant", "negative", "nan",
                           "zeros"]))  # fmt: skip
    frames = rng.random() < 0.08
    vol = _volume(rng, (*shape, 2) if frames else shape, dtype, kind)
    _save(d / "in.mgz", vol, zooms)
    if rng.random() < 0.3:
        return DN, (["--rician"] if rng.random() < 0.4 else []) + ["-i", "in.mgz", "-o",
                                                                   "out.mgz"], ["out.mgz"]  # fmt: skip
    args = ["-i", "in.mgz", "-o", "out.mgz"]
    if rng.random() < 0.6:
        levels = int(rng.integers(1, 4))
        its = [int(v) for v in rng.integers(1, 6, levels)]
        if rng.random() < 0.05:
            its[0] = 0
        args += ["-t", *map(str, its)]
    else:
        args += ["-t", str(int(rng.integers(1, 4))), str(int(rng.integers(1, 4)))]
    if rng.random() < 0.5:
        args += ["-s", str(int(rng.choice([0, 1, 2, 3, 4, 5, 6, -1])))]
    if rng.random() < 0.5:
        args += ["-d", str(rng.choice(["float", "uchar", "int", "UChar", "INT", "short"]))]
    seg = rng.random() < 0.25
    if rng.random() < 0.3:
        mshape = list(shape)
        mz = zooms
        w = rng.random()
        if w < 0.15:
            mshape[0] += int(rng.integers(1, 5))
        elif w < 0.3:
            mshape[1] = max(1, mshape[1] - int(rng.integers(1, 5)))
        elif w < 0.4:
            mz = (zooms[0] * 1.5, zooms[1], zooms[2])
        m = (rng.random(mshape) < 0.7).astype(np.uint8) * rng.integers(1, 3, mshape).astype(
            np.uint8
        )
        _save(d / "mask.mgz", m, mz)
        args += ["-m", "mask.mgz" if rng.random() > 0.05 else "nomask.mgz"]
    if rng.random() < 0.25:
        args += ["-r", *(f"{v:g}" for v in (rng.integers(0, 3), rng.uniform(0, 2))),
                 str(int(rng.integers(0, 2)))]  # fmt: skip
    if seg:
        lab = rng.integers(0, 4, shape).astype(np.int32)
        _save(d / "seg.mgz", lab, zooms)
        ids = [str(int(v)) for v in rng.choice([1, 2, 3, 7], int(rng.integers(1, 3)), False)]
        args += ["-c", f"{rng.uniform(50, 150):.3f}", "seg.mgz", *ids]
        if rng.random() < 0.3:
            args += ["--rescale-only"]
    if rng.random() < 0.03:
        args[1] = "missing.mgz"
    return N4, args, ["out.mgz"]


def files(d: Path) -> dict[str, str]:
    return {
        p.name: hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(d.iterdir())
        if p.is_file()
    }


def run_port(program: str, args: list[str], d: Path, mode: str) -> dict:
    env = {"PATH": "/usr/bin:/bin", **FIXED}
    done = subprocess.run(
        [str(TARGET / "larmorx-freesurfer"), "--n-threads", "1", "--upstream-defects", mode,
         "freesurfer", program, *args],
        env=env, cwd=d, capture_output=True, timeout=600,
    )  # fmt: skip
    err = done.stderr.decode("utf-8", "surrogateescape")
    ids = sorted(set(re.findall(r"^larmorx: upstream defect (\S+) ", err, re.M)))
    return {
        "status": status(done.returncode),
        "text": mask(done.stdout.decode("utf-8", "surrogateescape"), err, d),
        "files": files(d),
        "notices": ids,
    }


def one(ws: Path, env: dict[str, str], seed: int, k: int, root: Path) -> dict:
    rng = np.random.default_rng([seed, k])
    base = root / f"case-{k}"
    program, args, _outs = make_case(rng, base / "in")
    res = {}
    for side in ("official", "reproduce", "fix"):
        d = base / side
        shutil.copytree(base / "in", d)
        if side == "official":
            done = run_official(env, program, args, d, "fs-ants-prog")
            res[side] = {
                "status": status(done.returncode),
                "text": mask(done.stdout, done.stderr, d),
                "files": files(d),
            }
        else:
            res[side] = run_port(program, args, d, side)
    o, r, f = res["official"], res["reproduce"], res["fix"]
    same = all(o[x] == r[x] for x in ("status", "text", "files"))
    fix_same = all(o[x] == f[x] for x in ("status", "text", "files"))
    # fix and reproduce differ only in the defects (each named) and the C library's last bits
    # (GLIBC-07, quiet in these iterative filters: the default's correctly rounded logf, expf,
    # exp): a fix run that names nothing and differs only in its files differs by those bits
    explaining = [n for n in f["notices"] if n not in KEPT]
    libm = same and not explaining and all(o[x] == f[x] for x in ("status", "text"))
    verdict = (
        "identical"
        if same and fix_same
        else "fix-explained"
        if same and explaining
        else "fix-libm"
        if libm
        else "fix-unexplained"
        if same
        else "different"
    )
    row = {"k": k, "program": program, "args": args, "verdict": verdict,
           "status": o["status"], "fix_notices": f["notices"]}  # fmt: skip
    if not same:
        row["official"] = {"status": o["status"], "text": o["text"][-800:], "files": o["files"]}
        row["reproduce"] = {"status": r["status"], "text": r["text"][-800:], "files": r["files"]}
    return row


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--n", type=int, default=100)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--parallel", type=int, default=6)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--golden", action="store_true", help="the golden cases' official value")
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    if a.golden:
        return golden(ws, a.jobs)
    build(a.jobs, "-p", "larmorx-freesurfer-cli")
    env = official_env(ws)
    root = ws / "oracles" / "inputs" / "fs-ants" / f"prog-{a.seed}"
    if root.exists():
        shutil.rmtree(root)
    with concurrent.futures.ThreadPoolExecutor(a.parallel) as pool:
        rows = list(pool.map(lambda k: one(ws, env, a.seed, k, root), range(a.n)))
    counts: dict[str, int] = {}
    for r in rows:
        counts[r["verdict"]] = counts.get(r["verdict"], 0) + 1
    summary = {"seed": a.seed, "n": a.n, "verdicts": counts, "rows": rows}
    print(json.dumps({"seed": a.seed, "n": a.n, "verdicts": counts}, indent=1))
    for r in rows:
        if r["verdict"] in ("different", "fix-unexplained"):
            print(json.dumps(r)[:1500])
    if a.json:
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    return 1 if counts.get("different", 0) + counts.get("fix-unexplained", 0) else 0


if __name__ == "__main__":
    raise SystemExit(main())
