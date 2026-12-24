# SPDX-License-Identifier: Apache-2.0
"""mri_em_register as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the spec is ``specs/freesurfer-mri-em-register.md``). It
holds no FreeSurfer code: the official programs are run, never read, through the oracle-output
cache (``docs/validation/oracle-cache.md``). Inputs are the six recorded heads' files
(``<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/<subject>/mri``), the
same heads, folders and changed-input rule as ``../freesurfer-mri-ca-register-compare/compare.py``,
whose helpers this file uses. Each head has recon-all's two calls:

- ``skull``: ``-skull nu.mgz <atlas with skull> transforms/talairach_with_skull.lta`` (classic stream);
- ``brain``: ``-uns 3 -mask brainmask.mgz nu.mgz <atlas> transforms/talairach.lta`` (both streams).

Commands:

- ``heads``: the heads and whether their files are there;
- ``runs``: FreeSurfer's runs that measure its spread, as jobs under a thread budget;
- ``snapshot``: FreeSurfer's own thinned samples, written by its ``-w`` snapshots (the spec's §6.5);
- ``band``: every run's transform against the recorded one: the displacement in the brain, the
  criterion (``band.json`` with ``--write``);
- ``downstream``: the programs that read the transforms (``mri_watershed``, ``mri_ca_normalize``)
  run with each FreeSurfer or candidate transform, their outputs against the recorded ones;
- ``labels``: the whole chain from the brain call's transform to the labels (``mri_ca_normalize``,
  ``mri_ca_register``, ``mri_ca_label``: hours), the labels against the recorded ones;
- ``candidate``: a candidate program on one head's inputs, its measures beside FreeSurfer's band;
- ``trial``: a candidate's seven runs per head and call, each against FreeSurfer's run on the same
  inputs: the measures of the spec's §6.3 and, once every run exists, the verdict of its rule item by
  item;
- ``speed``: FreeSurfer and a candidate in turns at the same thread counts;
- ``cli``: short command lines, FreeSurfer's status and output and a candidate's beside them;
- ``forms``: a run's line forms against the recorded run's;
- ``job``, ``downstream-job``, ``labels-job``: one run (the commands above start these).

    python -P emreg.py heads
    python -P emreg.py runs --seeds 1,2,3,4,5,6 --threads 1 --budget 4 --log <log>
    python -P emreg.py band --write
    python -P emreg.py trial --tag <tag> --candidate '<command line>' --threads 4
"""

from __future__ import annotations

import argparse
import difflib
import json
import re
import shlex
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-register-compare"))

import compare as careg  # noqa: E402
from compare import (  # noqa: E402
    HEADS,
    NUMBER,
    REALISATIONS,
    fs_home,
    label_measures,
    official_env,
    perturb_mgz,
    read_mgz,
    rule_b,
    subject_mri,
    ws,
)
from larmorx_validation import oracle_cache  # noqa: E402

#: recon-all's two calls: the arguments (the atlas's place filled in at run time), the input files
#: they read from the subject's ``mri`` folder and the transform they write.
CALLS = {
    "skull": {
        "args": ["-skull", "nu.mgz", "{atlas}", "transforms/talairach_with_skull.lta"],
        "atlas": "RB_all_withskull_2020_01_02.gca",
        "files": ("nu.mgz",),
        "out": "transforms/talairach_with_skull.lta",
    },
    "brain": {
        "args": ["-uns", "3", "-mask", "brainmask.mgz", "nu.mgz", "{atlas}", "transforms/talairach.lta"],
        "atlas": "RB_all_2020-01-02.gca",
        "files": ("nu.mgz", "brainmask.mgz"),
        "out": "transforms/talairach.lta",
    },
}  # fmt: skip
#: recon-all's next program on each transform: its arguments, the files it reads, what it writes.
NEXT = {
    "skull": {
        "program": "mri_watershed",
        "args": ["-T1", "-brain_atlas", "{atlas}", "transforms/talairach_with_skull.lta", "T1.mgz",
                 "brainmask.auto.mgz"],
        "files": ("T1.mgz",),
        "out": "brainmask.auto.mgz",
    },
    "brain": {
        "program": "mri_ca_normalize",
        "args": ["-c", "ctrl_pts.mgz", "-mask", "brainmask.mgz", "nu.mgz", "{atlas}",
                 "transforms/talairach.lta", "norm.mgz"],
        "files": ("nu.mgz", "brainmask.mgz"),
        "out": "norm.mgz",
    },
}  # fmt: skip
#: What the official programs print that changes from run to run without changing the result.
VOLATILE = (
    r" took \d+ minutes and \d+ seconds\.",
    r"#VMPC#[^\n]*",
    r"FSRUNTIME@[^\n]*",
)
#: PLAN.md section 11.3's registration row: displacement in the mask, mean and 95th percentile, mm.
FLOOR = {"mean": 0.2, "p95": 0.5}
BAND_FILE = HERE / "band.json"
#: The model that scores a transform by the program's own criterion: run, never read, by the clean
#: room (``../freesurfer-mri-em-register-spec-check/README.md``).
SCORE = HERE.parent / "freesurfer-mri-em-register-spec-check" / "score.py"


def work(head: str, variant: str, call: str) -> Path:
    return ws() / "oracles" / "inputs" / "fs-em-register" / head / variant / call


def fill(args: list[str], call: str) -> list[str]:
    atlas = str(fs_home() / "average" / CALLS[call]["atlas"])
    return [a.replace("{atlas}", atlas) for a in args]


# ---------------------------------------------------------------- runs


def prepare(head: str, variant: str, call: str, seed: int | None) -> Path:
    """The run's folder: the call's inputs (``nu.mgz`` changed with ``seed``), an empty
    ``transforms``."""
    src = subject_mri(head)
    d = work(head, variant, call)
    if d.exists():
        shutil.rmtree(d)
    (d / "transforms").mkdir(parents=True)
    for name in CALLS[call]["files"]:
        if name == "nu.mgz" and seed is not None:
            n = perturb_mgz(src / name, d / name, seed)
            (d.parent / "PERTURBED.txt").write_text(
                f"nu.mgz: seed {seed}, {n} voxels moved by one unit\n"
            )
        else:
            shutil.copyfile(src / name, d / name)
    return d


def policy(threads: int, never: str | None = None) -> oracle_cache.Policy:
    more = {"never": never} if never else {}
    return oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=VOLATILE, **more
    )


