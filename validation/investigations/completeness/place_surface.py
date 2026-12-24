# SPDX-License-Identifier: Apache-2.0
"""``mris_place_surface``: its completeness table (``docs/completeness/freesurfer-mris-place-surface.md``).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads FreeSurfer's source for the names; the page it
writes holds names, lines and counts only).

A row for every option the parser of ``mris_place_surface.cpp`` compares, in the source's order, and
the comparisons with FreeSurfer's program that use it, counted from where they are kept:

- the recorded calls of recon-all (``oracles/freesurfer-8.2.0/runs/*/record``), on real heads;
- whole placements on small synthetic surfaces, the calls that end before the positioning (the maps, the
  checks, the refusals), and the states before a positioning: the lists of the port's example
  ``fs_place_surface_golden``;
- the options recon-all does not use on a real head, and the calls that crash FreeSurfer
  (``validation/probes/fs-place-surface/``).

An option none of them uses is tried here, on a placement of the probe's (:data:`TRIED`), by both programs: FreeSurfer's
through the oracle-output cache; the exit status, both streams and the surface compared.

That each of them passes is the validation record's word (``docs/validation/freesurfer-mris-place-surface.json``);
this script refuses to write a page when the record says otherwise or counts other cases.

    scripts/orchestration/boxed.sh 12 python -P validation/investigations/completeness/place_surface.py \
        --larmorx crates-freesurfer/target/release/larmorx-freesurfer [--out <page>]
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path[:0] = [
    str(HERE),
    str(REPO / "validation" / "src"),
    str(REPO / "validation/probes/fs-place-surface"),
]

import prog  # noqa: E402
from completeness_table import Row, render  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_place_surface"
SOURCE = "tags/freesurfer-8.2.0/mris_make_surfaces/mris_place_surface.cpp"
RECORD = REPO / "docs/validation/freesurfer-mris-place-surface.json"
PAGE = REPO / "docs/completeness/freesurfer-mris-place-surface.md"
#: the example's lists: the record's name for each, and what it is
LISTS = {
    "placed": ("placed-cases", "whole placements"),
    "golden": ("cases", "calls that end earlier"),
    "unit": ("unit-cases", "states before a positioning"),
}

#: a placement of the probe's, and the words each option without a comparison is tried with (an option that undoes
#: another comes after it)
BASE = "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --wm wm.mgh --seg aseg.mgh --threads 1"
BASE += " --nsmooth 5 --rip-label lh.cortex.label"
SUBJECT = "--adgws-in gw.dat --sd . --s subj lh orig lh.out --white --threads 1"
TRIED = {
    "--no-rip-wmsa": f"{BASE} --rip-wmsa --no-rip-wmsa",
    "--rip-freeze": f"{BASE} --rip-freeze",
    "--no-rip-lesion": f"{BASE} --rip-lesion --no-rip-lesion",
    "--no-rip-bg-lof": f"{BASE} --rip-bg-lof --no-rip-bg-lof",
    "--no-rip-bg": f"{BASE} --rip-bg --no-rip-bg",
    "--rip-midline": f"{BASE} --no-rip-midline --rip-midline",
    "--no-intensity-proc": f"{BASE} --no-intensity-proc",
    "--no-first-peak-d1": f"{BASE} --first-peak-d1 --no-first-peak-d1",
    "--no-first-peak-d2": f"{BASE} --first-peak-d2 --no-first-peak-d2",
    "--no-cbv-zero": f"{BASE} --cbv-zero --no-cbv-zero",
    "--no-pin-medial-wall": f"{BASE} --pin-medial-wall lh.cortex.label --no-pin-medial-wall",
    "--no-seg": f"{BASE} --no-rip-midline --no-seg",
    "--adgws": BASE.replace("--adgws-in", "--adgws"),
    "--segvolname": f"{SUBJECT} --segvolname other.mgz",
    "--involname": f"{SUBJECT} --involname other.mgz",
    "--nthreads": BASE.replace("--threads 1", "--nthreads 1"),
    "--max-threads-minus-1": BASE.replace("--threads 1", "--max-threads-minus-1"),
}
#: never given to the official program: with a diagnostic setting its licence check would print the licence file
REFUSED = {
    "--debug-vertex": "a diagnostic setting, never given to the official program: written from the source"
}


def tried(ws: Path, larmorx: Path, words: str) -> tuple[str, str]:
    """One call of both programs on the probe's inputs: the row's state and its detail."""
    root = ws / "oracles" / "inputs" / "completeness-place-surface"
    prog.fresh(root)
    env = prog.environment(ws)
    args = words.split()
    answers = []
    for side in ("official", "port"):
        d = root / "case"
        shutil.copytree(root / "in", d)
        if side == "official":
            done = prog.oracle_cache.run([PROGRAM, *args], env=env, cwd=d, outputs=[d], policy=prog.POLICY, timeout=600,
                                         runner="completeness-place-surface",
                                         inputs=sorted(p for p in d.rglob("*") if p.is_file()))  # fmt: skip
        else:
            call = [
                str(larmorx),
                "--n-threads",
                "1",
                "--upstream-defects",
                "reproduce",
                "freesurfer",
                PROGRAM,
                *args,
            ]
            done = subprocess.run(
                call, env=env, cwd=d, capture_output=True, text=True, check=False, timeout=600
            )
        (root / "o").write_text(done.stdout, encoding="utf-8")
        (root / "e").write_text(done.stderr, encoding="utf-8")
        files = {p.relative_to(d).as_posix() for p in d.rglob("*") if p.is_file()}
        new = sorted(
            files - {p.relative_to(root / "in").as_posix() for p in (root / "in").rglob("*")}
        )
        answers.append((prog.status(done.returncode), prog.example("mask", root / "o", root / "e"),
                        [(n, prog.example("digest", d / n).strip()) for n in new]))  # fmt: skip
        shutil.rmtree(d)
    official, port = answers
    shown = f"tried: `{words.replace(BASE, 'P')}`"
    if official != port:
        what = [
            k
            for k, a, b in zip(("status", "messages", "files"), official, port, strict=True)
            if a != b
        ]
        for name, a in zip(("official", "port"), answers, strict=True):
            (root / f"differs.{name}").write_text(repr(a).replace("\\n", "\n"), encoding="utf-8")
        return "differs", f"{', '.join(what)} ({shown})"
    if official[0] == 0 and official[2]:
        return "same", shown
    last = [ln for ln in official[1].splitlines() if ln.strip()]
    return "both fail", f"exit {official[0]}: {last[-1].strip()[:90] if last else ''} ({shown})"


def options(text: str) -> list[tuple[list[str], int]]:
    """The parser's branches: the names each compares, and its line."""
    start = text.index("static int parse_commandline(int argc, char **argv) {")
    first = text.count("\n", 0, start) + 1
    out = []
    for k, line in enumerate(text[start:].splitlines()):
        if line.startswith("}"):
            break
        code = line.split("//")[0]
        names = re.findall(r'str(?:case)?cmp\(option,\s*"([^"]+)"', code)
        if names:
            out.append((names, first + k))
    return out


