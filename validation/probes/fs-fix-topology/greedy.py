# SPDX-License-Identifier: Apache-2.0
"""mris_fix_topology's default (the greedy search, no ``-ga``) on the recorded heads: the official program
against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

recon-all calls ``mris_fix_topology`` with ``-ga``; the program's default (the greedy retessellation,
then with ``-add``, the default without ``-ga``, the long edges divided) runs on no recorded step.
For each step named, the subject directory before it is rebuilt (the replay tool's ``rebuild``), its
five inputs (``?h.qsphere.nofix``, ``?h.orig.nofix``, ``?h.inflated.nofix``, ``brain.mgz``,
``wm.mgz``) copied into a case folder of their own under
``<workspace>/oracles/inputs/fs-fix-topology-greedy/``, and the recorded command without ``-ga`` (kept with
``--ga``; ``--args`` added before the subject) run there (``-sdir .``) by the official program (through the
oracle-output cache, one thread) and by the port (``--upstream-defects reproduce``, and with
``--fix`` also its default, in copies). Prints per step the statuses, whether the masked streams
are the same and each output's digest equal (``fs_fix_topology_golden digest``: provenance aside),
and both times. No case sets a diagnostic level (``prog.safe``).

    python -P validation/probes/fs-fix-topology/greedy.py --port <larmorx-freesurfer> \\
        --step ds000005-sub-01-classic:0037 [--step ...] [--args "-noadd"] [--fix]
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import prog  # noqa: E402

FILES = ("qsphere.nofix", "orig.nofix", "inflated.nofix")


def rebuild(run: str, step: str, dest: Path) -> list[str]:
    """The subject directory before ``step`` in ``dest``; the step's command (its words)."""
    r = subprocess.run(
        [sys.executable, "-m", "larmorx_validation", "freesurfer-replay", "rebuild", run, step,
         str(dest)],
        check=True, capture_output=True, text=True,
    )  # fmt: skip
    return r.stdout.strip().splitlines()[-1].split()


def case_inputs(subjects: Path, subj: str, hemi: str, d: Path) -> None:
    (d / subj / "surf").mkdir(parents=True)
    (d / subj / "mri").mkdir(parents=True)
    for f in FILES:
        shutil.copy2(subjects / subj / "surf" / f"{hemi}.{f}", d / subj / "surf" / f"{hemi}.{f}")
    for f in ("brain.mgz", "wm.mgz"):
        shutil.copy2(subjects / subj / "mri" / f, d / subj / "mri" / f)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=Path, required=True, help="the port's larmorx-freesurfer")
    ap.add_argument("--step", action="append", required=True, help="<run>:<step>")
    ap.add_argument("--args", default="", help="options added before the subject")
    ap.add_argument("--fix", action="store_true", help="also the port's default mode")
    ap.add_argument("--ga", action="store_true", help="keep the recorded -ga (the genetic search)")
    ap.add_argument("--keep", action="store_true", help="keep the case folders")
    a = ap.parse_args(argv)
    ws = prog.workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / prog.FS_HOME / "bin" / prog.PROGRAM
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "FS_DISABLE_LANG": "1",
           "OMP_NUM_THREADS": "1", "USER": "golden"}  # fmt: skip
    env.update(prog.freesurfer_env())
    prog.build(8)
    tag = ("ga-" if a.ga else "") + ("-".join(w.lstrip("-") for w in a.args.split()) or "default")
    bad = 0
    for item in a.step:
        run, step = item.split(":")
        root = ws / "oracles" / "inputs" / "fs-fix-topology-greedy" / f"{run}-{step}-{tag}"
        if root.exists():
            shutil.rmtree(root)
        root.mkdir(parents=True)
        cmd = rebuild(run, step, root / "rebuilt")
        subjects = root / "rebuilt" / "subjects"
        subj, hemi = cmd[-2], cmd[-1]
        args = [w for w in cmd[1:-2] if a.ga or w != "-ga"]
        args = ["-sdir", ".", *args, *a.args.split(), subj, hemi]
        prog.safe(args)
        outs = [f"{subj}/surf/{hemi}.orig.premesh"] + [
            f"{subj}/surf/{hemi}.defect_{k}" for k in ("labels", "borders", "chull")
        ]
        d = root / "official"
        case_inputs(subjects, subj, hemi, d)
        t0 = time.monotonic()
        done = prog.official(args, dict(env), d, "fs-fix-topology-greedy")
        t_off = time.monotonic() - t0
        text = prog.masked(root, "official", done.stdout, done.stderr)
        digests = [prog.example("digest", d / n).strip() for n in outs]
        line = f"{run} {step} {hemi} [{' '.join(args[2:-2])}]: official exit {prog.status(done.returncode)}"
        modes = [("reproduce", "port")] + ([("fix", "fix")] if a.fix else [])
        for mode, name in modes:
            p = root / name
            case_inputs(subjects, subj, hemi, p)
            e = dict(env)
            t0 = time.monotonic()
            r = subprocess.run(
                [str(a.port), "--n-threads", "1", "--upstream-defects", mode, "freesurfer",
                 prog.PROGRAM, *args],
                env=e, cwd=p, capture_output=True, text=True, timeout=7200,
            )  # fmt: skip
            t_p = time.monotonic() - t0
            ptext = prog.masked(root, name, r.stdout, r.stderr)
            pd = [prog.example("digest", p / n).strip() for n in outs]
            same_out = [x == y for x, y in zip(pd, digests, strict=True)]
            same = prog.status(r.returncode) == prog.status(done.returncode) and ptext == text
            if mode == "reproduce":
                bad += not (same and all(same_out))
                line += (
                    f"; reproduce exit {prog.status(r.returncode)}, streams "
                    f"{'SAME' if same else 'DIFF'}, outputs "
                    + "".join("=" if s else "x" for s in same_out)
                )
            else:
                line += f"; fix exit {prog.status(r.returncode)}, outputs " + "".join(
                    "=" if s else "x" for s in same_out
                )
            line += f" ({t_p:.1f} s)"
        line += f"; official {t_off:.1f} s{' (cached)' if t_off < 1 else ''}"
        print(line, flush=True)
        if not a.keep:
            shutil.rmtree(root / "rebuilt")
            for name in ("official", "port", "fix"):
                if (root / name).exists():
                    shutil.rmtree(root / name)
    print("GREEDY-PASS" if bad == 0 else f"GREEDY-FAIL {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    os.environ.pop("FSLDIR", None)
    raise SystemExit(main())
