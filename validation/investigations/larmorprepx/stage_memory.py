# SPDX-License-Identifier: Apache-2.0
"""The peak memory of each stage of larmorprepx, and of fMRIPrep's programs on the same head.

    python -P stage_memory.py ours RUN FOLDER [--threads 4]
    python -P stage_memory.py runs RUN FOLDER [--threads 4] [--bold NAME ...]
    python -P stage_memory.py theirs RUN FOLDER [--threads 4] [--nodes denoise inu_n4 ...]

``ours``: every stage of the anatomy in a process of its own (its peak, Python included). ``runs``: the same for the
functional runs, on fMRIPrep's anatomy and field map, beside what ``functional.memory`` expects. ``theirs``: the command
fMRIPrep recorded for a node, run again on the recorded inputs by the oracles' builds of ANTs and FSL.
"""

import argparse
import os
import pickle
import shlex
import sys
import time
from pathlib import Path

from larmorx_validation.prep import series_steps, steps
from larmorx_validation.prep.record import Recorded

from larmorx.io import read_header
from larmorx.pipelines.larmorprepx import anatomy, functional
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import parse_space
from larmorx.pipelines.larmorprepx.work import Work

WORKSPACE = Path(os.environ["WS"])
NODES = {
    "denoise": "anat_fit_wf/anat_template_wf/denoise",
    "inu_n4": "anat_fit_wf/brain_extraction_wf/inu_n4",
    "atropos": "anat_fit_wf/brain_extraction_wf/atropos_wf/01_atropos",
    "inu_n4_final": "anat_fit_wf/brain_extraction_wf/atropos_wf/inu_n4_final",
    "fast": "anat_fit_wf/fast",
    "registration": "anat_fit_wf/register_template_wf/_template_*/registration",
}


def measured(words: list, cwd: Path, env: dict) -> tuple[float, float]:
    """A program's seconds and peak memory (GB)."""
    start = time.perf_counter()
    with open(os.devnull, "wb") as null:
        pid = os.fork()
        if pid == 0:
            os.chdir(cwd)
            os.dup2(null.fileno(), 1)
            os.execvpe(str(words[0]), [str(w) for w in words], env)
        _, status, usage = os.wait4(pid, 0)
    if status:
        raise SystemExit(f"{words[0]} ended with status {status}")
    return time.perf_counter() - start, usage.ru_maxrss * 1024 / 1e9


class Apart(Work):
    """Every stage in a process of its own."""

    def run(self, function, *args, **kwargs):
        call = self.folder.with_suffix(".call")
        call.parent.mkdir(parents=True, exist_ok=True)
        call.write_bytes(pickle.dumps((self.folder, function, args, kwargs)))
        seconds, peak = measured(
            [sys.executable, "-P", __file__, "stage", str(call)], Path.cwd(), dict(os.environ)
        )
        print(f"| {function.stage_name} | {peak:.2f} | {seconds:.0f} |", flush=True)
        return super().run(function, *args, **kwargs)


def ours(run: Recorded, folder: Path, threads: int) -> None:
    settings, space = Settings(n_threads=threads), parse_space(steps.SPACE)
    templates, work = steps._templates(run), Apart(folder / "ours")
    made = anatomy.fit_anatomy(run.t1w, [space], templates, work, settings, lesion=run.lesion)
    work.run(
        anatomy.standard_volumes,
        made.brain.t1w,
        made.brain.mask,
        made.tissues,
        made.normalization(space).to_template,
        space,
        templates.head(space, 2).head,
        settings=settings,
    )


def runs(run: Recorded, folder: Path, threads: int, names: list[str]) -> None:
    settings, space = Settings(n_threads=threads), parse_space(steps.SPACE)
    templates, made = steps._templates(run), series_steps._anatomy(run)
    head = templates.head(space, 2)
    target = functional.Target(space, head, made.normalization(space).to_template)
    for name in names or run.bold_runs:
        this = series_steps._bold_run(run, name)
        shape = " x ".join(map(str, read_header(this.file).shape))
        expected = functional.memory(this, [head.head])
        print(
            f"| **{name}** ({shape}, {len(this.echoes)} echo) | {expected} expected | |", flush=True
        )
        place = folder / name
        out = Derivatives(place / "out", templates, settings, Path(run.run.mounts["/data"]))
        functional.process_run(
            this, made, series_steps._fieldmap(run, name), templates.bold(), out, Apart(place / "work"),
            functional.Options(), settings, native=True, in_t1w=True, targets=[target],
        )  # fmt: skip


def theirs(run: Recorded, folder: Path, threads: int, nodes: list[str]) -> None:
    env = {
        **os.environ,
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(threads),
        "ANTS_RANDOM_SEED": "50495",
        "FSLOUTPUTTYPE": "NIFTI_GZ",
    }
    ants, fsl = (
        WORKSPACE / "oracles/ants-2.6.5/bin",
        Path(os.environ.get("ORACLE_FSL", Path.home() / "fsl/bin")),
    )
    env["FSLDIR"] = str(fsl.parent)
    for name in nodes:
        found = sorted(run.subject.glob(NODES[name]))[0]
        if (found / "mapflow").is_dir():
            found = sorted((found / "mapflow").iterdir())[0]
        words = shlex.split(run.run.host_text((found / "command.txt").read_text()))
        out = folder / name
        out.mkdir(parents=True, exist_ok=True)
        words[0] = str((fsl if name == "fast" else ants) / words[0])
        seconds, peak = measured(words, out, env)
        print(f"| {name} | {peak:.2f} | {seconds:.0f} |", flush=True)


def main() -> None:
    if sys.argv[1] == "stage":
        folder, function, args, kwargs = pickle.loads(Path(sys.argv[2]).read_bytes())
        Work(folder).run(function, *args, **kwargs)
        return
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("what", choices=("ours", "runs", "theirs"))
    p.add_argument("run")
    p.add_argument("folder", type=Path)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--nodes", nargs="+", default=list(NODES), choices=list(NODES))
    p.add_argument("--bold", nargs="+", default=[], help="these functional runs (default: all)")
    a = p.parse_args()
    run, folder = Recorded(a.run), a.folder.absolute()
    print(
        f"{run.short}, {a.what}, {a.threads} threads\n\n| stage | peak (GB) | seconds |\n|---|---:|---:|"
    )
    if a.what == "ours":
        ours(run, folder, a.threads)
    elif a.what == "runs":
        runs(run, folder, a.threads, a.bold)
    else:
        theirs(run, folder, a.threads, a.nodes)


if __name__ == "__main__":
    main()
