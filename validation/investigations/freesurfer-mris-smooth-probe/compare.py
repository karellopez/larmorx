# SPDX-License-Identifier: Apache-2.0
"""mris_smooth as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official
program, never reads it. The behaviour it checks is ``specs/mris_smooth.md``'s.

Each case runs in a copy of its inputs of its own (fsaverage5's ``lh.white`` as ``lh.in``, ``rh.in``
and ``surf.in``: 10,242 vertices), the official program (``$FREESURFER_HOME/bin/mris_smooth``, by
name, one thread, ``FS_DISABLE_LANG=1``, through the oracle-output cache) in one copy and the
candidate in another, for each mode. Compared: the exit status, both streams (the candidate's
``larmorx:`` notice lines set apart) and every file the run leaves in its folder, a surface's
command lines and creation line aside (``larmorx_validation.freesurfer.files.same_result``).
``{mode}`` in the candidate's command line becomes ``reproduce`` (FreeSurfer's results, which it
must give: SAME) and then ``fix`` (the default: SAME, or different with a notice: FIXED). Cases
marked "candidate only" never end in FreeSurfer (FS-1137) and run on the candidate alone.

No case gives the official program a diagnostic setting (``-v``, ``-w``, or a ``DIAG*`` variable):
its licence check prints the licence file from a diagnostic level of 1; such a case is refused.

    python -P validation/investigations/freesurfer-mris-smooth-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_smooth' \\
        [--only <case,...>] [--heads [<run,...>]] [--modes reproduce,fix]

Prints one line per case and mode and ``COMPARE-PASS`` or ``COMPARE-FAIL <n>``. ``--heads`` adds
recon-all's four calls on the recorded heads' surfaces (``lh``/``rh`` ``orig.nofix`` and
``white.preaparc`` of each run named, by default ds000005's and ds000228's classic runs).
"""

from __future__ import annotations

import argparse
import shlex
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
DIAG_OPTS = {"-v", "-w"}
HEADS = ("ds000005-sub-01-classic", "ds000228-sub-pixar008-classic")

C1100 = "c" * 1100
Y1021 = "y" * 1021

# (name, arguments, candidate only)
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


def official(env: dict[str, str], d: Path, args: list[str]) -> tuple[int, str, str]:
    inputs = sorted(p for p in d.rglob("*") if p.is_file())
    # FS_PROBE_ARGS (FreeSurfer does not read it): the cache keys a file argument by its content,
    # so the case's own spelling of its arguments goes into the key through the environment
    e = dict(env, FS_PROBE_ARGS=" ".join(args))
    done = oracle_cache.run(
        ["mris_smooth", *args],
        env=e,
        cwd=d,
        outputs=[d],
        policy=POLICY,
        timeout=1800,
        runner="fs-smooth-open",
        inputs=inputs,
    )
    return status(done.returncode), done.stdout, done.stderr


def candidate(cmd: str, mode: str, env: dict[str, str], d: Path, args: list[str]):
    p = subprocess.run(
        [*shlex.split(cmd.replace("{mode}", mode)), *args],
        env=dict(env),
        cwd=d,
        capture_output=True,
        text=True,
        errors="replace",
        timeout=1800,
        stdin=subprocess.DEVNULL,
    )
    return status(p.returncode), p.stdout, p.stderr


def differences(a, b) -> list[str]:
    (rc0, o0, e0, f0), (rc1, o1, e1, f1) = a, b
    diffs = []
    if rc0 != rc1:
        diffs.append(f"exit {rc0} vs {rc1}")
    for tag, x, y in (("stdout", o0, o1), ("stderr", e0, e1)):
        if x != y:
            xl, yl = x.splitlines(), y.splitlines()
            k = next(
                (i for i, (p, q) in enumerate(zip(xl, yl, strict=False)) if p != q),
                min(len(xl), len(yl)),
            )
            diffs.append(f"{tag} first difference at line {k}: {xl[k : k + 1]} vs {yl[k : k + 1]}")
    if set(f0) != set(f1):
        diffs.append(f"files {sorted(f0)} vs {sorted(f1)}")
    for k in sorted(set(f0) & set(f1)):
        same, why = same_result(f0[k], f1[k])
        if not same:
            diffs.append(f"{k}: {why}")
    return diffs


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only", default="")
    ap.add_argument("--modes", default="reproduce,fix")
    ap.add_argument("--heads", nargs="?", const=",".join(HEADS), default="")
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / "mris_smooth"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.upper().startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    modes = [m for m in a.modes.split(",") if m]
    root = ws / "oracles" / "inputs" / "fs-smooth-open"
    if root.exists():
        shutil.rmtree(root)
    cases: list[tuple[str, list[str], bool, Path, set[str]]] = []
    src = ws / FS_HOME / "subjects" / "fsaverage5" / "surf" / "lh.white"
    (root / "in").mkdir(parents=True)
    for name in ("lh.in", "rh.in", "surf.in"):
        shutil.copyfile(src, root / "in" / name)
    given = {"lh.in", "rh.in", "surf.in"}
    only = set(filter(None, a.only.split(",")))
    for name, args, cand_only in CASES:
        if not only or name in only:
            cases.append((name, args, cand_only, root / "in", given))
    for run in filter(None, a.heads.split(",")):
        subject = "-".join(run.split("-")[1:3])  # ds000005-sub-01-classic: sub-01
        surf = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / subject / "surf"
        for h in ("lh", "rh"):
            d = root / f"head-{run}-{h}"
            d.mkdir(parents=True)
            for f in ("orig.nofix", "white.preaparc"):
                shutil.copyfile(surf / f"{h}.{f}", d / f"{h}.{f}")
            hg = {f"{h}.orig.nofix", f"{h}.white.preaparc"}
            for k, args in (
                ("1", ["-nw", "-seed", "1234", f"{h}.orig.nofix", f"{h}.smoothwm.nofix"]),
                ("2", ["-n", "3", "-nw", "-seed", "1234", f"{h}.white.preaparc", f"{h}.smoothwm"]),
            ):
                cases.append((f"{run}-{h}-{k}", args, False, d, hg))
    bad = 0
    for name, args, cand_only, src_dir, gv in cases:
        if any(w.lower() in DIAG_OPTS for w in args):
            raise SystemExit(f"case {name}: a diagnostic option on the official program")
        ref = None
        if not cand_only:
            d = root / f"{name}-official"
            shutil.copytree(src_dir, d)
            rc, out, err = official(env, d, args)
            ref = (rc, out, err, files_of(d, gv))
        for mode in modes:
            d = root / f"{name}-{mode}"
            shutil.copytree(src_dir, d)
            rc, out, err = candidate(a.candidate, mode, env, d, args)
            err, notes = split_notices(err)
            got = (rc, out, err, files_of(d, gv))
            if ref is None:
                print(
                    f"{name} [{mode}]: candidate only, exit {rc}, {len(got[3])} files; notices {notes}"
                )
                continue
            diffs = differences(ref, got)
            if not diffs:
                print(f"{name} [{mode}]: SAME (exit {rc}); notices {len(notes)}")
            elif mode != "reproduce" and notes:
                print(f"{name} [{mode}]: FIXED ({'; '.join(diffs)[:200]}); notices {notes}")
            else:
                bad += 1
                print(f"{name} [{mode}]: DIFFERS: {'; '.join(diffs)}")
    print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
