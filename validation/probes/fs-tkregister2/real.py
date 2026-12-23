# SPDX-License-Identifier: Apache-2.0
"""tkregister2_cmdl on real heads: the official program against the port, on the calls fMRIPrep's
``bbregister`` makes and those of FreeSurfer's other scripts.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each head is a recorded recon-all run (``oracles/freesurfer-8.2.0/runs/*-classic``: ``orig.mgz``,
``rawavg.mgz``, ``T1.mgz``, ``nu.mgz``, the transforms), its movable volume the BOLD reference of
fMRIPrep's run on the same subject (``oracles/fmriprep-25.2.6``; the anatomical ``rawavg.mgz`` for the
head without BOLD). A copy of the subject's files is made for every call (some write into it). The
registration ``bbregister`` would end with is the header one turned by a few degrees and moved by a
few millimetres (written here). The calls:

- ``header``, ``lta``, ``int``: ``bbregister``'s starts (``--init-header``, ``--init-rr``'s LTA, an
  intermediate volume); ``fslregout``, ``ltaout``: its last conversions (fMRIPrep: ``--ltaout``);
- ``conf2hires``, ``conf2hires-back``: between ``orig.mgz`` and ``rawavg.mgz``;
- ``fstal-reg``: ``reg-mni305.2mm``'s; ``fstal``: the talairach.xfm read and written back;
- ``gca``, ``gca-skull``: the atlas registrations (the atlas's name in the recorded transform, a path
  in the recording's container, set to this installation's).

The official program runs through the oracle-output cache at one thread; status, both streams and the
files written are compared byte for byte with ``reproduce``; ``fix`` is listed with its notices.

    python -P validation/probes/fs-tkregister2/real.py [--port <program>] [--json out.json] [--time N]
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

TEMPORARY = re.compile(r"/tmp\.[A-Za-z0-9]{6}")
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer",
                             volatile=(TEMPORARY.pattern,))  # fmt: skip
CALLS = {
    "header": "--s SUB --mov MOV --regheader --reg out.dat --noedit",
    "lta": "--mov MOV --s SUB --lta in.lta --reg out.dat",
    "int": "--s SUB --mov MOV --int RAWAVG in.dat --noedit --reg out.dat",
    "fslregout": "--mov MOV --reg reg.dat --noedit --fslregout out.mat",
    "ltaout": "--mov MOV --reg reg.dat --noedit --ltaout out.lta",
    "conf2hires": "--noedit --mov ORIG --targ RAWAVG --regheader --reg out.dat --ltaout out.lta",
    "conf2hires-back": "--noedit --mov RAWAVG --targ ORIG --regheader --reg out.dat --ltaout out.lta",
    "fstal-reg": "--fstal --reg out.dat --s SUB --xfmout out.xfm --noedit",
    "fstal": "--fstal --s SUB",
    "gca": "--gca SUB --reg out.dat --ltaout out.lta",
    "gca-skull": "--gca-skull SUB --reg out.dat",
}


def heads(ws: Path) -> list[tuple[str, Path, Path | None]]:
    """(name, the subject's folder, its BOLD reference)."""
    out = []
    for run in sorted((ws / "oracles" / "freesurfer-8.2.0" / "runs").glob("*-classic")):
        name = run.name.removesuffix("-classic")
        subject = next(p for p in (run / "subjects").iterdir() if p.name.startswith("sub-"))
        func = ws / "oracles" / "fmriprep-25.2.6" / f"{name}-noreconall" / "out"
        refs = sorted(func.rglob("*desc-hmc_boldref.nii.gz"))
        out.append((name, subject, refs[0] if refs else None))
    return out


def prepare(d: Path, subject: Path, mov: Path | None, home: Path) -> dict[str, str]:
    """The case's folder: the subject's files, the registrations; the words of the calls."""
    shutil.rmtree(d, ignore_errors=True)
    (d / "sub" / "mri" / "transforms").mkdir(parents=True)
    (d / "tmp").mkdir()
    mri = d / "sub" / "mri"
    for n in ("orig.mgz", "rawavg.mgz", "T1.mgz", "nu.mgz"):
        shutil.copy(subject / "mri" / n, mri / n)
    for n in ("talairach.xfm", "talairach.lta", "talairach_with_skull.lta"):
        text = (subject / "mri" / "transforms" / n).read_text(encoding="utf-8")
        text = re.sub(r"filename = \S*/average/", f"filename = {home}/average/", text)
        (mri / "transforms" / n).write_text(text, encoding="utf-8")
    movable = mri / "rawavg.mgz"
    if mov is not None:
        movable = d / "mov.nii.gz"
        shutil.copy(mov, movable)
    # turned by 3 degrees about the first axis and 2 about the third, moved by (1.5, -2.25, 3.75)
    rows = ((0.99939083, -0.03489950, 0.0, 1.5), (0.03485167, 0.99802119, -0.05233596, -2.25),
            (0.00182650, 0.05230408, 0.99862953, 3.75))  # fmt: skip
    text = "".join(" ".join(f"{v:.8f}" for v in r) + "\n" for r in rows)
    reg = f"sub\n3.0\n3.0\n0.15\n{text}0 0 0 1\nround\n"
    for n in ("reg.dat", "in.dat"):
        (d / n).write_text(reg, encoding="utf-8")
    return {"SUB": "sub", "MOV": str(movable.relative_to(d)), "ORIG": "sub/mri/orig.mgz",
            "RAWAVG": "sub/mri/rawavg.mgz"}  # fmt: skip


def snapshot(d: Path) -> dict[str, bytes]:
    names = (p for p in sorted(d.rglob("*")) if p.is_file())
    return {str(p.relative_to(d)): p.read_bytes() for p in names}


def result(rc: int | None, out: str, err: str, before: dict, d: Path) -> dict:
    def m(s: str) -> str:
        return TEMPORARY.sub("/tmp.<T>", s)

    files = {k: v for k, v in snapshot(d).items() if before.get(k) != v}
    return {"status": rc, "out": m(out), "err": m(err),
            "files": {m("/" + k): v for k, v in files.items()}}  # fmt: skip


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    default = REPO / "crates-nc" / "target" / "release" / "larmorx-nc-tkregister2"
    ap.add_argument("--port", type=Path, default=default)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--time", type=int, default=0, help="N timed rounds of ltaout and header")
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    home = ws / FS_HOME
    exe = home / "bin" / "tkregister2_cmdl"
    root = ws / "oracles" / "inputs" / "fs-tkregister2" / "real"
    base = {"LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1",
            "USER": "larmorx", "TZ": "UTC0", "FSLOUTPUTTYPE": "NIFTI_GZ",
            "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
            **freesurfer_env(), "PATH": f"{exe.parent}:/usr/bin:/bin"}  # fmt: skip
    rows = []
    bad = 0
    for name, subject, mov in heads(ws):
        d = root / name
        for call, text in CALLS.items():
            answers = {}
            for who in ("official", "reproduce", "fix"):
                words = prepare(d, subject, mov, home)
                env = {**base, "SUBJECTS_DIR": str(d), "FS_TMPDIR": str(d / "tmp")}
                if call == "lta":
                    # the LTA mri_robust_register would give: the same registration, by the
                    # official program
                    make = [words.get(w, w) for w in CALLS["ltaout"].split()]
                    oracle_cache.run([exe.name, *make], env=env, cwd=d, outputs=[d], policy=POLICY,
                                     timeout=600, runner="fs-tkregister2-real",
                                     inputs=[d / k for k in snapshot(d)])  # fmt: skip
                    (d / "out.lta").rename(d / "in.lta")
                args = [words.get(w, w) for w in text.split()]
                before = snapshot(d)
                if who == "official":
                    # the subject's files are named by SUBJECTS_DIR only: part of the key all the same
                    r = oracle_cache.run([exe.name, *args], env=env, cwd=d, outputs=[d],
                                         policy=POLICY, timeout=600, runner="fs-tkregister2-real",
                                         inputs=[d / k for k in before])  # fmt: skip
                    answers[who] = result(r.returncode, r.stdout, r.stderr, before, d)
                else:
                    cmd = [str(a.port), "--upstream-defects", who, "freesurfer", exe.name, *args]
                    p = subprocess.run(cmd, env=env, cwd=d, capture_output=True, text=True,
                                       stdin=subprocess.DEVNULL, timeout=600)  # fmt: skip
                    err = p.stderr.splitlines(keepends=True)
                    notes = [x for x in err if x.startswith("larmorx")]
                    own = "".join(x for x in err if not x.startswith("larmorx"))
                    answers[who] = result(p.returncode, p.stdout, own, before, d)
                    answers[who]["notes"] = sorted({m for x in notes for m in
                                                    re.findall(r"\b[A-Z]+-\d+\b", x)})  # fmt: skip
            o, r, f = (answers[w] for w in ("official", "reproduce", "fix"))
            keys = ("status", "out", "err", "files")
            same = all(o[k] == r[k] for k in keys)
            fixed = [k for k in keys if o[k] != f[k]]
            bad += not same
            rows.append({"head": name, "call": call, "status": o["status"], "reproduce": same,
                         "fix_differs_in": fixed, "fix_status": f["status"], "fix_notes": f["notes"],
                         "files": sorted(o["files"])})  # fmt: skip
            print(f"{'SAME' if same else 'DIFFERS'} {name} {call}: status {o['status']}, fix "
                  f"{'the same' if not fixed else 'differs in ' + ', '.join(fixed)} {f['notes']}")  # fmt: skip
            if not same:
                for k in keys:
                    if o[k] != r[k]:
                        print(f"    {k}: {str(o[k])[-300:]!r}\n    port: {str(r[k])[-300:]!r}")
    times: dict[str, dict[str, list[float]]] = {}
    if a.time:
        name, subject, mov = heads(ws)[0]
        d = root / name
        for call in ("header", "ltaout"):
            t = times.setdefault(call, {"official": [], "port": []})
            for _ in range(a.time):
                for who, head in (("official", [str(exe)]),
                                  ("port", [str(a.port), "freesurfer", exe.name])):  # fmt: skip
                    words = prepare(d, subject, mov, home)
                    env = {**base, "SUBJECTS_DIR": str(d), "FS_TMPDIR": str(d / "tmp")}
                    args = [words.get(w, w) for w in CALLS[call].split()]
                    t0 = time.perf_counter()
                    subprocess.run([*head, *args], env=env, cwd=d, capture_output=True, check=True)
                    t[who].append(time.perf_counter() - t0)
            for who, v in t.items():
                print(f"{call} {who}: median {sorted(v)[len(v) // 2] * 1000:.1f} ms of {len(v)}")
    shutil.rmtree(root, ignore_errors=True)
    print(f"REAL {len(rows) - bad} of {len(rows)} SAME; load {os.getloadavg()[0]:.0f}")
    if a.json:
        doc = {"calls": rows, "times_s": times, "load": os.getloadavg()}
        a.json.write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
