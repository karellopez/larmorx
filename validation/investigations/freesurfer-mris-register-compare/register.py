# SPDX-License-Identifier: Apache-2.0
"""``mris_register`` as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the spec is ``specs/freesurfer-mris-register.md``). It holds no FreeSurfer
code: the official programs are run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``).
Inputs are the six recorded heads' files (``<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/``), copied
first; the measures are ``../freesurfer-mris-sphere-compare/sphere.py``'s, whose helpers this file uses. Each of the
twelve hemispheres has recon-all's call:

    mris_register -curv -threads <n> ../surf/?h.sphere <atlas> ../surf/?h.sphere.reg

Variants of the input sphere:

- ``recorded``: the recorded files;
- ``e<k>``: one last bit: in 1 % of the sphere's vertices every coordinate moved to the next larger or smaller 32-bit
  number (seed ``k``);
- ``r<k>``: the sphere turned as a whole by 5 degrees about a random axis (seed ``k``), which means nothing to a
  registration that searches rotations up to 64 degrees itself;
- ``s<k>``: FreeSurfer's own sphere of the same surface with other random numbers (``mris_sphere -seed <k>``) and its
  registration: runs of ``mris_sphere``'s comparison tool, read where it left them.

Commands: ``queue`` (the jobs, one a line), ``job`` (one run and the programs that read it), ``band`` (every finished run
and pair measured: ``band.json`` with ``--write``), ``tables``, ``limits`` (the judging rule's), ``chance`` (how often a
program as good as FreeSurfer passes), ``candidate`` (one run), ``trial`` (the rule), ``forms``, ``cli`` (short command
lines), ``speed``.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
import time
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-sphere-compare"))

import sphere as sp  # noqa: E402
from compare import HEADS, ws  # noqa: E402

HEMIS = sp.HEMIS
BAND_FILE = HERE / "band.json"
ATLAS = "{average}/" + sp.FOLDING
CALL = ["-curv", "-threads", "{n}", "../surf/{h}.sphere", ATLAS, "../surf/{h}.sphere.reg"]
#: The programs that read the registered sphere: recon-all's, and the atlas painted at its vertices.
AFTER = sp.AFTER["full"][1:]
TURN = 5.0


# ---------------------------------------------------------------- places


def home_of(head: str, variant: str, hemi: str) -> Path:
    """The run's folder (``SUBJECTS_DIR`` of its programs)."""
    if variant == "recorded" or re.fullmatch(r"s\d+", variant):
        return sp.folder(head, variant, "full", hemi)
    return ws() / "oracles" / "inputs" / "fs-register-compare" / head / variant / hemi


def subject(head: str, variant: str, hemi: str) -> Path:
    if variant == "recorded":
        return sp.recorded(head)
    return home_of(head, variant, hemi) / HEADS[head]


def turned(path: Path, seed: int) -> None:
    """A surface file's vertices turned about 0 by ``TURN`` degrees around an axis drawn evenly."""
    raw = bytearray(path.read_bytes())
    at = raw.index(b"\n\n") + 2
    n = int.from_bytes(raw[at : at + 4], "big")
    first = at + 8
    xyz = np.frombuffer(bytes(raw[first : first + 12 * n]), dtype=">f4").reshape(n, 3)
    axis = np.random.default_rng(seed).standard_normal(3)
    x, y, z = axis / np.sqrt((axis**2).sum())
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    t = np.deg2rad(TURN)
    m = np.eye(3) + np.sin(t) * k + (1 - np.cos(t)) * (k @ k)
    raw[first : first + 12 * n] = (xyz.astype(np.float64) @ m.T).astype(">f4").tobytes()
    path.write_bytes(bytes(raw))


def prepare(head: str, variant: str, hemi: str) -> Path:
    """The run's folder with its input files; its subject folder."""
    home = home_of(head, variant, hemi)
    sub = home / HEADS[head]
    if home.exists():
        shutil.rmtree(home)
    for d in ("surf", "mri", "label", "scripts"):
        (sub / d).mkdir(parents=True)
    ball = sub / "surf" / f"{hemi}.sphere"
    given = variant.split("-")[-1] if variant.startswith("cand") else variant
    shutil.copyfile(
        subject(head, given if given[0] == "s" else "recorded", hemi) / "surf" / ball.name, ball
    )
    sp.give(head, hemi, sub, "full")
    sp.give(head, hemi, sub, "after-full")
    if given[0] == "e":
        sp.nudge(ball, int(given[1:]))
    if re.fullmatch(r"r\d+", given):
        turned(ball, int(given[1:]))
    return sub


def job(args: argparse.Namespace) -> int:
    """One variant on one hemisphere, then the programs that read the registered sphere."""
    head, variant, hemi, n = args.head, args.variant, args.hemi, args.threads
    if not re.fullmatch(r"[er]\d+", variant):
        raise SystemExit(f"{variant}: not a variant this tool runs")
    home = home_of(head, variant, hemi)
    if not (home / "DONE").is_file():
        sub = prepare(head, variant, hemi)
        for where, argv in (("scripts", ["mris_register", *CALL]), *AFTER):
            sp.official(sub, where, sp.fill(argv, head, hemi, n), n, home / "run.log")
        (home / "DONE").write_text(time.strftime("%Y-%m-%dT%H:%M:%S\n"))
    print(json.dumps({"head": head, "variant": variant, "hemi": hemi}))
    return 0


def queue(args: argparse.Namespace) -> int:
    for variant in args.variants.split(","):
        for head in args.heads.split(","):
            for hemi in HEMIS:
                print(
                    f"job --head {head} --variant {variant} --hemi {hemi} --threads {args.threads}"
                )
    return 0


# ---------------------------------------------------------------- measures of a run

