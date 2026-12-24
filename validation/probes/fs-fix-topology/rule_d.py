# SPDX-License-Identifier: Apache-2.0
"""Rule D's measurement of mris_fix_topology's five kept behaviours (FS-1563, FS-1564, FS-1567, FS-1568, and FS-627, the
distribution the patches' normals are compared with): does correcting them make the genetic search find better patches?

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs a build of the replica).

recon-all's recorded ``mris_fix_topology`` calls (every head of the classic and v8 recordings, both hemispheres) run with a
measuring build of the port (``crates-freesurfer/larmorx-freesurfer-defect/tools/rule_d_patch.py``; ``reproduce``, one
thread), which prints the fitness of the patch each defect's search ends with. The variants: FreeSurfer's behaviour with the
recorded seed and two others (the search's own spread), each correction alone, the four together with the three seeds. One
line of JSON per run in ``--out``; a run found there is not made again, so the measurement can be stopped and continued.

    nice -n 19 scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-fix-topology/rule_d.py \\
        --port <measuring build> --work <folder> --out rule_d.jsonl --jobs 3
    python -P validation/probes/fs-fix-topology/rule_d.py --out rule_d.jsonl --report

FS-627 changes the fitness itself (the distribution the patch's normals are compared with), so two fitnesses do not
compare: ``--terms`` keeps each term of the kept patches (the image at the faces, at the vertices and in the volume, the
curvatures, the normals) and reports them one by one, the normals' own left out of the ``rest``.

The report: for every variant, over the defects both it and the base (seed 1234) corrected, how many patches are better,
worse and the same, ``p`` (the sign test: how likely so uneven a split is by chance), the median and mean difference of the
fitness (a log-likelihood: higher is better), the median size of the differences, the time beside the base's, and the
defects left out because one of the two found no acceptable patch.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import greedy  # noqa: E402
import prog  # noqa: E402

ALL = "1563,1564,1567,1568"
#: (the corrections, the seed)
VARIANTS = [
    ("", 1234), (ALL, 1234), ("1563", 1234), ("1564", 1234), ("1567", 1234), ("1568", 1234),
    ("", 1235), (ALL, 1235), ("", 1236), (ALL, 1236),
]  # fmt: skip
#: ``--terms``: FS-627 changes one term of the fitness itself, so its patches are compared with the uncorrected
#: search's term by term, but for that one (and the spread is two other seeds').
TERMS_VARIANTS = [("", 1234), ("627", 1234), ("", 1235)]
RULED = re.compile(r"^RULED defect (\d+) fitness (\S+) vertices (-?\d+)$", re.M)
TERMS = re.compile(r"^TERMS defect (\d+) rest (\S+) face (\S+) vertex (\S+) volume (\S+) curvature (\S+) normals (\S+)$", re.M)  # fmt: skip
NAMES = ("rest", "face", "vertex", "volume", "curvature", "normals")
#: below it a fitness holds the search's penalty (1e7) for a patch it would refuse
REFUSED = -1e6
LOCK = threading.Lock()


def steps(ws: Path) -> list[tuple[str, str]]:
    """Every recorded mris_fix_topology step of the runs at four threads."""
    out = []
    for run in sorted((ws / "oracles" / "freesurfer-8.2.0" / "runs").iterdir()):
        if run.name.endswith(("-classic", "-v8")):
            r = subprocess.run(
                [sys.executable, "-m", "larmorx_validation", "freesurfer-replay", "steps", run.name],
                check=True, capture_output=True, text=True,
            )  # fmt: skip
            words = (x.split() for x in r.stdout.splitlines() if " mris_fix_topology " in x)
            out += [(run.name, w[0]) for w in words]
    return out


def inputs(run: str, step: str, work: Path) -> tuple[Path, list[str], str, str]:
    """The step's inputs (kept in ``work``), its words, its subject and hemisphere."""
    kept = work / f"{run}-{step}"
    words = kept / "command.json"
    if not words.is_file():
        shutil.rmtree(kept, ignore_errors=True)
        rebuilt = work / f"rebuilt-{run}-{step}"
        shutil.rmtree(rebuilt, ignore_errors=True)
        cmd = greedy.rebuild(run, step, rebuilt)
        greedy.case_inputs(rebuilt / "subjects", cmd[-2], cmd[-1], kept)
        shutil.rmtree(rebuilt)
        words.write_text(json.dumps(cmd), encoding="utf-8")
    cmd = json.loads(words.read_text(encoding="utf-8"))
    return kept, cmd[1:-2], cmd[-2], cmd[-1]


def one(a: argparse.Namespace, env: dict, run: str, step: str, rules: str, seed: int) -> None:
    with LOCK:
        kept, words, subject, hemi = inputs(run, step, a.work)
    d = a.work / f"run-{run}-{step}-{rules.replace(',', '+') or 'base'}-{seed}"
    shutil.rmtree(d, ignore_errors=True)
    shutil.copytree(kept, d)
    words = list(words)
    words[words.index("-seed") + 1] = str(seed)
    cmd = [str(a.port), "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer",
           prog.PROGRAM, "-sdir", ".", *words, subject, hemi]  # fmt: skip
    t0 = time.monotonic()
    r = subprocess.run(cmd, env={**env, "LARMORX_RULE_D": rules}, cwd=d, capture_output=True,
                       text=True, timeout=14400)  # fmt: skip
    out = d / subject / "surf" / f"{hemi}.orig.premesh"
    row = {
        "run": run, "step": step, "hemi": hemi, "rules": rules, "seed": seed,
        "status": r.returncode, "seconds": round(time.monotonic() - t0, 1),
        "defects": {n: [float(f), int(v)] for n, f, v in RULED.findall(r.stderr + r.stdout)},
        "terms": {n: [float(v) for v in t] for n, *t in TERMS.findall(r.stderr + r.stdout)},
        "surface": hashlib.sha256(out.read_bytes()).hexdigest() if out.is_file() else "",
    }  # fmt: skip
    shutil.rmtree(d)
    with LOCK, a.out.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(row) + "\n")


