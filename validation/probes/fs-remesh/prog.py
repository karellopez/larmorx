# SPDX-License-Identifier: Apache-2.0
"""mris_remesh as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_remesh``, run by name
through the oracle-output cache at one thread) on the golden cases' inputs (written by the port's
example ``fs_remesh_golden``), hashed as ``tests/mris_remesh_golden.rs``
hashes the port's run; prints the value to record. Each case runs in a copy of the inputs of its
own; every file of the copy is an input of the cache's key. The environment is the example's
(``env``: one thread) beside FreeSurfer's own. The program has no diagnostic option, and nothing
sets ``DIAG`` or ``DIAG_NO`` (:func:`safe` refuses an environment that does).

``--compare <larmorx-freesurfer>``: the same cases, the official program's run (from the cache)
beside the port's (``--upstream-defects reproduce``, run as a process), case by case: status,
masked streams and outputs' digests; prints the cases that differ.

    python -P validation/probes/fs-remesh/prog.py --golden
    python -P validation/probes/fs-remesh/prog.py --compare <larmorx-freesurfer>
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
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.licence_words import REFUSED, refused  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_remesh"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = (REPO / "crates-freesurfer" / "target" / "release" / "examples"
           / "fs_remesh_golden")  # fmt: skip


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_remesh_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def example(*args: object) -> str:
    return subprocess.run(
        [EXAMPLE, *map(str, args)], check=True, capture_output=True, text=True
    ).stdout


def safe(env: dict[str, str]) -> None:
    """Refuses an environment that sets FreeSurfer's diagnostics (the licence file's rule; the
    program has no diagnostic option)."""
    for k in ("DIAG", "DIAG_NO"):
        if k in env:
            raise SystemExit(f"refused: {k} is set")


def official(args: list[str], env: dict[str, str], d: Path, runner: str):
    if refused(args, env):
        raise SystemExit(f"{refused(args, env)}: {REFUSED}")
    safe(env)
    return oracle_cache.run(
        [PROGRAM, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=POLICY,
        timeout=3600,
        runner=runner,
        inputs=sorted(p for p in d.rglob("*") if p.is_file()),
    )


def masked(root: Path, tag: str, out: str, err: str) -> str:
    (root / f"{tag}.out").write_text(out, encoding="utf-8")
    (root / f"{tag}.err").write_text(err, encoding="utf-8")
    return example("mask", root / f"{tag}.out", root / f"{tag}.err")


def cases() -> list[tuple[str, list[str], list[str]]]:
    rows = []
    for line in example("cases").splitlines():
        k, args, outs = line.split("\t")
        rows.append((k, args.split(), outs.split()))
    return rows


def golden(ws: Path, env: dict[str, str], port: Path | None) -> int:
    """The golden cases: the official program on the port's inputs, hashed as the test hashes the
    port's run; prints the value to record. With ``port``, each case also run by the port
    (``reproduce``) and compared."""
    root = ws / "oracles" / "inputs" / "fs-remesh-prog" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    h = hashlib.sha256()
    bad = 0
    for k, args, outs in cases():
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = official(args, dict(env), d, "fs-remesh-prog-golden")
        text = masked(root, f"case-{k}", done.stdout, done.stderr).rstrip("\n")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        digests = [f"{name} {example('digest', d / name).strip()}" for name in outs]
        for line in digests:
            h.update(f"{line}\n".encode())
        line = f"case {k}: exit {status(done.returncode)}, {' '.join(outs)}"
        if port is not None:
            p = root / f"port-{k}"
            shutil.copytree(root / "in", p)
            e = dict(env)
            r = subprocess.run(
                [str(port), "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
                 PROGRAM, *args],
                env=e, cwd=p, capture_output=True, text=True, timeout=3600,
            )  # fmt: skip
            ptext = masked(root, f"port-{k}", r.stdout, r.stderr).rstrip("\n")
            pd = [f"{name} {example('digest', p / name).strip()}" for name in outs]
            same = (status(r.returncode), ptext, pd) == (status(done.returncode), text, digests)
            bad += not same
            line += " SAME" if same else f" DIFF (port exit {status(r.returncode)})"
            if not same:
                (root / f"diff-{k}.official").write_text(text + "\n" + "\n".join(digests) + "\n")
                (root / f"diff-{k}.port").write_text(ptext + "\n" + "\n".join(pd) + "\n")
        print(line, flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    if port is not None:
        print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 1 if bad else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--golden", action="store_true", help="the golden cases' official value")
    ap.add_argument("--compare", type=Path, help="the port's larmorx-freesurfer, case by case")
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / PROGRAM
    genv = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
            "FS_DISABLE_LANG": "1"}  # fmt: skip
    genv.update(freesurfer_env())
    build(a.jobs)
    for row in example("env").splitlines():
        k, _, v = row.partition("=")
        genv[k] = v
    if not (a.golden or a.compare):
        raise SystemExit("use --golden or --compare <larmorx-freesurfer>")
    return golden(ws, genv, a.compare.resolve() if a.compare else None)


if __name__ == "__main__":
    raise SystemExit(main())