def register(
    head: str, variant: str, call: str, threads: int, seed: int | None, extra: tuple[str, ...] = ()
) -> dict:
    """FreeSurfer's ``mri_em_register`` through the cache on the variant's inputs, ``extra`` options
    before recon-all's arguments."""
    d = prepare(head, variant, call, seed)
    t0 = time.monotonic()
    done = oracle_cache.run(
        ["mri_em_register", *extra, *fill(CALLS[call]["args"], call)],
        env=official_env(threads, d.parent),
        cwd=d,
        outputs=[d],
        policy=policy(threads),
        timeout=2 * 3600,
        runner="fs-em-register-band",
        inputs=careg.xfm_input(head),
    )
    (d.parent / f"{call}.log").write_text(done.stdout + done.stderr)
    return {"status": done.returncode, "served": done.cached,
            "seconds": round(time.monotonic() - t0, 1)}  # fmt: skip


#: FreeSurfer's own program with one documented setting of its search or its samples changed (the
#: spec's §6.4: what the search's grid and the samples decide).
SETTINGS = {
    "a25": ("-max_angle", "25"),
    "c12": ("-max_scale", "0.12"),
    "v25": ("-trans", "25"),
    "r45": ("-prior", "0.45"),
}


def variant_run(variant: str) -> tuple[int | None, tuple[str, ...]]:
    """A variant's changed-input seed and extra options: ``p<k>``, ``t<n>``, or a name of
    ``SETTINGS``."""
    if re.fullmatch(r"p\d+", variant):
        return int(variant[1:]), ()
    return None, SETTINGS.get(variant, ())


def job(args: argparse.Namespace) -> int:
    done = work(args.head, args.variant, args.call).parent / f"DONE-{args.call}.json"
    if done.is_file() and not args.again:  # finished in an earlier session: kept, not run again
        print(done.read_text().strip(), flush=True)
        return 0
    seed, extra = variant_run(args.variant)
    r = register(args.head, args.variant, args.call, args.threads, seed, extra)
    text = json.dumps({"head": args.head, "variant": args.variant, "call": args.call, **r})
    print(text, flush=True)
    if r["status"] == 0:
        done.write_text(text + "\n")
    return 0 if r["status"] == 0 else 1


def pool(jobs: list[tuple[list[str], int]], budget: int, log: Path | None) -> int:
    """This file's commands (arguments, threads) under a thread budget, in the list's order."""
    lock, cond, free, bad = threading.Lock(), threading.Condition(), [budget], [0]

    def say(text: str) -> None:
        line = f"{time.strftime('%Y-%m-%dT%H:%M:%S')} {text}"
        with lock:
            print(line, flush=True)
            if log:
                with log.open("a") as fh:
                    fh.write(line + "\n")

    def one(argv: list[str], threads: int) -> None:
        say(f"START {' '.join(argv)}")
        p = subprocess.run([sys.executable, "-P", str(Path(__file__)), *argv], capture_output=True,
                           text=True)  # fmt: skip
        say(f"END exit {p.returncode} {p.stdout.strip()[-300:]} {p.stderr.strip()[-300:]}")
        with cond:
            bad[0] += p.returncode != 0
            free[0] += min(threads, budget)
            cond.notify_all()

    say(f"RUNS {len(jobs)} jobs, budget {budget} threads")
    started = []
    for argv, threads in jobs:
        need = min(threads, budget)
        with cond:
            cond.wait_for(lambda n=need: free[0] >= n)
            free[0] -= need
        t = threading.Thread(target=one, args=(argv, threads))
        t.start()
        started.append(t)
    for t in started:
        t.join()
    say(f"RUNS-DONE ({bad[0]} failed)")
    return 1 if bad[0] else 0


def runs(args: argparse.Namespace) -> int:
    """The band's runs as jobs under a thread budget: ``t<n>`` (the head's own inputs at ``n``
    threads), ``p<seed>`` (``nu.mgz`` changed by one unit in a quarter of its voxels) and the
    ``SETTINGS`` (``--settings``)."""
    heads, calls = args.heads.split(","), args.calls.split(",")
    todo: list[tuple[str, str, str, int]] = []
    for item in args.threads_check.split(",") if args.threads_check else []:
        head, n = item.rsplit(":", 1)
        todo += [(head, f"t{n}", c, int(n)) for c in calls]
    variants = [f"p{s}" for s in args.seeds.split(",")] if args.seeds else []
    variants += args.settings.split(",") if args.settings else []
    todo += [(h, v, c, args.threads) for v in variants for h in heads for c in calls]
    jobs = [(["job", "--head", h, "--variant", v, "--call", c, "--threads", str(n)], n)
            for h, v, c, n in todo]  # fmt: skip
    return pool(jobs, args.budget, Path(args.log) if args.log else None)


def snapshot(args: argparse.Namespace) -> int:
    """FreeSurfer's own thinned samples, seen from outside: a short run with ``-w`` (its snapshots) and
    ``-s 1`` (one step per angle and scale), whose first snapshot holds the samples at the identity."""
    for call in args.calls.split(","):
        r = register(args.head, "snapshot", call, args.threads, None, ("-w", "1000", "-s", "1"))
        print(json.dumps({"head": args.head, "call": call, **r}), flush=True)
    return 0


# ---------------------------------------------------------------- measures


def read_lta(path: Path) -> np.ndarray:
    """The matrix of a one-transform ``.lta`` file."""
    lines = path.read_text().splitlines()
    at = next(i for i, s in enumerate(lines) if s.split() == ["1", "4", "4"]) + 1
    return np.array([[float(v) for v in lines[at + r].split()] for r in range(4)])


def lta_rest(path: Path) -> list[str]:
    """The transform file's lines but its comments and the matrix (type, spread, geometries)."""
    lines = path.read_text().splitlines()
    at = next(i for i, s in enumerate(lines) if s.split() == ["1", "4", "4"])
    return [s for i, s in enumerate(lines) if not s.startswith("# ") and not at < i <= at + 4]


def brain_points(head: str) -> tuple[np.ndarray, np.ndarray]:
    """The voxels of the head's recorded ``brainmask.mgz`` (nonzero), as homogeneous columns, and the
    voxel sizes (mm)."""
    mask, sizes, _ = read_mgz(subject_mri(head) / "brainmask.mgz")
    at = np.argwhere(mask != 0)
    return np.concatenate([at, np.ones((len(at), 1))], axis=1).T, sizes


def displacement(ref: np.ndarray, other: np.ndarray, points: np.ndarray, sizes: np.ndarray) -> dict:
    """``|ref^-1 other x - x|`` in mm over the brain's voxels ``x``: how far, in the head, the two
    transforms put the same atlas place (the spec's §6.2)."""
    d = ((np.linalg.inv(ref) @ other - np.eye(4)) @ points)[:3] * sizes[:, None]
    n = np.sqrt((d**2).sum(axis=0))
    return {"mean": float(n.mean()), "p95": float(np.percentile(n, 95)), "max": float(n.max())}


