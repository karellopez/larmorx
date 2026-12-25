# SPDX-License-Identifier: Apache-2.0
"""mris_register as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_register``, run by name through the
oracle-output cache at one thread) on the golden cases' inputs (written by the port's example
``fs_register_golden``: a subject of 162 vertices), hashed as ``tests/mris_register_golden.rs``
hashes the port's run; prints the value to record. Each case runs in a copy of the inputs of its own;
every file of the copy is an input of the cache's key. No case sets a diagnostic level (no ``-V``,
``DIAG`` or ``DIAG_NO``): the generator refuses any.

``--extra`` (with ``--compare``): the example's further cases (one or two for every option, the
several fields' registrations, FreeSurfer's own variables, the messages), compared the same way.

``--held`` (with ``--compare``): the cases of ``-L`` (a label held by a classifier).

``--writes`` (with ``--compare``): cases with ``-w``, every file either program leaves compared (the
line of the user and the date, the command line, the times and the host left out). ``-w`` sets
FreeSurfer's flags ``DIAG_SHOW`` and ``DIAG_WRITE`` only; its licence check prints the licence file
with a diagnostic *level* above 0, which it never reads from the flags (``utils/chklc.cpp``). Every
output of such an official run is scanned for the licence file's lines all the same before anything
reads or keeps it (``validation/probes/fs-careg/program.py``'s ``licence_guard``), and never cached.

``--compare <larmorx-freesurfer>``: the same cases, the official program's run (from the cache)
beside the port's (``--upstream-defects reproduce``, run as a process), case by case: status, masked
streams and outputs' digests; prints the cases that differ.

    python -P validation/probes/fs-register/prog.py --golden
    python -P validation/probes/fs-register/prog.py --compare <larmorx-freesurfer> [--extra | --held | --writes]
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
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

PROGRAM = "mris_register"
# what the program prints of the clock and of its own memory (the golden test masks them too)
VOLATILE = (
    r"(?<=registration took )[0-9.]+(?= hours)",
    r"(?m)(?<=^FSRUNTIME@ )(.*?)[0-9.]+(?= hours)",
    r"(?m)(?<=^#VMPC# mris_register VmPeak ) *[0-9]+",
    r"(?<=negative triangles  VmPeak )[0-9]+",
    r"(?<=elapsed since starting=)[0-9.]+(?= min)",
    r"(?<=MRISrigidBodyAlignGlobal\(\) done ) *[0-9.]+(?= min)",
)
POLICY = oracle_cache.Policy(
    threads=1, family="freesurfer", formats="freesurfer", volatile=VOLATILE
)
WRITES = oracle_cache.Policy(
    threads=1, family="freesurfer", formats="freesurfer", volatile=VOLATILE,
    never="DIAG_WRITE: scanned by the licence guard, never kept",
)  # fmt: skip
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = (REPO / "crates-freesurfer" / "target" / "release" / "examples"
           / "fs_register_golden")  # fmt: skip


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-cortex", "--example",
         "fs_register_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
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


def licence_guard(d: Path, blobs: list[bytes]) -> None:
    """``validation/probes/fs-careg/program.py``'s: stops, the case's folder deleted, when an output
    holds a line of the licence file."""
    path = HERE.parent / "fs-careg" / "program.py"
    sys.path.insert(0, str(path.parent))
    spec = importlib.util.spec_from_file_location("fs_careg_program", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.licence_guard(d, blobs)


def left(d: Path, before: set[Path]) -> dict[str, str]:
    """Every file a run wrote, by name, with the digest of what does not change from run to run."""
    out = {}
    for p in sorted(p for p in d.rglob("*") if p.is_file()):
        name = p.relative_to(d)
        if name in before:
            continue
        b = p.read_bytes()
        if b[:3] == b"\xff\xff\xfe":
            b = b[b.index(b"\n\n") :]
        k = b.find(b"ProgramName:")
        if k >= 0:
            b = b[: max(k - 12, 0)]
        if p.suffix == ".out":
            b = re.sub(rb"host=[^,]*", b"host=X", re.sub(rb"took [0-9.]+", b"took X", b))
        out[str(name)] = hashlib.sha256(b).hexdigest()
    return out


def official(args: list[str], env: dict[str, str], d: Path, runner: str, writes: bool = False):
    if refused(args, env):
        raise SystemExit(f"{refused(args, env)}: {REFUSED}")
    if not writes and any(a.lower() == "-w" for a in args):
        raise SystemExit("refused: -w without the licence guard (--writes)")
    safe(args)
    return oracle_cache.run(
        [PROGRAM, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=WRITES if writes else POLICY,
        timeout=3600,
        runner=runner,
        inputs=sorted(p for p in d.rglob("*") if p.is_file()),
    )


def masked(root: Path, tag: str, out: str, err: str) -> str:
    (root / f"{tag}.out").write_text(out, encoding="utf-8")
    (root / f"{tag}.err").write_text(err, encoding="utf-8")
    return example("mask", root / f"{tag}.out", root / f"{tag}.err")


def cases(which: str = "cases") -> list[tuple[str, list[str], list[str], dict[str, str]]]:
    rows = []
    for line in example(which).splitlines():
        k, args, outs, env = line.split("\t")
        more = dict(e.split("=", 1) for e in env.split())
        rows.append((k, args.split(), outs.split(), more))
    return rows


def writes(ws: Path, env: dict[str, str], port: Path) -> int:
    """The cases with ``-w``: status, masked streams and every file left, official and port."""
    root = ws / "oracles" / "inputs" / "fs-register-prog" / "writes"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    before = {p.relative_to(root / "in") for p in (root / "in").rglob("*") if p.is_file()}
    bad = 0
    for k, args, _, more in cases("write-cases"):
        d, p = root / f"case-{k}", root / f"port-{k}"
        for x in (d, p):
            shutil.copytree(root / "in", x)
        done = official(args, {**env, **more}, d, "fs-register-prog-writes", writes=True)
        licence_guard(d, [done.stdout.encode(), done.stderr.encode()])
        r = subprocess.run(
            [str(port), "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
             PROGRAM, *args],
            env={**env, **more}, cwd=p, capture_output=True, text=True, timeout=3600,
        )  # fmt: skip
        a, b = left(d, before), left(p, before)
        texts = [
            masked(root, f"{tag}-{k}", x.stdout, x.stderr).rstrip("\n").replace(str(f), "<case>")
            for tag, x, f in (("case", done, d), ("port", r, p))
        ]
        differ = sorted(n for n in a.keys() | b.keys() if a.get(n) != b.get(n))
        same = status(done.returncode) == status(r.returncode) and texts[0] == texts[1]
        ok = same and not differ
        bad += not ok
        print(
            f"case {k}: exit {status(done.returncode)}, {len(a)} files "
            + ("SAME" if ok else f"DIFF (port exit {status(r.returncode)}; {differ[:5]})"),
            flush=True,
        )
    print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 1 if bad else 0


def golden(ws: Path, env: dict[str, str], port: Path | None, which: str = "cases") -> int:
    """The golden cases: the official program on the port's inputs, hashed as the test hashes the
    port's run; prints the value to record. With ``port``, each case also run by the port
    (``reproduce``) and compared."""
    root = (
        ws / "oracles" / "inputs" / "fs-register-prog" / ("golden" if which == "cases" else which)
    )
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    h = hashlib.sha256()
    bad = 0
    for k, args, outs, more in cases(which):
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = official(args, {**env, **more}, d, "fs-register-prog-golden")
        text = masked(root, f"case-{k}", done.stdout, done.stderr).rstrip("\n")
        text = text.replace(str(d), "<case>")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        digests = [f"{name} {example('digest', d / name).strip()}" for name in outs]
        for line in digests:
            h.update(f"{line}\n".encode())
        line = f"case {k}: exit {status(done.returncode)}, {' '.join(outs)}"
        if port is not None:
            p = root / f"port-{k}"
            shutil.copytree(root / "in", p)
            e = {**env, **more}
            r = subprocess.run(
                [str(port), "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
                 PROGRAM, *args],
                env=e, cwd=p, capture_output=True, text=True, timeout=3600,
            )  # fmt: skip
            ptext = masked(root, f"port-{k}", r.stdout, r.stderr).rstrip("\n")
            ptext = ptext.replace(str(p), "<case>")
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
    ap.add_argument("--held", action="store_true", help="the cases of -L (with --compare)")
    ap.add_argument("--writes", action="store_true", help="the cases with -w (with --compare)")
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
    if a.writes:
        if a.compare is None:
            raise SystemExit("--writes needs --compare <larmorx-freesurfer>")
        return writes(ws, genv, a.compare.resolve())
    which = "extra-cases" if a.extra else "held-cases" if a.held else "cases"
    return golden(ws, genv, a.compare.resolve() if a.compare else None, which)


if __name__ == "__main__":
    raise SystemExit(main())
