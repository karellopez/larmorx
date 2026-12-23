# SPDX-License-Identifier: Apache-2.0
"""mris_sphere as a whole program: FreeSurfer 8.2.0's official binary against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each case runs in a copy of its inputs of its own: fsaverage4's ``lh.inflated`` and ``rh.inflated``
(2,562 vertices) as ``lh.in`` and ``rh.in`` with their ``smoothwm`` and ``white`` surfaces beside
them (the original surfaces the program reads without ``-q``), and fsaverage5's (10,242 vertices)
in ``f5/``. The official program (``$FREESURFER_HOME/bin/mris_sphere``, run by name through the
oracle-output cache at one thread) runs in one copy and the port (``<larmorx-freesurfer>
--upstream-defects reproduce freesurfer mris_sphere``) in another; compared: the exit status,
both streams (the port's ``larmorx:`` notices set apart; the hours taken, the peak memory and the
times masked) and every file the run leaves in its folder, provenance aside
(``larmorx_validation.freesurfer.files.same_result``). A case is refused when it would give the
official program a diagnostic setting (``-V``/``-v...`` but ``-vnum``, ``-W``/``-w...``,
``-debug``, or ``DIAG`` in the environment): its licence check prints the licence file from a
diagnostic level of 1. The diagnostic options, the paths the port does not have yet and a run without
a seed (FreeSurfer then seeds its generator from the clock) run on the port only; every case that
draws random numbers (the sampled distances without ``-q``, ``-dist`` with ``-q``, ``-D``) gives a seed.

    python -P validation/probes/fs-sphere/check.py <larmorx-freesurfer> [--only <case,...>]
    python -P validation/probes/fs-sphere/check.py --golden

Prints one line per case (``SAME`` or what differs, the port's notices) and ``CHECK-PASS`` or
``CHECK-FAIL <n>``. ``--golden``: the official program on the golden cases' inputs (written by the
port's example ``fs_sphere_golden``: a small closed surface), hashed as
``tests/mris_sphere_golden.rs`` hashes the port's run; prints the value to record.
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
Q = ["-q", "-p", "6", "-a", "128", "-seed", "1234"]

# (name, arguments, port only[, extra environment])
CASES = [
    ("qrecon", [*Q, "lh.in", "lh.qsphere.nofix"], False),
    ("qrecon_rh", [*Q, "rh.in", "rh.qsphere.nofix"], False),
    ("qrecon5", [*Q, "f5/lh.in", "f5/lh.qsphere.nofix"], False),
    ("recon", ["-seed", "1234", "lh.in", "lh.sphere"], False),
    ("recon_threads", ["-threads", "2", "-seed", "1234", "rh.in", "rh.sphere"], False),
    ("recon5", ["-threads", "1", "-seed", "1234", "f5/lh.in", "f5/lh.sphere"], False),
    ("noseed", ["-q", "lh.in", "lh.out"], False),
    # the angle term on faces turned over (its macro's order of operations: relay 6 of track G)
    ("angle", ["-seed", "1234", "-angle", "0.5", "-a", "64", "lh.in", "lh.sphere"], False),
    ("qangle", ["-q", "-seed", "3", "-angle", "0.5", "-a", "64", "rh.in", "rh.sphere"], False),
    ("defaults_envseed", ["-a", "64", "lh.in", "lh.out"], False, {"FREESURFER_SEED": "99"}),
    ("qopts", ["-q", "-seed", "3", "-a", "16", "-dist", "0.5", "-tol", "0.5", "-N", "5", "-curv", "0.3",
               "-angle", "0.2", "-spring", "0.2", "-tspring", "0.1", "-PAREA", "0.3", "lh.in",
               "lh.out"], False),
    ("qinflate", ["-q", "-in", "40", "-idt", "0.5", "-itol", "2", "-iavgs", "4", "-iarea", "0.2",
                  "-inlarea", "0.3", "-ispring", "0.2", "-itspring", "0.1", "-convex", "0.5",
                  "-spring_norm", "0.5", "-sphere", "0.05", "-a", "16", "rh.in", "rh.out"],
     False),
    ("qsteps", ["-q", "-dt", "0.1", "-B", "2", "-M", "0.5", "-error_ratio", "1.1", "-dt_inc", "1.1",
                "-dt_dec", "0.9", "-a", "8", "lh.in", "lh.out"], False),
    ("qnbrs", ["-q", "-nbrs", "2", "-a", "8", "lh.in", "lh.out"], False),
    ("qvnum", ["-q", "-seed", "3", "-vnum", "3", "4", "-dist", "0.2", "-a", "8", "lh.in", "lh.out"], False),
    ("qradius", ["-q", "-RADIUS", "50", "-a", "8", "lh.in", "lh.out"], False),
    ("qra", ["-q", "-RA", "-a", "8", "lh.in", "lh.out"], False),
    ("qscale", ["-q", "-S", "0.5", "-a", "8", "lh.in", "lh.out"], False),
    ("qdisturb", ["-q", "-D", "0.2", "-seed", "7", "-a", "8", "lh.in", "lh.out"], False),
    ("qrand", ["-q", "-R", "-a", "8", "lh.in", "lh.out"], False),
    ("qrotate", ["-q", "-rotate", "10", "20", "30", "-a", "8", "lh.in", "lh.out"], False),
    ("qlrrev", ["-q", "-left-right-reverse", "-a", "8", "lh.in", "lh.out"], False),
    ("qvolgeom", ["-q", "-remove-vol-geom", "-a", "8", "lh.in", "lh.out"], False),
    ("qnovolgeom", ["-q", "-no-vol-geom", "-a", "8", "lh.in", "lh.out"], False),
    ("qname", ["-q", "-name", "foo", "-a", "8", "lh.in", "lh.out"], False),
    ("qrusage", ["-q", "-rusage", "ru.txt", "-a", "8", "lh.in", "lh.out"], False),
    ("qtal", ["-q", "-talairach", "-a", "8", "lh.in", "lh.out"], False),
    ("qnotal", ["-q", "-talairach", "-notal", "-a", "8", "lh.in", "lh.out"], False),
    ("qremneg", ["-q", "-remove_negative", "1", "-a", "8", "lh.in", "lh.out"], False),
    ("qupper", ["-Q", "-A", "8", "lh.in", "lh.out"], False),
    ("qload", ["-q", "-L", "lh.in", "lh.out"], False),
    ("qopenmp", ["-openmp", "2", "-q", "-a", "8", "lh.in", "lh.out"], False),
    ("qlogsse", ["-q", "-a", "8", "lh.in", "lh.out"], False, {"FREESURFER_logSSE": "1"}),
    ("inflate", ["-seed", "5", "-I", "-in", "30", "-a", "16", "-P", "1", "lh.in", "lh.out"], False),
    ("orig", ["-seed", "5", "-O", "white", "-a", "64", "lh.in", "lh.out"], False),
    ("avgs", ["-seed", "5", "-avgs", "3", "-a", "64", "lh.in", "lh.out"], False),
    ("passes", ["-seed", "5", "-P", "2", "-a", "32", "-N", "10", "lh.in", "lh.out"], False),
    ("nlarea", ["-seed", "5", "-NLAREA", "0.5", "-a", "64", "rh.in", "rh.out"], False),
    ("area", ["-seed", "5", "-area", "0.5", "-dist", "0.5", "-a", "64", "lh.in", "lh.out"], False),
    ("noremneg", ["-seed", "5", "-remove_negative", "0", "-a", "64", "lh.in", "lh.out"], False),
    ("mom", ["-seed", "5", "-M", "0.5", "-dt", "0.2", "-a", "64", "lh.in", "lh.out"], False),
    ("tol", ["-seed", "5", "-tol", "2", "-a", "64", "lh.in", "lh.out"], False),
    ("tolbad", ["-tol", "abc", "lh.in", "lh.out"], False),
    ("distbad", ["-q", "-dist", "abc", "-a", "8", "lh.in", "lh.out"], False),
    ("noorig", ["-O", "nosuch", "lh.in", "lh.out"], False),
    ("vnumbig", ["-q", "-vnum", "1e20", "4", "-a", "8", "lh.in", "lh.out"], False),
    ("seedonly", ["-seed", "abc", "-q", "-a", "8", "lh.in", "lh.out"], False),
    ("noargs", [], False),
    ("onearg", ["lh.in"], False),
    ("threeargs", ["lh.in", "lh.out", "extra"], False),
    ("help", ["--help"], False),
    ("usage", ["-u", "lh.in", "lh.out"], False),
    ("hletter", ["-h", "lh.in", "lh.out"], False),
    ("question", ["-?"], False),
    ("version", ["--version"], False),
    ("version2", ["--version", "-seed", "3", "-q", "-a", "8", "lh.in", "lh.out"], False),
    ("unknown", ["-z", "lh.in", "lh.out"], False),
    ("dash", ["-", "lh.in", "lh.out"], False),
    ("missing", ["-dist"], False),
    ("missing2", ["-q", "-rotate", "10", "20"], False),
    ("missing3", ["-name"], False),
    ("missing4", ["-vnum", "3"], False),
    ("missing_rusage", ["-rusage"], False),
    ("missing_t", ["-T", "a.lta"], False),
    ("missing_o", ["-O"], False),
    ("noinput", ["nosuch.in", "lh.out"], False),
    ("name1024", ["-q", "-name", "y" * 1024, "-a", "8", "lh.in", "lh.out"], False),
    # relay 74: -vnum of 200 rings or more (FS-1538) and output names of 1,024 bytes or more
    # without -name (FS-1539, FS-1540; FS-126 at the write)
    ("vnum250", ["-q", "-vnum", "250", "4", "-a", "8", "lh.in", "lh.out"], False),
    ("vnum458", ["-q", "-vnum", "458", "4", "-a", "8", "lh.in", "lh.out"], False),
    ("vnum2110", ["-q", "-vnum", "2110", "4", "-a", "8", "lh.in", "lh.out"], False),
    ("vnum_dist2117", ["-q", "-seed", "3", "-vnum", "2117", "4", "-dist", "0.2", "-a", "8", "lh.in", "lh.out"], False),
    ("vnum_dist2118", ["-q", "-seed", "3", "-vnum", "2118", "4", "-dist", "0.2", "-a", "8", "lh.in", "lh.out"], False),
    ("vnum_full100", ["-seed", "5", "-vnum", "100", "4", "-a", "16", "lh.in", "lh.out"], False),
    ("vnum_full2112", ["-seed", "5", "-vnum", "2112", "4", "-a", "16", "lh.in", "lh.out"], False),
    ("outbase1100", ["-q", "-seed", "1", "-a", "8", "lh.in", "lh." + "y" * 1100], False),
    ("outname1100", ["-q", "-seed", "1", "-a", "8", "lh.in", "x" * 1100], False),
    # the port's paths not ported yet, and the diagnostic options: the port only
    ("lm", ["-q", "-lm", "-a", "8", "lh.in", "lh.out"], False),
    ("adaptive", ["-q", "-adaptive", "-a", "8", "lh.in", "lh.out"], False),
    ("nldist", ["-q", "-seed", "3", "-NLDIST", "0.5", "-a", "8", "lh.in", "lh.out"], False),
    ("nldistfull", ["-seed", "5", "-NLDIST", "0.3", "-a", "16", "lh.in", "lh.out"], False),
    ("lmfull", ["-seed", "5", "-lm", "-a", "16", "rh.in", "rh.out"], False),
    ("adaptivefull", ["-seed", "5", "-adaptive", "-a", "16", "lh.in", "lh.out"], False),
    # -expand: FreeSurfer crashes in the inflation (FS-1536, signal 11); -T: the transforms (relay 73)
    ("expand", ["-q", "-expand", "0.5", "-a", "8", "lh.in", "lh.out"], False),
    ("xform", ["-T", "a.lta", "v.mgz", "-q", "-a", "8", "lh.in", "lh.out"], False),
    ("xform_ras", ["-T", "t.lta", "v.mgz", "-q", "-a", "8", "lh.in", "lh.out"], False),
    ("xform_nolta", ["-T", "nosuch.lta", "v.mgz", "-q", "lh.in", "lh.out"], False),
    ("xform_novol", ["-T", "a.lta", "nosuch.mgz", "-q", "lh.in", "lh.out"], False),
    ("debug", ["-q", "-debug", "-a", "8", "lh.in", "lh.out"], True),
    ("wdiag", ["-q", "-W", "5", "-a", "8", "lh.in", "lh.out"], True),
    ("vdiag", ["-q", "-V", "5", "-a", "8", "lh.in", "lh.out"], True),
    ("debugfull", ["-seed", "5", "-debug", "-a", "16", "lh.in", "lh.out"], True),
    # no seed: FreeSurfer seeds from the clock (FS-04), so only the port's run is shown
    ("unseeded", ["-a", "16", "lh.in", "lh.out"], True),
    # -expand with inflation averages: FreeSurfer's next round runs 2^31 steps (FS-1536)
    ("expand_iavgs", ["-q", "-expand", "0.5", "-iavgs", "2", "-a", "8", "lh.in", "lh.out"], True),
]  # fmt: skip


def is_diag(word: str) -> bool:
    """A diagnostic option: ``-V``/``-W`` by their first letter (``-vnum`` is its own option),
    ``-debug``."""
    w = word.lower()
    return w == "-debug" or (w.startswith(("-v", "-w")) and w != "-vnum")


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


VOLATILE = [
    (re.compile(r"^spherical transformation took [0-9.]+ hours$", re.M),
     "spherical transformation took X hours"),
    (re.compile(r"^FSRUNTIME@ mris_sphere +[0-9.]+ hours", re.M), "FSRUNTIME@ mris_sphere X hours"),
    (re.compile(r"^#VMPC# mris_sphere VmPeak +\d+$", re.M), "#VMPC# mris_sphere VmPeak X"),
    (re.compile(r"negative triangles  VmPeak \d+$", re.M), "negative triangles  VmPeak X"),
    (re.compile(r"^unfolding took [0-9.]+ hours$", re.M), "unfolding took X hours"),
    # the case's own folder in a full path (mghRead's message, -T): <name>-fs or <name>-port
    (re.compile(r"/cases/([^/\s]+)-(?:fs|port)/"), r"/cases/\1-X/"),
]  # fmt: skip


def mask(text: str) -> str:
    """The values that change from run to run: the hours taken, the peak memory."""
    for pat, rep in VOLATILE:
        text = pat.sub(rep, text)
    return text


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
    """The golden cases (``tests/mris_sphere_golden.rs``): the official program on the port's inputs,
    hashed as the test hashes the port's run; prints the value to record."""
    e = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_sphere_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True, env=e,
    )  # fmt: skip
    ex = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_sphere_golden"
    root = ws / "oracles" / "inputs" / "fs-sphere" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([ex, "inputs", root / "in"], check=True)
    lines = subprocess.run([ex, "cases"], check=True, capture_output=True, text=True).stdout
    h = hashlib.sha256()
    for line in lines.splitlines():
        k, args, outs = line.split("\t")
        if any(is_diag(w) for w in args.split()):
            raise SystemExit(f"case {k}: a diagnostic option on the official program")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        given = sorted(p for p in d.rglob("*") if p.is_file())
        done = oracle_cache.run(
            ["mris_sphere", *args.split()],
            env=dict(env),
            cwd=d,
            outputs=[d],
            policy=POLICY,
            timeout=900,
            runner="fs-sphere-golden",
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
    exe = ws / FS_HOME / "bin" / "mris_sphere"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    if a.golden:
        return golden(ws, env, a.jobs)
    if not a.port:
        raise SystemExit("give <larmorx-freesurfer> or --golden")
    subjects = ws / FS_HOME / "subjects"
    root = ws / "oracles" / "inputs" / "fs-sphere" / "cases"
    if root.exists():
        shutil.rmtree(root)
    (root / "in" / "f5").mkdir(parents=True)
    given = set()
    for sub, folder in (("fsaverage4", root / "in"), ("fsaverage5", root / "in" / "f5")):
        for hemi in ("lh", "rh"):
            for src, dst in (("inflated", "in"), ("smoothwm", "smoothwm"), ("white", "white")):
                if sub == "fsaverage5" and hemi == "rh":
                    continue
                shutil.copyfile(subjects / sub / "surf" / f"{hemi}.{src}", folder / f"{hemi}.{dst}")
                given.add(str((folder / f"{hemi}.{dst}").relative_to(root / "in")))
    # -T's inputs (relay 73): fsaverage's orig.mgz as the volume, ds000005's recorded cc_up.lta
    # (voxel to voxel) and talairach.xfm.lta as the transforms
    rec = ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
    xf = rec / "sub-01" / "mri" / "transforms"
    # (in their own folder, copied only into the cases that name them: the other cases' inputs, and
    # so their cached runs, stay as they were)
    (root / "xin").mkdir()
    for src, dst in ((subjects / "fsaverage" / "mri" / "orig.mgz", "v.mgz"),
                     (xf / "cc_up.lta", "a.lta"), (xf / "talairach.xfm.lta", "t.lta")):  # fmt: skip
        shutil.copyfile(src, root / "xin" / dst)
        given.add(dst)
    only = set(filter(None, a.only.split(",")))
    bad = 0
    for case in CASES:
        name, args, port_only = case[:3]
        extra = case[3] if len(case) > 3 else {}
        if only and name not in only:
            continue
        if not port_only and any(is_diag(w) for w in args):
            raise SystemExit(f"case {name}: a diagnostic option on the official program")
        got = {}
        for side in ("fs", "port"):
            if side == "fs" and port_only:
                continue
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            for x in ("v.mgz", "a.lta", "t.lta"):
                if x in args:
                    shutil.copyfile(root / "xin" / x, d / x)
            if side == "fs":
                inputs = sorted(p for p in d.rglob("*") if p.is_file())
                done = oracle_cache.run(
                    ["mris_sphere", *args],
                    env={**env, **extra},
                    cwd=d,
                    outputs=[d],
                    policy=POLICY,
                    timeout=3600,
                    runner="fs-sphere-check",
                    inputs=inputs,
                )
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                e = {**env, **extra}
                p = subprocess.run(
                    [a.port, "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
                     "mris_sphere", *args],
                    env=e, cwd=d, capture_output=True, text=True, errors="replace", timeout=3600,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            err, notes = split_notices(err)
            got[side] = (rc, mask(out), err, notes, files_of(d, given))
        if port_only:
            rc, out, err, notes, files = got["port"]
            last = err.strip().splitlines()[-1:] if err.strip() else []
            print(f"{name}: port only, exit {rc}, {len(files)} files; {last}; notices {notes}")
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
