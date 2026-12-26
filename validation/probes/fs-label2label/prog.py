# SPDX-License-Identifier: Apache-2.0
"""mri_label2label as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mri_label2label``, run by name through
the oracle-output cache at one thread, ``SUBJECTS_DIR=sd``) on the golden cases' inputs (written by
the port's example ``fs_label2label_golden``: a subjects folder of two tessellated balls, labels,
transforms, a segmentation), hashed as ``tests/mri_label2label_golden.rs`` hashes the port's run;
prints the value to record. Each case runs in a copy of the inputs of its own; every file of the
copy is an input of the cache's key. ``--compare <larmorx-freesurfer>`` also runs the port
(``reproduce``) on each case and prints the cases whose text or files differ.

The recorded steps (recon-all's 74 calls per head) are replayed with the replay tool
(``python -m larmorx_validation freesurfer-replay run <run> <step> --command <wrapper>``); their speed
with ``validation/probes/fs-speed/time_steps.py``. Nothing here sets ``DIAG`` or a diagnostic level
(no case passes ``--Gdiag_no``).

    python -P validation/probes/fs-label2label/prog.py --golden [--compare <larmorx-freesurfer>]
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

PROGRAM = "mri_label2label"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_label2label_golden"


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_label2label_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def official(args: list[str], env: dict[str, str], d: Path, runner: str,
             inputs: list[Path] | None = None, never: str = ""):  # fmt: skip
    if refused(args, env):
        raise SystemExit(f"{refused(args, env)}: {REFUSED}")
    own = sorted(p for p in d.rglob("*") if p.is_file())
    return oracle_cache.run(
        [PROGRAM, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=POLICY.but_never(never),
        timeout=3600,
        runner=runner,
        inputs=sorted(set(own) | set(inputs or [])),
    )


def masked(root: Path, tag: str, out: str, err: str) -> str:
    (root / f"{tag}.out").write_text(out, encoding="utf-8")
    (root / f"{tag}.err").write_text(err, encoding="utf-8")
    return subprocess.run(
        [EXAMPLE, "mask", root / f"{tag}.out", root / f"{tag}.err"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout


def digest(p: Path) -> str:
    return subprocess.run(
        [EXAMPLE, "digest", p], check=True, capture_output=True, text=True
    ).stdout.strip()


def golden(ws: Path, env: dict[str, str], port: Path | None) -> int:
    root = ws / "oracles" / "inputs" / "fs-label2label-prog" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([EXAMPLE, "inputs", root / "in"], check=True)
    lines = subprocess.run([EXAMPLE, "cases"], check=True, capture_output=True, text=True).stdout
    h = hashlib.sha256()
    differ = 0
    for line in lines.splitlines():
        k, args, outs = line.split("\t")
        if refused(args.split(), env):
            print(f"case {k}: {REFUSED}", flush=True)
            continue
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = official(args.split(), dict(env), d, "fs-label2label-prog-golden")
        text = masked(root, f"case-{k}", done.stdout, done.stderr).rstrip("\n")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        files = {name: digest(d / name) for name in outs.split()}
        for name, dg in files.items():
            h.update(f"{name} {dg}\n".encode())
        line_out = f"case {k}: exit {status(done.returncode)}"
        if port is not None:
            p = root / f"port-{k}"
            shutil.copytree(root / "in", p)
            e = dict(env)
            q = subprocess.run(
                [str(port), "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
                 PROGRAM, *args.split()],
                env=e, cwd=p, capture_output=True, text=True, timeout=3600, check=False,
            )  # fmt: skip
            ptext = masked(root, f"port-{k}", q.stdout, q.stderr).rstrip("\n")
            pfiles = {name: digest(p / name) for name in outs.split()}
            same = (status(q.returncode), ptext, pfiles) == (status(done.returncode), text, files)
            differ += not same
            line_out += "" if same else f"  DIFF (port exit {status(q.returncode)})"
            if not same:
                (root / f"diff-{k}.txt").write_text(
                    f"OFFICIAL\n{text}\n{files}\nPORT\n{ptext}\n{pfiles}\n", encoding="utf-8"
                )
            shutil.rmtree(p)
        print(line_out, flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    if port is not None:
        print(f"COMPARE {differ} cases differ")
    return 0


EXTRA_RUN = "ds000005-sub-01-classic"


def extra(ws: Path, env: dict[str, str], port: Path) -> int:
    """The paths the golden inputs cannot hold, on a recorded head (``ds000005-sub-01-classic``,
    its subjects folder read in place, FreeSurfer's own home): a source mask of a real overlay
    and of the thickness as a paint file, the icosahedron of order 7, ``--direct`` of the head's
    ``lh.aparc.annot`` onto ``fsaverage``, ``--baryfill`` of a real label (and of a label with a
    point at vertex -1: FS-1502's abort on a large surface), a path file of a real label; each
    the official program against the port (``reproduce``; the default's outputs printed beside).
    Then FS-1492: a path of -2 points, the official program twice, uncached (its line number
    changes from run to run)."""
    sd = ws / "oracles" / "freesurfer-8.2.0" / "runs" / EXTRA_RUN / "subjects"
    s = sd / "sub-01"
    root = ws / "oracles" / "inputs" / "fs-label2label-prog" / "extra"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    lab = s / "label" / "lh.BA1_exvivo.label"
    lines = lab.read_text(encoding="utf-8").splitlines()
    pts = [ln.split() for ln in lines[2:]]
    (root / "in" / "neg.label").write_text(
        f"{lines[0]}\n2\n{' '.join(pts[0])}\n-1 {' '.join(pts[1][1:])}\n", encoding="utf-8"
    )
    body = "".join(f"{p[1]} {p[2]} {p[3]} {p[0]}\n" for p in pts)
    (root / "in" / "ba1.path").write_text(
        f"# Path file\nVERSION 2\nBEGINPATH\nNUMPOINTS {len(pts)}\n{body}ENDPATH\n",
        encoding="utf-8",
    )
    (root / "in" / "neg.path").write_text(
        "# Path file\nVERSION 2\nBEGINPATH\nNUMPOINTS -2\nENDPATH\n", encoding="utf-8"
    )
    fsa = sd / "fsaverage" / "surf"
    m = f"--srcsubject sub-01 --srclabel {lab} --trgsubject fsaverage --hemi lh --regmethod surface"
    ico = f"--srcsubject sub-01 --srclabel {lab} --trgsubject ico --trgicoorder 7 --hemi lh --regmethod surface"
    reads = [s / "surf" / "lh.sphere.reg", s / "surf" / "lh.white", fsa / "lh.white",
             fsa / "lh.sphere.reg", lab]  # fmt: skip
    cases = [
        (f"{m} --trglabel ./x1.label --srcmask {s}/surf/lh.w-g.pct.mgh 20 mgh", ["./x1.label"],
         [s / "surf" / "lh.w-g.pct.mgh"]),
        (f"{m} --trglabel ./x2.label --srcmask {s}/surf/lh.thickness 2.5 paint --srcmasksign pos",
         ["./x2.label"], [s / "surf" / "lh.thickness"]),
        (f"{ico} --trglabel ./x3.label", ["./x3.label"], []),
        (f"{m} --trglabel x.label --direct {s}/label/lh.aparc.annot ./x4.annot", ["x4.annot"],
         [s / "label" / "lh.aparc.annot"]),
        (f"--baryfill {s}/surf/lh.white {lab} 0.1 ./x5.label", ["./x5.label"], []),
        (f"--baryfill {s}/surf/lh.white neg.label 0.1 ./x6.label", ["./x6.label"], []),
        ("--srcsubject sub-01 --srclabel ba1.path --trgsubject fsaverage --hemi lh --regmethod surface --trglabel x7.path --usepathfiles",
         ["x7.path"], []),
    ]  # fmt: skip
    e = dict(env)
    e["SUBJECTS_DIR"] = str(sd)
    e["FREESURFER_HOME"] = str(ws / FS_HOME)
    failed = 0
    for k, (args, outs, more) in enumerate(cases):
        got = {}
        for side in ("official", "reproduce", "fix"):
            d = root / f"{side}-{k}"
            shutil.copytree(root / "in", d)
            if side == "official":
                done = official(args.split(), dict(e), d, "fs-label2label-prog-extra",
                                inputs=reads + more)  # fmt: skip
                rc, so, se = status(done.returncode), done.stdout, done.stderr
            else:
                q = subprocess.run(
                    [str(port), "--n-threads", "1", "--upstream-defects", side, "freesurfer",
                     PROGRAM, *args.split()],
                    env=dict(e), cwd=d, capture_output=True, text=True, timeout=3600, check=False,
                )  # fmt: skip
                rc, so, se = status(q.returncode), q.stdout, q.stderr
            got[side] = (rc, masked(root, f"{side}-{k}", so, se),
                         {n: digest(d / n) for n in outs})  # fmt: skip
        same = got["official"] == got["reproduce"]
        failed += not same
        if not same:
            (root / f"diff-{k}.txt").write_text(
                f"{got['official']}\n{got['reproduce']}\n", encoding="utf-8"
            )
        fix = "same" if got["fix"] == got["reproduce"] else f"differs (exit {got['fix'][0]})"
        print(
            f"x{k + 1}: official exit {got['official'][0]}: {'SAME' if same else 'DIFF'}; default {fix}",
            flush=True,
        )
    # FS-1492: two fresh official runs
    nums = []
    for k in range(2):
        d = root / f"neg-{k}"
        shutil.copytree(root / "in", d)
        done = official(["--srcsubject", "sub-01", "--srclabel", "neg.path", "--trgsubject", "fsaverage",
                         "--hemi", "lh", "--regmethod", "surface", "--trglabel", "o.path", "--usepathfiles"],
                        dict(e), d, "fs-label2label-prog-extra", never="FS-1492: a pointer's low bits printed")  # fmt: skip
        nums += [ln for ln in done.stderr.splitlines() if "line number" in ln]
    print(f"FS-1492: the official line numbers {nums}")
    print("EXTRA-PASS" if failed == 0 else f"EXTRA-FAIL ({failed})")
    return 0 if failed == 0 else 1


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--golden", action="store_true", help="the golden cases' official value")
    ap.add_argument("--compare", type=Path, help="the port's larmorx-freesurfer, case by case")
    ap.add_argument("--extra", type=Path, help="the real-head cases with this larmorx-freesurfer")
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / PROGRAM
    genv = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
            "OMP_NUM_THREADS": "1", "USER": "golden", "FS_DISABLE_LANG": "1"}  # fmt: skip
    genv.update(freesurfer_env())
    genv["SUBJECTS_DIR"] = "sd"
    # the cases' own FreeSurfer folder (the octahedron as the icosahedron of order 0); the
    # licence comes from FS_LICENSE
    genv["FREESURFER_HOME"] = "fshome"
    build(a.jobs)
    if a.extra:
        return extra(ws, genv, a.extra.resolve())
    if not a.golden:
        raise SystemExit("use --golden or --extra")
    return golden(ws, genv, a.compare.resolve() if a.compare else None)


if __name__ == "__main__":
    raise SystemExit(main())