def reference(head: str, call: str, realisation: str) -> tuple[Path, str]:
    """FreeSurfer's transform on the same inputs, and its output: the recorded run, or the band's
    ``p<k>``."""
    if realisation == "recorded":
        return subject_mri(head) / CALLS[call]["out"], recorded_log(head, call)
    d = work(head, realisation, call)
    return d / CALLS[call]["out"], (d.parent / f"{call}.log").read_text(errors="replace")


def recorded_log(head: str, call: str, stream: str = "classic-1thread") -> str:
    """The program's own output in the recorded recon-all log."""
    log = (ws() / "oracles" / "freesurfer-8.2.0" / "runs" / f"{head}-{stream}" / "subjects" / HEADS[head]
           / "scripts" / "recon-all.log")  # fmt: skip
    lines = log.read_text(errors="replace").splitlines()
    first = " mri_em_register " + CALLS[call]["args"][0]
    start = next(i for i, s in enumerate(lines) if s.startswith(first))
    end = next(i for i in range(start, len(lines)) if lines[i].startswith("registration took"))
    return "\n".join(lines[start + 1 : end + 1]) + "\n"


def intensity_scale(log: str) -> tuple[int, int]:
    """FreeSurfer's intensity scale on these inputs: the atlas's white matter mode over the peak it
    found (equal numbers where it left the intensities alone)."""
    wm = int(re.search(r"mean wm in atlas = +(\d+)", log).group(1))
    peak = int(re.search(r"after smoothing, mri peak at (\d+)", log).group(1))
    return wm, peak


def scores(
    call: str, head: str, nu: Path, log: str, transforms: dict[str, Path]
) -> dict[str, dict]:
    """The criterion of each transform on FreeSurfer's thinned samples and on all samples, on one set
    of inputs, with FreeSurfer's intensity scale for them (``score.py``)."""
    wm, peak = intensity_scale(log)
    cmd = [sys.executable, "-P", str(SCORE), call, str(nu), "--scale", f"{wm}/{peak}"]
    if call == "brain":
        cmd += ["--mask", str(subject_mri(head) / "brainmask.mgz")]
    cmd += [f"{k}={v}" for k, v in transforms.items()]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode:
        raise SystemExit(p.stderr)
    return json.loads(p.stdout)


def band(args: argparse.Namespace) -> int:
    """FreeSurfer's runs (``p<k>``, ``t<n>``, the settings) against its recorded transform."""
    out: dict = {}
    for head in args.heads.split(","):
        points, sizes = brain_points(head)
        for call in args.calls.split(","):
            ref = subject_mri(head) / CALLS[call]["out"]
            found = sorted(
                p.parent.name
                for p in work(head, "x", call).parent.parent.glob(f"*/DONE-{call}.json")
            )
            rows = {}
            for v in found:
                f = work(head, v, call) / CALLS[call]["out"]
                rows[v] = displacement(read_lta(ref), read_lta(f), points, sizes)
                rows[v]["same_file"] = lta_rest(ref) == lta_rest(f)
            if not args.no_score:
                nu, log = subject_mri(head) / "nu.mgz", recorded_log(head, call)
                s = scores(call, head, nu, log,
                           {"recorded": ref, **{v: work(head, v, call) / CALLS[call]["out"] for v in found}})  # fmt: skip
                for v in found:
                    rows[v]["criterion"], rows[v]["criterion_all"] = s[v]["thinned"], s[v]["all"]
                out.setdefault(head, {})[f"{call}_criterion"] = s["recorded"]
            changed = [rows[v] for v in found if re.fullmatch(r"p\d+", v)]
            entry: dict = {"runs": rows}
            if len(changed) >= 2:
                for q in ("mean", "p95", "max"):
                    entry[q] = {**rule_b([r[q] for r in changed]), "largest": max(r[q] for r in changed),
                                "n": len(changed)}  # fmt: skip
            out.setdefault(head, {})[call] = entry
            c0 = out[head].get(f"{call}_criterion", {}).get("thinned")
            print(f"{head} {call}: criterion {c0}" if c0 is not None else f"{head} {call}")
            for v in found:
                r = rows[v]
                print(f"  {v:9s} mean {r['mean']:.4f} p95 {r['p95']:.4f} max {r['max']:.4f} mm"
                      + (f"; criterion {r['criterion']:.4f} ({r['criterion'] - c0:+.4f})" if c0 is not None else "")
                      + ("" if r["same_file"] else "; OTHER FIELDS DIFFER"))  # fmt: skip
            if "mean" in entry:
                print("  p1.. " + "; ".join(
                    f"{q} average {entry[q]['avg']:.4f} sd {entry[q]['sd']:.4f} largest {entry[q]['largest']:.4f}"
                    f" rule B {entry[q]['limit']:.4f}" for q in ("mean", "p95", "max")), flush=True)  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
    return 0


# ---------------------------------------------------------------- the programs that read the transforms


