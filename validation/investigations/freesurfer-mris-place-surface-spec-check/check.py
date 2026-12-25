# SPDX-License-Identifier: Apache-2.0
"""recon-all's three placements on the recorded heads: the model beside the recorded surfaces and the recorded lines (closed: README.md).

    check.py --model <binary> --work <folder> [--v8 | --long] [--heads ds005454-sub-16,...] [--hemis lh,rh] [--which white,pial.T1]

The recorded subjects are only read. Exit status 1 when a coordinate or a line differs.
"""

from __future__ import annotations

import argparse
import contextlib
import difflib
import io
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-sphere-compare"))
import place  # noqa: E402
import sphere as sp  # noqa: E402
from compare import HEADS  # noqa: E402

LINES = re.compile(r"^\d{3}: |^rms = |RMS incr|^mean border|maximum number|^#SI|intersect|no progress|FML|^removing|nthresh|^MRI(clip|find)|bright non-wm voxels|Ganglia\(\): 0 .*ripped")  # fmt: skip


def lines(text: str) -> list[str]:
    # the threads' numbers are the run's own; the model makes the volumes before it reads the surface
    out = [re.sub(r"thread:\d+", "thread:<n>", x.rstrip()) for x in text.splitlines() if LINES.search(x) and x != "Removing intersections"]  # fmt: skip
    return sorted(out, key=lambda x: "MRI" not in x[:3])


def recorded_lines(subject: Path, hemi: str, which: str) -> list[str]:
    log = (subject / "scripts" / "recon-all.log").read_text(errors="replace")
    for m in re.finditer(r"\ncd [^\n]*\nsetenv SUBJECTS_DIR[^\n]*\nmris_place_surface ([^\n]*)", log):  # fmt: skip
        if f"--o ../surf/{hemi}.{which} " in m.group(1) + " ":
            return lines(log[m.end() : log.index("mris_place_surface done", m.end())])
    return []


LONG = "ds000114-sub-01-classic-long"


def longitudinal() -> Path:
    """The recording's time point (in ``recording/`` until it is moved to ``runs/``)."""
    root = sp.recorded(next(iter(HEADS))).parents[3]
    for folder in ("runs", "recording"):
        for p in sorted((root / folder / LONG / "subjects").glob("*.long.*")):
            return p
    raise SystemExit(f"no {LONG} below {root}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("--model", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--hemis", default="lh,rh")
    ap.add_argument(
        "--v8",
        action="store_true",
        help="the heads of version 8's stream, whose calls hold more options",
    )
    ap.add_argument(
        "--long",
        action="store_true",
        help="the longitudinal time point of ds000114 (its own input surfaces, --max-cbv-dist 3.5, --blend-surf .25)",
    )
    ap.add_argument("--which", default="white.preaparc,white,pial.T1")
    args = ap.parse_args()
    bad = 0
    for head in (LONG,) if args.long else args.heads.split(","):
        subject = longitudinal() if args.long else sp.recorded(head)
        if args.v8:
            subject = subject.parents[2] / f"{head}-v8" / "subjects" / subject.name
        for hemi in args.hemis.split(","):
            for which in args.which.split(","):
                out = Path(args.work) / f"{head}.{hemi}.{which}"
                changed, more = [], {}
                if args.v8:  # --restore-255; the basal ganglia: everywhere, then with the lateral orbitofrontal
                    changed = ["bg=1"] if which == "white.preaparc" else []
                    more = {"restore": True, "lof": which == "white"}
                if args.long:  # from the base's surfaces, no smoothing; the pial one blended with a quarter of the new white one
                    changed = ["cbv=3.5", "smooth=0"]
                    more = {"given": {"white.preaparc": "orig", "white": "orig_white", "pial.T1": "orig_pial"}[which]}  # fmt: skip
                    if which == "pial.T1":
                        more["blend"] = (0.25, subject / "surf" / f"{hemi}.white")
                one = argparse.Namespace(subject=str(subject), hemi=hemi, which=which, out=str(out), set=changed, more=more)  # fmt: skip
                first = io.StringIO()
                with contextlib.redirect_stdout(first):
                    place.prep(one)
                ran = subprocess.run([args.model, str(out)], capture_output=True, text=True, check=False)  # fmt: skip
                if ran.returncode:
                    print(f"{head} {hemi} {which}: the model stopped: {ran.stdout.splitlines()[-1:]}", flush=True)  # fmt: skip
                    bad += 1
                    continue
                mine, theirs = lines(first.getvalue() + ran.stdout), recorded_lines(subject, hemi, which)  # fmt: skip
                differ = sum(a != b for a, b in zip(mine, theirs, strict=False)) + abs(len(mine) - len(theirs))  # fmt: skip
                said = io.StringIO()
                with contextlib.redirect_stdout(said):
                    off = place.compare(one)
                print(f"{head} {said.getvalue().strip()}; {differ} of {len(theirs)} lines differ", flush=True)  # fmt: skip
                if differ:
                    print("\n".join(list(difflib.unified_diff(theirs, mine, "FreeSurfer", "model", lineterm="", n=0))[2:12]), flush=True)  # fmt: skip
                bad += bool(off or differ)
                shutil.rmtree(out)
    print("CHECK: " + ("equal" if not bad else f"{bad} placements differ"))
    return int(bad > 0)


if __name__ == "__main__":
    sys.exit(main())
