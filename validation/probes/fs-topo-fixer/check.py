# SPDX-License-Identifier: Apache-2.0
"""mris_topo_fixer as a whole program: FreeSurfer 8.2.0's official binary against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each case runs in a folder of its own that is also its ``SUBJECTS_DIR``, holding three subjects: ``s``
(ds000005-sub-01-classic's recorded ``lh.orig.nofix`` with its ``lh.qsphere.nofix`` as ``lh.qsphere``,
``brain.mgz`` and ``wm.mgz``: recon-all's inputs of the program), ``e2`` (fsaverage4's ``lh.white``
as ``lh.orig``: Euler number 2) and ``x`` (``s``'s surface with its vertex farthest from the centroid
moved to the centroid: a self-intersecting surface with the same defects). The official program
(``$FREESURFER_HOME/bin/mris_topo_fixer``, run by name through the oracle-output cache at one
thread) runs in one folder and the port (``<larmorx-freesurfer> --upstream-defects reproduce
freesurfer mris_topo_fixer``) in another; compared: the exit status, both streams (the port's
``larmorx:`` notices set apart; the case's folder masked) and every file the run leaves, provenance
aside (``larmorx_validation.freesurfer.files.same_result``). A case never gives the official program
a diagnostic setting (``-V``, ``-verbose``, or ``DIAG`` in the environment).

Part 1 of the port (relay 74 of track D) ends at the defects' identification: the cases marked
``partial`` compare the standard error up to ``identify defects...``, the standard output up to the
same point and the files the port wrote (``lh.input``); the official program goes on.

    python -P validation/probes/fs-topo-fixer/check.py <larmorx-freesurfer> [--only <case,...>]

Prints one line per case (``SAME`` or what differs, the port's notices) and ``CHECK-PASS`` or
``CHECK-FAIL <n>``.
"""

from __future__ import annotations

import argparse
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
RECON = [
    "-orig_name",
    "orig.nofix",
    "-out_name",
    "orig.premesh",
    "-mgz",
    "-warnings",
    "-seed",
    "1234",
]
OPTS = ["-mgz", "-fast", "-verbose_low", "-warnings", "-errors", "-mri", "1", "-curv", "2",
        "-qcurv", "3", "-unmri", "4", "-pct", "0.5", "-nmin", "0", "-loop_pct", "0.3", "-smooth",
        "2", "-match", "0", "-inverted_contrast", "-detect_contrast", "-usual_contrast", "-asc",
        "-int", "-no_intersection", "-minimal", "-write", "-z", "-seed", "7"]  # fmt: skip

# (name, arguments, partial[, extra environment]); "<unset>" removes a variable
CASES = [
    ("recon", [*RECON, "s", "lh"], True),
    ("euler2", ["-orig_name", "orig", "e2", "lh"], False),
    ("opts", [*OPTS, "e2", "lh"], False),
    ("help", ["--help", "e2", "lh"], False),
    ("qmark", ["-?", "e2", "lh"], False),
    ("uletter", ["-Ux", "e2", "lh"], False),
    ("seedlast", ["-seed"], False),
    ("mrilast", ["-mri"], False),
    ("matchlast", ["-match"], False),
    ("nosuch", ["-orig_name", "nosuch", "s", "lh"], False),
    ("onearg", ["s"], False),
    ("selfint", ["x", "lh"], False),
    ("nosdir", ["e2", "lh"], False, {"SUBJECTS_DIR": "<unset>"}),
    ("longsdir", ["e2", "lh"], False, {"SUBJECTS_DIR": "/tmp/" + "a" * 1100}),
]


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


VOLATILE = [
    (re.compile(r"^topology fixing took [0-9.]+ minutes$", re.M), "topology fixing took X minutes"),
    # the case's own folder in a full path: <name>-fs or <name>-port
    (re.compile(r"/cases/([^/\s]+)-(?:fs|port)/"), r"/cases/\1-X/"),
]  # fmt: skip


def mask(text: str) -> str:
    for pat, rep in VOLATILE:
        text = pat.sub(rep, text)
    return text


def split_notices(text: str) -> tuple[str, list[str]]:
    keep, notes = [], []
    for ln in text.splitlines(keepends=True):
        (notes if ln.startswith("larmorx: ") else keep).append(ln)
    return mask("".join(keep)), [n.strip() for n in notes]


def upto(text: str, line: str) -> str:
    """``text`` up to and with its first ``line`` (all of it without one)."""
    i = text.find(line + "\n")
    return text if i < 0 else text[: i + len(line) + 1]