def downstream_job(args: argparse.Namespace) -> int:
    """recon-all's next program on one transform (``--variant``: ``recorded``, a band run or a
    candidate's), every other input the recorded one; the output against the recorded one, a candidate's
    against the output of FreeSurfer's transform for the same input."""
    n = NEXT[args.call]
    src = subject_mri(args.head)
    lta = src if args.variant == "recorded" else work(args.head, args.variant, args.call)
    d = work(args.head, args.variant, f"next-{args.call}")
    done = d.parent / f"DONE-next-{args.call}.json"
    if done.is_file() and not args.again:
        print(done.read_text().strip(), flush=True)
        return 0
    if d.exists():
        shutil.rmtree(d)
    (d / "transforms").mkdir(parents=True)
    for name in n["files"]:
        shutil.copyfile(src / name, d / name)
    shutil.copyfile(lta / CALLS[args.call]["out"], d / CALLS[args.call]["out"])
    p = oracle_cache.run(
        [n["program"], *fill(n["args"], args.call)],
        env=official_env(1, d.parent),
        cwd=d,
        outputs=[d],
        policy=policy(1),
        timeout=3600,
        runner="fs-em-register-next",
        inputs=careg.xfm_input(args.head),
    )
    (d.parent / f"next-{args.call}.log").write_text(p.stdout + p.stderr)
    row: dict = {
        "head": args.head,
        "variant": args.variant,
        "call": args.call,
        "status": p.returncode,
    }
    if p.returncode == 0:
        # a candidate's run is compared with the output FreeSurfer's transform for the same input gives
        real = args.variant.rsplit("-", 1)[-1] if args.variant.startswith("cand-") else "recorded"
        real = real if real in REALISATIONS else "recorded"
        base = src if real == "recorded" else work(args.head, real, f"next-{args.call}")
        row["against"] = real
        a, _, _ = read_mgz(base / n["out"])
        b, _, _ = read_mgz(d / n["out"])
        if args.call == "skull":
            m = label_measures((a != 0).astype(np.uint8), (b != 0).astype(np.uint8))
            row |= {"dice": m["dice"]["1"], "ref_mm3": m["volume_ref_mm3"]["1"],
                    "diff_mm3": m["volume_mm3"]["1"] - m["volume_ref_mm3"]["1"],
                    "changed": int(((a != 0) != (b != 0)).sum())}  # fmt: skip
        else:
            brain = a != 0
            e = np.abs(a.astype(float) - b.astype(float))[brain]
            row |= {"mean_abs": float(e.mean()), "p95_abs": float(np.percentile(e, 95)),
                    "ratio": float(b[brain].mean() / a[brain].mean())}  # fmt: skip
        done.write_text(json.dumps(row) + "\n")
    print(json.dumps(row), flush=True)
    return 0 if p.returncode == 0 else 1


def downstream(args: argparse.Namespace) -> int:
    jobs = [(["downstream-job", "--head", h, "--variant", v, "--call", c], 1)
            for v in args.variants.split(",") for h in args.heads.split(",") for c in args.calls.split(",")]  # fmt: skip
    return pool(jobs, args.budget, Path(args.log) if args.log else None)


def labels_job(args: argparse.Namespace) -> int:
    """recon-all's chain from the brain call's transform to the labels: ``mri_ca_normalize`` (the
    ``downstream`` command's run), ``mri_ca_register``, ``mri_ca_label``; the labels against the
    recorded ``aseg.auto_noCCseg.mgz``."""
    if downstream_job(args):
        return 1
    d = work(args.head, args.variant, "labels")
    done = d.parent / "DONE-labels.json"
    if done.is_file() and not args.again:
        print(done.read_text().strip(), flush=True)
        return 0
    if d.exists():
        shutil.rmtree(d)
    (d / "transforms").mkdir(parents=True)
    src = subject_mri(args.head)
    lta = src if args.variant == "recorded" else work(args.head, args.variant, args.call)
    shutil.copyfile(work(args.head, args.variant, "next-brain") / "norm.mgz", d / "norm.mgz")
    shutil.copyfile(src / "brainmask.mgz", d / "brainmask.mgz")
    shutil.copyfile(lta / CALLS["brain"]["out"], d / CALLS["brain"]["out"])
    for program, argv, threads in (
        ("mri_ca_register", careg.ARGS, args.threads),
        ("mri_ca_label", careg.LABEL_ARGS, 1),
    ):
        p = oracle_cache.run(
            [program, *careg.fill(argv)],
            env=official_env(threads, d.parent),
            cwd=d,
            outputs=[d],
            policy=oracle_cache.Policy(
                threads=threads, family="freesurfer", formats="freesurfer", volatile=careg.VOLATILE
            ),
            timeout=6 * 3600,
            runner="fs-em-register-labels",
            inputs=careg.xfm_input(args.head),
        )
        (d.parent / f"labels-{program}.log").write_text(p.stdout + p.stderr)
        if p.returncode:
            print(f"{program}: status {p.returncode}")
            return 1
    ref, _, _ = read_mgz(src / "aseg.auto_noCCseg.mgz")
    mine, _, _ = read_mgz(d / "aseg.auto_noCCseg.mgz")
    m = label_measures(ref, mine)
    done.write_text(json.dumps({"head": args.head, "variant": args.variant, "labels": m}) + "\n")
    short = {k: m[k] for k in ("agree", "dice_min", "dice_mean")}
    print(json.dumps({"head": args.head, "variant": args.variant, **short}), flush=True)
    return 0


def labels(args: argparse.Namespace) -> int:
    tail = ["--call", "brain", "--threads", str(args.threads)]
    jobs = [
        (["labels-job", "--head", h, "--variant", v, *tail], args.threads)
        for v in args.variants.split(",")
        for h in args.heads.split(",")
    ]
    return pool(jobs, args.budget, Path(args.log) if args.log else None)


# ---------------------------------------------------------------- a candidate


def run_candidate(
    head: str, call: str, tag: str, realisation: str, command: str, threads: int
) -> bool:
    """The candidate on a head's inputs with recon-all's arguments after its own; whether a transform
    was written."""
    variant = careg.cand_variant(tag, realisation)
    d = prepare(head, variant, call, careg.realisation_seed(realisation))
    env = official_env(threads, d.parent)
    env["PATH"] = "/usr/bin:/bin"  # not FreeSurfer's programs
    t0 = time.monotonic()
    p = subprocess.run([*shlex.split(command), *fill(CALLS[call]["args"], call)], cwd=d, env=env,
                       capture_output=True, text=True, timeout=2 * 3600)  # fmt: skip
    secs = time.monotonic() - t0
    (d.parent / f"{call}.log").write_text(p.stdout + p.stderr)
    (d.parent / f"CANDIDATE-{call}.txt").write_text(
        f"command {command}\nthreads {threads}\nexit {p.returncode}\nseconds {secs:.1f}\n"
    )
    ok = p.returncode == 0 and (d / CALLS[call]["out"]).is_file()
    print(f"{head} {variant} {call}: candidate exit {p.returncode}, {secs:.1f} s at {threads} threads"
          + ("" if ok else ", NO TRANSFORM"), flush=True)  # fmt: skip
    return ok


def candidate_row(
    head: str, call: str, tag: str, realisation: str, points: np.ndarray, sizes: np.ndarray
) -> dict:
    """One candidate run's measures against FreeSurfer's run on the same inputs."""
    d = work(head, careg.cand_variant(tag, realisation), call)
    ref, log = reference(head, call, realisation)
    mine = d / CALLS[call]["out"]
    r: dict = displacement(read_lta(ref), read_lta(mine), points, sizes)
    s = scores(call, head, d / "nu.mgz", log, {"fs": ref, "cand": mine})
    r["criterion"], r["criterion_fs"] = s["cand"]["thinned"], s["fs"]["thinned"]
    r["fields"] = lta_rest(ref) == lta_rest(mine)
    same, text = compare_forms(log, (d.parent / f"{call}.log").read_text(errors="replace"))
    r["forms"], r["forms_text"] = same, text
    r["fixed"], r["fixed_text"] = fixed_lines(
        log, (d.parent / f"{call}.log").read_text(errors="replace")
    )
    return r


