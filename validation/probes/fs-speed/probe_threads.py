# SPDX-License-Identifier: Apache-2.0
"""An open probe's cases run with the port on several thread counts: the same verdict on each.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each thread count, the open probe ``validation/investigations/<probe>/compare.py`` runs its
cases with the candidate ``<larmorx-freesurfer> --n-threads <n> --upstream-defects {mode}
freesurfer <program>`` against FreeSurfer 8.2.0's official program (one thread, through the
oracle-output cache: served after the first run); its JSON summary is kept as
``<out>/<probe>-s<seed>-t<n>.json``. Then each case's row (the exit statuses, the differences from
the official run, the notices' IDs, the verdict; for a counted case, whose official run may change
from run to run, only the port's exit status and notices) on every count must equal the row on the
first count: the port's answer does not depend on its threads (relay 61 of track D, the user's rule of
2026-11-30). Run it inside a memory box; the probes refuse diagnostic settings themselves.

    scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-speed/probe_threads.py \\
        --probe freesurfer-mri-binarize-probe --program mri_binarize --bin <larmorx-freesurfer> \\
        --seed 1 --threads 1 2 3 5 8 --out <folder> [-- <the probe's own options>]
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]

#: Row fields that hold text tails or times (they may differ by a path or a clock, never by a
#: verdict).
VOLATILE = ("tails", "seconds", "time")


def clean(x):
    if isinstance(x, dict):
        return {k: clean(v) for k, v in x.items() if k not in VOLATILE}
    if isinstance(x, list):
        return [clean(v) for v in x]
    return x


def port_side(row: dict) -> dict:
    """A row as the port's runs decide it. A counted case (``skip``: the official program reads
    memory it does not own, its own output may change from run to run, and the probes run such
    cases fresh) keeps only the port's exit status and notices: the differences from that run of
    the official program are not the port's."""
    row = clean(row)
    if any(isinstance(v, dict) and v.get("skip") for v in row.values()):
        row = {k: ({"exit": v.get("exit"), "notices": v.get("notices")} if isinstance(v, dict)
                   and "exit" in v else v)
               for k, v in row.items() if k != "official_exit"}  # fmt: skip
    return row


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--probe", required=True)
    ap.add_argument("--program", required=True)
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--threads", nargs="+", type=int, default=[1, 2, 3, 5, 8])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--reuse", action="store_true", help="compare the JSONs already in --out")
    ap.add_argument("rest", nargs="*", help="the probe's own options, after --")
    a = ap.parse_args(argv)
    script = REPO / "validation" / "investigations" / a.probe / "compare.py"
    a.out.mkdir(parents=True, exist_ok=True)
    rows: dict[int, dict] = {}
    for n in a.threads:
        js = a.out / f"{a.probe}-s{a.seed}-t{n}.json"
        cand = (
            f"{a.bin.resolve()} --n-threads {n} --upstream-defects {{mode}} freesurfer {a.program}"
        )
        code = "reused"
        if not (a.reuse and js.exists()):
            p = subprocess.run(
                [sys.executable, "-P", str(script), "--seed", str(a.seed), "--candidate", cand,
                 "--json", str(js), *a.rest],
                capture_output=True, text=True, check=False,
            )  # fmt: skip
            code = p.returncode
        summary = json.loads(js.read_text(encoding="utf-8"))
        rows[n] = {r.get("case"): port_side(r) for r in summary["rows"]}
        print(f"t{n}: exit {code}, {summary.get('cases')} cases, "
              f"{json.dumps(summary.get('verdicts'), sort_keys=True)}", flush=True)  # fmt: skip
    first = a.threads[0]
    same = True
    for n in a.threads[1:]:
        diff = sorted(
            c for c in rows[first].keys() | rows[n].keys() if rows[first].get(c) != rows[n].get(c)
        )
        same &= not diff
        print(
            f"t{n} against t{first}: {len(diff)} cases differ{': ' + str(diff[:10]) if diff else ''}"
        )
    print("SAME-ON-EVERY-COUNT" if same else "DIFFERS")
    return 0 if same else 1


if __name__ == "__main__":
    raise SystemExit(main())
