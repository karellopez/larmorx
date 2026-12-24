# SPDX-License-Identifier: Apache-2.0
"""A program's calls timed at equal thread counts: FreeSurfer 8.2.0's program and the port, alternately.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For programs whose calls no recording holds (``validation/probes/fs-speed/time_steps.py`` times recorded
steps). The inputs are the ``big`` folder of the program's open probe
(``validation/investigations/freesurfer-<program>-probe/compare.py``); the calls are :data:`CALLS`. Each call runs
``--rounds`` times per thread count, FreeSurfer first (``OMP_NUM_THREADS``), then the port (``--n-threads``), on the
wall clock; both must end alike. Writes the rows ``record.py`` reads.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-blackbox-golden/time_calls.py <program> \\
        --bin <larmorx-freesurfer> --threads 1 4 8 --rounds 3 --work <folder> --json <times.json>
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import shutil
import statistics
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

A = "--srcsubject sub-01 --trgsubject"
#: bbregister's two calls of mri_segreg, as fMRIPrep's settings make them.
B1 = "--subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --surf white --s sub-01 --gm-proj-frac 0.5"
B2 = ("--interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost out.mincost --dof 6 --nmax 36 --param out.param "
      "--surf white --brute -0.1 0.1 0.1 --cur-reg cur.dat --gm-proj-frac 0.5 --nsub 1 --gm-gt-wm 0.5 --initcost i.txt")  # fmt: skip
CALLS = {
    "bbregister": {
        "fMRIPrep's call": "--s sub-01 --mov bold.nii.gz --t2 --6 --reg b.dat --lta b.lta --initcost b.initcost --init-reg coreg.lta",
        "sMRIPrep's kind (mri_coreg first)": "--s sub-01 --mov bold.nii.gz --t2 --6 --reg b.dat --lta b.lta --init-coreg --gm-proj-abs 2 "
        "--wm-proj-abs 1",
    },
    "mri_segreg": {
        "bbregister's pass 1": f"--mov template.mgh --init-reg reg.dat --out-reg p1.dat {B1} --gm-gt-wm 0.5",
        "bbregister's pass 2": f"--mov template.mgh --init-reg reg.dat --out-reg out.dat {B2}",
        "bbregister's pass 2, 9 parameters": f"--mov template.mgh --init-reg reg.dat --out-reg out.dat {B2} --dof 9",
    },
    "mri_fwhm": {
        "bbregister's --fwhm": "--so --fwhm 5 --i bold.nii.gz --o o.nii.gz",
        "the smoothness in a mask": "--i bold.nii.gz --auto-mask .2 --sum s.txt --ar1red r.mgz",
        "to 9 mm": "--i bold.nii.gz --auto-mask .2 --to-fwhm 9 --to-fwhm-tol .05 --dat d.txt",
        "a median filter": "--so --median 3 --i mean.nii.gz --o m.nii.gz",
    },
    "mris_expand": {"sMRIPrep's call": "-thickness lh.white 0.5 lh.midthickness"},
    "mri_surf2surf": {
        "bbregister's RMS": "--reg reg.dat --reg-diff reg2.dat --sval-xyz white --rms rms.dat --s sub-01 --hemi lh",
        "thickness to ico 7": f"{A} ico --trgicoorder 7 --hemi lh --sval thickness --sfmt curv --tval out.mgh",
        "thickness smoothed by 10 mm": "--s sub-01 --hemi lh --sval thickness --sfmt curv --fwhm 10 --cortex --tval out.mgh",
        "annotation to fsaverage5": f"{A} fsaverage5 --hemi lh --sval-annot aparc.annot --tval ./out.annot",
    },
}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program", choices=sorted(CALLS))
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--threads", nargs="+", type=int, default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    probe = (
        REPO
        / f"validation/investigations/freesurfer-{a.program.replace('_', '-')}-probe/compare.py"
    )
    spec = importlib.util.spec_from_file_location("probe", probe)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if a.work.exists():
        shutil.rmtree(a.work)
    a.work.mkdir(parents=True)
    module.make_big(ws, a.work)
    rows = []
    for n in a.threads:
        env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".",
               "OMP_NUM_THREADS": str(n), "FS_OMP_NUM_THREADS": str(n), "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
        env.update(freesurfer_env())
        for name, words in CALLS[a.program].items():
            official = [a.program, *words.split()]
            port = [str(a.bin.resolve()), "--n-threads", str(n), "--upstream-defects", "reproduce", "freesurfer", *official]  # fmt: skip
            t: dict[str, list[float]] = {"freesurfer": [], "port": []}
            codes = set()
            for _ in range(a.rounds):
                for side, cmd in (("freesurfer", official), ("port", port)):
                    start = time.perf_counter()
                    p = subprocess.run(cmd, cwd=a.work, env=env, capture_output=True, check=False)
                    t[side].append(time.perf_counter() - start)
                    codes.add(p.returncode)
            rows.append(
                {"run": a.program, "step": name, "threads": n, **t, "exit_ok": codes == {0}}
            )
            med = {k: statistics.median(v) for k, v in t.items()}
            print(f"{name} t{n}: FreeSurfer {med['freesurfer']:.2f} s, port {med['port']:.2f} s"
                  f"{'' if codes == {0} else f' EXITS {codes}'}", flush=True)  # fmt: skip
    shutil.rmtree(a.work)
    a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    print("TIMES-END")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
