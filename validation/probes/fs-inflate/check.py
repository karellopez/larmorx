# SPDX-License-Identifier: Apache-2.0
"""mris_inflate as a whole program: FreeSurfer 8.2.0's official binary against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each case runs in a copy of its inputs of its own (fsaverage5's ``lh.white`` as ``lh.in``,
``rh.in`` and ``surf.in``: 10,242 vertices), the official program
(``$FREESURFER_HOME/bin/mris_inflate``, run by name through the oracle-output cache at one thread)
in one copy and the port (``<larmorx-freesurfer> --upstream-defects reproduce freesurfer
mris_inflate``) in another; compared: the exit status, both streams (the port's ``larmorx:``
notices set apart; the resource usage's values and the minutes the run took masked) and every
file the run leaves in its folder, provenance aside (``larmorx_validation.freesurfer.files.
same_result``; the ``-rusage`` file by name only). A case is refused when it would give the
official program a diagnostic setting (an option starting with ``-v`` or ``-w``, or ``DIAG`` in
the environment): its licence check prints the licence file from a diagnostic level of 1. The
diagnostic options and a sulcal-depth name cut at 1,023 bytes (no file system takes it) run on the
port only; every other path is compared (``-explode``, ``-sphere``, ``-lm``, ``-curv`` since relay
71 of track D).

    python -P validation/probes/fs-inflate/check.py <larmorx-freesurfer> [--only <case,...>]
    python -P validation/probes/fs-inflate/check.py --golden

Prints one line per case (``SAME`` or what differs, the port's notices) and ``CHECK-PASS`` or
``CHECK-FAIL <n>``. ``--golden``: the official program on the golden cases' inputs (written by the
port's example ``fs_inflate_golden``: a small closed surface), hashed as
``tests/mris_inflate_golden.rs`` hashes the port's run; prints the value to record.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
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
DIAG_PREFIXES = ("-v", "-w")

Y1021 = "y" * 1021

# (name, arguments, port only[, extra environment])
CASES = [
    ("recon1", ["-no-save-sulc", "lh.in", "lh.inflated.nofix"], False),
    ("recon2", ["lh.in", "lh.inflated"], False),
    ("rh", ["rh.in", "rh.inflated"], False),
    ("nohemi", ["surf.in", "surf.out"], False),
    ("lhopt", ["-lh", "-n", "2", "surf.in", "surf.out"], False),
    ("rhopt", ["-rh", "-n", "2", "surf.in", "surf.out"], False),
    ("iters", ["-n", "3", "-a", "4", "lh.in", "lh.inflated"], False),
    ("n0", ["-n", "0", "lh.in", "lh.inflated"], False),
    ("aneg", ["-a", "-1", "lh.in", "lh.inflated"], False),
    ("a0", ["-a", "0", "-n", "4", "lh.in", "lh.inflated"], False),
    ("target", ["-f", "0.5", "lh.in", "lh.inflated"], False),
    ("dist", ["-dist", "0.5", "-n", "3", "lh.in", "lh.inflated"], False),
    ("distbad", ["-dist", "abc", "-n", "2", "lh.in", "lh.inflated"], False),
    ("springs", ["-spring", "0.3", "-nspring", "0.2", "-tspring", "0.2", "-n", "3",
                 "lh.in", "lh.inflated"], False),
    ("sletter", ["-s", "0.4", "-n", "2", "lh.in", "lh.inflated"], False),
    ("snorm", ["-spring_norm", "0.5", "-n", "3", "lh.in", "lh.inflated"], False),
    ("snorm0", ["-spring_norm", "0", "-n", "3", "lh.in", "lh.inflated"], False),
    ("steps", ["-dt", "0.5", "-m", "0.5", "-b", "2", "-e", "0.3", "-tol", "1e-3", "-n", "3",
               "lh.in", "lh.inflated"], False),
    ("rates", ["-error_ratio", "2", "-dt_inc", "1.1", "-dt_dec", "0.9", "-hvariable", "-n",
               "2", "lh.in", "lh.inflated"], False),
    ("sse", ["-angle", "0.5", "-area", "0.5", "-n", "3", "lh.in", "lh.inflated"], False),
    ("avgs", ["-avgs", "3", "-n", "2", "lh.in", "lh.inflated"], False),
    ("nbrs1", ["-nbrs", "1", "-n", "3", "lh.in", "lh.inflated"], False),
    ("nbrs3", ["-nbrs", "3", "-n", "2", "lh.in", "lh.inflated"], False),
    ("sulcname", ["-sulc", "mysulc", "-n", "2", "lh.in", "lh.inflated"], False),
    ("name", ["-name", "foo", "-n", "2", "lh.in", "lh.inflated"], False),
    ("noscale", ["-scale", "0", "-n", "2", "lh.in", "lh.inflated"], False),
    ("scalebrain", ["-scale_brain", "1", "-n", "2", "lh.in", "lh.inflated"], False),
    ("mm", ["-mm", "-n", "2", "lh.in", "lh.inflated"], False),
    ("savesulc", ["-no-save-sulc", "-save-sulc", "-n", "2", "lh.in", "lh.inflated"], False),
    ("tal", ["-T", "-n", "2", "lh.in", "lh.inflated"], False),
    ("threads", ["-threads", "2", "-n", "2", "lh.in", "lh.inflated"], False),
    ("seed", ["-seed", "5", "-n", "2", "lh.in", "lh.inflated"], False),
    ("rusage", ["-rusage", "ru.txt", "-n", "2", "lh.in", "lh.inflated"], False),
    ("rusagelast", ["lh.in", "lh.inflated", "-rusage"], False),
    ("outdir", ["-n", "2", "lh.in", "sub/lh.inflated"], False),
    ("logsse", ["-n", "2", "-a", "8", "-dist", "0.3", "-spring", "0.1", "-tspring", "0.1", "-angle",
                "0.2", "-area", "0.2", "lh.in", "lh.inflated"], False, {"FREESURFER_logSSE": "1"}),
    ("noargs", [], False),
    ("onearg", ["lh.in"], False),
    ("help", ["--help"], False),
    ("usage", ["-u", "lh.in", "lh.out"], False),
    ("hletter", ["-h", "lh.in", "lh.out"], False),
    ("question", ["-?"], False),
    ("version", ["--version"], False),
    ("version2", ["--version", "lh.in", "lh.out"], False),
    ("pversion", ["-n", "2", "--version", "lh.in", "lh.out"], False),
    ("unknown", ["-z", "lh.in", "lh.out"], False),
    ("dash", ["-", "lh.in", "lh.out"], False),
    ("missing", ["-n"], False),
    ("missing2", ["-mm", "-dist"], False),
    ("missing3", ["-name"], False),
    ("noinput", ["nosuch.in", "lh.out"], False),
    ("trunc", ["-sulc", Y1021, "-n", "1", "lh.in", "lh.inflated"], True),
    ("explode", ["-explode", "2", "lh.in", "lh.inflated"], False),
    ("explodeneg", ["-explode", "-1", "lh.in", "lh.inflated"], False),
    ("explode0", ["-explode", "2", "-n", "0", "lh.in", "lh.inflated"], False),
    ("explodeaneg", ["-explode", "3", "-a", "-1", "-sphere", "0.5", "rh.in", "rh.inflated"],
     False),
    ("sphere", ["-sphere", "0.5", "lh.in", "lh.inflated"], False),
    ("spherelm", ["-sphere", "0.5", "-lm", "-n", "2", "lh.in", "lh.inflated"], False),
    ("spheresse", ["-sphere", "1", "-curv", "0.5", "-spring", "0.2", "-tspring", "0.2", "-angle",
                   "0.1", "-n", "3", "rh.in", "rh.inflated"], False, {"FREESURFER_logSSE": "1"}),
    ("spheretol", ["-sphere", "1", "-tol", "70", "lh.in", "lh.inflated"], False),
    ("spherea0", ["-sphere", "0.5", "-a", "0", "-n", "3", "lh.in", "lh.inflated"], False),
    ("sphereaneg", ["-sphere", "0.5", "-a", "-1", "lh.in", "lh.inflated"], False),
    ("lm", ["-lm", "lh.in", "lh.inflated"], False),
    ("lmsprings", ["-lm", "-spring", "0.5", "-tspring", "0.5", "-n", "5", "lh.in", "lh.inflated"],
     False),
    ("lmcurv", ["-lm", "-curv", "0.5", "-n", "3", "lh.in", "lh.inflated"], False,
     {"FREESURFER_logSSE": "1"}),
    ("lmdt", ["-lm", "-dt", "0.5", "-n", "2", "lh.in", "lh.inflated"], False),
    ("curv", ["-curv", "0.5", "lh.in", "lh.inflated"], False),
    ("curvneg", ["-curv", "-2", "-n", "4", "rh.in", "rh.inflated"], False),
    ("name1024", ["-name", "y" * 1024, "-n", "1", "lh.in", "lh.inflated"], False),
    ("name1023", ["-name", Y1021 + "yy", "-n", "1", "lh.in", "lh.inflated"], False),
    ("out1100", ["-n", "1", "lh.in", "a" * 1100], False),
    ("out1100sphere", ["-sphere", "0.5", "-n", "1", "lh.in", "a" * 1100], False),
    ("vdiag", ["-v", "5", "-n", "1", "lh.in", "lh.inflated"], True),
    ("vdiagcurv", ["-v", "5", "-curv", "0.5", "-sphere", "0.5", "-explode", "2", "-n", "1",
                   "lh.in", "lh.inflated"], True),
    ("vdiagsphere", ["-v", "7", "-sphere", "0.5", "-curv", "0.5", "-n", "1", "lh.in",
                     "lh.inflated"], True),
    ("wdiag", ["-w", "2", "-n", "2", "lh.in", "lh.inflated"], True),
    ("wdiagexplode", ["-w", "1", "-explode", "2", "lh.in", "lh.inflated"], True),
    ("wdiagsphere", ["-w", "5", "-sphere", "0.5", "-n", "5", "lh.in", "lh.inflated"], True),
]  # fmt: skip


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


RUSAGE = re.compile(r"^(mris_inflate (?:utimesec|stimesec|ru_\w+)\s+)\S+$", re.M)
TOOK = re.compile(r"^inflation took [0-9.]+ minutes$", re.M)


def mask(text: str) -> str:
    """The values that change from run to run: the resource usage and the minutes taken."""
    return TOOK.sub("inflation took X minutes", RUSAGE.sub(r"\1X", text))


def split_notices(text: str) -> tuple[str, list[str]]:
    keep, notes = [], []
    for ln in text.splitlines(keepends=True):
        (notes if ln.startswith("larmorx: ") else keep).append(ln)
    return mask("".join(keep)), [n.strip() for n in notes]


def files_of(d: Path, given: set[str]) -> dict[str, Path]:
    return {
        str(p.relative_to(d)): p
        for p in sorted(d.rglob("*"))
        if p.is_file() and str(p.relative_to(d)) not in given
    }


def golden(ws: Path, env: dict[str, str], jobs: int) -> int:
    """The golden cases (``tests/mris_inflate_golden.rs``): the official program on the port's inputs,
    hashed as the test hashes the port's run; prints the value to record."""
    e = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_inflate_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True, env=e,
    )  # fmt: skip
    ex = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_inflate_golden"
    root = ws / "oracles" / "inputs" / "fs-inflate" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([ex, "inputs", root / "in"], check=True)
    lines = subprocess.run([ex, "cases"], check=True, capture_output=True, text=True).stdout
    h = hashlib.sha256()
    for line in lines.splitlines():
        k, args, outs = line.split("\t")
        if any(w.lower().startswith(DIAG_PREFIXES) for w in args.split()):
            raise SystemExit(f"case {k}: a diagnostic option on the official program")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        given = sorted(p for p in d.rglob("*") if p.is_file())
        done = oracle_cache.run(
            ["mris_inflate", *args.split()],
            env=dict(env),
            cwd=d,
            outputs=[d],
            policy=POLICY,
            timeout=600,
            runner="fs-inflate-golden",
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
    exe = ws / FS_HOME / "bin" / "mris_inflate"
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
    root = ws / "oracles" / "inputs" / "fs-inflate" / "cases"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    for name in ("lh.in", "rh.in", "surf.in"):
        shutil.copyfile(src, root / "in" / name)
    given = {"lh.in", "rh.in", "surf.in"}
    only = set(filter(None, a.only.split(",")))
    bad = 0
    for case in CASES:
        name, args, port_only = case[:3]
        extra = case[3] if len(case) > 3 else {}
        if only and name not in only:
            continue
        if not port_only and any(w.lower().startswith(DIAG_PREFIXES) for w in args):
            raise SystemExit(f"case {name}: a diagnostic option on the official program")
        got = {}
        for side in ("fs", "port"):
            if side == "fs" and port_only:
                continue
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            (d / "sub").mkdir()
            if side == "fs":
                inputs = sorted(p for p in d.rglob("*") if p.is_file())
                done = oracle_cache.run(
                    ["mris_inflate", *args],
                    env={**env, **extra},
                    cwd=d,
                    outputs=[d],
                    policy=POLICY,
                    timeout=1800,
                    runner="fs-inflate-check",
                    inputs=inputs,
                )
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                e = {**env, **extra}
                p = subprocess.run(
                    [a.port, "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
                     "mris_inflate", *args],
                    env=e, cwd=d, capture_output=True, text=True, errors="replace", timeout=1800,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            err, notes = split_notices(err)
            got[side] = (rc, mask(out), err, notes, files_of(d, given))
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
            if k == "ru.txt":
                continue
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
