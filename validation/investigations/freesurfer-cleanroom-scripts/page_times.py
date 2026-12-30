# SPDX-License-Identifier: Apache-2.0
"""Times for the evidence pages of recon-all's scripts: FreeSurfer's script and the clean room in turns, whole programs, the least of the
rounds, at 1, 4 and 8 threads; written to ``page_times.json``, which the pages' speed charts read.

LARMORX_WORKSPACE=<workspace> python -P page_times.py <candidate> <scratch folder> [--rounds 3] [--threads 1 4 8] [--only <program>] [--quiet]

``<candidate>``: a program that runs the clean rooms (``target/release/larmorx``). recon-all's calls run on their steps' folders, rebuilt in the
scratch folder (``freesurfer-replay rebuild``), the others on copies of a recorded head's files: the recordings are only read. ``rca-surfreg``, five to
twelve minutes in FreeSurfer, is not run here: its times are those of ``../freesurfer-recon-all-times`` (a quiet machine). ``--quiet``: nothing else
runs (the page then says so); times beside other work are first estimates."""

from __future__ import annotations

import argparse
import csv
import datetime
import json
import os
import shutil
import subprocess
import time
from pathlib import Path

from larmorx_validation.evidence.freesurfer_step import recording
from larmorx_validation.freesurfer import replay
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_fslregister import reference
from larmorx_validation.parity.freesurfer_longitudinal import begun_from
from larmorx_validation.parity.freesurfer_words import refuse

HERE = Path(__file__).resolve().parent
RUNS = Path(os.environ["LARMORX_WORKSPACE"]) / "oracles/freesurfer-8.2.0/runs"
ADULT, LONG = "ds000005-sub-01-classic", "ds000114-sub-01-classic-long"
WHOLE = HERE.parent / "freesurfer-recon-all-times/ds000005-sub-01.csv"
#: recon-all's own calls: the script, what it is, the step.
STEPS = (
    ("label-cortex", "a hemisphere", "label-cortex:1"),
    ("pctsurfcon", "a hemisphere", "pctsurfcon:1"),
    ("vertexvol", "a hemisphere", "vertexvol:1"),
    ("seg2cc", "a head", "seg2cc:1"),
    ("defect2seg", "a head", "defect2seg:1"),
)
#: Calls that recon-all does not make on that head, in a folder with copies of its files.
CALLS = (
    ("mergeseg", "a second volume as one label", "--src aseg.mgz --merge surface.defects.mgz --segid 999 --o marked.mgz"),
    ("make_upright", "a head", "norm.mgz upright.mgz upright.lta"),
    ("fslregister", "a BOLD image, 6 parameters", "--s sub-01 --mov bold.nii.gz --reg six.dat"),
    ("fslregister", "a BOLD image, 12 parameters", "--s sub-01 --mov bold.nii.gz --reg twelve.dat --dof 12"),
)  # fmt: skip


def seconds(argv: list[str], cwd: Path, env: dict[str, str], threads: int) -> tuple[float, int]:
    began = time.perf_counter()
    done = subprocess.run(argv, cwd=cwd, env={**env, "OMP_NUM_THREADS": str(threads), "FS_OMP_NUM_THREADS": str(threads)}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)  # fmt: skip
    return time.perf_counter() - began, done.returncode