def report(rows: list[dict]) -> None:
    held = {(r["run"], r["step"], r["rules"], r["seed"]): r for r in rows if r["status"] == 0}
    print(f"{len(rows)} runs, {len(rows) - len(held)} not ended with status 0\n")
    print("| Corrected | Seed | Hemispheres | Defects | Better | Worse | Same | p | Median | Mean (its error) | "
          "Median size | Time | Refused: it, the base |")  # fmt: skip
    print("|---" * 13 + "|")
    for rules, seed in VARIANTS[1:]:
        better = worse = same = 0
        diffs, ratio, hemis = [], [], 0
        refused = [0, 0]
        for (run, step, x, s), r in held.items():
            base = held.get((run, step, "", 1234))
            if (x, s) != (rules, seed) or base is None:
                continue
            hemis += 1
            ratio.append(r["seconds"] / base["seconds"])
            for n in base["defects"].keys() & r["defects"].keys():
                pair = (r["defects"][n][0], base["defects"][n][0])
                if min(pair) < REFUSED:
                    refused[0] += pair[0] < REFUSED
                    refused[1] += pair[1] < REFUSED
                    continue
                e = pair[0] - pair[1]
                diffs.append(e)
                better += e > 0
                worse += e < 0
                same += e == 0
        if diffs:
            p = sign_test(better, worse)
            error = statistics.stdev(diffs) / math.sqrt(len(diffs)) if len(diffs) > 1 else 0.0
            print(f"| {rules or 'FreeSurfer'} | {seed} | {hemis} | {len(diffs)} | {better} | {worse} | {same} | {p:.2f} | "
                  f"{statistics.median(diffs):+.3f} | {statistics.fmean(diffs):+.3f} ({error:.3f}) | "
                  f"{statistics.median(map(abs, diffs)):.3f} | {statistics.median(ratio):.2f} | "
                  f"{refused[0]}, {refused[1]} |")  # fmt: skip


def sign_test(better: int, worse: int) -> float:
    """How likely a split at least this uneven is when neither side is better."""
    n = better + worse
    return min(1.0, 2 * sum(math.comb(n, k) for k in range(min(better, worse) + 1)) / 2**n) if n else 1.0  # fmt: skip


def report_terms(rows: list[dict]) -> None:
    """Each term of the kept patches' fitness, beside the uncorrected search's (seed 1234)."""
    held = {(r["run"], r["step"], r["rules"], r["seed"]): r for r in rows if r["status"] == 0}
    print("| Corrected | Seed | Hemispheres | Defects | Term | Better | Worse | Same | p | Mean difference (its error) |")  # fmt: skip
    print("|---" * 10 + "|")
    for rules, seed in TERMS_VARIANTS[1:]:
        pairs, hemis = [], 0
        for (run, step, x, s), r in held.items():
            base = held.get((run, step, "", 1234))
            if (x, s) != (rules, seed) or base is None:
                continue
            hemis += 1
            pairs += [
                (r["terms"][n], base["terms"][n])
                for n in base["terms"].keys() & r["terms"].keys()
                if min(r["defects"][n][0], base["defects"][n][0]) >= REFUSED
            ]
        for k, name in enumerate(NAMES if pairs else ()):
            e = [a[k] - b[k] for a, b in pairs]
            better, worse = sum(v > 0 for v in e), sum(v < 0 for v in e)
            error = statistics.stdev(e) / math.sqrt(len(e)) if len(e) > 1 else 0.0
            print(f"| {rules or 'FreeSurfer'} | {seed} | {hemis} | {len(e)} | {name} | {better} | {worse} | "
                  f"{len(e) - better - worse} | {sign_test(better, worse):.2f} | {statistics.fmean(e):+.3f} ({error:.3f}) |")  # fmt: skip


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=Path)
    ap.add_argument("--work", type=Path)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--terms", action="store_true", help="FS-627: the kept patches' terms")
    ap.add_argument("--runs", nargs="+", default=[], help="these recordings only")
    a = ap.parse_args(argv)
    rows = []
    if a.out.is_file():
        rows = [json.loads(x) for x in a.out.read_text(encoding="utf-8").splitlines()]
    if a.report:
        (report_terms if a.terms else report)(rows)
        return 0
    ws = prog.workspace()
    if ws is None or a.port is None or a.work is None:
        raise SystemExit("a workspace with oracles/, --port and --work are needed")
    a.work.mkdir(parents=True, exist_ok=True)
    a.work, a.port, a.out = a.work.resolve(), a.port.resolve(), a.out.resolve()
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "USER": "measure"}
    env.update(prog.freesurfer_env())
    done = {(r["run"], r["step"], r["rules"], r["seed"]) for r in rows}
    known = [(run, step) for run, step in steps(ws) if not a.runs or run in a.runs]
    todo = [(run, step, x, s) for x, s in (TERMS_VARIANTS if a.terms else VARIANTS)
            for run, step in known if (run, step, x, s) not in done]  # fmt: skip
    print(f"{len(todo)} runs to make", flush=True)
    with ThreadPoolExecutor(a.jobs) as pool:
        for f in [pool.submit(one, a, env, *t) for t in todo]:
            f.result()
    print("RULE-D-DONE", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
