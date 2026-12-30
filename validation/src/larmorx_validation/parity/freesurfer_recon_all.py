# SPDX-License-Identifier: Apache-2.0
"""Parity of the clean room of FreeSurfer's ``recon-all`` itself (crate larmorx-fs-recon, written from ``specs/recon-all.md``) with FreeSurfer 8.2.0's
script, which is run, never opened: both over small stand-ins in the place of every program (:mod:`larmorx_validation.recon_all`). The programs
have suites of their own."""

from __future__ import annotations

import hashlib
import json
import re
import sys
from collections import Counter

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite
from larmorx_validation.recon_all import HERE, ask, calls, compare, draw, recon, recorded, stand_in

SUITE = "freesurfer-recon-all-clean-room"
#: FreeSurfer 8's own stream and its neural networks, and what larmorx leaves out: refused before anything runs, whatever the script does.
REFUSED = re.compile(
    r"-synth|-samseg|-topofit|-josareg|(?<!no)-fix-(ento|mca|vsinus)|-v8(?= |$)|-cblum"
)
NEWER = re.compile(r"(?<=no)-v8|-no-v8")
#: Calls whose answers may differ, and why.
EXPLAINED = (
    (r"-onlyversions", "the script names /tmp for its folder, larmorx the current one"),
    (r"-mail ", "larmorx sends no mail and says so; the script calls the program `mail`"),
    (r"-allowcoredump", "the script raises its shell's limit; larmorx tells the one it has"),
    (r"-superclean", "the lines of `rm -v` for each file"),
    (r"-no-ants-n4", "the script asks the program nu_correct for its version, which is not there"),
    (r"-openmp x", "the lines of the GNU thread library, once a program"),
    (r"-(log|status) \S", "a relative name of a text: beside another file (FS-1818)"),
    (r"-base-affine -dontrun", "the shell's basename takes the next word for its option"),
    (r"-(subfields|label-exvivo-ec-avg|high-myelin|conf2hires|qcache)", "a script of FreeSurfer's own runs here, on files that are no images"),
    (r"SET_FS_CMD_TIMING", "the processor's clock rate of the moment"),
    (r"-parallel", "two programs beside each other write the same table of colours: the last one's stays"),
    (r"^(new|none) .*-i .*-dontrun", "the script asks mri_info for the size of an image that is not there"),
)  # fmt: skip
MOST = 20


def command() -> list[str]:
    """larmorx's recon-all, in a process of its own."""
    from larmorx.cli import own_program

    return [
        *own_program().split("\x1f"),
        "--implementation",
        "clean-room",
        "freesurfer",
        "recon-all",
    ]


def runner() -> recon.Recon:
    return recon.Recon(stand_in(), command())


def theirs(r: recon.Recon, line: str) -> list[dict]:
    """FreeSurfer's answer to a line, asked once for each state of the stand-in and the scenes."""
    key = hashlib.sha256()
    for name in ("stand_in.rs", "recon.py", "scenes.py", "full.txt"):
        key.update((HERE / name).read_bytes())
    folder = stand_in().parent / f"answers-{key.hexdigest()[:16]}"
    kept = folder / f"{hashlib.sha256(line.encode()).hexdigest()[:32]}.json"
    if kept.exists():
        return json.loads(kept.read_text(encoding="utf-8"))["answer"]
    answer = ask.ask(r, "freesurfer", "", line)
    folder.mkdir(parents=True, exist_ok=True)
    new = kept.with_suffix(f".{np.random.default_rng().integers(1 << 40)}")
    new.write_text(json.dumps({"line": line, "answer": answer}), encoding="utf-8")
    new.replace(kept)
    return json.loads(json.dumps(answer))