MINIMUM = re.compile(r"min @ \(\s*([-\d.]+),\s*([-\d.]+),\s*([-\d.]+)\) sse = ([\d.]+)")


def first_rotation(head: str, variant: str, hemi: str) -> list[float] | None:
    """The rotation (degrees) and the error the first search prints at its end."""
    if variant == "recorded":
        text = (sp.recorded(head) / "scripts" / "recon-all.log").read_text(errors="replace")
        at = [m.start() for m in re.finditer(rf"^\s*mris_register .*{hemi}\.sphere ", text, re.M)]
        text = text[at[-1] :] if at else ""
        found = MINIMUM.search(text)
        return [float(v) for v in found.groups()] if found else None
    log = home_of(head, variant, hemi) / "run.log"
    found = MINIMUM.findall(log.read_text(errors="replace")) if log.is_file() else []
    return [float(v) for v in found[-1]] if found else None


def done(head: str, variant: str, hemi: str) -> bool:
    if variant == "recorded":
        return True
    home = home_of(head, variant, hemi)
    return (home / ("DONE-after" if re.fullmatch(r"s\d+", variant) else "DONE")).is_file()


def one(head: str, hemi: str, variant: str, against: str = "recorded") -> dict | None:
    """A run's measures (the spec's section 6.2) against another run's; ``None`` while one is not there."""
    if not (done(head, variant, hemi) and done(head, against, hemi)):
        return None
    ref, sub = subject(head, against, hemi), subject(head, variant, hemi)
    reg = f"surf/{hemi}.sphere.reg"
    a, faces = sp.read_surface(ref / reg)
    b, other = sp.read_surface(sub / reg)
    m = sp.original_metric(head, "recorded", hemi)
    r = {
        "registered": sp.displacement(a, b),
        "same_faces": bool(np.array_equal(faces, other)),
        "equal": bool(np.array_equal(a, b)),
        "sphere": sp.sphere_measures(b, m),
        "reference": sp.sphere_measures(a, m),
        "labels": {
            n: sp.annotation_measures(
                ref / "label" / f"{hemi}.{n}.annot", sub / "label" / f"{hemi}.{n}.annot"
            )
            for n in sp.PARCELLATIONS
        },
        "atlas": sp.atlas_agreement(head, sub, hemi, home_of(head, variant, hemi)),
        "atlas_reference": sp.atlas_agreement(head, ref, hemi, home_of(head, against, hemi)),
        "rotation": first_rotation(head, variant, hemi),
        "rotation_reference": first_rotation(head, against, hemi),
        "seconds": sp.last_seconds(home_of(head, variant, hemi) / "run.log", "mris_register"),
    }
    x, y = (nf.read_morph_data(d / "surf" / f"{hemi}.jacobian_white") for d in (ref, sub))
    fine = (x > 0) & (y > 0)
    r["jacobian"] = float(np.abs(np.log2(y[fine] / x[fine])).mean())
    return r


#: The measures shown, in the tables' order; ``.``-paths into a run's measures.
SHOWN = ("registered.mean", "registered.p95", "labels.aparc.agree", "labels.aparc.dice", "labels.aparc.a2009s.agree", "jacobian",
         "atlas.sulc_r", "atlas.curv_r", "sphere.folded", "sphere.distance_error", "sphere.area_error")  # fmt: skip
#: FreeSurfer's runs of a surface that the rule knows (the spec's section 6.3).
RUNS_OF = ("recorded", "e1", "e2", "e3", "e4")
#: Pairs measured besides every run against the recorded one.
PAIRED = {"e": RUNS_OF[1:], "s": ("s1", "s2", "s3", "s4"), "r": ("r1", "r2")}


def pairs_there(head: str, hemi: str) -> list[tuple[str, str]]:
    runs = [v for group in PAIRED.values() for v in group if done(head, v, hemi)]
    out = [(v, "recorded") for v in runs]
    for group in PAIRED.values():
        there = [v for v in group if v in runs]
        out += [(b, a) for i, a in enumerate(there) for b in there[i + 1 :]]
    return out


def band(args: argparse.Namespace) -> int:
    """Every finished run's and pair's measures; with ``--write`` into ``band.json``."""
    data = json.loads(BAND_FILE.read_text()) if BAND_FILE.is_file() else {}
    print(" ".join(SHOWN))
    for head in HEADS:
        for hemi in HEMIS:
            known = data.setdefault(f"{head} {hemi}", {})
            for variant, against in pairs_there(head, hemi):
                key = variant if against == "recorded" else f"{variant}~{against}"
                if key in known and not args.again:
                    continue
                r = known[key] = one(head, hemi, variant, against)
                print(f"{head:22s} {hemi} {key:6s} " + " ".join(f"{sp.leaf_of(r, n):.4g}" for n in SHOWN)
                      + f" {r['rotation']}", flush=True)  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(sp.rounded(data), indent=1, sort_keys=True) + "\n")
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    s = p.add_subparsers(dest="command", required=True)
    q = s.add_parser("queue")
    q.add_argument("--variants", required=True)
    q.add_argument("--heads", default=",".join(HEADS))
    q.add_argument("--threads", type=int, default=1)
    q.set_defaults(run=queue)
    j = s.add_parser("job")
    j.add_argument("--head", required=True, choices=list(HEADS))
    j.add_argument("--variant", required=True)
    j.add_argument("--hemi", choices=HEMIS, required=True)
    j.add_argument("--threads", type=int, default=1)
    j.set_defaults(run=job)
    b = s.add_parser("band")
    b.add_argument("--write", action="store_true")
    b.add_argument("--again", action="store_true", help="also the runs and pairs band.json has")
    b.set_defaults(run=band)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