def files(folder: Path) -> dict[Path, bytes]:
    return {p: p.read_bytes() for at, _, names in os.walk(folder) for p in (Path(at) / n for n in names) if not p.is_symlink()}  # fmt: skip


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("candidate", type=os.path.abspath)
    ap.add_argument("scratch", type=Path)
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--threads", type=int, nargs="*", default=[1, 4, 8])
    ap.add_argument("--only", default="")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()
    out = HERE / "page_times.json"
    args.scratch.mkdir(parents=True, exist_ok=True)
    root = freesurfer_env()["FREESURFER_HOME"]
    home = {"PATH": f"{root}/bin:/usr/bin:/bin", "LC_ALL": "C", **freesurfer_env()}
    data = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {"calls": []}
    load = [os.getloadavg()[0]]

    def keep(row: dict) -> None:
        """A call's times into the file at once, in the place of those it had."""
        same = [k for k, c in enumerate(data["calls"]) if (c["program"], c["label"]) == (row["program"], row["label"])]  # fmt: skip
        if same:
            data["calls"][same[0]] = row
        else:
            data["calls"].append(row)
        loads = [*load, *([float(x) for x in data["load"].split(" to ")] if args.only and "load" in data else [])]  # fmt: skip
        data.update({"date": datetime.date.today().isoformat(), "rounds": args.rounds, "quiet": args.quiet, "load": f"{min(loads):.0f} to {max(loads):.0f}", "threads": args.threads})  # fmt: skip
        out.write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")

    def timed(name: str, label: str, words: list[str], cwd: Path, env: dict[str, str], folder: Path) -> None:  # fmt: skip
        refuse(words, env)
        row: dict = {"program": name, "label": label, "seconds": {}}
        before = files(folder)

        def once(argv: list[str], n: int) -> float:
            """A run's time; the folder is what it was afterwards (a script leaves alone what is newer than what it is made from)."""
            took, status = seconds(argv, cwd, env, n)
            for p, held in files(folder).items():
                if p not in before:
                    p.unlink()
                elif held != before[p]:
                    p.write_bytes(before[p])
            if status:
                raise SystemExit(f"{name}, {label}: status {status}: {' '.join(argv)}")
            return took

        for n in args.threads:
            swapped = [str(n) if k and words[k - 1] == "--threads" else w for k, w in enumerate(words)]  # fmt: skip
            own = [args.candidate, "--n-threads", str(n), "--implementation", "clean-room", "freesurfer", name, *swapped]  # fmt: skip
            best = {"original": float("inf"), "clean-room": float("inf")}
            for _ in range(args.rounds):
                best["original"] = min(best["original"], once([f"{root}/bin/{name}", *swapped], n))
                best["clean-room"] = min(best["clean-room"], once(own, n))
            row["seconds"][str(n)] = {k: round(v, 3) for k, v in best.items()}
        load.append(os.getloadavg()[0])
        keep(row)
        print(name, label, row["seconds"], flush=True)

    if not args.only or args.only == "rca-surfreg":
        with WHOLE.open(encoding="utf-8") as f:
            own = next(r for r in csv.DictReader(f) if r["program"] == "rca-surfreg")
        keep({"program": "rca-surfreg", "label": "both hemispheres", "seconds": {n: {"original": float(own[f"freesurfer_{n}_s"]), "clean-room": float(own[f"clean_room_{n}_s"])} for n in ("1", "4", "8")}})  # fmt: skip
    for name, label, step in STEPS:
        if args.only and name != args.only:
            continue
        where = args.scratch / "step"
        shutil.rmtree(where, ignore_errors=True)
        rec = recording(ADULT)
        rb = replay.rebuild(rec, rec.select(step), where, threads=4)
        env = {**home, **{k: str(v) for k, v in rb.env.items()}}
        timed(name, label, [str(a) for a in rb.argv[1:]], Path(rb.cwd), env, where)
        shutil.rmtree(where)
    folder = args.scratch / "calls"
    shutil.rmtree(folder, ignore_errors=True)
    head = RUNS / ADULT / "subjects/sub-01/mri"
    (folder / "sub-01/mri").mkdir(parents=True)
    for name in ("aseg", "surface.defects", "norm"):
        shutil.copyfile(head / f"{name}.mgz", folder / f"{name}.mgz")
    shutil.copyfile(head / "brainmask.mgz", folder / "sub-01/mri/brainmask.mgz")
    shutil.copyfile(reference(), folder / "bold.nii.gz")
    for name, label, words in CALLS:
        if not args.only or name == args.only:
            timed(name, label, words.split(), folder, {**home, "SUBJECTS_DIR": str(folder)}, folder)
    shutil.rmtree(folder)
    if not args.only or args.only == "rca-long-tp-init":
        kept = next(p for p in (RUNS / LONG / "subjects").iterdir() if ".long." in p.name)
        begun_from(kept, folder)
        words = ["-long", *kept.name.split(".long."), "-s", kept.name]
        timed("rca-long-tp-init", "a session begun from its template", words, folder, {**home, "SUBJECTS_DIR": str(folder)}, folder)  # fmt: skip
        shutil.rmtree(folder)


if __name__ == "__main__":
    main()