def recorded(ws: Path) -> list[list[str]]:
    """The recorded calls of the program on every head whose replay the record holds."""
    from larmorx_validation.freesurfer.recording import Recording

    calls = []
    for run in sorted((ws / "oracles/freesurfer-8.2.0/runs").iterdir()):
        if not run.name.endswith("-1thread") and (run / "record").is_dir():
            rec = Recording(run)
            calls += [s.argv for s in rec.steps if s.argv and Path(s.argv[0]).name == PROGRAM]
    return calls


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--larmorx", type=Path, required=True)
    ap.add_argument("--out", type=Path, default=PAGE)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    record = json.loads(RECORD.read_text(encoding="utf-8"))
    if record["summary"] != {"pass": record["compared"], "fail": 0}:
        raise SystemExit("the validation record holds failures")
    used: dict[str, Counter] = {}
    totals = []
    for name, (listed, what) in LISTS.items():
        lines = prog.example(listed).splitlines()
        part = record["synthetic"][name]
        if not part["passed"] or part["same"] != len(lines):
            raise SystemExit(f"{name}: {len(lines)} cases, the record holds {part}")
        used[what] = Counter(w for ln in lines for w in set(ln.split("\t")[1].split()))
        totals.append(f"{len(lines)} {what}")
    calls = recorded(ws)
    want = next(r for r in record["recorded_calls"] if r["mode"] == "reproduce")
    count = want["placement"]["calls"] + want["map"]["calls"]
    if len(calls) != count:
        raise SystemExit(f"{len(calls)} recorded calls, the record holds {count}")
    used["recorded calls"] = Counter(w for c in calls for w in set(c[1:]))
    totals.insert(0, f"{count} recorded calls (six heads in both streams, one with a T2w image)")
    head = record["other_options_on_a_head"]
    if not all(h["same"] for h in head):
        raise SystemExit("an option on a real head differs")
    used["on a real head"] = Counter(w for h in head for w in set(h["options"].split()))
    used["crashes"] = Counter(w for c in prog.CRASHES for w in set(c.split()))
    text = (ws / SOURCE).read_text(encoding="utf-8", errors="replace")
    rows = []
    for names, line in options(text):
        for name in names:
            seen = {what: n for what, c in used.items() if (n := c[name])}
            detail = ", ".join(f"{n} {what}" for what, n in seen.items())
            state = "cases" if seen else "no case"
            if not seen and name in TRIED:
                state, detail = tried(ws, a.larmorx.resolve(), TRIED[name])
            elif not seen:
                detail = REFUSED.get(name, "")
            rows.append(
                Row(
                    PROGRAM, "options", f"`{name}`", f"mris_place_surface.cpp:{line}", state, detail
                )
            )
    page = render(
        "mris_place_surface: what is complete and what is not",
        ["Every option FreeSurfer 8.2.0's `mris_place_surface` takes, beside the comparisons with FreeSurfer's program that use it in",
         "larmorx's replica. Made by `validation/investigations/completeness/place_surface.py` from the original's source, the",
         "recordings and the probe's lists. Not edited by hand. Each comparison passes: the validation record",
         "(`docs/validation/freesurfer-mris-place-surface.md`), without which the page is not made."],
        rows,
        [f"The comparisons: {'; '.join(totals)}; {len(head)} options on a real head; {len(prog.CRASHES)} calls that crash FreeSurfer.",
            f"`P`, the placement an option without a comparison is tried on by both programs: `{BASE}`."],
    )  # fmt: skip
    a.out.parent.mkdir(parents=True, exist_ok=True)
    a.out.write_text(page, encoding="utf-8")
    done = sum(r.complete for r in rows)
    print(f"{PROGRAM}: {len(rows)} options, {done} complete, {len(rows) - done} open")
    for r in rows:
        if not r.complete:
            print("  open:", r.item, r.original, r.state, r.detail)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