def show_row(name: str, r: dict) -> str:
    return (f"  {name:9s} mean {r['mean']:.4f} p95 {r['p95']:.4f} max {r['max']:.4f} mm; criterion "
            f"{r['criterion']:.4f} (FreeSurfer's {r['criterion_fs']:.4f}, {r['criterion'] - r['criterion_fs']:+.4f}); "
            f"fields {'same' if r['fields'] else 'DIFFERENT'}; forms {r['forms_text']}; numbers {r['fixed_text']}")  # fmt: skip


def candidate(args: argparse.Namespace) -> int:
    points, sizes = brain_points(args.head)
    for call in args.calls.split(","):
        if run_candidate(args.head, call, args.tag, args.realisation, args.candidate, args.threads):
            r = candidate_row(args.head, call, args.tag, args.realisation, points, sizes)
            print(show_row(args.realisation, r), flush=True)
    return 0


#: The judging rule (the spec's §6.3, decided 2026-12-22 and 23 before any candidate existed): the pooled limits of
#: item 2 (mm), the wide limit's factor and item 3's floor (``FLOOR``), item 4's, item 5's, and the average above
#: which the report says where the paths part. The pooled limits are FreeSurfer's averages plus a one-sided 99 %
#: margin, cut at the fourth decimal (``whole_chance.py`` prints them; 95 % until 2026-12-23: 1.70, 3.13, 0.988,
#: 16.0, 0.65).
POOLED = {"mean": 1.8556, "p95": 3.4374}
WIDE = 3.8215
CRITERION = -0.005
NEXT_LIMITS = {"dice": 0.9872, "volume_cm3": 18.7369, "mean_abs": 0.6989}
TELL = 0.67
#: Item 5's labels: FreeSurfer's four chains (§6.4), the two heads a candidate's transform is taken to the
#: labels on, and the limits of their averages (the mean Dice of the structures of 100 voxels or more, the
#: share of voxels that agree): FreeSurfer's average over its chains less ``LABEL_T x sd x sqrt(1/4 + 1/2)``
#: (Student's t for four values, one-sided 95 %), cut at the fourth decimal.
LABEL_CHAINS = {
    "ds000005-sub-01": "p2",
    "ds005003-sub-RS001": "p3",
    "ds005454-sub-16": "p5",
    "ds004173-sub-603309": "p4",
}
LABEL_HEADS = ("ds000005-sub-01", "ds005003-sub-RS001")
LABEL_T = 2.3534
LABEL_LIMITS: dict[str, float] = {"dice_mean": 0.9004, "agree": 0.9909}


def label_run(head: str, variant: str) -> dict | None:
    done = work(head, variant, "labels").parent / "DONE-labels.json"
    return json.loads(done.read_text())["labels"] if done.is_file() else None


def labels_limit(_args: argparse.Namespace) -> int:
    """FreeSurfer's label chains (the spec's §6.4), beside ``mri_ca_register``'s own spread on the same head,
    and the limits item 5 of §6.3 takes from them."""
    rows = {h: label_run(h, v) for h, v in LABEL_CHAINS.items()}
    own_file = HERE.parent / "freesurfer-mri-ca-register-compare" / "band.json"
    own_band = json.loads(own_file.read_text())["heads"]
    for h, m in rows.items():
        if m is None:
            print(f"{h} {LABEL_CHAINS[h]}: not finished")
            continue
        own = [v["labels"] for v in own_band[h]["variants"].values() if "labels" in v]
        judged = own_band[h]["judged"]
        dice = float(np.mean([m["dice"].get(k, 0.0) for k in judged]))
        theirs = float(np.mean([np.mean([v["dice"].get(k, 0.0) for k in judged]) for v in own]))
        agree = float(np.mean([v["agree"] for v in own]))
        print(
            f"{h} {LABEL_CHAINS[h]}: agree {m['agree']:.5f}, mean Dice {m['dice_mean']:.4f}, "
            f"smallest {m['dice_min']:.4f}; {len(judged)} judged structures {dice:.4f}; "
            f"mri_ca_register's own spread: agree {agree:.5f}, judged {theirs:.4f}"
        )
    have = [m for m in rows.values() if m]
    if len(have) < len(rows):
        return 1
    for key in ("dice_mean", "agree"):
        v = np.array([m[key] for m in have])
        sd = float(v.std(ddof=1))
        limit = float(v.mean()) - LABEL_T * sd * (1 / len(v) + 1 / len(LABEL_HEADS)) ** 0.5
        print(
            f"{key}: {v.mean():.5f}, sd {sd:.5f}, limit {limit:.5f} (set: {LABEL_LIMITS.get(key)})"
        )
    return 0


def wide(b: dict) -> float:
    return max(b["avg"] + WIDE * b["sd"], 0.0)


def identical(tag: str) -> tuple[int, int]:
    """How many of the trial's transform files are FreeSurfer's apart from their comment lines (the name as given,
    the user and the date), and of how many. The programs after this one read nothing else of a run, so where all are,
    item 5's labels are the reference's: met by identity (the orchestrator, 2026-12-23)."""

    def numbers(path: Path) -> list[str]:
        return [s for s in path.read_text().splitlines() if not s.startswith("# ")]

    same = [
        numbers(reference(h, c, r)[0])
        == numbers(work(h, careg.cand_variant(tag, r), c) / CALLS[c]["out"])
        for h in HEADS
        for c in CALLS
        for r in REALISATIONS
    ]
    return sum(same), len(same)


