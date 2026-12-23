# SPDX-License-Identifier: Apache-2.0
"""mri_ca_label's validation record from the replica's runs: ``docs/validation/freesurfer-mri-ca-label.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the whole program's case summaries (``program.py --json``), the step-by-step sets (``check.py
--json``), the replay tool's reports of recon-all's recorded step (``larmorx_validation
freesurfer-replay run --json``, one file per run and mode: only their verdicts and exit statuses are
kept, never their paths), the memory figures of ``tests/parity/test_memory_peak.py`` (its printed
lines) and the speed log of ``validation/probes/fs-speed/time_ca_label.sh`` (each line one pair), and
writes the record with the commit the runs were made from (a clean one: a record stamped ``-dirty`` is
redone). A head whose recorded step the default reproduces has no label changed by it.

    python -P validation/probes/fs-calabel/record.py --program <p1.json> <p4.json> \\
        --sets <set.json> ... --replay reproduce:<dir> fix:<dir> --memory <memory.log> \\
        --speed <time.log> ... [--commit <sha>] [--measured <text>] [--out <folder>]
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import statistics
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
NAME = "freesurfer-mri-ca-label"


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def program(p: Path) -> dict:
    """The summary, with how the official program ended counted from the cases themselves."""
    d = json.loads(p.read_text(encoding="utf-8"))
    ends = [c["status"] for c in d["cases"]]
    ok = sum(e == 0 for e in ends)
    crashed = sum(str(e).startswith("CRASH") for e in ends)
    return {
        **d["summary"],
        "official_ok": ok,
        "official_crash": crashed,
        "official_error": len(ends) - ok - crashed,
    }


def replays(mode: str, d: Path) -> list[dict]:
    rows = []
    for f in sorted(d.glob(f"cal-*-{mode}.json")):
        for step in json.loads(f.read_text(encoding="utf-8")):
            rows.append(
                {
                    "run": step["run"],
                    "step": step["step"],
                    "mode": mode,
                    "verdict": step["verdict"],
                    "exit": step["exit"]["replayed"],
                }
            )
    return rows


def speed(logs: list[Path]) -> list[dict]:
    per: dict[tuple[int, str], dict[str, list[float]]] = {}
    for log in logs:
        for line in log.read_text(encoding="utf-8").splitlines():
            m = re.match(
                r"\d+ ca_label threads=(\d+) \| official rc=0 ([\d.]+) s (\d+) kB \| "
                r"port \((\w+)\) rc=0 ([\d.]+) s (\d+) kB \| same",
                line,
            )
            if not m:
                continue
            v = per.setdefault(
                (int(m.group(1)), m.group(4)),
                {"official": [], "port": [], "official_kib": [], "port_kib": []},
            )
            v["official"].append(float(m.group(2)))
            v["official_kib"].append(float(m.group(3)))
            v["port"].append(float(m.group(5)))
            v["port_kib"].append(float(m.group(6)))
    return [
        {
            "threads": t,
            "mode": mode,
            "runs": len(v["port"]),
            "official_s": v["official"],
            "port_s": v["port"],
            "official_median_s": round(statistics.median(v["official"]), 1),
            "port_median_s": round(statistics.median(v["port"]), 1),
            "official_peak_mib": round(statistics.median(v["official_kib"]) / 1024, 1),
            "port_peak_mib": round(statistics.median(v["port_kib"]) / 1024, 1),
        }
        for (t, mode), v in sorted(per.items())
    ]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--program", type=Path, nargs="+", required=True)
    ap.add_argument("--sets", type=Path, nargs="*", default=[])
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--speed", type=Path, nargs="+", required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument("--measured", default="", help="what ran beside the timings, and their build")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    programs = [program(p) for p in a.program]
    sets = [json.loads(p.read_text(encoding="utf-8")) for p in a.sets]
    steps = []
    for r in a.replay:
        mode, _, d = r.partition(":")
        steps += replays(mode, Path(d))
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in re.findall(
            r"mri_ca_label ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
            a.memory.read_text(encoding="utf-8", errors="replace"),
        )
    ]
    changed = {s["run"]: 0 for s in steps if s["mode"] == "fix" and s["verdict"] == "reproduced"}
    rec = {
        "tool": "mri_ca_label",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.6-07 to 3.6-10 (mri_ca_label, the whole program)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "program": programs,
        "sets": sets,
        "recorded_steps": steps,
        "labels_changed_by_default": changed,
        "memory": memory,
        "speed": speed(a.speed),
        "speed_measured": a.measured,
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    def threads(n: int) -> str:
        return f"{n} thread{'s' if n != 1 else ''}"

    md = [
        "# Validation: FreeSurfer's `mri_ca_label` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-calabel/record.py` (the whole program: "
        "recon-all's call and every option).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_ca_label/) on the atlas "
        "functions of larmorx-freesurfer-gca (the labelling, its Markov field, the topology rule, "
        "the renormalization by structure alignment), the volume and filter functions of "
        "larmorx-freesurfer-volume and -filter, the larmorx-freesurfer program "
        "(`larmorx-freesurfer [--n-threads N] [--upstream-defects reproduce|fix] freesurfer "
        "mri_ca_label ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_ca_label), "
        "its own source's functions one at a time (the fs-calabel probe), and recon-all's recorded "
        "calls on the FreeSurfer reference heads.",
        "",
        "## recon-all's recorded step",
        "",
        "The replay tool (`larmorx_validation freesurfer-replay`): `-relabel_unlikely 9 .3 -prior "
        "0.5 -align norm.mgz transforms/talairach.m3z RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz`, "
        "replayed with the port; the labels, the label intensities' file and the exit status "
        "compared:",
        "",
    ]
    for mode in ("reproduce", "fix"):
        rows = [s for s in steps if s["mode"] == mode]
        ok = sum(s["verdict"] == "reproduced" for s in rows)
        rest = ", ".join(f"{s['run']} {s['verdict']}" for s in rows if s["verdict"] != "reproduced")
        md.append(
            f"- `{mode}`: {ok} of {len(rows)} steps reproduced"
            + (f" ({rest})" if rest else "")
            + "."
        )
    md += [
        "",
        "Voxels whose label the default changes from FreeSurfer's: "
        + ", ".join(f"{r} {n}" for r, n in changed.items())
        + ". (The default differs in the last bits of the logarithms; no label of these heads "
        "depends on them.)",
        "",
        "## The whole program against the official one",
        "",
        "`validation/probes/fs-calabel/program.py`: command lines on small synthetic atlases and "
        "images (up to 32^3; with and without neighbour statistics, with hypointensities, as a "
        "temporal lobe's, of two inputs, with gradient inputs), every option, its messages and "
        "failures; the official program at one thread through the oracle-output cache, the port at "
        "the thread count given; exit status, both streams (times, peak memory and the thread count "
        "masked) and every file written. Not compared: the extra volumes of `-debug`, ported from the "
        "source only (no official run sets a diagnostic flag):",
        "",
    ]
    for p in programs:
        md.append(
            f"- the port at {threads(p['threads'])}: {p['cases']} cases (the official program "
            f"succeeds in {p['official_ok']}, ends with an error in {p['official_error']} and "
            f"crashes in {p['official_crash']}: there the files and messages before its end are "
            f"compared); `reproduce` "
            f"{p.get('reproduce_identical', 0)} identical, {p.get('reproduce_different', 0)} "
            f"different, {p.get('reproduce_not_ported', 0)} not ported; `fix` "
            f"{p.get('fix_identical', 0)} identical, {p.get('fix_noted', 0)} different with a "
            f"notice, {p.get('fix_different', 0)} without one."
        )
    md += [
        "",
        "## The steps one at a time",
        "",
        "`validation/probes/fs-calabel/check.py`: FreeSurfer's own functions against the port's on the "
        "recorded heads, every line compared (the labels', atlas's and images' hashes after each "
        "step, the messages). `aseg`: recon-all's call step by step, with the likelihood and the "
        "ordered probabilities of its labels; `options`, `options2`: the options' steps on the "
        "recorded labels; `temporal`: `-tl`'s step, FreeSurfer's function given the memory it lacks "
        "(FS-1440), against the default:",
        "",
    ]
    for s in sets:
        for run, modes in s["results"].items():
            said = "; ".join(f"`{m}` {v}" for m, v in modes.items())
            md.append(f"- `{s['set']}` on {run}, the port at {threads(s['threads'])}: {said}.")
    md += [
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRI_CA_LABEL_CASES`; the rule: at most 10 % above "
        "FreeSurfer's peak plus 8 MiB):",
        "",
    ]
    for m in memory:
        md.append(
            f"- `{m['case']}` ({m['mode']}): larmorx {m['larmorx_mib']} MiB, FreeSurfer "
            f"{m['freesurfer_mib']} MiB."
        )
    md += [
        "",
        "## Speed",
        "",
        "`validation/probes/fs-speed/time_ca_label.sh`: recon-all's whole call on ds000005, both "
        "programs one after the other in one memory box, the same thread count on both sides "
        "(FreeSurfer runs it on one thread whatever the count)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    for v in rec["speed"]:
        md.append(
            f"- {threads(v['threads'])} ({v['mode']}): FreeSurfer {v['official_median_s']} s, "
            f"larmorx {v['port_median_s']} s ({v['runs']} run{'s' if v['runs'] != 1 else ''}; peaks "
            f"{v['official_peak_mib']} and {v['port_peak_mib']} MiB)."
        )
    md += [
        "",
        "## Defects",
        "",
        "FS-1424 to FS-1440 and FS-1800 to FS-1804 (`docs/findings/upstream-defects.md`; the "
        "mechanisms in `docs/findings/freesurfer-mri-ca-label.md`), with FS-01, FS-271, FS-291, "
        "FS-1352, FS-1353 and FS-1378 from the library modules.",
        "",
    ]
    (a.out / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']}) in {a.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
