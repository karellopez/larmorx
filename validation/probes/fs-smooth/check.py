# SPDX-License-Identifier: Apache-2.0
"""mris_smooth as a whole program: FreeSurfer 8.2.0's official binary against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each case runs in a copy of its inputs of its own (fsaverage5's ``lh.white`` as ``lh.in``,
``rh.in`` and ``surf.in``: 10,242 vertices), the official program
(``$FREESURFER_HOME/bin/mris_smooth``, run by name through the oracle-output cache at one thread)
in one copy and the port (``<larmorx-freesurfer> --upstream-defects reproduce freesurfer
mris_smooth``) in another; compared: the exit status, both streams (the port's ``larmorx:``
notices set apart) and every file the run leaves in its folder, provenance aside
(``larmorx_validation.freesurfer.files.same_result``). A case is refused when it would give the
official program a diagnostic setting (``-v``, ``-w``, or ``DIAG`` in the environment): its licence
check prints the licence file from a diagnostic level of 1. The ``-g`` cases whose halving never
reaches 2 (FS-1137) never end in FreeSurfer and are run on the port only.

    python -P validation/probes/fs-smooth/check.py <larmorx-freesurfer> [--only <case,...>]
    python -P validation/probes/fs-smooth/check.py --golden

Prints one line per case (``SAME`` or what differs, the port's notices) and ``CHECK-PASS`` or
``CHECK-FAIL <n>``. ``--golden``: the official program on the golden cases' inputs (written by the
port's example ``fs_smooth_golden``: a small closed surface), hashed as
``tests/mris_smooth_golden.rs`` hashes the port's run; prints the value to record.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import shutil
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

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
DIAG_OPTS = {"-v", "-w"}

C1100 = "c" * 1100
Y1021 = "y" * 1021

# (name, arguments, port only)
CASES = [
    ("recon1", ["-nw", "-seed", "1234", "lh.in", "lh.out"], False),
    ("recon2", ["-n", "3", "-nw", "-seed", "1234", "lh.in", "lh.out"], False),
    ("default", ["lh.in", "lh.out"], False),
    ("navgs", ["-a", "3", "-normalize", "-n", "2", "lh.in", "lh.out"], False),
    ("names", ["-c", "mycurv", "-b", "myarea", "-n", "2", "lh.in", "lh.out"], False),
    ("rescale", ["-r", "-n", "2", "-nw", "lh.in", "lh.out"], False),
    ("nbrs1", ["-nbrs", "1", "-n", "2", "lh.in", "lh.out"], False),
    ("nbrs3", ["-nbrs", "3", "-n", "2", "-nw", "lh.in", "lh.out"], False),
    ("nbrs4", ["-nbrs", "4", "lh.in", "lh.out"], False),
    ("nbrs0", ["-nbrs", "0", "lh.in", "lh.out"], False),
    ("misc", ["-area", "-m", "0.5", "-d", "3", "-p", "2", "-n", "1", "-nw", "lh.in", "lh.out"], False),
    ("n0", ["-n", "0", "-a", "0", "lh.in", "lh.out"], False),
    ("rh", ["-n", "2", "rh.in", "rh.out"], False),
    ("nohemi", ["-n", "2", "surf.in", "surf.out"], False),
    ("gt", ["-gt", "0.9", "-d", "2", "-p", "2", "lh.in", "lh.out"], False),
    ("gt-high", ["-gt", "2", "lh.in", "lh.out"], False),
    ("g2", ["-g", "20", "2", "-n", "1", "-nw", "lh.in", "lh.out"], False),
    ("g4", ["-g", "20", "4", "-n", "1", "-m", "0.5", "lh.in", "lh.out"], False),
    ("g3", ["-g", "20", "3", "-n", "1", "-nw", "lh.in", "lh.out"], True),
    ("noargs", [], False),
    ("onearg", ["lh.in"], False),
    ("help", ["--help"], False),
    ("usage", ["-u", "lh.in", "lh.out"], False),
    ("question", ["-?"], False),
    ("version", ["--version"], False),
    ("version2", ["--version", "lh.in", "lh.out"], False),
    ("pversion", ["-n", "2", "--version", "lh.in", "lh.out"], False),
    ("unknown", ["-z", "lh.in", "lh.out"], False),
    ("dash", ["-", "lh.in", "lh.out"], False),
    ("missing", ["-n"], False),
    ("missing2", ["-g", "20"], False),
    ("missing3", ["-gt", "0.9", "-area", "-n"], False),
    ("longb", ["-area", "-b", C1100, "lh.in", "lh.out"], False),
    ("noinput", ["nosuch.in", "lh.out"], False),
    ("longc", ["-c", C1100, "-nw", "lh.in", "lh.out"], False),
    ("trunc", ["-c", Y1021, "-nw", "lh.in", "lh.out"], False),
]  # fmt: skip


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def split_notices(text: str) -> tuple[str, list[str]]:
    keep, notes = [], []
    for ln in text.splitlines(keepends=True):
        (notes if ln.startswith("larmorx: ") else keep).append(ln)
    return "".join(keep), [n.strip() for n in notes]


def files_of(d: Path, given: set[str]) -> dict[str, Path]:
    return {
        str(p.relative_to(d)): p
        for p in sorted(d.rglob("*"))
        if p.is_file() and str(p.relative_to(d)) not in given
    }


def golden(ws: Path, env: dict[str, str], jobs: int) -> int:
    """The golden cases (``tests/mris_smooth_golden.rs``): the official program on the port's inputs,
    hashed as the test hashes the port's run; prints the value to record."""
    e = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_smooth_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True, env=e,
    )  # fmt: skip
    ex = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_smooth_golden"
    root = ws / "oracles" / "inputs" / "fs-smooth" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([ex, "inputs", root / "in"], check=True)
    lines = subprocess.run([ex, "cases"], check=True, capture_output=True, text=True).stdout
    h = hashlib.sha256()
    for line in lines.splitlines():
        k, args, outs = line.split("\t")
        if any(w.lower() in DIAG_OPTS for w in args.split()):
            raise SystemExit(f"case {k}: a diagnostic option on the official program")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        given = sorted(p for p in d.rglob("*") if p.is_file())
        done = oracle_cache.run(
            ["mris_smooth", *args.split()],
            env=dict(env),
            cwd=d,
            outputs=[d],
            policy=POLICY,
            timeout=600,
            runner="fs-smooth-golden",
            inputs=given,
        )
        (root / f"stdout-{k}.txt").write_text(done.stdout, encoding="utf-8")
        (root / f"stderr-{k}.txt").write_text(done.stderr, encoding="utf-8")
        text = subprocess.run(
            [ex, "mask", root / f"stdout-{k}.txt", root / f"stderr-{k}.txt"],
            check=True, capture_output=True, text=True,
        ).stdout.rstrip("\n")  # fmt: skip
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        for name in outs.split():
            dig = subprocess.run(
                [ex, "digest", d / name], check=True, capture_output=True, text=True
            )
            h.update(f"{name} {dig.stdout.strip()}\n".encode())
        print(f"case {k}: exit {status(done.returncode)}, {outs}", flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("port", nargs="?")
    ap.add_argument("--only", default="")
    ap.add_argument("--golden", action="store_true")
    ap.add_argument("--jobs", type=int, default=8)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / "mris_smooth"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    if a.golden:
        return golden(ws, env, a.jobs)
    if not a.port:
        raise SystemExit("give <larmorx-freesurfer> or --golden")
    src = ws / FS_HOME / "subjects" / "fsaverage5" / "surf" / "lh.white"
    root = ws / "oracles" / "inputs" / "fs-smooth" / "cases"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    for name in ("lh.in", "rh.in", "surf.in"):
        shutil.copyfile(src, root / "in" / name)
    given = {"lh.in", "rh.in", "surf.in"}
    only = set(filter(None, a.only.split(",")))
    bad = 0
    for name, args, port_only in CASES:
        if only and name not in only:
            continue
        if any(w.lower() in DIAG_OPTS for w in args):
            raise SystemExit(f"case {name}: a diagnostic option on the official program")
        got = {}
        for side in ("fs", "port"):
            if side == "fs" and port_only:
                continue
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            if side == "fs":
                inputs = sorted(p for p in d.rglob("*") if p.is_file())
                done = oracle_cache.run(
                    ["mris_smooth", *args],
                    env=dict(env),
                    cwd=d,
                    outputs=[d],
                    policy=POLICY,
                    timeout=1800,
                    runner="fs-smooth-check",
                    inputs=inputs,
                )
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                e = dict(env)
                p = subprocess.run(
                    [a.port, "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
                     "mris_smooth", *args],
                    env=e, cwd=d, capture_output=True, text=True, errors="replace", timeout=1800,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            err, notes = split_notices(err)
            got[side] = (rc, out, err, notes, files_of(d, given))
        if port_only:
            rc, out, err, notes, files = got["port"]
            print(f"{name}: port only, exit {rc}, {len(files)} files; notices {notes}")
            continue
        (rc0, o0, e0, _, f0), (rc1, o1, e1, n1, f1) = got["fs"], got["port"]
        diffs = []
        if rc0 != rc1:
            diffs.append(f"exit {rc0} vs {rc1}")
        if o0 != o1:
            diffs.append("stdout differs")
        if e0 != e1:
            diffs.append("stderr differs")
        if set(f0) != set(f1):
            diffs.append(f"files {sorted(f0)} vs {sorted(f1)}")
        for k in sorted(set(f0) & set(f1)):
            same, why = same_result(f0[k], f1[k])
            if not same:
                diffs.append(f"{k}: {why}")
        if diffs:
            bad += 1
            print(f"{name}: DIFFERS: {'; '.join(diffs)}")
            for tag, x, y in (("stdout", o0, o1), ("stderr", e0, e1)):
                if x != y:
                    xl, yl = x.splitlines(), y.splitlines()
                    k = next(
                        (i for i, (p, q) in enumerate(zip(xl, yl, strict=False)) if p != q),
                        min(len(xl), len(yl)),
                    )
                    print(
                        f"  {tag} first difference at line {k}: {xl[k : k + 1]} vs {yl[k : k + 1]}"
                    )
        else:
            print(f"{name}: SAME (exit {rc0}, {len(f0)} files); notices {n1}")
        sys.stdout.flush()
    print("CHECK-PASS" if bad == 0 else f"CHECK-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
