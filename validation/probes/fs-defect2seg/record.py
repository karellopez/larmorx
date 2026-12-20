# SPDX-License-Identifier: Apache-2.0
"""defect2seg's validation record from the replica's runs: ``docs/validation/freesurfer-defect2seg.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads ``prog.py --compare``'s and ``--real``'s JSON, the replay tool's JSON reports of recon-all's
recorded steps (one folder per mode), the memory figures of ``tests/parity/test_memory_peak.py``
(its printed lines), ``prog.py --time``'s JSON and the golden values, and writes the record with
the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-defect2seg/record.py --compare <compare.json> \\
        --real <real.json> [--real <real4.json>] --replays <dir with reproduce/ and fix/> \\
        --memory <memory.log> --times <times.json> --golden <sha> --golden-fix <sha> \\
        --beside "<what else ran during the timings>"
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
NAME = "freesurfer-defect2seg"


def commit() -> str:
    head = subprocess.run(
        ["git", "-C", str(REPO), "rev-parse", "--short=12", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    dirty = subprocess.run(
        ["git", "-C", str(REPO), "status", "--porcelain", "--untracked-files=no"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    return head + ("-dirty" if dirty else "")


def replays(folder: Path) -> dict:
    """The replay tool's reports in ``folder/<mode>/*.json``: per mode, steps and their verdicts,
    the files' verdicts, how many segmentations had the same voxels."""
    out = {}
    for mode in ("reproduce", "fix"):
        steps, verdicts, files, voxels, runs = 0, {}, {}, 0, set()
        for p in sorted((folder / mode).glob("*.json")):
            d = json.loads(p.read_text(encoding="utf-8"))
            for r in d if isinstance(d, list) else [d]:
                steps += 1
                runs.add(r["run"])
                verdicts[r["verdict"]] = verdicts.get(r["verdict"], 0) + 1
                for f in r["files"]:
                    files[f["verdict"]] = files.get(f["verdict"], 0) + 1
                    voxels += "voxels: the same values" in f["detail"]
        out[mode] = {"runs": len(runs), "steps": steps, "verdicts": verdicts, "files": files,
                     "segmentation_voxels_same": voxels}  # fmt: skip
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--compare", type=Path, required=True)
    ap.add_argument("--real", type=Path, action="append", required=True)
    ap.add_argument("--replays", type=Path, required=True)
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--times", type=Path, required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    stamp = commit()
    cmp_ = json.loads(a.compare.read_text(encoding="utf-8"))
    cases = cmp_["cases"]
    fixed_ids = sorted({i for c in cases if c["fix"] != "fix-identical" for i in c["fix_ids"]})
    compare = {
        "cases": len(cases),
        "reproduce_identical": sum(c["reproduce"] == "identical" for c in cases),
        "fix_identical": sum(c["fix"] == "fix-identical" for c in cases),
        "fix_explained": sum(c["fix"] == "fix-explained" for c in cases),
        "fix_unexplained": sum(c["fix"] == "fix-unexplained" for c in cases),
        "fix_notices": fixed_ids,
    }
    real = [row for p in a.real for row in json.loads(p.read_text(encoding="utf-8"))]
    rep = replays(a.replays)
    memory = []
    pat = re.compile(r"defect2seg (\S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)")
    for mm in pat.finditer(a.memory.read_text(encoding="utf-8")):
        memory.append({"run": mm[1], "mode": mm[2], "larmorx_mib": float(mm[3]),
                       "freesurfer_mib": float(mm[4])})  # fmt: skip
    times = json.loads(a.times.read_text(encoding="utf-8"))
    speed = []
    for n in sorted(times, key=int):
        t = times[n]
        speed.append(
            {
                "threads": int(n),
                "calls": t["calls"],
                "rounds": t["rounds"],
                "freesurfer_s": round(t["total"]["freesurfer"], 2),
                "port_s": round(t["total"]["port"], 2),
                "port_faster_in_every_call": t["port_faster_every_call"],
                "call_medians_s": {
                    side: {k: round(v, 3) for k, v in t["medians"][side].items()}
                    for side in ("freesurfer", "port")
                },
                "exit_ok": t["exits_ok"],
            }
        )
    payload = {
        "name": NAME,
        "tool": "defect2seg (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-topology (src/defect2seg/) on the volumes "
        "crate's shell model (src/script.rs), running mri_label2label, mri_label2vol and "
        "mris_defects_pointset in its process, the larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official tcsh script ($FREESURFER_HOME/bin/defect2seg) "
        "and the files its recon-all runs recorded (oracles/freesurfer-8.2.0/runs/)",
        "replays": rep,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix},
        "compare": compare,
        "real": real,
        "memory": memory,
        "speed": {"rows": speed, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    r, f = rep["reproduce"], rep["fix"]
    lines = [
        "# Validation: FreeSurfer's `defect2seg` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-defect2seg/record.py` (queue item 3.4-31; "
        "the whole script).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer defect2seg ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## recon-all's recorded steps",
        "",
        "`defect2seg --s <subject> --cortex`, once per stream on each of the six heads, replayed "
        "with the replay tool (`larmorx_validation freesurfer-replay`, the subject rebuilt as it "
        "was before the step, the port at one thread):",
        "",
    ]
    for mode, x in (("reproduce", r), ("the default", f)):
        lines.append(
            f"- {mode}: {x['steps']} steps on {x['runs']} runs: "
            + ", ".join(f"{v} {k}" for k, v in sorted(x["verdicts"].items()))
            + "; files: "
            + ", ".join(f"{v} {k}" for k, v in sorted(x["files"].items()))
            + f"; the segmentation's voxels the same in {x['segmentation_voxels_same']}."
        )
    lines += [
        "",
        "The labels and point sets are identical. `mri/surface.defects.mgz` holds a colour table "
        "of random colours (FreeSurfer's FS-04: recon-all sets no `FREESURFER_SEED`, so two "
        "official runs differ there too); its voxels are the same. The log differs only where the "
        "replay tool expects (dates, times, the process number) and in `uname -a`'s kernel "
        "release, updated on the machine since the recording.",
        "",
        "## Every option, message and failure",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/defect2seg_golden.rs` (the example "
        "`fs_defect2seg_golden` writes the same inputs for the official script): "
        f"{compare['cases']} cases on two surfaces tessellated from 32^3 volumes with defect "
        "numbers by vertex, an integer segmentation for the cortex labels, a stand-in "
        "`FREESURFER_HOME` and a subject without a label folder: `--s` with and without `--cortex`, "
        "`--lh-only`, `--rh-only` and both, the explicit form with both hemispheres and one, "
        "`--cortex` without `--s` (FS-1503), `--log` and `--nolog` with `--s` (FS-1508), the "
        "temporary folder kept, given and removed, a log in a missing folder, `--sd` (FS-1506), "
        "every check, no output, short `--lh` (FS-1507), a missing value, an unknown flag, the "
        "usage, `--help`, `--version`, `-version` inside a name (FS-1274), `SUBJECTS_DIR` unset "
        "with and without `--s` (FS-1505), `FREESURFER_HOME` unset, `FS_GII`, `PBS_JOBID`, a step "
        "that fails, a point set in a missing folder (FS-1400), a label folder missing, an output "
        "folder under a file; `FREESURFER_SEED=1234`. Each case's canonical text (status, both "
        "streams, every file written, what varies masked), hashed:",
        "",
        f"- The official script (`prog.py --compare`): **{compare['reproduce_identical']} of "
        f"{compare['cases']} identical** with `reproduce`; the value `{a.golden}`, the port's "
        "`reproduce` on every platform at 1 and 4 threads.",
        f"- The default: {compare['fix_identical']} identical, {compare['fix_explained']} "
        f"different each with its notice ({', '.join(compare['fix_notices'])}), "
        f"{compare['fix_unexplained']} without one; `{a.golden_fix}`.",
        "",
        "## Real heads, seeded",
        "",
        "`prog.py --real`: recon-all's call on the recorded heads' files with "
        "`FREESURFER_SEED=1234` (the colour table then fixed), the official script against the "
        "port in both modes, every output byte for byte, both streams and the log:",
        "",
    ]
    for row in real:
        lines.append(
            f"- {row['run']} at {row['threads']} thread{'s' if row['threads'] > 1 else ''}: "
            f"reproduce {'the same' if row['reproduce_same'] else 'DIFFERENT'}, the default "
            f"{'the same' if row['fix_same'] else 'DIFFERENT'}."
        )
    lines += [
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_defect2seg_replica_needs_no_more_memory_than_"
        "freesurfer` (recon-all's call on ds000005 sub-01's classic files, one thread; "
        "FreeSurfer's peak is its largest program's, the port runs the three programs in one "
        "process; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):",
        "",
    ]
    for mm in memory:
        lines.append(
            f"- {mm['run']} ({mm['mode']}): {mm['larmorx_mib']:.1f} MiB, FreeSurfer "
            f"{mm['freesurfer_mib']:.1f} MiB."
        )
    lines += [
        "",
        "## Speed",
        "",
        "`prog.py --time`: recon-all's call on four runs, FreeSurfer's script and the port "
        "alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for "
        "FreeSurfer, whose surface reads have OpenMP loops; `--n-threads` for the port), each "
        f"call's median over the rounds, summed. Beside the timings: {a.beside or 'not stated'}.",
        "",
    ]
    for t in speed:
        lines.append(
            f"- {t['threads']} thread{'s' if t['threads'] > 1 else ''}: {t['calls']} calls, "
            f"{t['rounds']} rounds; FreeSurfer {t['freesurfer_s']:.2f} s, port "
            f"**{t['port_s']:.2f} s** (the port faster in every call: "
            f"{'yes' if t['port_faster_in_every_call'] else 'no'}; exit statuses 0: "
            f"{'yes' if t['exit_ok'] else 'no'})."
        )
    lines += [
        "",
        "## Defects",
        "",
        "FS-1503 (`--cortex` without `--s` cannot work), FS-1504 (the minutes are the seconds "
        "divided by 50), FS-1505 (no `SUBJECTS_DIR` stops the explicit form), FS-1506 (`--sd` "
        "ends the script with status 0, nothing done), FS-1507 (`--lh`, `--rh` say three "
        "arguments for four), FS-1508 (`--s` ignores `--log` and `--nolog`); the shell's FS-1274, "
        "FS-1277, FS-1278. Each corrected by default, FreeSurfer's behaviour with `reproduce` "
        "(`docs/findings/freesurfer-defect2seg.md`, closed to clean-room implementers; the "
        "behaviour in `specs/defect2seg.md` §5).",
        "",
    ]
    (a.out / f"{NAME}.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote {a.out / NAME}.json and .md from {stamp}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