def verdict(out: dict, known: dict, tag: str) -> bool | None:
    """§6.3's items on a whole trial (six heads, both calls, seven runs): each printed with its figure; None while runs
    are missing. Item 5 reads what ``downstream`` and ``labels`` left for the candidate's variants."""
    pairs = {(h, c): r for h, calls in out.items() for c, r in calls.items()}
    want = [(h, c) for h in HEADS for c in CALLS]
    short = [k for k in want if len(pairs.get(k, {}).get("runs", {})) < len(REALISATIONS)]
    if short:
        print(f"no verdict: {len(short)} of {len(want)} pairs of head and call lack runs")
        return None
    items: list[tuple[str, bool | None, str]] = []
    rows = [r for k in want for r in pairs[k]["runs"].values()]
    off = sum(not (r["fields"] and r["forms"] and r["fixed"]) for r in rows)
    items.append(
        (
            "1 each run",
            off == 0,
            f"{off} of {len(rows)} runs differ in fields, forms or fixed numbers",
        )
    )
    pooled = {q: float(np.mean([pairs[k]["means"][q] for k in want])) for q in POOLED}
    items.append(("2 pooled", all(pooled[q] <= POOLED[q] for q in POOLED),
                  "; ".join(f"{q} {pooled[q]:.4f} mm, limit {POOLED[q]:.4f}" for q in POOLED)))  # fmt: skip
    far = []
    for h, c in want:
        for q in POOLED:
            limit = max(wide(known[h][c][q]), FLOOR[q])
            if pairs[h, c]["means"][q] > limit:
                far.append(f"{h} {c} {q} {pairs[h, c]['means'][q]:.3f} > {limit:.2f}")
    items.append(
        ("3 no pair far off", not far, "; ".join(far) or "every pair within its wide limit")
    )
    gain = float(np.mean([r["criterion"] - r["criterion_fs"] for r in rows]))
    items.append(("4 criterion", gain >= CRITERION, f"{gain:+.4f}, at least {CRITERION}"))
    after: dict[str, list[dict]] = {c: [] for c in CALLS}
    for h, c in want:
        for real in REALISATIONS:
            done = work(h, careg.cand_variant(tag, real), c).parent / f"DONE-next-{c}.json"
            if done.is_file():
                after[c].append(json.loads(done.read_text()))
    n = len(HEADS) * len(REALISATIONS)
    if all(len(v) == n for v in after.values()):
        dice = float(np.mean([r["dice"] for r in after["skull"]]))
        vol = float(np.mean([abs(r["diff_mm3"]) for r in after["skull"]])) / 1000
        dif = float(np.mean([r["mean_abs"] for r in after["brain"]]))
        ok = (
            dice >= NEXT_LIMITS["dice"]
            and vol <= NEXT_LIMITS["volume_cm3"]
            and dif <= NEXT_LIMITS["mean_abs"]
        )
        items.append(("5 downstream", ok, f"mask Dice {dice:.4f} (>= {NEXT_LIMITS['dice']}), volume {vol:.4f} cm3 "
                      f"(<= {NEXT_LIMITS['volume_cm3']}), normalised volume {dif:.4f} (<= {NEXT_LIMITS['mean_abs']})"))  # fmt: skip
    else:
        have = ", ".join(f"{c} {len(v)} of {n}" for c, v in after.items())
        items.append(
            ("5 downstream", None, f"run `downstream` on the candidate's variants first ({have})")
        )
    done = [label_run(h, careg.cand_variant(tag, "recorded")) for h in LABEL_HEADS]
    same, runs = identical(tag)
    if same == runs:
        text = f"met by identity: {same} of {runs} transform files are FreeSurfer's but for their comment lines"
        items.append(("5 labels", True, text))
    elif LABEL_LIMITS and all(done):
        got = {k: float(np.mean([m[k] for m in done])) for k in LABEL_LIMITS}
        ok = all(got[k] >= LABEL_LIMITS[k] for k in got)
        text = "; ".join(f"{k} {got[k]:.5f} (>= {LABEL_LIMITS[k]})" for k in got)
        items.append(("5 labels", ok, text))
    else:
        items.append(("5 labels", None, f"run `labels` on {', '.join(LABEL_HEADS)} first"))
    for name, ok, text in items:
        print(f"  item {name}: {'PASS' if ok else 'not yet' if ok is None else 'FAIL'}: {text}")
    if pooled["mean"] > TELL:
        print(
            f"  to report (no part of the verdict): the average is above {TELL} mm: say where the paths part"
        )
    done_all = None if any(ok is None for _, ok, _ in items) else all(ok for _, ok, _ in items)
    print("verdict: " + {True: "PASS", False: "FAIL", None: "not yet"}[done_all])
    return done_all


def trial(args: argparse.Namespace) -> int:
    """The seven runs per head and call (the recorded inputs and ``p1`` to ``p6``), each against
    FreeSurfer's run on the same inputs, their means beside FreeSurfer's band, and the verdict of the spec's
    §6.3 once every run exists."""
    known = json.loads(BAND_FILE.read_text()) if BAND_FILE.is_file() else {}
    out: dict = {}
    for head in args.heads.split(","):
        points, sizes = brain_points(head)
        for call in args.calls.split(","):
            rows = {}
            for real in REALISATIONS:
                made = (
                    work(head, careg.cand_variant(args.tag, real), call) / CALLS[call]["out"]
                ).is_file()
                if not made and not (args.candidate and run_candidate(
                        head, call, args.tag, real, args.candidate, args.threads)):  # fmt: skip
                    continue
                rows[real] = candidate_row(head, call, args.tag, real, points, sizes)
            print(f"{head} {call}: {len(rows)} of {len(REALISATIONS)} runs")
            for real, r in rows.items():
                print(show_row(real, r))
            if rows:
                b = known.get(head, {}).get(call, {})
                means = {
                    q: float(np.mean([r[q] for r in rows.values()])) for q in ("mean", "p95", "max")
                }
                gain = float(np.mean([r["criterion"] - r["criterion_fs"] for r in rows.values()]))
                print("  means: " + "; ".join(
                    f"{q} {means[q]:.4f} (FreeSurfer's own: average {b[q]['avg']:.4f}, rule B {b[q]['limit']:.4f})"
                    if q in b else f"{q} {means[q]:.4f}" for q in means)
                    + f"; criterion {gain:+.4f}", flush=True)  # fmt: skip
                out.setdefault(head, {})[call] = {
                    "runs": rows,
                    "means": means,
                    "criterion_gain": gain,
                }
    pairs = [c for calls in out.values() for c in calls.values()]
    if pairs:
        pooled = [float(np.mean([c["means"][q] for c in pairs])) for q in ("mean", "p95")]
        gain = float(
            np.mean([r["criterion"] - r["criterion_fs"] for c in pairs for r in c["runs"].values()])
        )
        print(
            f"over {len(pairs)} pairs of head and call: mean {pooled[0]:.4f} p95 {pooled[1]:.4f} mm; criterion {gain:+.4f}"
        )
    verdict(out, known, args.tag)
    if args.json:
        Path(args.json).write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
    return 0


