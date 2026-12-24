# SPDX-License-Identifier: Apache-2.0
"""``mris_ca_label`` as a black box: a candidate against FreeSurfer 8.2.0's program, recon-all's calls.

An open comparison tool (``README.md``; the specs are ``specs/freesurfer-mris-ca-label.md`` and ``specs/mris_ca_label.md``). It holds no
FreeSurfer code: the official program is run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``). The options, messages
and failures have their own tool: ``../freesurfer-mris-ca-label-probe/compare.py``.

- ``recorded``: recon-all's three calls a hemisphere on the six recorded heads, 36 in all: every vertex's annotation, the colour table, standard output;
- ``seeds``: how much other random orders change (FreeSurfer's program with ``-seed``);
- ``speed``: both programs in turns.

No call sets a diagnostic level (``-v``, the variable ``DIAG``): FreeSurfer's licence check would print the licence file.
"""

from __future__ import annotations

import argparse
import os
import re
import shlex
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

import nibabel.freesurfer as nf

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-inflate-compare"))

import inflate as inf  # noqa: E402  (its folder; it puts the sphere tool's folder on the path)
import sphere as sp  # noqa: E402
from compare import HEADS, fs_home, official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

#: the annotation recon-all writes and the atlas it comes from
ATLASES = {"aparc": "DKaparc", "aparc.a2009s": "CDaparc", "aparc.DKTatlas": "DKTaparc"}
NEEDS = {"surf": ("{h}.smoothwm", "{h}.sphere.reg", "{h}.sulc"), "mri": ("aseg.presurf.mgz",), "label": ("{h}.cortex.label",)}  # fmt: skip


def arguments(h: str, name: str, seed: int = 1234) -> list[str]:
    gcs = fs_home() / "average" / f"{h}.{ATLASES[name]}.atlas.acfb40.noaparc.i12.2016-08-02.gcs"
    return ["-l", f"../label/{h}.cortex.label", "-aseg", "../mri/aseg.presurf.mgz", "-seed", str(seed), "subject", h, f"../surf/{h}.sphere.reg", str(gcs), f"../label/{h}.{name}.annot"]  # fmt: skip


def subject(head: str, h: str, tag: str) -> Path:
    """A folder with the call's files, as recon-all has them."""
    sub = inf.fresh(ws() / "oracles" / "inputs" / "fs-mris-ca-label-compare" / head / f"{h}-{tag}") / "subject"  # fmt: skip
    for kind, names in NEEDS.items():
        (sub / kind).mkdir(parents=True)
        for name in names:
            file = name.replace("{h}", h)
            shutil.copyfile(sp.recorded(head) / kind / file, sub / kind / file)
    (sub / "scripts").mkdir()
    return sub


def run(who: str, sub: Path, argv: list[str], threads: int = 1):  # type: ignore[no-untyped-def]
    """FreeSurfer's program (``who`` empty) through the cache, or the command line ``who``."""
    env = {**official_env(threads, sub.parent), "SUBJECTS_DIR": str(sub.parent)}
    if who:
        return subprocess.run([*shlex.split(who), *argv], cwd=sub / "scripts", env=env, capture_output=True, text=True, errors="replace", timeout=1800)  # fmt: skip
    given = [p for d in ("surf", "mri", "label") for p in sorted((sub / d).iterdir())]
    return oracle_cache.run(["mris_ca_label", *argv], env=env, cwd=sub / "scripts", outputs=[sub / "label"], policy=sp.policy(threads), timeout=1800, runner="fs-mris-ca-label-compare", inputs=given)  # fmt: skip


def stream(text: str) -> list[str]:
    lines = (re.sub(r"\S*/fs-mris-ca-label-compare/\S*?/subject", "<subject>", x.rstrip()) for x in text.split("\n"))  # fmt: skip
    return [re.sub(r"took \d+ minutes and \d+ seconds", "took <time>", x) for x in lines if "upstream defect FS-" not in x]  # fmt: skip


def difference(a: Path, b: Path) -> str:
    """How two annotation files differ, or nothing."""
    if not b.is_file():
        return "no file"
    if a.read_bytes() == b.read_bytes():
        return ""
    (x, _, m), (y, _, n) = (nf.read_annot(p, orig_ids=True) for p in (a, b))
    if len(x) != len(y):
        return "another length"
    off = int((x != y).sum())
    return f"{off} of {len(x)} vertices" if off else ("other names" if m != n else "another colour table or tag")  # fmt: skip