def before(text: str, line: str) -> str:
    """``text`` before its first ``line`` (all of it without one)."""
    i = text.find(line + "\n")
    return text if i < 0 else text[:i]


def files_of(d: Path, given: set[str]) -> dict[str, Path]:
    return {
        str(p.relative_to(d)): p
        for p in sorted(d.rglob("*"))
        if p.is_file() and str(p.relative_to(d)) not in given
    }


def prepare(ws: Path, root: Path) -> set[str]:
    """The three subjects in ``root/in``; the names of the files given."""
    import nibabel.freesurfer as nfs
    import numpy as np

    run = (
        ws
        / "oracles"
        / "freesurfer-8.2.0"
        / "runs"
        / "ds000005-sub-01-classic"
        / "subjects"
        / "sub-01"
    )
    subjects = ws / FS_HOME / "subjects"
    src = root / "in"
    for sub in ("s/surf", "s/mri", "e2/surf", "x/surf"):
        (src / sub).mkdir(parents=True)
    shutil.copyfile(run / "surf" / "lh.orig.nofix", src / "s" / "surf" / "lh.orig.nofix")
    shutil.copyfile(run / "surf" / "lh.qsphere.nofix", src / "s" / "surf" / "lh.qsphere")
    for v in ("brain.mgz", "wm.mgz"):
        shutil.copyfile(run / "mri" / v, src / "s" / "mri" / v)
    shutil.copyfile(subjects / "fsaverage4" / "surf" / "lh.white", src / "e2" / "surf" / "lh.orig")
    v, f, meta = nfs.read_geometry(str(src / "s" / "surf" / "lh.orig.nofix"), read_metadata=True)
    c = v.mean(0)
    k = int(np.argmax(((v - c) ** 2).sum(1)))
    v = v.copy()
    v[k] = c
    nfs.write_geometry(str(src / "x" / "surf" / "lh.orig"), v, f, volume_info=meta)
    shutil.copyfile(src / "s" / "surf" / "lh.qsphere", src / "x" / "surf" / "lh.qsphere")
    return {str(p.relative_to(src)) for p in src.rglob("*") if p.is_file()}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("port")
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / "mris_topo_fixer"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    root = ws / "oracles" / "inputs" / "fs-topo-fixer" / "cases"
    if root.exists():
        shutil.rmtree(root)
    given = prepare(ws, root)
    only = set(filter(None, a.only.split(",")))
    bad = 0
    for case in CASES:
        name, args, partial = case[:3]
        extra = case[3] if len(case) > 3 else {}
        if only and name not in only:
            continue
        if any(w == "-verbose" or (w.lower().startswith("-v") and w.lower() != "-verbose_low")
               for w in args):  # fmt: skip
            raise SystemExit(f"case {name}: a diagnostic option on the official program")
        got = {}
        for side in ("fs", "port"):
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            e = {**env, "SUBJECTS_DIR": str(d), **extra}
            e = {k: v for k, v in e.items() if v != "<unset>"}
            if side == "fs":
                inputs = sorted(p for p in d.rglob("*") if p.is_file())
                done = oracle_cache.run(
                    ["mris_topo_fixer", *args],
                    env=e,
                    cwd=d,
                    outputs=[d],
                    policy=POLICY,
                    timeout=7200,
                    runner="fs-topo-fixer-check",
                    inputs=inputs,
                )
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                p = subprocess.run(
                    [a.port, "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
                     "mris_topo_fixer", *args],
                    env=e, cwd=d, capture_output=True, text=True, errors="replace", timeout=7200,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            err, notes = split_notices(err)
            got[side] = (rc, mask(out), err, notes, files_of(d, given))
        (rc0, o0, e0, _, f0), (rc1, o1, e1, n1, f1) = got["fs"], got["port"]
        diffs = []
        if partial:
            # the port stops at the identification: the official run up to there, the port's files
            mark = "identify defects..."
            e0, e1 = upto(e0, mark), upto(e1, mark)
            o0 = before(o0, "reading brain volume from brain...")
            f0 = {k: v for k, v in f0.items() if k in f1}
            if not f1:
                diffs.append("the port wrote no file")
        elif rc0 != rc1:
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
            kind = "SAME up to the identification" if partial else "SAME"
            print(f"{name}: {kind} (exit {rc0}/{rc1}, {len(f1)} files); notices {n1}")
        sys.stdout.flush()
    print("CHECK-PASS" if bad == 0 else f"CHECK-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