def speed(args: argparse.Namespace) -> int:
    """FreeSurfer and the candidate in turns at each thread count; FreeSurfer's timing runs are never
    served from the cache."""
    for head in args.heads.split(","):
        for call in args.calls.split(","):
            argv = fill(CALLS[call]["args"], call)
            for threads in (int(t) for t in args.threads.split(",")):
                times: dict[str, list[float]] = {"FreeSurfer": [], "candidate": []}
                for _ in range(args.repeats):
                    d = prepare(head, f"speed-fs-{threads}", call, None)
                    t0 = time.monotonic()
                    a = oracle_cache.run(["mri_em_register", *argv], env=official_env(threads, d.parent), cwd=d,
                                         outputs=[d], policy=policy(threads, never="a timing run"),
                                         timeout=7200, runner="fs-em-register-speed",
                                         inputs=careg.xfm_input(head))  # fmt: skip
                    times["FreeSurfer"].append(time.monotonic() - t0)
                    d = prepare(head, f"speed-cand-{threads}", call, None)
                    env = official_env(threads, d.parent)
                    env["PATH"] = "/usr/bin:/bin"
                    t0 = time.monotonic()
                    b = subprocess.run(
                        [*shlex.split(args.candidate), *argv], cwd=d, env=env, capture_output=True
                    )
                    times["candidate"].append(time.monotonic() - t0)
                    if a.returncode or b.returncode:
                        print(f"{head} {call} {threads}: exit {a.returncode} / {b.returncode}")
                print(f"{head} {call} threads {threads}: " + ", ".join(
                    f"{k} {np.median(v):.1f} s" for k, v in times.items()) + f" (medians of {args.repeats})",
                    flush=True)  # fmt: skip
    return 0


# ---------------------------------------------------------------- the command line and the line forms

#: The lines whose number follows the search or the minimiser, which the clean room is free to
#: replace (the spec's §5): counted, not compared.
FREE_LINES = re.compile(
    r"^(max log p =|dfp_em_step_func|after pass:|\s+\(|pass <n> through|outof Quasi|\s*IFLAG=|iteration took"
    r"|reducing scale|min search scale|Nine parameter search|Result so far|\*+$|$|Quasinewton)"
)


def line_forms(log: str) -> tuple[list[str], int]:
    out, free, matrix = [], 0, 0
    for s in log.splitlines():
        for c in CALLS.values():
            s = s.replace(str(fs_home() / "average" / c["atlas"]), "<atlas>")
        f = NUMBER.sub("<n>", s.rstrip())
        matrix = matrix + 1 if re.fullmatch(r"\s*(<n>\s+){3}<n>;", f) else 0
        if FREE_LINES.match(f) or matrix:
            free += 1
        else:
            out.append(f)
    return out, free


def compare_forms(ref: str, other: str, show: int = 0) -> tuple[bool, str]:
    a, na = line_forms(ref)
    b, nb = line_forms(other)
    ops = [
        o
        for o in difflib.SequenceMatcher(a=a, b=b, autojunk=False).get_opcodes()
        if o[0] != "equal"
    ]
    text = f"{len(b)} of {len(a)} {'same' if not ops else f'{len(ops)} differences'} (free lines {nb}, {na})"
    for tag, i1, i2, j1, j2 in ops[:show]:
        text += f"\n    {tag}: {a[i1:i2][:3]} -> {b[j1:j2][:3]}"
    return not ops, text


#: The lines whose numbers do not depend on the search (the spec's §6.3 item 1): equal as printed.
FIXED_LINES = re.compile(
    r"^(average std|\d+ singular and|bounding|total sample mean|spacing=|resetting|input volume #|using real data"
    r"|skull bounding box|using \(|mean wm in atlas|before smoothing|robust fit|distribution too broad"
    r"|after smoothing|scaling channel)"
)


def fixed_lines(ref: str, other: str) -> tuple[bool, str]:
    """§6.3 item 1's numbers: the lines above as printed, and the starting criterion within 0.001."""
    a, b = ([s.rstrip() for s in t.splitlines() if FIXED_LINES.match(s)] for t in (ref, other))
    start = [re.search(r"^initial log_p = (\S+)", t, re.M) for t in (ref, other)]
    near = all(start) and abs(float(start[0][1]) - float(start[1][1])) < 0.0015
    off = [x for x in a if x not in b] + [x for x in b if x not in a]
    ok = a == b and near
    return (
        ok,
        "same"
        if ok
        else f"DIFFERENT ({len(off)} lines, start {'near' if near else 'off'}): {off[:2]}",
    )


def forms(args: argparse.Namespace) -> int:
    for call in args.calls.split(","):
        ref = recorded_log(args.head, call)
        for v in args.variants.split(","):
            log = (work(args.head, v, call).parent / f"{call}.log").read_text(errors="replace")
            print(
                f"{args.head} {call} {v}: {compare_forms(ref, log, args.show)[1]}; numbers {fixed_lines(ref, log)[1]}"
            )
    return 0


def cli_cases(d: Path) -> list[tuple[str, list[str]]]:
    """Short command lines (no registration runs): the help, the options' matching, the failures."""
    atlas = fill(["{atlas}"], "brain")[0]
    ras = "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n"
    (d / "ras2ras.lta").write_text(ras + "1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n")
    tail = ["nu.mgz", atlas, "out.lta"]
    ins = []
    for i in range(21):
        ins += ["-insert", "17", "60", str(i), "1", "1", "1"]
    every = ["-DIST", "2", "-nomap", "-var", "-CLAMP", "5", "-robust", "-max_angle", "20", "-Max_Scale", "0.1",
             "-lh", "-rh", "-baby", "-threads", "1", "-mask", "m.mgz", "-skull", "-rusage", "r", "-nocerebellum",
             "-rigid", "-uns", "4", "-vent_spacing", "7", "-bigvent", "-debug_label", "17", "-tr", "20", "-te", "3",
             "-alpha", "30", "-samples", "s", "-fsamples", "f", "-nsamples", "n", "-transonly", "-write_mean", "w",
             "-prior", "0.4", "-spacing", "16", "-scales", "2", "-nscales", "5", "-novar", "-dt", "1e-5", "-tol",
             "1e-4", "-center", "-noscale", "-noiscale", "-iscale", "1.1", "-num", "2", "-area", "1", "-nlarea", "1",
             "-levels", "3", "-intensity", "2", "-reduce", "1", "-norm", "n", "-trans", "20", "-steps", "7", "-f",
             "c", "-b", "1", "-n", "5", "-w", "0", "-p", "0.3", "-m", "0.5", "-s", "4", "-exvivo", "-lscale", "17",
             "1.1", "-debug_voxel", "1", "2", "3", "-flash", "-t2mask", "t", "50", "-amask", "a", "t", "50",
             "-renorm", "r", "-example", "a", "b", "-flash_parms", "p", "-contrast"]  # fmt: skip
    return [
        ("no-arguments", []),
        ("two-arguments", ["nu.mgz", atlas]),
        ("help-letter", ["-help"]),
        ("usage-letter", ["-u"]),
        ("question", ["-?"]),
        ("double-dash-help", ["--help"]),
        ("double-dash-usage", ["--usage"]),
        ("version", ["--version"]),
        ("unknown", ["-qqq"]),
        ("letter-of-unknown", ["-nonsense", "3"]),
        ("letter-any-case", ["-mAnything", "0.3", "-Zz"]),
        ("mask-missing-value", ["-mask"]),
        ("clamp-missing-value", ["-clamp"]),
        ("t-missing-value", ["-t"]),
        ("t-unreadable", ["-t", "missing.lta", *tail]),
        ("t-ras2ras", ["-t", "ras2ras.lta", *tail]),
        ("l-unreadable", ["-l", "missing.lta", "ras2ras.lta", *tail]),
        ("l-registration", ["-l", "ras2ras.lta", "missing.lta", *tail]),
        ("atlas-missing", ["nu.mgz", "missing.gca", "out.lta"]),
        ("input-missing", ["missing.mgz", atlas, "out.lta"]),
        ("mask-unreadable", ["-mask", "missing.mgz", *tail]),
        ("two-inputs", ["nu.mgz", *tail]),
        ("diag-unmade", ["-diag", "nofolder/x.txt", *tail]),
        ("insert-21", ins),
        ("options-only", every),
    ]