def recorded(args: argparse.Namespace) -> int:
    good = total = 0
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            for name in args.atlases.split(","):
                file = f"{h}.{name}.annot"
                a, b = subject(head, h, f"{name}-fs"), subject(head, h, f"{name}-candidate")
                x = run("", a, arguments(h, name))
                y = run(args.candidate, b, arguments(h, name))
                if t := difference(sp.recorded(head) / "label" / file, a / "label" / file):
                    print(f"  FreeSurfer's own run differs from the recorded one: {t}")
                good += inf.verdict(f"{head} {h} {name}", [(file, difference(a / "label" / file, b / "label" / file))],
                                    (stream(x.stdout) == stream(y.stdout), stream(x.stderr) == stream(y.stderr)), (x.returncode, y.returncode))  # fmt: skip
                total += 1
    print(f"{good} of {total} equal")
    return 0 if good == total else 1


def seeds(args: argparse.Namespace) -> int:
    """The share of vertices another random order labels differently, by the atlas; FreeSurfer's program, or ``--candidate``."""
    for name in args.atlases.split(","):
        share = []
        for head in args.heads.split(","):
            for h in sp.HEMIS:
                file = f"{h}.{name}.annot"
                first = nf.read_annot(sp.recorded(head) / "label" / file, orig_ids=True)[0]
                for k in range(1, args.seeds + 1):
                    sub = subject(head, h, f"{name}-s{k}")
                    run(args.candidate or "", sub, arguments(h, name, k))
                    share.append(100 * float((nf.read_annot(sub / "label" / file, orig_ids=True)[0] != first).mean()))  # fmt: skip
                    shutil.rmtree(sub.parent)
        print(f"{name}: {len(share)} runs, {min(share):.2f} to {max(share):.2f} % of the vertices, {statistics.mean(share):.2f} on average", flush=True)  # fmt: skip
    return 0


def speed(args: argparse.Namespace) -> int:
    for n in (int(x) for x in args.threads.split(",")):
        for name in args.atlases.split(","):
            times: dict[str, list[float]] = {}
            for _ in range(args.repeats):
                for who in ("FreeSurfer", "candidate"):
                    sub = subject(args.head, args.hemi, "speed")
                    program = str(fs_home() / "bin" / "mris_ca_label") if who == "FreeSurfer" else args.candidate.replace("{threads}", str(n))  # fmt: skip
                    env = {**official_env(n, sub.parent), "SUBJECTS_DIR": str(sub.parent)}
                    t0 = time.monotonic()
                    subprocess.run([*shlex.split(program), *arguments(args.hemi, name)], cwd=sub / "scripts", env=env, capture_output=True, check=True)  # fmt: skip
                    times.setdefault(who, []).append(time.monotonic() - t0)
            f, c = (statistics.median(times[w]) for w in ("FreeSurfer", "candidate"))
            print(f"{args.head} {args.hemi} {name} {n} threads: FreeSurfer {f:.2f} s, candidate {c:.2f} s ({f / c:.1f} times; load {os.getloadavg()[0]:.0f})", flush=True)  # fmt: skip
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    sub = ap.add_subparsers(required=True)
    r = sub.add_parser("recorded")
    r.add_argument("--candidate", required=True)
    r.set_defaults(run=recorded)
    q = sub.add_parser("seeds")
    q.add_argument("--candidate")
    q.add_argument("--seeds", type=int, default=3)
    q.set_defaults(run=seeds)
    s = sub.add_parser("speed")
    s.add_argument("--candidate", required=True)
    s.add_argument("--threads", default="1")
    s.add_argument("--repeats", type=int, default=3)
    s.add_argument("--head", default="ds005454-sub-16")
    s.add_argument("--hemi", default="lh")
    s.set_defaults(run=speed)
    for p in (r, q, s):
        p.add_argument("--atlases", default=",".join(ATLASES))
    for p in (r, q):
        p.add_argument("--heads", default=",".join(HEADS))
    args = ap.parse_args()
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
