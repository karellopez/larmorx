# SPDX-License-Identifier: Apache-2.0
"""``recon-all -i <file of a DICOM series> -autorecon1`` with larmorx's programs against FreeSurfer 8.2.0's own
recorded run: one JSON file from what the replay tool and ``whole_stream.py finished`` say.

    python -P validation/probes/fs-dicom-series/autorecon1.py <recording> --replays <reproduce.json> <fix.json>
        --finished <reproduce.log> <fix.log> --runs <reproduce's recon-all.out> <fix's> --json autorecon1.json

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS. The README says how each of them is made."""

from __future__ import annotations

import argparse
import ast
import json
import re
from pathlib import Path

#: The line recon-all's ``fs_time`` prints when a program ends.
ENDED = re.compile(r"(?m)^@#@FSTIME +\S+ (\S+) N \d+ e ([0-9.]+) ")
MODES = ("reproduce", "fix")


def seconds(out: Path) -> list[tuple[str, float]]:
    text = out.read_text(encoding="utf-8", errors="replace")
    return [(Path(p).name, float(s)) for p, s in ENDED.findall(text)]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("recording", type=Path)
    for name in ("replays", "finished", "runs"):
        ap.add_argument(f"--{name}", nargs=2, type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    a = ap.parse_args()
    theirs = seconds(a.recording / "recon-all.out")
    rows = [{"step": k, "program": p, "FreeSurfer": s} for k, (p, s) in enumerate(theirs, start=1)]
    whole = {}
    for mode, replays, finished, run in zip(MODES, a.replays, a.finished, a.runs, strict=True):
        alone = {}
        for r in json.loads(replays.read_text(encoding="utf-8")):
            bad = [f for f in r["files"] if f["verdict"] in ("differs", "missing", "extra")]
            told = "; ".join(f"{f['path']}: {f['detail'].split('; ')[-1]}" for f in bad)
            alone[int(r["step"].split("-")[0])] = told or "the same files"
        ours = seconds(run)
        assert [p for p, _ in ours] == [p for p, _ in theirs], "other programs, or another order"
        for row, (_, s) in zip(rows, ours, strict=True):
            row[mode] = {"alone": alone.get(row["step"], ""), "seconds in the run": s}
        *lines, last = finished.read_text(encoding="utf-8").splitlines()
        counts = ast.literal_eval(last[last.index("{") :])
        whole[mode] = {
            "files": counts,
            "differ": [ln for ln in lines if ": differs" in ln or ": missing" in ln],
        }
    info = (a.recording / "RUN_INFO.txt").read_text(encoding="utf-8")
    threads = re.search(r"^threads: (\d+)", info, re.M)[1]
    a.json.write_text(
        json.dumps({"threads": int(threads), "steps": rows, "whole": whole}, indent=1) + "\n",
        encoding="utf-8",
    )
    print(f"{len(rows)} steps; " + "; ".join(f"{m}: {whole[m]['files']}" for m in MODES))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
