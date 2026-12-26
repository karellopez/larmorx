# SPDX-License-Identifier: Apache-2.0
"""mri_em_register's validation record from the replica's runs: ``docs/validation/freesurfer-mri-em-register.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the probe's summaries (``check.py --json``), the replay tool's reports of the recorded steps
(``larmorx_validation freesurfer-replay run --json``, one file per run and mode: only their verdicts and
exit statuses are kept, never their paths), the golden values, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines) and the speed logs of
``validation/probes/fs-speed/time_em_register.sh`` (one per head: medians of each thread count), and writes
the record with the commit the runs were made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-emreg/record.py --probe <s1.json> <s2.json> \\
        --replay reproduce:<dir> --replay fix:<dir> --memory <memory.log> \\
        --speed <head>:<time.log> ... --golden <official sha> --golden-fix <sha> [--commit <sha>]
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
NAME = "freesurfer-mri-em-register"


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


def speed(head: str, log: Path, call: str) -> dict:
    """The medians of one of recon-all's calls (``skull``, ``uns``) in a log of time_em_register.sh."""
    per: dict[int, dict[str, list[float]]] = {}
    for line in log.read_text(encoding="utf-8").splitlines():
        m = re.match(
            r"\d+ (\w+) threads=(\d+) \| official rc=0 ([\d.]+) \| port rc=0 ([\d.]+) \| same", line
        )
        if not m or m.group(1) != call:
            continue
        t = int(m.group(2))
        per.setdefault(t, {"official": [], "port": []})
        per[t]["official"].append(float(m.group(3)))
        per[t]["port"].append(float(m.group(4)))
    return {
        "head": head,
        "call": call,
        "threads": {
            str(t): {
                "runs": len(v["port"]),
                "official_median_s": round(statistics.median(v["official"]), 1),
                "port_median_s": round(statistics.median(v["port"]), 1),
            }
            for t, v in sorted(per.items())
        },
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--probe", type=Path, nargs="+", required=True)
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--speed", nargs="+", required=True, help="<head>:<time log>")
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument("--prelude", type=int, default=82, help="the prelude's case count")
    ap.add_argument(
        "--measured",
        default="",
        help="where the memory and speed figures were measured, when not at the record's commit",
    )
    a = ap.parse_args(argv)
    keys = ("seed", "family", "cases", "reproduce_equal", "reproduce_differ", "skipped",
            "skipped_but_identical", "not_ported", "not_run", "fix_differ", "fix_differ_without_notice",
            "official_sha256_skip")  # fmt: skip
    probes = [
        {k: json.loads(p.read_text(encoding="utf-8")).get(k, 0) for k in keys} for p in a.probe
    ]
    steps = []
    for r in a.replay:
        mode, _, d = r.partition(":")
        steps += replays(mode, Path(d))
    mem = re.findall(
        r"mri_em_register (\w+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
        a.memory.read_text(encoding="utf-8", errors="replace"),
    )
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in mem
    ]
    speeds = []
    for s in a.speed:
        head, _, log = s.partition(":")
        speeds += [r for c in ("skull", "uns") if (r := speed(head, Path(log), c))["threads"]]
    rec = {
        "tool": "mri_em_register",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.3-11 to 3.3-13 (mri_em_register, the whole program)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "probe": probes,
        "recorded_steps": steps,
        "golden": {"reproduce": a.golden, "fix": a.golden_fix},
        "memory": memory,
        "speed": speeds,
        "memory_speed_measured": a.measured,
    }
    out = REPO / "docs" / "validation" / f"{NAME}.json"
    out.write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    md = [
        "# Validation: FreeSurfer's `mri_em_register` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-emreg/record.py` (queue items 3.3-11 to "
        "3.3-13: the whole program, every option).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_em_register/, "
        "src/views.rs) on the atlas functions of larmorx-freesurfer-gca, the volume and filter "
        "functions of larmorx-freesurfer-volume and -filter and the minimizers of "
        "larmorx-freesurfer-core, the larmorx-freesurfer program (`larmorx-freesurfer "
        "[--upstream-defects reproduce|fix] freesurfer mri_em_register ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_em_register) "
        "and recon-all's recorded calls on the six FreeSurfer reference heads.",
        "",
        "## recon-all's recorded steps",
        "",
        "The replay tool (`larmorx_validation freesurfer-replay`): recon-all's `mri_em_register` calls "
        "(classic stream: `-skull` and `-uns 3 -mask brainmask.mgz`; v8 stream: the second), replayed "
        "with the port at one thread; the transform (but its creation line), the log and the exit "
        "status compared:",
        "",
    ]
    for mode in ("reproduce", "fix"):
        rows = [s for s in steps if s["mode"] == mode]
        ok = sum(s["verdict"] == "reproduced" for s in rows)
        runs = len({s["run"] for s in rows})
        md.append(
            f"- `{mode}`: {ok} of {len(rows)} steps reproduced on {runs} runs"
            + (
                ""
                if ok == len(rows)
                else " (other: "
                + ", ".join(
                    f"{s['run']} {s['step']} {s['verdict']}"
                    for s in rows
                    if s["verdict"] != "reproduced"
                )
                + ")"
            )
            + "."
        )
    md += [
        "",
        "## The whole program against the official one",
        "",
        "`validation/probes/fs-emreg/check.py`: the command line, then every option on a 32^3 head "
        "with a small atlas written in the atlas format (with and without neighbour statistics, as a "
        "parameter atlas and as FLASH atlases of one and two sequences; inputs carrying their TR, "
        "flip angle and TE), then seeded combinations of options; the official program at one thread "
        "through the oracle-output cache. Exit status, both streams and every file written "
        "(`exvivo.gca` among them), case by case; counted apart: the cases "
        "whose result in FreeSurfer is undefined (`check.py`'s `SKIP`: memory contents, runs that "
        "never end; some of them identical anyway). Cases with `-diag`, `-debug_voxel`, `-v` or `-w` "
        "are not run: with a debug, diagnostic or watch option the official program would print the "
        "licence file (the rule of 2026-12-24, `larmorx_validation.licence_words`), so larmorx's side "
        "of them is held by its own tests:",
        "",
    ]
    for p in probes:
        n = p["cases"] - a.prelude
        what = (
            "the prelude"
            if n == 0
            else f"the prelude and {n} seeded combinations, seed {p['seed']}"
        )
        md.append(
            f"- {what}: {p['cases']} cases; `reproduce` {p['reproduce_equal']} identical, "
            f"{p['reproduce_differ']} different, {p['skipped']} undefined "
            f"({p['skipped_but_identical']} of them identical anyway), {p['not_ported']} not ported, "
            f"{p['not_run']} not run; `fix` {p['fix_differ'] - p['fix_differ_without_notice']} different with a notice, "
            f"{p['fix_differ_without_notice']} without."
        )
    md += [
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-atlas/tests/mri_em_register_golden.rs`: 8 cases on the "
        "probe's small atlas and head (the default path, `-uns` with `-mask`, `-lh -var`, `-renorm "
        "-robust`, `-t` with an `.xfm` output, `-exvivo`'s atlas update, a two-sequence FLASH atlas "
        "mapped to other sequences, `-w`'s snapshots), on every platform and at 1 and 3 threads: "
        f"`reproduce` `{a.golden}` (the official program's value on the same inputs, recorded on "
        f"2026-12-10, before the case of `-w` stopped being run), `fix` `{a.golden_fix}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRI_EM_REGISTER_CASES`: recon-all's two calls on "
        "ds000005, 8 threads; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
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
        "`validation/probes/fs-speed/time_em_register.sh`: recon-all's two calls (`-skull`, and "
        "`-uns 3 -mask`), both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's "
        "`OMP_NUM_THREADS`), medians in seconds (other agents ran beside them)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    for s in speeds:
        parts = [
            f"{t} thread{'s' if t != '1' else ''}: FreeSurfer {v['official_median_s']} s, larmorx "
            f"{v['port_median_s']} s ({v['runs']} run{'s' if v['runs'] != 1 else ''})"
            for t, v in s["threads"].items()
        ]
        name = {"skull": "`-skull`", "uns": "`-uns 3 -mask`"}[s["call"]]
        md.append(f"- {s['head']}, {name}: " + "; ".join(parts) + ".")
    md += [
        "",
        "## Defects",
        "",
        "FS-1371 to FS-1394 and FS-1441 to FS-1450 (`docs/findings/upstream-defects.md`; the mechanisms "
        "in `docs/findings/freesurfer-mri-em-register.md`), with FS-22, FS-37, FS-286, FS-615, FS-874, "
        "FS-01 and GLIBC-07 from the library modules.",
        "",
    ]
    (REPO / "docs" / "validation" / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
