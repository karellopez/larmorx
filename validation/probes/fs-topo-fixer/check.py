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

The subject ``ov`` (``make_overlap.py``: ``s``'s surface and sphere renumbered, the sphere folded so
that a defect lies inside a later one) reaches FreeSurfer's removal of overlapping defects (FS-1545);
its case runs the port also without ``reproduce`` and checks that the other defects are kept there.
Every case runs to its end (relay 76: the whole program); a case marked ``partial`` (none now) would
compare the port's streams up to a ``... is not ported yet (larmorx)`` stop.

    python -P validation/probes/fs-topo-fixer/check.py <larmorx-freesurfer> [--only <case,...>]
    python -P validation/probes/fs-topo-fixer/check.py <larmorx-freesurfer> --heads [--jobs N]

    python -P validation/probes/fs-topo-fixer/check.py <larmorx-freesurfer> --golden <inputs>

``--golden`` (relay 76): the golden cases of ``tests/mris_topo_fixer_golden.rs`` (``GOLDEN``'s first two;
the third, ``-minimal -asc -int -errors`` for defect 1, only here) on their
inputs (written by that test's ``print_digests`` with ``LARMORX_TOPO_FIXER_GOLDEN_DIR=<inputs>``):
the official program against the port with ``reproduce``, compared as the cases are.
``--heads`` (relay 76): recon-all's call (``RECON``) on the six heads' recorded ``orig.nofix`` of both
hemispheres (the classic stream's, with its ``qsphere.nofix``, ``brain.mgz`` and ``wm.mgz``), one subject
folder per head and hemisphere, ``N`` cases at once (default 3), the port with ``reproduce`` and as it
is by default (``(fix)``: the same files are expected, as no head reaches a corrected defect).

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

POLICY = oracle_cache.Policy(
    threads=1,
    family="freesurfer",
    formats="freesurfer",
    volatile=(r"topology fixing took [0-9.]+ minutes",),
)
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

# the sphere's vertex the overlap subject is folded round (67 degrees from every defect of ``s``)
OVERLAP_CENTRE = 27160
# the port's stop after the defects' identification
STOP = "is not ported yet (larmorx)"

# (name, arguments, partial[, extra environment]); "<unset>" removes a variable
CASES = [
    ("recon", [*RECON, "s", "lh"], False),
    ("overlap", [*RECON, "ov", "lh"], False),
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
    (re.compile(r"/golden/(case\d+)-(?:fs|port)/"), r"/golden/\1-X/"),
    (re.compile(r"/heads/([^/\s]+)/(?:fs|port|fix)/"), r"/heads/\1/X/"),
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


def port_part(text: str) -> str:
    """The port's standard error before its stop (and the error lines printed with it)."""
    lines = text.splitlines(keepends=True)
    k = next((i for i, ln in enumerate(lines) if STOP in ln), len(lines))
    while k > 0 and lines[k - 1].startswith("error: "):
        k -= 1
    return "".join(lines[:k])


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
    for sub in ("s/surf", "s/mri", "e2/surf", "x/surf", "ov/surf", "ov/mri"):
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
    subprocess.run(
        [sys.executable, "-P", str(HERE / "make_overlap.py"), str(run / "surf" / "lh.orig.nofix"),
         str(run / "surf" / "lh.qsphere.nofix"), str(OVERLAP_CENTRE),
         str(src / "ov" / "surf" / "lh.orig.nofix"), str(src / "ov" / "surf" / "lh.qsphere")],
        check=True, capture_output=True,
    )  # fmt: skip
    for v in ("brain.mgz", "wm.mgz"):
        shutil.copyfile(run / "mri" / v, src / "ov" / "mri" / v)
    return {str(p.relative_to(src)) for p in src.rglob("*") if p.is_file()}


def overlap_fixed(port: str, root: Path, env: dict[str, str], args: list[str]) -> int:
    """The overlap case without ``reproduce``: FS-1545 noted and the other defects kept (the
    surface's own and the ring's, which holds the removed one)."""
    import nibabel.freesurfer as nfs
    import numpy as np

    d = root / "overlap-port-fix"
    shutil.copytree(root / "in", d)
    p = subprocess.run(
        [port, "--n-threads", "1", "freesurfer", "mris_topo_fixer", *args],
        env={**env, "SUBJECTS_DIR": str(d)}, cwd=d, capture_output=True, text=True,
        errors="replace", timeout=7200,
    )  # fmt: skip
    c = nfs.read_morph_data(str(d / "ov" / "surf" / "lh.defects"))
    n = len(np.unique(c[c != 0]))
    ok = "FS-1545" in p.stderr and n > 1 and p.returncode == 0
    print(f"overlap (fix): {'CHECK' if ok else 'WRONG'}: {n} defects kept, FS-1545 noted: "
          f"{'FS-1545' in p.stderr}")  # fmt: skip
    return 0 if ok else 1


HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip


def compare(name: str, got: dict) -> int:
    """One case's two sides compared: prints the line, returns 1 when they differ."""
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
        print(f"{name}: DIFFERS: {'; '.join(diffs)}")
        for tag, x, y in (("stdout", o0, o1), ("stderr", e0, e1)):
            if x != y:
                xl, yl = x.splitlines(), y.splitlines()
                k = next(
                    (i for i, (p, q) in enumerate(zip(xl, yl, strict=False)) if p != q),
                    min(len(xl), len(yl)),
                )
                print(f"  {tag} first difference at line {k}: {xl[k : k + 1]} vs {yl[k : k + 1]}")
    else:
        ids = sorted({w for n in n1 for w in re.findall(r"\bFS-\d+\b", n)})
        print(f"{name}: SAME (exit {rc0}/{rc1}, {len(f1)} files); notices {ids}")
    sys.stdout.flush()
    return 1 if diffs else 0


def run_side(side: str, port: str, d: Path, args: list[str], env: dict[str, str], runner: str):
    """One side of a case in its folder (``fs``, ``port`` with ``reproduce``, ``fix`` the port as it
    is by default): (status, stdout, stderr)."""
    e = {**env, "SUBJECTS_DIR": str(d)}
    if side == "fs":
        inputs = sorted(p for p in d.rglob("*") if p.is_file())
        done = oracle_cache.run(["mris_topo_fixer", *args], env=e, cwd=d, outputs=[d],
                                policy=POLICY, timeout=7200, runner=runner, inputs=inputs)  # fmt: skip
        return status(done.returncode), done.stdout, done.stderr
    mode = "fix" if side == "fix" else "reproduce"
    p = subprocess.run(
        [port, "--n-threads", "1", "--upstream-defects", mode, "freesurfer",
         "mris_topo_fixer", *args],
        env=e, cwd=d, capture_output=True, text=True, errors="replace", timeout=7200,
    )  # fmt: skip
    return status(p.returncode), p.stdout, p.stderr


RECON_G = [*RECON[:-2], "-seed", "1234"]
GOLDEN = [
    [*RECON_G, "golden", "lh"],
    [*RECON_G, "-int", "-pct", "0", "golden", "lh"],
    ["-orig_name", "orig.nofix", "-out_name", "orig.premesh", "-minimal", "-asc", "-int", "-errors",
     "-seed", "7", "golden", "lh", "1"],
]  # fmt: skip


def golden(port: str, ws: Path, env: dict[str, str], inputs: Path) -> int:
    """The golden cases on their inputs (``--golden``)."""
    root = ws / "oracles" / "inputs" / "fs-topo-fixer" / "golden"
    if root.exists():
        shutil.rmtree(root)
    given = {str(p.relative_to(inputs)) for p in inputs.rglob("*") if p.is_file()}
    bad = 0
    for k, args in enumerate(GOLDEN):
        got = {}
        for side in ("fs", "port"):
            d = root / f"case{k}-{side}"
            shutil.copytree(inputs, d)
            rc, out, err = run_side(side, port, d, args, env, "fs-topo-fixer-golden")
            err, notes = split_notices(err)
            got[side] = (rc, mask(out), err, notes, files_of(d, given))
        bad += compare(f"golden case {k}", got)
    print("GOLDEN-PASS" if bad == 0 else f"GOLDEN-FAIL {bad}")
    return 0 if bad == 0 else 1


def heads(port: str, ws: Path, env: dict[str, str], jobs: int) -> int:
    """recon-all's call on the six heads, both hemispheres (``--heads``)."""
    from concurrent.futures import ThreadPoolExecutor

    root = ws / "oracles" / "inputs" / "fs-topo-fixer" / "heads"
    if root.exists():
        shutil.rmtree(root)
    cases = []
    for head in HEADS:
        sub = head.split("-", 1)[1]
        run = ws / "oracles" / "freesurfer-8.2.0" / "runs" / f"{head}-classic" / "subjects" / sub
        for hemi in ("lh", "rh"):
            src = root / f"{head}-{hemi}" / "in"
            (src / "s" / "surf").mkdir(parents=True)
            (src / "s" / "mri").mkdir(parents=True)
            shutil.copyfile(
                run / "surf" / f"{hemi}.orig.nofix", src / "s" / "surf" / f"{hemi}.orig.nofix"
            )
            shutil.copyfile(
                run / "surf" / f"{hemi}.qsphere.nofix", src / "s" / "surf" / f"{hemi}.qsphere"
            )
            for v in ("brain.mgz", "wm.mgz"):
                shutil.copyfile(run / "mri" / v, src / "s" / "mri" / v)
            given = {str(p.relative_to(src)) for p in src.rglob("*") if p.is_file()}
            cases.append((f"{head}-{hemi}", src, given, [*RECON, "s", hemi]))

    def one(case) -> tuple[str, dict]:
        name, src, given, args = case
        got = {}
        for side in ("fs", "port", "fix"):
            d = src.parent / side
            shutil.copytree(src, d)
            rc, out, err = run_side(side, port, d, args, env, "fs-topo-fixer-heads")
            err, notes = split_notices(err)
            got[side] = (rc, mask(out), err, notes, files_of(d, given))
        return name, got

    bad = 0
    with ThreadPoolExecutor(max_workers=jobs) as ex:
        for name, got in ex.map(one, cases):
            bad += compare(name, got)
            bad += compare(f"{name} (fix)", {"fs": got["fs"], "port": got["fix"]})
    print("HEADS-PASS" if bad == 0 else f"HEADS-FAIL {bad}")
    return 0 if bad == 0 else 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("port")
    ap.add_argument("--only", default="")
    ap.add_argument("--heads", action="store_true")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--golden", type=Path)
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
    if a.heads:
        return heads(a.port, ws, env, a.jobs)
    if a.golden:
        return golden(a.port, ws, env, a.golden)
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
        if name == "overlap":
            bad += overlap_fixed(a.port, root, env, args)
        (rc0, o0, e0, _, f0), (rc1, o1, e1, n1, f1) = got["fs"], got["port"]
        diffs = []
        if partial:
            # the port stops after the identification: its streams up to its stop must begin the
            # official program's; the files the port wrote
            e1 = port_part(e1)
            e0, o0 = e0[: len(e1)], o0[: len(o1)]
            f0 = {k: v for k, v in f0.items() if k in f1}
            if not f1:
                diffs.append("the port wrote no file")
            if STOP not in got["port"][2]:
                diffs.append("the port did not stop where expected")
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
