# SPDX-License-Identifier: Apache-2.0
"""The classic stream's small programs: FreeSurfer 8.2.0's against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replicas).

``talairach_afd``, ``mri_matrix_multiply``, ``fs_temp_dir``, ``avi2talxfm`` (a tcsh script) and
``extract_talairach_avi_QA.awk`` (the system's ``awk`` in the C locale): each case in a folder of its
own with the inputs it names (the recorded heads' Talairach transforms, logs and voxel-to-voxel
files, small matrix files made here), the official program (through the oracle-output cache where its
answer is the same every run) in one, the port (``<larmorx-freesurfer> --upstream-defects <mode>
freesurfer <program>``) in another; compared: the exit status, both streams (the notices apart; the
folder's name masked; a temporary folder's random name masked) and every file left.

    python -P validation/probes/fs-classic-small/check.py <larmorx-freesurfer> [--only <case,...>]

``reproduce``: ``SAME`` or what differs; ``fix``: ``SAME``, or ``FIXED`` (different, with a notice).
``MEMORY``: the
official answer depends on memory it does not own. ``CHECK-PASS`` or ``CHECK-FAIL <n>``. Run it boxed.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
HEADS = [
    "ds000005-sub-01",
    "ds000228-sub-pixar008",
    "ds002422-sub-02",
    "ds004173-sub-603309",
    "ds005003-sub-RS001",
    "ds005454-sub-16",
]
V2V = "talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt"
LONG = "n" * 1010

AFD = "talairach_afd"
MUL = "mri_matrix_multiply"
TMP = "fs_temp_dir"
AVI = "avi2talxfm"
AWK = "extract_talairach_avi_QA.awk"

CASES: list[tuple[str, str, list[str]]] = [
    *[(f"afd-{h}", AFD, ["-T", "0.005", "-xfm", f"{h}.xfm"]) for h in HEADS],
    ("afd-verbose", AFD, ["-xfm", "ds000005-sub-01.xfm", "-V"]),
    ("afd-fail", AFD, ["-xfm", "odd.xfm"]),
    ("afd-fail-verbose", AFD, ["-xfm", "odd.xfm", "-v", "-threshold", "0.5"]),
    ("afd-folder", AFD, ["-xfm", "ds000005-sub-01.xfm", "-afd", "afd", "-V"]),
    ("afd-folder-nine", AFD, ["-xfm", "ds000005-sub-01.xfm", "-afd", "afd8"]),
    ("afd-folder-ten", AFD, ["-xfm", "ds000005-sub-01.xfm", "-afd", "afd10"]),
    ("afd-folder-cov", AFD, ["-xfm", "ds000005-sub-01.xfm", "-afd", "afdcov"]),
    ("afd-folder-probas", AFD, ["-xfm", "ds000005-sub-01.xfm", "-afd", "afdprob"]),
    ("afd-folder-none", AFD, ["-xfm", "ds000005-sub-01.xfm", "-afd", "nosuch"]),
    ("afd-subj", AFD, ["-subj", "subjects/one"]),
    ("afd-subjects-dir", AFD, ["-subj", "one"]),
    ("afd-both", AFD, ["-subj", "subjects/one", "-xfm", "odd.xfm"]),
    ("afd-missing", AFD, ["-xfm", "nosuch.xfm"]),
    ("afd-lta", AFD, ["-xfm", "one.lta"]),
    ("afd-bad", AFD, ["-xfm", "bad.xfm"]),
    ("afd-noargs", AFD, []),
    ("afd-help", AFD, ["--help"]),
    ("afd-h", AFD, ["-h"]),
    ("afd-version", AFD, ["--version"]),
    ("afd-version1", AFD, ["-version"]),
    ("afd-unknown", AFD, ["-z"]),
    ("afd-last-T", AFD, ["-xfm", "ds000005-sub-01.xfm", "-T"]),
    ("afd-last-xfm", AFD, ["-xfm"]),
    ("afd-long", AFD, ["-xfm", LONG]),
    ("afd-long-afd", AFD, ["-xfm", "ds000005-sub-01.xfm", "-afd", "a" * 985]),
    ("mul-dat", MUL, ["-im", "a.dat", "-im", "b.dat", "-om", "o.dat"]),
    ("mul-inverse", MUL, ["-v", "-im", "a.dat", "-iim", "b.dat", "-om", "o.dat", "-om", "o.xfm"]),
    ("mul-subject", MUL, ["-s", "bert", "-im", "a.reg", "-om", "o.dat"]),
    ("mul-xfm", MUL, ["-im", "a.xfm", "-om", "o.xfm"]),
    ("mul-xfm2", MUL, ["-im", "a.xfm", "-im", "b.xfm", "-om", "o.xfm"]),
    ("mul-xfm-inverse", MUL, ["-iim", "a.xfm", "-om", "o.xfm"]),
    ("mul-dat-xfm", MUL, ["-v", "-im", "a.dat", "-iim", "b.xfm", "-om", "o.xfm"]),
    ("mul-fsl", MUL, ["-v", "-fsl", "-im", "a.fsl", "-iim", "b.fsl", "-om", "o.fsl"]),
    ("mul-bin", MUL, ["-fsl", "-bin", "-im", "a.fsl", "-om", "o.fsl"]),
    ("mul-singular", MUL, ["-fsl", "-iim", "zero.fsl", "-om", "o.fsl"]),
    ("mul-empty", MUL, ["-fsl", "-im", "a.fsl", "-im", "empty.fsl", "-om", "o.fsl"]),
    ("mul-empty-first", MUL, ["-fsl", "-im", "empty.fsl", "-om", "o.fsl"]),
    ("mul-eof", MUL, ["-im", "nolinear.xfm", "-om", "o.xfm"]),
    ("mul-noregister", MUL, ["-im", "a.xfm", "-om", "o.dat"]),
    ("mul-out-type", MUL, ["-im", "a.dat", "-om", "o.txt"]),
    ("mul-mat", MUL, ["-v", "-im", "a.dat", "-im", "a.mat", "-om", "o.dat"]),
    ("mul-missing", MUL, ["-im", "nosuch.dat", "-om", "o.dat"]),
    ("mul-unwritable", MUL, ["-im", "a.dat", "-om", "nosuch/o.dat"]),
    ("mul-unknown", MUL, ["-z", "-im", "a.dat", "-om", "o.dat"]),
    ("mul-noargs", MUL, []),
    ("mul-noin", MUL, ["-om", "o.dat"]),
    ("mul-noout", MUL, ["-im", "a.dat"]),
    ("mul-last-im", MUL, ["-om", "o.dat", "-im"]),
    ("mul-last-om", MUL, ["-im", "a.dat", "-om", "o.dat", "-om"]),
    ("mul-last-s", MUL, ["-im", "a.dat", "-om", "o.dat", "-s"]),
    ("mul-version", MUL, ["--version"]),
    ("tmp-base", TMP, ["--base", "."]),
    ("tmp-b", TMP, ["-b", "sub"]),
    ("tmp-bad", TMP, ["--base", "nosuch"]),
    ("tmp-help", TMP, ["--help"]),
    ("tmp-unknown", TMP, ["--zz"]),
    ("tmp-short", TMP, ["--base"]),
    ("tmp-default", TMP, []),
    *[(f"avi-{h}", AVI, [f"{h}.mgz", "@FS@/average/mni305.cor.mgz", f"{h}.v2v", "o.xfm"])
      for h in HEADS],
    ("avi-again", AVI, ["ds000005-sub-01.mgz", "ds000005-sub-01.mgz", "ds000005-sub-01.v2v", "a.xfm"]),
    ("avi-noargs", AVI, []),
    ("avi-nov2v", AVI, ["ds000005-sub-01.mgz", "@FS@/average/mni305.cor.mgz", "nosuch.v2v", "o.xfm"]),
    ("avi-novolume", AVI, ["nosuch.mgz", "@FS@/average/mni305.cor.mgz", "ds000005-sub-01.v2v", "o.xfm"]),
    ("avi-nodir", AVI, ["ds000005-sub-01.mgz", "@FS@/average/mni305.cor.mgz", "ds000005-sub-01.v2v",
                        "nosuch/o.xfm"]),
    *[(f"awk-{h}", AWK, [f"{h}.log"]) for h in HEADS],
    ("awk-two", AWK, ["ds000005-sub-01.log", "ds000228-sub-pixar008.log"]),
    ("awk-nothing", AWK, ["a.dat"]),
]  # fmt: skip


#: What FreeSurfer prints or does there depends on what lies in memory before its arguments (FS-1676).
MEMORY = {"mul-singular", "mul-xfm-inverse"}


def status(code: int) -> int:
    return 128 - code if code < 0 else code


def make_inputs(ws: Path, d: Path) -> None:
    runs = ws / "oracles/freesurfer-8.2.0/runs"
    d.mkdir(parents=True)
    for h in HEADS:
        mri = next((runs / f"{h}-classic/subjects").glob("sub*/mri"))
        shutil.copyfile(mri / "transforms/talairach.xfm", d / f"{h}.xfm")
        shutil.copyfile(mri / "transforms/talairach_avi.log", d / f"{h}.log")
        shutil.copyfile(mri / "transforms" / V2V, d / f"{h}.v2v")
        shutil.copyfile(mri / "orig_nu.mgz", d / f"{h}.mgz")
    one = next((runs / "ds000005-sub-01-classic/subjects").glob("sub*/mri"))
    shutil.copyfile(one / "transforms/talairach.lta", d / "one.lta")
    sub = d / "subjects/one/mri/transforms"
    sub.mkdir(parents=True)
    shutil.copyfile(d / "ds002422-sub-02.xfm", sub / "talairach.xfm")
    (d / "sub").mkdir()
    (d / "sub" / "keep").write_text("", encoding="utf-8")
    text = (d / "ds000005-sub-01.xfm").read_text(encoding="utf-8")

    def xfm(name: str, rows: list[str]) -> None:
        head = "MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n"
        (d / name).write_text(head + "\n".join(rows) + ";\n", encoding="utf-8")

    xfm("odd.xfm", ["1.9 0.4 0.1 3", "-0.4 0.5 0.3 7", "0.2 0.3 1.6 -9"])
    xfm("a.xfm", ["1.02 0.01 -0.03 3.5", "-0.02 0.97 0.1 7.25", "0.04 -0.09 1.1 -9.125"])
    xfm("b.xfm", ["0.9 0.2 0.01 1", "-0.21 0.95 0.05 -2", "0.03 -0.04 1.05 4"])
    (d / "bad.xfm").write_text(text.split("Linear_Transform")[0], encoding="utf-8")
    (d / "nolinear.xfm").write_text("MNI Transform File\n", encoding="utf-8")

    def dat(name: str, m: list[str], extra: str = "one\n1.5\n2.25\n0.15\n") -> None:
        (d / name).write_text(extra + "\n".join(m) + "\n0 0 0 1\nround\n", encoding="utf-8")

    dat("a.dat", ["-1 0 0.001 3.25", "0 0.002 -1 -4.5", "0 1 0.003 10"])
    dat("b.dat", ["0.99 0.1 0 1", "-0.1 0.99 0.01 2", "0.002 -0.01 1 3"], "two\n1\n1\n0.2\n")
    shutil.copyfile(d / "a.dat", d / "a.reg")
    # a MATLAB file of version 4: one 4 x 4 matrix of doubles, column by column
    m = [0.5, 0.25, 0, 0, -0.25, 0.5, 0, 0, 0, 0, 2, 0, 4, -3, 1.5, 1]
    (d / "a.mat").write_bytes(struct.pack("<5i2s16d", 0, 4, 4, 0, 2, b"m\0", *m))
    (d / "a.fsl").write_text("0.8 0.6 0 5\n-0.6 0.8 0 6\n0 0 1 7\n0 0 0 1\n", encoding="utf-8")
    (d / "b.fsl").write_text("1.1 0 0.2 -5\n0 1 0 3\n-0.2 0 0.9 1\n0 0 0 1\n", encoding="utf-8")
    (d / "zero.fsl").write_text("1 1 0 0\n1 1 0 0\n0 0 1 0\n0 0 0 1\n", encoding="utf-8")
    (d / "empty.fsl").write_text("", encoding="utf-8")
    fsafd = ws / FS_HOME / "fsafd"
    names = ["TalairachingMean.adf", "TalairachingCovariance.adf", "TalairachingProbas.adf"]
    for name, change in (
        ("afd", {}),
        ("afd8", {0: lambda t: " ".join(t.rstrip().split(" ")[:-1])}),
        ("afd10", {0: lambda t: t + " 0.5\n"}),
        ("afdcov", {1: lambda t: t + "\n1.5\n"}),
        ("afdprob", {2: lambda t: t + "\n0.5\n"}),
    ):
        (d / name).mkdir()
        for k, f in enumerate(names):
            t = (fsafd / f).read_text(encoding="utf-8")
            (d / name / f).write_text(change[k](t) if k in change else t, encoding="utf-8")


def split_notices(text: str) -> tuple[str, list[str]]:
    keep, ids = [], set()
    for ln in text.splitlines(keepends=True):
        if ln.startswith("larmorx: "):
            m = re.search(r"defect ([A-Z]+-\d+)", ln)
            ids.add(m.group(1) if m else ln.strip())
        else:
            keep.append(ln)
    return "".join(keep), sorted(ids)


def mask(text: str, d: Path) -> str:
    return re.sub(r"tmp\.\w{6}\b", "tmp.XXXXXX", text.replace(str(d), "@DIR@"))


def files_of(d: Path, given: dict[str, bytes]) -> dict[str, bytes]:
    got = {}
    for p in sorted(d.rglob("*")):
        n = re.sub(r"tmp\.\w{6}\b", "tmp.XXXXXX", str(p.relative_to(d)))
        if p.is_dir():
            if "tmp.XXXXXX" in n:
                got[n + "/"] = b""
        elif given.get(n) != p.read_bytes():
            got[n] = p.read_bytes()
    return got


def golden(fs: Path, env: dict[str, str], ex: Path) -> int:
    """The golden cases (``tests/classic_small_golden.rs``) with FreeSurfer's programs: their text
    made by the port's example as the test makes the port's; prints the values to record."""

    def tool(*a: object) -> str:
        return subprocess.run([ex, *map(str, a)], check=True, capture_output=True, text=True).stdout

    text = ""
    with tempfile.TemporaryDirectory() as t:
        d = Path(t) / "in"
        d.mkdir()
        tool("inputs", d)
        for k, line in enumerate(tool("cases").splitlines()):
            prog, *args = [w for w in line.split("\t") if w]
            cmd = ["awk", "-f", str(fs / "bin" / prog)] if prog == AWK else [prog]
            p = subprocess.run(
                [*cmd, *args],
                env={**env, "FS_TMPDIR": "afd", "TMPDIR": "afd"},
                cwd=d,
                capture_output=True,
            )
            (Path(t) / "o").write_bytes(p.stdout)
            (Path(t) / "e").write_bytes(p.stderr)
            got = tool("text", d, status(p.returncode), Path(t) / "o", Path(t) / "e")
            text += f"case {k}\n{got}\n"
        port = {m: tool("run", d, m) for m in ("reproduce", "fix")}
    a, b = text.splitlines(), port["reproduce"].splitlines()
    for n, (x, y) in enumerate(zip(a, b, strict=False)):
        if x != y:
            print(f"DIFFERS at line {n}: {x!r} vs {y!r}")
    print(f"OFFICIAL_SHA256 {hashlib.sha256(text.encode()).hexdigest()}")
    print(f"FIX_SHA256 {hashlib.sha256(port['fix'].encode()).hexdigest()}")
    print("GOLDEN-PASS" if text == port["reproduce"] else "GOLDEN-FAIL")
    return 0 if text == port["reproduce"] else 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("port", help="<larmorx-freesurfer>, or with --golden <fs_classic_small_golden>")
    ap.add_argument("--golden", action="store_true")
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    fs = ws / FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    if a.golden:
        return golden(fs, env, Path(a.port).resolve())
    root = ws / "oracles/inputs/fs-classic-small/cases"
    if root.exists():
        shutil.rmtree(root)
    make_inputs(ws, root / "in")
    given = {
        str(p.relative_to(root / "in")): p.read_bytes()
        for p in (root / "in").rglob("*")
        if p.is_file()
    }
    recorded = {}
    for h in HEADS:
        mri = next(
            (ws / "oracles/freesurfer-8.2.0/runs" / f"{h}-classic/subjects").glob("sub*/mri")
        )
        recorded[f"avi-{h}"] = (mri / "transforms/talairach.auto.xfm").read_bytes()
    only = set(filter(None, a.only.split(",")))
    bad = 0
    for name, prog, words in CASES:
        if only and name not in only:
            continue
        args = [w.replace("@FS@", str(fs)) for w in words]
        got = {}
        for side in ("fs", "reproduce", "fix"):
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d, copy_function=os.link)
            e = dict(env)
            e["TMPDIR"] = str(d / "sub")
            if name == "afd-subjects-dir":
                e["SUBJECTS_DIR"] = str(d / "subjects")
            if side == "fs":
                cmd = ["awk", "-f", str(fs / "bin" / prog)] if prog == AWK else [prog]
                if prog in (AFD, MUL):
                    done = oracle_cache.run(
                        [*cmd, *args], env=e, cwd=d, outputs=[d], policy=POLICY, timeout=600,
                        runner="fs-classic-small", inputs=sorted(p for p in d.rglob("*") if p.is_file()),
                    )  # fmt: skip
                else:
                    done = subprocess.run([*cmd, *args], env=e, cwd=d, capture_output=True, text=True,
                                          errors="replace", timeout=600)  # fmt: skip
            else:
                done = subprocess.run(
                    [a.port, "--n-threads", "1", "--upstream-defects", side, "freesurfer", prog, *args],
                    env=e, cwd=d, capture_output=True, text=True, errors="replace", timeout=600,
                )  # fmt: skip
            err, notes = split_notices(done.stderr)
            got[side] = (status(done.returncode), mask(done.stdout, d), mask(err, d), notes,
                         files_of(d, given))  # fmt: skip
            shutil.rmtree(d)
        r0, o0, e0, _, f0 = got["fs"]
        for mode in ("reproduce", "fix"):
            r1, o1, e1, notes, f1 = got[mode]
            diffs = [] if r0 == r1 else [f"exit {r0} vs {r1}"]
            for tag, x, y in (("stdout", o0, o1), ("stderr", e0, e1)):
                if x != y:
                    xl, yl = x.splitlines(), y.splitlines()
                    n = next((i for i, (p, q) in enumerate(zip(xl, yl, strict=False)) if p != q),
                             min(len(xl), len(yl)))  # fmt: skip
                    diffs.append(f"{tag} line {n}: {xl[n : n + 1]} vs {yl[n : n + 1]}"[:300])
            if set(f0) != set(f1):
                diffs.append(f"files {sorted(f0)} vs {sorted(f1)}")
            diffs += [f"{k} differs" for k in sorted(set(f0) & set(f1)) if f0[k] != f1[k]]
            if name in recorded and f1.get("o.xfm") != recorded[name]:
                diffs.append("not recon-all's recorded talairach.auto.xfm")
            tail = f"exit {r0}, {len(f0)} files; notices {notes}"
            if not diffs:
                print(f"{name} [{mode}]: SAME ({tail})")
            elif name in MEMORY:
                print(f"{name} [{mode}]: MEMORY ({tail}): {'; '.join(diffs)}")
            elif mode == "fix" and notes:
                print(f"{name} [fix]: FIXED ({tail}): {'; '.join(diffs)}")
            else:
                bad += 1
                print(f"{name} [{mode}]: DIFFERS ({tail}): {'; '.join(diffs)}")
        sys.stdout.flush()
    shutil.rmtree(root)
    print("CHECK-PASS" if bad == 0 else f"CHECK-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
