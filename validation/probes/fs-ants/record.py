# SPDX-License-Identifier: Apache-2.0
"""The validation records of AntsN4BiasFieldCorrectionFs and AntsDenoiseImageFs from the replica's
runs: ``docs/validation/freesurfer-ants-n4-replica.{json,md}`` and ``freesurfer-ants-denoise-replica.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the random cases' summaries (``prog.py --json``), the recorded heads' direct comparisons
(``real.py direct --json``) and replays (``real.py replay --json``), the thread counts' run
(``threads.py --json``), the memory test's printed lines and the golden values, and writes the
records with the commit they were made from (a clean one: a record stamped ``-dirty`` is redone).
Only verdicts, counts, times and peaks are kept, never paths.

    python -P validation/probes/fs-ants/record.py --prog <s1.json> ... --direct <d.json> \\
        --replay <r.json> --threads <t.json> --memory <memory.log> --golden <sha> --golden-fix <sha>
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
N4 = "AntsN4BiasFieldCorrectionFs"
#: Notices of behaviours both modes keep (they explain no difference; `prog.py`'s `KEPT`).
KEPT = ("FS-1335",)
DN = "AntsDenoiseImageFs"


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def prog_counts(paths: list[Path], program: str) -> list[dict]:
    out = []
    for p in paths:
        d = json.loads(p.read_text(encoding="utf-8"))
        rows = [r for r in d["rows"] if r["program"] == program]
        counts: dict[str, int] = {}
        for r in rows:
            counts[r["verdict"]] = counts.get(r["verdict"], 0) + 1
        notices: dict[str, int] = {}
        for r in rows:
            for n in r["fix_notices"]:
                notices[n] = notices.get(n, 0) + 1
        out.append({"seed": d["seed"], "cases": len(rows), "verdicts": counts,
                    "fix_notices": notices})  # fmt: skip
    return out


def memory_lines(path: Path, program: str) -> list[str]:
    pat = re.compile(rf"^{program} .*MiB.*$", re.M)
    return pat.findall(path.read_text(encoding="utf-8", errors="replace"))


def write(name: str, data: dict, md: str) -> None:
    v = REPO / "docs" / "validation"
    (v / f"{name}.json").write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")
    (v / f"{name}.md").write_text(md, encoding="utf-8")


def verdict_text(c: dict[str, int]) -> str:
    order = ("identical", "fix-explained", "fix-libm", "fix-unexplained", "different")
    return ", ".join(f"{c.get(k, 0)} {k}" for k in order if c.get(k, 0))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--prog", type=Path, nargs="+", required=True)
    ap.add_argument("--direct", type=Path, required=True)
    ap.add_argument("--replay", type=Path, required=True)
    ap.add_argument("--threads", type=Path, required=True)
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument(
        "--official-times",
        type=Path,
        help="a real.py direct summary whose official runs were fresh (the record's are served by "
        "the oracle-output cache, which keeps no time): FreeSurfer's seconds taken from it",
    )
    a = ap.parse_args(argv)
    made = a.commit or commit()
    today = datetime.date.today().isoformat()
    direct = json.loads(a.direct.read_text(encoding="utf-8"))
    if a.official_times:
        fresh = {
            (r["head"], r["recipe"]): r["seconds"]["official"]
            for r in json.loads(a.official_times.read_text(encoding="utf-8"))["rows"]
            if not r["served"]
        }
        for r in direct["rows"]:
            if r["served"] and (r["head"], r["recipe"]) in fresh:
                r["seconds"]["official"] = fresh[(r["head"], r["recipe"])]
    replay = json.loads(a.replay.read_text(encoding="utf-8"))
    threads = json.loads(a.threads.read_text(encoding="utf-8"))
    head = f"Generated {today} on {platform.system()} {platform.machine()} from commit `{made}`"
    for program, name, recipes, item in (
        (N4, "freesurfer-ants-n4-replica", ("n4-uchar", "n4-float"), "3.2-18"),
        (DN, "freesurfer-ants-denoise-replica", ("denoise",), "3.2-30"),
    ):
        steps = [r for r in replay["rows"] if r["program"] in
                 ((DN,) if program == DN else ("mri_nu_correct.mni",))]  # fmt: skip
        rows = [r for r in direct["rows"] if r["recipe"] in recipes]
        runs = [
            r for r in threads["runs"] if r["program"] == ("n4" if program == N4 else "denoise")
        ]
        pairs = threads["pairs"] if program == N4 else []
        data = {
            "name": name,
            "program": program,
            "queue_item": item,
            "status": "experimental",
            "commit": made,
            "date": today,
            "golden": {"reproduce_official": a.golden, "fix": a.golden_fix},
            "random": prog_counts(a.prog, program),
            "heads": [
                {
                    k: r[k]
                    for k in (
                        "head",
                        "recipe",
                        "reproduce_identical",
                        "fix_identical",
                        "fix_notices",
                        "seconds",
                        "peak_mib",
                    )
                }
                for r in rows
            ],
            "replay": [
                {k: r[k] for k in ("run", "step", "mode", "verdict", "counts", "exit")}
                for r in steps
            ],
            "threads": {"head": threads["head"], "runs": runs, "pairs": pairs},
            "memory": memory_lines(a.memory, program),
        }
        md = [f"# Validation: FreeSurfer's `{program}` (replica)", "",
              f"Status `experimental`. {head} with `validation/probes/fs-ants/record.py` (queue "
              f"item {item}: the whole program).", ""]  # fmt: skip
        md += ["## Random cases against the official program", "",
               "`validation/probes/fs-ants/prog.py`: small volumes of every type with random "
               "options; exit status, both streams and every file, byte for byte (`fix-libm`: the "
               "default's correctly rounded C library functions, GLIBC-07):", ""]  # fmt: skip
        for p in data["random"]:
            md.append(f"- seed {p['seed']}: {p['cases']} cases; {verdict_text(p['verdicts'])}"
                      f"; `fix`'s notices {p['fix_notices']}.")  # fmt: skip
        md += ["", "## The recorded heads", "",
               "`validation/probes/fs-ants/real.py direct` (one thread both sides; three runs side "
               "by side, FreeSurfer's times from its fresh runs of the same calls the same day, the "
               "record's own being served by the oracle-output cache; the quiet timings are under "
               "the thread counts below):", ""]  # fmt: skip
        for r in data["heads"]:
            why = [n for n in r["fix_notices"] if n not in KEPT]
            fix_text = (
                "identical"
                if r["fix_identical"]
                else f"different ({', '.join(why)})"
                if why
                else "different in the last bits only (the correctly rounded C library functions, "
                "GLIBC-07)"
            )
            md.append(
                f"- {r['head']}, {r['recipe']}: `reproduce` "
                f"{'identical in every byte' if r['reproduce_identical'] else 'DIFFERENT'}; "
                f"`fix` {fix_text}"
                f"{' (named: ' + ', '.join(r['fix_notices']) + ')' if r['fix_notices'] else ''}; "
                f"{r['seconds']['reproduce']} s against FreeSurfer's {r['seconds']['official']} s; "
                f"peak {r['peak_mib']['reproduce']:.1f} MiB against {r['peak_mib']['official']:.1f}."
            )
        md += ["", "## The recorded steps", "",
               "`validation/probes/fs-ants/real.py replay` (the replay tool; "
               + ("the steps run by the port" if program == DN else
                  "FreeSurfer's `mri_nu_correct.mni` with the port standing in for "
                  "`AntsN4BiasFieldCorrectionFs`") + "):", ""]  # fmt: skip
        for mode in ("reproduce", "fix"):
            rs = [r for r in data["replay"] if r["mode"] == mode]
            counts: dict[str, int] = {}
            for r in rs:
                counts[r["verdict"]] = counts.get(r["verdict"], 0) + 1
            md.append(f"- `{mode}`: {len(rs)} steps; " + ", ".join(f"{v} '{k}'" for k, v in
                                                                 sorted(counts.items())) + ".")  # fmt: skip
        md += ["", "## Thread counts and speed", "",
               f"`validation/probes/fs-ants/threads.py` on {threads['head']} (fresh runs, one at a "
               "time; the same thread count on both sides):", ""]  # fmt: skip
        for r in runs:
            md.append(f"- {r['side']}, {r['threads']} thread{'s' if r['threads'] > 1 else ''}"
                      f"{' (again)' if r['repeat'] else ''}: {r['seconds']} s, peak "
                      f"{r['peak_mib']} MiB, output `{r['sha256'][:16]}`.")  # fmt: skip
        for p in pairs:
            md.append(f"- {p['output']} against {p['against']}: {p['voxels_differ']} of "
                      f"{p['voxels']} voxels differ, largest {p['max_abs_diff']:.6g}.")  # fmt: skip
        md += ["", "## Golden cases", "",
               "`crates-freesurfer/larmorx-freesurfer-volumes/tests/ants_golden.rs` (19 cases of "
               "both programs, 32^3 inputs made with integer arithmetic): `reproduce` "
               f"`{a.golden}` (the official programs' value, `prog.py --golden`), `fix` "
               f"`{a.golden_fix}`.", "", "## Memory", ""]  # fmt: skip
        if data["memory"]:
            md.append("`tests/parity/test_memory_peak.py` (one thread; the rule: at most 10 % "
                      "above FreeSurfer's peak plus 8 MiB):")  # fmt: skip
            md.append("")
            md += [f"- {x}" for x in data["memory"]]
        else:
            md.append("Not yet within the rule: `docs/findings/freesurfer-ants-denoise.md` §4 "
                      "(the peaks above).")  # fmt: skip
        md += ["", "## Defects", "",
               "`docs/findings/freesurfer-ants-n4.md`, `freesurfer-ants-denoise.md`; the specs "
               f"`specs/{program}.md`.", ""]  # fmt: skip
        write(name, data, "\n".join(md))
        print(f"wrote docs/validation/{name}.{{json,md}} ({made})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
