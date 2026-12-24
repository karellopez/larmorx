# SPDX-License-Identifier: Apache-2.0
"""Add to mri_watershed's validation record how far FreeSurfer's own brain moves, and each correction alone.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the JSON files of ``input_spread.py`` (several: one per run) and of ``corrections.py`` and writes
the sections "How far FreeSurfer's own brain moves" and "Each correction alone" into
``docs/validation/freesurfer-mri-watershed.{json,md}`` as ``record.py`` left them (before "Golden cases";
an earlier copy of the two sections is replaced).

    python -P validation/probes/fs-watershed/record_spread.py --spread <a.json> [<b.json> ...]
        --corrections <c.json> --commit <sha> [--corrections-commit <sha>]
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
OUT = REPO / "docs/validation/freesurfer-mri-watershed"
KINDS = {
    "one": "1 voxel",
    "edge": "1 voxel at the brain's edge",
    "hundred": "100 voxels",
    "permille": "1 in 1,000",
    "percent": "1 in 100",
}
START, END = "## How far FreeSurfer's own brain moves\n", "## Golden cases\n"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--spread", type=Path, nargs="+", required=True)
    ap.add_argument("--corrections", type=Path, required=True)
    ap.add_argument("--commit", required=True)
    ap.add_argument(
        "--corrections-commit", help="where the corrections were measured (else --commit)"
    )
    a = ap.parse_args()
    spread: dict[str, dict] = {}
    runs = same = 0
    for f in a.spread:
        for r in json.loads(f.read_text(encoding="utf-8")):
            head = spread.setdefault(r["head"], {})
            brain = r["brain"].replace("one voxel changed", "one")
            moved = r["only_here"] + r["only_there"]
            # (the files of 2026-12-22 say "the port's default": it was exactly rounded then)
            if brain in ("the port's, --rounding exact", "the port's default"):
                head["rounding_exact"] = {"dice": round(r["dice"], 4), "voxels": moved}
            elif brain.startswith("FreeSurfer's, "):
                kind = head.setdefault(brain.removeprefix("FreeSurfer's, "), [])
                kind.append(
                    {"dice": round(r["dice"], 4), "voxels": moved, "changed": r.get("changed", 1)}
                )
                runs += 1
                same += r["port_reproduces"]
    alone = json.loads(a.corrections.read_text(encoding="utf-8"))
    rec = json.loads(OUT.with_suffix(".json").read_text(encoding="utf-8"))
    rec["input_spread"] = {
        "commit": a.commit,
        "runs": runs,
        "port_reproduces": same,
        "heads": spread,
    }
    rec["corrections_alone"] = {"commit": a.corrections_commit or a.commit, "rows": alone}
    OUT.with_suffix(".json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    def cell(rows: list[dict]) -> str:
        d = [r["dice"] for r in rows]
        return f"{min(d):.4f}" if min(d) == max(d) else f"{min(d):.4f} to {max(d):.4f}"

    md = [
        START,
        "`validation/probes/fs-watershed/input_spread.py`: recon-all's call in the official program, one thread, on "
        "`T1.mgz` with some voxels inside the head one unit higher (or lower), three draws each: the Dice of "
        "FreeSurfer's brain with its own on the unchanged volume, beside the port's with `--rounding exact` (the "
        "default until 2026-12-23) on the unchanged volume "
        f"(probe and program at commit `{a.commit}`).",
        "",
        "| head | `--rounding exact` | "
        + " | ".join(f"FreeSurfer, {k}" for k in KINDS.values())
        + " |",
        "|---|---|" + "---|" * len(KINDS),
        *[
            f"| {h} | {s['rounding_exact']['dice']:.4f} | "
            + " | ".join(cell(s[k]) if k in s else "-" for k in KINDS)
            + " |"
            for h, s in sorted(spread.items())
        ],
        "",
        "One voxel never moves it: a changed byte counts only where it crosses a threshold the surface looks at, "
        "while the last bit of `tanh` reaches every vertex at every pass. A hundred voxels (of about 2 to 5 million "
        "inside a head) move it on most draws; one voxel in a thousand moves it further than the exact rounding does on "
        "the five heads whose strip works. On ds005454-sub-16, whose strip fails and where FS-1661 is corrected, it "
        "is as far from FreeSurfer's brain as one voxel in a hundred takes it. "
        f"The port with `reproduce` gives FreeSurfer's brain on {same} of the {runs} changed volumes.",
        "",
        "## Each correction alone",
        "",
        "`validation/probes/fs-watershed/corrections.py`: the port's `reproduce` with one of FS-1661, FS-1663 and "
        "FS-1664 corrected, against FreeSurfer's brain and against the `brainmask.mgz` of the same head's v8 run "
        "(SynthStrip's method: another one, on the same grid), beside the default (FS-1661 and FS-1663, commit "
        f"`{a.corrections_commit or a.commit}`); the heads a correction reaches:",
        "",
        "| head | brain | Dice with FreeSurfer's | Dice with the v8 stream's |",
        "|---|---|---|---|",
    ]
    for head in sorted({r["head"] for r in alone}):
        rows = {r["mask"]: r for r in alone if r["head"] == head}
        if all(rows[k]["against_freesurfer"]["dice"] == 1.0 for k in rows if k.endswith("alone")):
            continue
        for name in (
            "FreeSurfer",
            "FS-1661 alone",
            "FS-1663 alone",
            "FS-1664 alone",
            "the three",
            "the default",
        ):
            r = rows[name]
            md.append(
                f"| {head} | {name} | {r['against_freesurfer']['dice']:.4f} | {r['against_v8_brainmask']['dice']:.4f} |"
            )
    md += ["", "On the other heads none of the three changes a voxel.", "", ""]
    p = OUT.with_suffix(".md")
    s = p.read_text(encoding="utf-8")
    s = re.sub(re.escape(START) + ".*?(?=" + re.escape(END) + ")", "", s, flags=re.S)
    if s.count(END) != 1:
        raise SystemExit("the record has no 'Golden cases' section")
    p.write_text(s.replace(END, "\n".join(md) + END), encoding="utf-8")
    print(f"{runs} runs on {len(spread)} heads, {same} reproduced")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