def compare_line(r: recon.Recon, line: str) -> tuple[str, str]:
    """How a line compares (``the same``, ``refused by larmorx``, ``explained``, ``differs``), and the difference."""
    ours = ask.ask(r, "larmorx", "reproduce", line)
    if REFUSED.search(NEWER.sub("", line)) or (" -no-v8" not in line and "-help" not in line and "-version" not in line and re.search(r" -(all|auto)", line)):  # fmt: skip
        told = any("larmorx: " in x["err"] and x["status"] == 1 for x in ours)
        if told:
            return "refused by larmorx", ""
    found = [
        d for t, o in zip(theirs(r, line), ours, strict=True) for d in compare.difference(t, o, 6)
    ]
    if not found:
        return "the same", ""
    for pattern, reason in EXPLAINED:
        if re.search(pattern, line):
            return "explained", reason
    return "differs", f"{line}: {'; '.join(found[:3])}"[:600]


def cases(tier: str) -> list[Case]:
    if available():
        return []
    groups, out = calls(), []
    for name, lines in groups.items():
        if tier == "smoke" and name not in ("b", "p9"):
            continue
        for k in range(0, len(lines), MOST):
            part = f"{name}-{k // MOST + 1:02d}" if len(lines) > MOST else name
            out.append(
                Case(
                    part,
                    "calls",
                    f"{len(lines[k : k + MOST])} calls of the group {name}",
                    ("lines", tuple(lines[k : k + MOST])),
                )
            )
    names = [
        p.name
        for p in sorted(recorded.RUNS.iterdir())
        if "-classic" in p.name and not p.name.endswith(("-base", "-long"))
    ]
    for name in names[:1] if tier == "smoke" else names:
        out.append(
            Case(
                f"recorded-{name}",
                "recorded",
                "the list of commands of a recorded head",
                ("recorded", name),
            )
        )
    for long in (False, True):
        for seed in range(1, 2 if tier == "smoke" else 6):
            n = 5 if tier == "smoke" else 25
            what = "of a base or a longitudinal subject" if long else "of a subject"
            out.append(
                Case(
                    f"random-{tier}-{'long' if long else 'cross'}-{seed}",
                    "random",
                    f"{n} calls {what} drawn",
                    ("random", (long, seed, n)),
                )
            )
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    r = runner()
    if kind == "recorded":
        lines, alone = recorded.beside(r, what)
        checks(
            "commands of one list alone",
            not alone,
            metric="count",
            value=len(alone),
            threshold=0,
            detail="; ".join(alone[:4])[:1500],
        )
        checks("commands", True, metric="count", value=lines, threshold="reported")
        return
    if kind == "random":
        long, seed, n = what
        rng = np.random.default_rng([20261229, seed])
        what = [draw.draw(rng, long) for _ in range(n)]
    how: Counter[str] = Counter()
    wrong, reasons = [], set()
    for line in what:
        verdict, detail = compare_line(r, line)
        how[verdict] += 1
        if verdict == "differs":
            wrong.append(detail)
        elif detail:
            reasons.add(detail)
    checks(
        "calls that differ",
        not wrong,
        metric="count",
        value=len(wrong),
        threshold=0,
        detail=" | ".join(wrong)[:2000],
    )
    checks(
        "how they compare",
        True,
        metric="calls",
        value=how["the same"],
        threshold="reported",
        detail="; ".join([*(f"{k} {v}" for k, v in sorted(how.items())), *sorted(reasons)]),
    )


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for v in calls().values())
    return [
        f"**Compared:** {n} chosen calls (every flag alone and after `-all`, the checks and their messages, new and finished subjects, second runs, failures of programs, a base and its "
        "time points) and drawn ones: the exit status, both streams, every program's call with its folder and threads, every file, the records in `scripts/`; and the lists of commands of every "
        "recorded classic head.",
        "**Refused by larmorx** before anything runs: FreeSurfer 8's own stream and its neural networks (`--implementation replica` runs them), and the few programs that have no clean room yet (FSL's motion correction, `-deface`, `-gcut` ...).",
    ]  # fmt: skip


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer recon-all: the clean room of the script itself",
        tool="larmorx freesurfer recon-all (the clean room, crates/larmorx-fs-recon)",
        reference="FreeSurfer 8.2.0's script, with small stand-ins in the place of the programs, in a folder and a /tmp of its own",
        thresholds=[
            ("exit status, standard output, standard error, the programs' calls, the files", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/recon-all.md`, its second part and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip


if __name__ == "__main__":
    line = " ".join(sys.argv[1:])
    print(*compare_line(runner(), line))
