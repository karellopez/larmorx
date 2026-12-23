# SPDX-License-Identifier: Apache-2.0
"""tkregister2_cmdl's validation record from the replica's runs: ``docs/validation/freesurfer-tkregister2.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads ``check.py --json`` (all the cases) and ``check.py --golden --json``, ``verify_fix.py --json``,
``real.py --json --time N``, the printed lines of the memory test and the golden test's default value, and
writes the record with the commit it was made from (a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-tkregister2/record.py --cases all.json --golden golden.json \\
        --verify verify.json --real real.json --memory memory.log --golden-fix <sha> \\
        --beside "<what else ran during the timings>"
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
NAME = "freesurfer-tkregister2"
#: what each call of ``real.py`` is
CALLS = {
    "header": "`bbregister --init-header`: the registration of the headers",
    "lta": "`bbregister --init-rr`: from a linear transform array",
    "int": "`bbregister` with an intermediate volume",
    "fslregout": "`bbregister --fslmat`: to FSL's matrix",
    "ltaout": "`bbregister --lta` (fMRIPrep): to a linear transform array",
    "conf2hires": "`conf2hires`: `orig.mgz` to `rawavg.mgz`, with the array",
    "conf2hires-back": "`conf2hires`: the way back",
    "fstal-reg": "`reg-mni305.2mm`: the talairach.xfm as a registration file",
    "fstal": "`--fstal`: the talairach.xfm read and written back",
    "gca": "`--gca`: the atlas registration",
    "gca-skull": "`--gca-skull`: the one with the skull",
}


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(["git", "-C", str(REPO), *a], check=True, capture_output=True,
                              text=True).stdout.strip()  # fmt: skip

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("cases", "golden", "verify", "real", "memory"):
        ap.add_argument(f"--{name}", type=Path, required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", required=True)
    a = ap.parse_args(argv)
    cases, golden, verify, real = (
        json.loads(p.read_text(encoding="utf-8")) for p in (a.cases, a.golden, a.verify, a.real)
    )
    memory = [
        {"call": m[0], "mode": m[1], "larmorx_mib": float(m[2]), "freesurfer_mib": float(m[3])}
        for m in re.findall(r"tkregister2_cmdl (\S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer "
                            r"([\d.]+)", a.memory.read_text(encoding="utf-8"))
    ]  # fmt: skip
    times = {
        call: {who: {"median_ms": round(1000 * statistics.median(v), 2), "runs": len(v)}
               for who, v in t.items()}
        for call, t in real["times_s"].items()
    }  # fmt: skip
    doc = {
        "name": NAME,
        "status": "experimental",
        "date": datetime.date.today().isoformat(),
        "commit": commit(),
        "platform": f"{platform.system()} {platform.machine()}",
        "cases": cases,
        "golden": {**golden, "default_sha256": a.golden_fix},
        "verify": verify,
        "real": real["calls"],
        "times": times,
        "times_load": real["load"],
        "times_beside": a.beside,
        "memory": memory,
    }
    out = REPO / "docs" / "validation"
    (out / f"{NAME}.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    heads = sorted({r["head"] for r in real["calls"]})
    same = sum(r["reproduce"] for r in real["calls"])
    skipped = cases.get("skipped", 0)
    t = [
        "# Validation: FreeSurfer's `tkregister2_cmdl` (replica)",
        "",
        f"Status `experimental`. Generated {doc['date']} on {doc['platform']} from commit `{doc['commit']}` with "
        "`validation/probes/fs-tkregister2/record.py` (queue items 3.5-26 and 3.5-27).",
        "",
        "- **Replica:** `crates-nc/larmorx-nc-tkregister2`, a program of its own under the FreeSurfer/CorTechs Software "
        "License Agreement (non-commercial internal research and education by not-for-profit entities), complete "
        "(`larmorx-nc-tkregister2 [--upstream-defects reproduce|fix] freesurfer tkregister2_cmdl ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program (`$FREESURFER_HOME/bin/tkregister2_cmdl`), one thread.",
        "",
        "## Options, messages, failures",
        "",
        f"`check.py`: every option, message and failure, then thirteen ways to give a registration with every output on "
        f"twelve pairs of volumes (header-only files). Exit status, both streams and every file written, byte for byte: "
        f"**{cases['reproduce_equal']} of {cases['cases'] - skipped} the same with `reproduce`**; {skipped} more are names so long that "
        "FreeSurfer's library reads or writes memory it does not own.",
        "",
        f"The golden cases, which every platform runs: {golden['reproduce_equal']} of {golden['cases']} the same; the official "
        f"program's SHA-256 `{golden['official_sha256']}` is the test's; the default `{a.golden_fix}`.",
        "",
        "## Real heads",
        "",
        f"`real.py`: {len(heads)} recorded heads ({', '.join(heads)}), the movable volume fMRIPrep's BOLD reference of the "
        f"same subject (the anatomical volume where there is no BOLD): **{same} of {len(real['calls'])} calls the same with "
        "`reproduce`** (status, messages, files).",
        "",
        "| Call | Same with `reproduce` | Default |",
        "|---|---|---|",
    ]
    for call, what in CALLS.items():
        rows = [r for r in real["calls"] if r["call"] == call]
        fixed = sorted({n for r in rows if r["fix_differs_in"] for n in r["fix_notes"]})
        n = sum(bool(r["fix_differs_in"]) for r in rows)
        default = f"differs in {n}: {', '.join(fixed)}" if n else "the same bytes"
        t.append(f"| {what} | {sum(r['reproduce'] for r in rows)} of {len(rows)} | {default} |")
    t += [
        "",
        "## The default's corrections",
        "",
        "The registrations of the default composed again in double precision from the volumes' geometry and the matrix given "
        f"(`verify_fix.py`, {verify['outputs']} outputs): the largest movement of a corner of a 160 mm cube, and FreeSurfer's own "
        "distance from the same registration (large where a defect is corrected: FS-1773 `--int`, FS-1774 `--vox2vox`, FS-1775 "
        "`--targ-orientation`, FS-1776 `--fstal`, FS-1789 an `--ltaout` named `.dat`):",
        "",
        "| Output | Default | FreeSurfer |",
        "|---|---|---|",
    ]
    for k in sorted(verify["default"]):
        t.append(f"| {k} | {verify['default'][k]:.1e} | {verify['freesurfer'][k]:.3g} |")
    t += ["", "## Memory and speed", ""]
    for m in memory:
        t.append(
            f"- `{m['call']}`, {m['mode']}: larmorx {m['larmorx_mib']:.1f} MiB, FreeSurfer {m['freesurfer_mib']:.1f} MiB"
        )
    t += [
        "",
        f"Both programs in turns in one box, one thread each (all FreeSurfer's program has), load {real['load'][0]:.0f} of 32 threads, beside "
        f"{a.beside}: a first estimate.",
        "",
        "| Call | FreeSurfer, median ms | larmorx, median ms | Runs |",
        "|---|---|---|---|",
    ]
    for call, v in times.items():
        t.append(
            f"| `{call}` | {v['official']['median_ms']} | {v['port']['median_ms']} | {v['port']['runs']} |"
        )
    t.append("")
    (out / f"{NAME}.md").write_text("\n".join(t), encoding="utf-8")
    print(f"written: {out / NAME}.json, .md ({doc['commit']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
