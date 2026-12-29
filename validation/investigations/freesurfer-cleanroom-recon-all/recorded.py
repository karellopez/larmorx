# SPDX-License-Identifier: Apache-2.0
"""``recon-all.cmd`` of the recorded heads beside larmorx's list for the same call (its programs are the stand-ins: a list of commands, no head):

    python -P recorded.py <stand-in> <candidate> [<run> ...]

A line that only one of the two has is printed. What an image decides (a topology that the new program had to fix, a second atlas for a
Talairach transform that failed) is not in larmorx's list."""

import difflib
import os
import re
import shlex
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import ask
import recon

RUNS = Path(
    os.environ.get(
        "LARMORX_FREESURFER_RUNS",
        Path(__file__).resolve().parents[7] / "oracles/freesurfer-8.2.0/runs",
    )
)


#: A fit of `talairach_avi`'s that passes recon-all's check.
FIT = r"@say=talairach_avi:log=second\spartial\sin\sparameter\sspace:\n1\s1\s1\s1\s1\s1\n1\s1\s1\s1\s1\s1\neta,q\s0.9756\s12.4\n"


def commands(text: str) -> list[str]:
    out = []
    for line in text.splitlines():
        line = re.sub(
            r"(#@# .*?|# New invocation of recon-all) (?:\w{3} (?:\w{3} +\d+|\d+ \w{3} \d{4}) [\d:]{8} .*|<DATE>)$",
            r"\1",
            line.rstrip(),
        )
        out.append(re.sub(r"-iscale(only)?\b", r"-iscale\1", line))
    return [x for x in out if x]


def main() -> int:
    r = recon.Recon(Path(sys.argv[1]), [sys.argv[2]])
    names = sys.argv[3:] or sorted(
        p.name for p in RUNS.iterdir() if "-classic" in p.name and (p / "RUN_INFO.txt").exists()
    )
    wrong = 0
    for name in names:
        info = (RUNS / name / "RUN_INFO.txt").read_text()
        call = shlex.split(re.search(r"^command: recon-all (.*)$", info, re.M)[1])
        if "-base" in call or "-long" in call:
            continue
        subject = call[call.index("-s") + 1]
        images = [w for w in call if w.startswith("/")]
        made = {w: n for w, n in zip(images, ["T1.nii", "T2.nii", "FLAIR.nii"], strict=False)}
        if "-T2" in call:
            made[call[call.index("-T2") + 1]] = "T2.nii"
        words = ["sub" if w == subject else made.get(w, w) for w in call]
        ours = ask.ask(r, "larmorx", "reproduce", f"none {' '.join(words)} '{FIT}'")[0]
        theirs = (RUNS / name / "subjects" / subject / "scripts/recon-all.cmd").read_text(
            errors="replace"
        )
        theirs = re.sub(r"/\S*/(?:runs|recording)/[^/\s]*/subjects\b", "<SD>", theirs)
        theirs = re.sub(r"[^\s,]*/freesurfer/8\.2\.0", "<FS>", theirs).replace(
            "/usr/local/freesurfer/8.2.0", "<FS>"
        )
        theirs = re.sub(rf"\b{re.escape(subject)}\b(?!_)", "sub", theirs)
        for w, n in made.items():
            theirs = re.sub(
                r"\S*/"
                + re.escape(Path(w).name).replace(
                    re.escape(subject), f"(?:{re.escape(subject)}|sub)"
                ),
                f"<SD>/{n}",
                theirs,
            )
        a, b = commands(theirs), commands(ours["files"]["sub/scripts/recon-all.cmd"])
        found = [
            d
            for d in difflib.unified_diff(a, b, "FreeSurfer", "larmorx", n=0, lineterm="")
            if d[:1] in "+-" and d[:3] not in ("+++", "---")
        ]
        wrong += bool(found)
        print(f"{name}: {len(a)} lines, {len(found)} of one list alone")
        for d in found[:12]:
            print("   ", d[:260])
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
