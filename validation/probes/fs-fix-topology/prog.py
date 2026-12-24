# SPDX-License-Identifier: Apache-2.0
"""mris_fix_topology as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_fix_topology``, run by name
through the oracle-output cache at one thread) on the golden cases' inputs (written by the port's
example ``fs_fix_topology_golden``: a subject ``golden``, a sphere with a handle), hashed as
``tests/mris_fix_topology_golden.rs`` hashes the port's run; prints the value to record. Each case
runs in a copy of the inputs of its own (``-sdir .``); every file of the copy is an input of the
cache's key. The environment is the example's (``env``: one thread) beside FreeSurfer's own. No
case sets a diagnostic level (no ``-V``, ``-diag``, ``DIAG`` or ``DIAG_NO``): the generator refuses
any.

``--greedy``: the greedy search's golden cases (``tests/mris_fix_topology_greedy_golden.rs``), as
``--golden``'s. ``--save``: the ``-save``/``-movie`` golden cases
(``tests/mris_fix_topology_save_golden.rs``). ``--crossing``: a white surface that crosses itself
(``tests/mris_fix_topology_crossing_golden.rs``, FS-1756).
``--extra`` (with ``--compare``): the example's further cases (verbose modes, options, recon-all's
whole call), compared the same way (their value is not recorded).

``--compare <larmorx-freesurfer>``: the same cases, the official program's run (from the cache)
beside the port's (``--upstream-defects reproduce``, run as a process), case by case: status,
masked streams and outputs' digests; prints the cases that differ.

    python -P validation/probes/fs-fix-topology/prog.py --golden
    python -P validation/probes/fs-fix-topology/prog.py --compare <larmorx-freesurfer>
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
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.licence_words import REFUSED, refused  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_fix_topology"
# what the program prints of the clock and of its own memory (the golden test masks them too)
VOLATILE = (
    r"(?<=topology fixing took )[0-9.]+(?= minutes)",
    r"(?m)(?<=^FSRUNTIME@ )(.*?)[0-9.]+(?= hours)",
    r"(?m)(?<=^#VMPC# mris_fix_topology VmPeak ) *[0-9]+",
)
POLICY = oracle_cache.Policy(
    threads=1, family="freesurfer", formats="freesurfer", volatile=VOLATILE
)
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = (REPO / "crates-freesurfer" / "target" / "release" / "examples"
           / "fs_fix_topology_golden")  # fmt: skip


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_fix_topology_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def example(*args: object) -> str:
    return subprocess.run(
        [EXAMPLE, *map(str, args)], check=True, capture_output=True, text=True
    ).stdout


def atoi(s: str) -> int:
    """C's ``atoi``: leading blanks, a sign, digits; 0 without digits."""
    m = re.match(r"\s*([+-]?\d+)", s)
    return int(m.group(1)) if m else 0


def safe(args: list[str]) -> None:
    """Refuses a case that would set a diagnostic level or vertex (the licence file's rule): any
    ``-V``, ``-diag`` or ``-v`` with a value above 0."""
    for k, a in enumerate(args):
        if a.lower() in ("-diag",) or (a[:1] == "-" and a[1:2] in ("v", "V") and len(a) == 2):
            n = atoi(args[k + 1]) if k + 1 < len(args) else 0
            if a.lower() == "-diag" or n > 0:
                raise SystemExit(f"refused: {a} sets a diagnostic level")


def official(args: list[str], env: dict[str, str], d: Path, runner: str):
    if refused(args, env):
        raise SystemExit(f"{refused(args, env)}: {REFUSED}")
    safe(args)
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


def cases(which: str = "cases") -> list[tuple[str, list[str], list[str]]]:
    rows = []
    for line in example(which).splitlines():
        k, args, outs = line.split("\t")
        rows.append((k, args.split(), outs.split()))
    return rows


def golden(ws: Path, env: dict[str, str], port: Path | None, which: str = "cases") -> int:
    """The golden cases: the official program on the port's inputs, hashed as the test hashes the
    port's run; prints the value to record. With ``port``, each case also run by the port
    (``reproduce``) and compared."""
    root = (
        ws
        / "oracles"
        / "inputs"
        / "fs-fix-topology-prog"
        / ("golden" if which == "cases" else which)
    )
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    h = hashlib.sha256()
    bad = 0
    for k, args, outs in cases(which):
        if refused(args, env):
            print(f"case {k}: {REFUSED}", flush=True)
            continue
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = official(args, dict(env), d, "fs-fix-topology-prog-golden")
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
    ap.add_argument("--extra", action="store_true", help="the extra cases (with --compare)")
    ap.add_argument("--greedy", action="store_true", help="the greedy search's golden cases")
    ap.add_argument("--save", action="store_true", help="the -save/-movie golden cases")
    ap.add_argument(
        "--crossing", action="store_true", help="the golden cases of a surface that crosses itself"
    )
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
    which = ("extra-cases" if a.extra else "greedy-cases" if a.greedy
             else "save-cases" if a.save else "crossing-cases" if a.crossing else "cases")  # fmt: skip
    return golden(ws, genv, a.compare.resolve() if a.compare else None, which)


if __name__ == "__main__":
    raise SystemExit(main())
