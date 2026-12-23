# SPDX-License-Identifier: Apache-2.0
"""mri_ca_register's validation record from the replica's runs: ``docs/validation/freesurfer-mri-ca-register.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the whole program's case summaries (``program.py --json``: the small, renormalization,
two-input and 16-bit cases against the official program), the piece-by-piece sets (``check.py
--json``), the replay tool's reports of recon-all's recorded step (``larmorx_validation
freesurfer-replay run --json``, one file per run and mode: only their verdicts and exit statuses are
kept, never their paths), the memory figures of ``tests/parity/test_memory_peak.py`` (its printed
lines) and the speed logs of ``validation/probes/fs-speed/time_ca_register.sh`` (each line one pair;
several logs of one head merged: medians per thread count), and writes the record with the commit
the runs were made from (a clean one: a record stamped ``-dirty`` is redone). Track A's relay 71
wrote it; the record itself waits for the heads' replays and the timings at the record's commit.

    python -P validation/probes/fs-careg/record.py --program <p1.json> <p4.json> \\
        --sets <set.json> ... --replay reproduce:<dir> fix:<dir> --memory <memory.log> \\
        --speed <label>:<time.log> ... [--commit <sha>] [--measured <text>] [--out <folder>]

Relay 78: the memory cases and FS-1419's reference of ``program.py``'s summary, the ``mlvs`` and
``farid`` sets (``fs-farid/check.py --json``), speed labels naming the call (recon-all's, or with
``-bigventricles`` or ``-align``).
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
NAME = "freesurfer-mri-ca-register"


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def replays(mode: str, d: Path) -> list[dict]:
    rows = []
    for f in sorted(d.glob("*.json")):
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


def speed(logs: list[Path]) -> dict:
    # the port's mode: `port rc=` (reproduce, before relay 72) or `port (<mode>) rc=`
    per: dict[tuple[int, str], dict[str, list[float]]] = {}
    for log in logs:
        for line in log.read_text(encoding="utf-8").splitlines():
            m = re.match(
                r"\d+ ca_register threads=(\d+) \| official rc=0 ([\d.]+) \| port (?:\((\w+)\) )?"
                r"rc=0 ([\d.]+) \| same",
                line,
            )
            if not m:
                continue
            key = (int(m.group(1)), m.group(3) or "reproduce")
            per.setdefault(key, {"official": [], "port": []})
            per[key]["official"].append(float(m.group(2)))
            per[key]["port"].append(float(m.group(4)))
    return {
        (str(t) if mode == "reproduce" else f"{t}-{mode}"): {
            "threads": t,
            "mode": mode,
            "runs": len(v["port"]),
            "official_s": v["official"],
            "port_s": v["port"],
            "official_median_s": round(statistics.median(v["official"]), 1),
            "port_median_s": round(statistics.median(v["port"]), 1),
            # the port's slowest run against FreeSurfer's fastest (the orchestrator's rule for two
            # rounds)
            "port_slowest_s": max(v["port"]),
            "official_fastest_s": min(v["official"]),
        }
        for (t, mode), v in sorted(per.items())
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--program", type=Path, nargs="+", required=True)
    ap.add_argument("--sets", type=Path, nargs="*", default=[])
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument(
        "--speed", nargs="+", required=True, help="<label>:<time log> (a label holds no colon)"
    )
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument(
        "--measured",
        default="",
        help="where the memory and speed figures were measured, when not at the record's commit",
    )
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    programs = []
    for p in a.program:
        j = json.loads(p.read_text(encoding="utf-8"))
        programs.append(j["summary"])
    sets = []
    for p in a.sets:
        j = json.loads(p.read_text(encoding="utf-8"))
        sets.append(j["summary"])
    steps = []
    for r in a.replay:
        mode, _, d = r.partition(":")
        steps += replays(mode, Path(d))
    mem = re.findall(
        r"mri_ca_register ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
        a.memory.read_text(encoding="utf-8", errors="replace"),
    )
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in mem
    ]
    logs: dict[str, list[Path]] = {}
    for s in a.speed:
        head, _, log = s.partition(":")
        logs.setdefault(head, []).append(Path(log))
    speeds = [{"head": h, "threads": speed(v)} for h, v in logs.items()]
    rec = {
        "tool": "mri_ca_register",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.3 (mri_ca_register, the whole program)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "program": programs,
        "sets": sets,
        "recorded_steps": steps,
        "memory": memory,
        "speed": speeds,
        "memory_speed_measured": a.measured,
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    md = [
        "# Validation: FreeSurfer's `mri_ca_register` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-careg/record.py` (the whole program: recon-all's "
        "call and the options ported, with a voxel-to-voxel transform or a previous morph).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_ca_register/) on the "
        "morph and atlas functions of larmorx-freesurfer-gca (the morph, its energies, gradient terms, "
        "step search, registration levels, fold removal, renormalization by structure alignment), "
        "the volume and filter functions of larmorx-freesurfer-volume and -filter, the "
        "larmorx-freesurfer program (`larmorx-freesurfer [--n-threads N] [--upstream-defects "
        "reproduce|fix] freesurfer mri_ca_register ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_ca_register), "
        "its library functions one at a time (the fs-careg probe), and recon-all's recorded calls on "
        "the FreeSurfer reference heads.",
        "",
        "## recon-all's recorded step",
        "",
        "The replay tool (`larmorx_validation freesurfer-replay`): recon-all's `mri_ca_register` call "
        "(`-nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz "
        "RB_all_2020-01-02.gca transforms/talairach.m3z`, the classic stream), replayed with the "
        "port; `talairach.m3z`, `talairach.label_intensities.txt` and the exit status compared:",
        "",
    ]
    for mode in ("reproduce", "fix"):
        rows = [s for s in steps if s["mode"] == mode]
        if not rows:
            continue
        ok = sum(s["verdict"] == "reproduced" for s in rows)
        md.append(
            f"- `{mode}`: {ok} of {len(rows)} steps reproduced"
            + (
                ""
                if ok == len(rows)
                else " ("
                + ", ".join(
                    f"{s['run']} {s['verdict']}" for s in rows if s["verdict"] != "reproduced"
                )
                + ")"
            )
            + "."
        )
    md += [
        "",
        "## The whole program against the official one",
        "",
        "`validation/probes/fs-careg/program.py --cases small`: command lines on the probe's small "
        "synthetic case (an atlas of 10 x 8 x 8 prior points and a 24 x 20 x 18 image), the "
        "renormalization case (32^3), its two-input form and the small case's image as unsigned "
        "16-bit voxels: every option ported, its messages and failures; the official program at one "
        "thread through the oracle-output cache, the port at the thread count given; exit status, "
        "both streams (times, peak memory and the thread count masked) and every file written:",
        "",
    ]
    for p in programs:
        nmem = p.get("memory", 0)
        ref = (
            f"; FS-1419's correction against the official program on equivalent inputs: "
            f"{p['grad_reference_identical']} of {p['grad_reference']} morphs identical"
            if "grad_reference" in p
            else ""
        )
        if "warp_reference" in p:
            ref += (
                f"; FS-1423's correction against the official program given the same morph under "
                f"a morph's name: {p['warp_reference_identical']} of {p['warp_reference']} calls "
                "identical"
            )
        md.append(
            f"- the port at {p['threads']} thread{'s' if p['threads'] != 1 else ''}: {p['cases']} "
            f"cases; `reproduce` {p['reproduce_identical']} identical"
            + (
                f", {nmem} where the official program's outcome depends on memory contents (it "
                "reads past a volume or its frames, FS-53 and FS-1419, or writes through a closed "
                "log and then ends, aborts, crashes or hangs, FS-1420; counted apart)"
                if nmem
                else ""
            )
            + f", {p['not_ported']} not ported; `fix` {p['fix_identical']} identical, "
            f"{p['fix_noted']} different with a notice{ref}."
        )
    if sets:
        md += [
            "",
            "## The functions one at a time",
            "",
            "`validation/probes/fs-careg/check.py`: the morph's initialisation, energies, gradient "
            "terms, step search, levels, registration and fold removal on the recorded heads' "
            "inputs (or the small case), the structures' most likely volumes of the renormalization "
            "by alignment (`mlvs`), and `validation/probes/fs-farid/check.py`'s Farid alignment "
            "(`farid`, generated volume pairs), FreeSurfer's functions against the port's, bit for "
            "bit:",
            "",
        ]
        for s in sets:
            md.append(
                f"- `{s['set']}` at {s['threads']} thread{'s' if s['threads'] != 1 else ''}: "
                f"{s['runs']} run{'s' if s['runs'] != 1 else ''}, `reproduce` "
                f"{s['reproduce_identical']} identical, `fix` "
                f"{s['fix_identical']} identical."
            )
    md += [
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRI_CA_REGISTER_CASES`; the rule: at most 10 % above "
        "FreeSurfer's peak plus 8 MiB)" + (f"; {a.measured}" if a.measured else "") + ":",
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
        "`validation/probes/fs-speed/time_ca_register.sh`: recon-all's whole call on a recorded "
        "head (and the same call with `-bigventricles` or `-align` and a short schedule), both "
        "programs alternating in one memory box, the same thread count on both sides "
        "(FreeSurfer's `OMP_NUM_THREADS`), medians in seconds, with the port's slowest run and "
        "FreeSurfer's fastest (other agents ran beside them)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    for s in speeds:
        # by thread count, `reproduce` before the default (`fix`)
        rows = sorted(s["threads"].values(), key=lambda v: (v["threads"], v["mode"] != "reproduce"))
        parts = [
            f"{v['threads']} thread{'s' if v['threads'] != 1 else ''}, "
            f"{'reproduce' if v['mode'] == 'reproduce' else 'the default (' + v['mode'] + ')'}: "
            f"FreeSurfer {v['official_median_s']} s, larmorx "
            f"{v['port_median_s']} s ({v['runs']} run{'s' if v['runs'] != 1 else ''}; the port's slowest {v['port_slowest_s']} s, "
            f"FreeSurfer's fastest {v['official_fastest_s']} s)"
            for v in rows
        ]
        md.append(f"- {s['head']}: " + "; ".join(parts) + ".")
    md += [
        "",
        "## Defects",
        "",
        "FS-271 to FS-280, FS-1346 to FS-1363, FS-1401 to FS-1416, FS-1418 to FS-1421, FS-1481 to "
        "FS-1486 "
        "(`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mri-ca-register.md`), with FS-01, FS-53, FS-555, FS-615, "
        "FS-874, FS-1378, FS-1471, FS-1477 and GLIBC-07 from the library modules.",
        "",
    ]
    (a.out / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']}) in {a.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