def cli(args: argparse.Namespace) -> int:
    """The cases of ``cli_cases``: FreeSurfer's status and output, a candidate's beside them."""
    d = ws() / "oracles" / "inputs" / "fs-em-register" / "cli"
    d.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(subject_mri(args.head) / "nu.mgz", d / "nu.mgz")
    differ = 0
    for name, argv in cli_cases(d):
        if args.only and name not in args.only.split(","):
            continue
        for f in d.glob("out*"):
            f.unlink()
        done = oracle_cache.run(["mri_em_register", *argv], env=official_env(1, d), cwd=d, outputs=[d],
                                policy=policy(1), timeout=600, runner="fs-em-register-cli")  # fmt: skip
        fs = (done.returncode, done.stdout, done.stderr)
        line = f"{name}: FreeSurfer status {fs[0]}, {len(fs[1].splitlines())} + {len(fs[2].splitlines())} lines"
        if args.candidate:
            env = official_env(1, d)
            env["PATH"] = "/usr/bin:/bin"
            p = subprocess.run([*shlex.split(args.candidate), *argv], cwd=d, env=env, capture_output=True,
                               text=True, timeout=600)  # fmt: skip
            same = (p.returncode, p.stdout, p.stderr) == fs
            differ += not same
            line += f"; candidate status {p.returncode}, {'same' if same else 'DIFFERENT'}"
        print(line)
        for stream, text in (("out", fs[1]), ("err", fs[2])) if args.show else ():
            for t in text.splitlines()[-args.show :]:
                print(f"    {stream}| {t[:200]}")
    if args.candidate:
        print(f"{differ} cases differ")
    return 1 if differ else 0


def heads(_args: argparse.Namespace) -> int:
    for h in HEADS:
        mri = subject_mri(h)
        names = sorted({n for c in CALLS.values() for n in (*c["files"], c["out"])})
        missing = [n for n in names if not (mri / n).is_file()]
        print(f"{h}: {'complete' if not missing else 'missing ' + ', '.join(missing)}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    def add(name: str, *, heads: bool = False, one_head: bool = False) -> argparse.ArgumentParser:
        p = sub.add_parser(name)
        if heads:
            p.add_argument("--heads", default=",".join(HEADS))
        if one_head:
            p.add_argument("--head", default="ds000005-sub-01", choices=list(HEADS))
        if heads or one_head:
            p.add_argument("--calls", default=",".join(CALLS))
        return p

    add("heads")
    add("labels-limit")
    p = add("runs", heads=True)
    p.add_argument("--seeds", default="")
    p.add_argument("--settings", default="", help=f"of {', '.join(SETTINGS)}")
    p.add_argument("--threads", type=int, default=1)
    p.add_argument(
        "--threads-check", default="", help="<head>:<n>,...: the recorded inputs at n threads"
    )
    p.add_argument("--budget", type=int, default=4)
    p.add_argument("--log")
    p = add("snapshot", one_head=True)
    p.add_argument("--threads", type=int, default=1)
    p = add("band", heads=True)
    p.add_argument("--write", action="store_true")
    p.add_argument("--no-score", action="store_true")
    p = add("downstream", heads=True)
    p.add_argument("--variants", default="recorded,p1,p2,p3,p4,p5,p6")
    p.add_argument("--budget", type=int, default=4)
    p.add_argument("--log")
    p = add("labels", heads=True)
    p.add_argument("--variants", required=True)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--budget", type=int, default=4)
    p.add_argument("--log")
    p = add("candidate", one_head=True)
    p.add_argument("--candidate", required=True)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--tag", default="c")
    p.add_argument("--realisation", default="recorded", choices=list(REALISATIONS))
    p = add("trial", heads=True)
    p.add_argument("--tag", required=True)
    p.add_argument("--candidate")
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--json")
    p = add("speed", heads=True)
    p.add_argument("--candidate", required=True)
    p.add_argument("--threads", default="1,4,8")
    p.add_argument("--repeats", type=int, default=3)
    p = add("cli", one_head=True)
    p.add_argument("--candidate")
    p.add_argument("--only")
    p.add_argument("--show", type=int, default=0)
    p = add("forms", one_head=True)
    p.add_argument("--variants", required=True)
    p.add_argument("--show", type=int, default=5)
    for name in ("job", "downstream-job", "labels-job"):
        p = sub.add_parser(name)
        p.add_argument("--head", required=True)
        p.add_argument("--variant", required=True)
        p.add_argument("--call", required=True, choices=list(CALLS))
        p.add_argument("--threads", type=int, default=1)
        p.add_argument("--again", action="store_true")
    args = ap.parse_args()
    table = {"heads": heads, "runs": runs, "snapshot": snapshot, "band": band, "downstream": downstream,
             "candidate": candidate, "trial": trial, "speed": speed, "cli": cli, "forms": forms, "job": job,
             "downstream-job": downstream_job, "labels": labels, "labels-job": labels_job, "labels-limit": labels_limit}  # fmt: skip
    return table[args.cmd](args)


if __name__ == "__main__":
    raise SystemExit(main())
