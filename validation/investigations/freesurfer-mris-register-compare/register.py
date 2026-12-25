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
- ``a1``: the recorded files, FreeSurfer's program with the C library's arctangent in place of its table of arctangents (its own
  switch, the variable ``EXACT``): the same method in more exact arithmetic; ``a<k>``: the same on ``e<k-1>``'s sphere;
- ``r<k>``: the sphere turned as a whole by 5 degrees about a random axis (seed ``k``), which means nothing to a
  registration that begins with a search over rotations up to 32 degrees itself;
- ``b<k>``: the ``k``-th of the twelve runs ``recorded``, ``e1`` to ``e6``, ``a1`` to ``a5``, its sphere first turned as a whole to
  where ``s1``'s run ended and registered without the search over rotations (``-norot``): on a surface with two minima FreeSurfer's
  own descent from the other one;
- ``t<k>``: the same turned spheres with recon-all's call, the search included;
- ``s<k>``: FreeSurfer's own sphere of the same surface with other random numbers (``mris_sphere -seed <k>``) and its
  registration: runs of ``mris_sphere``'s comparison tool, read where it left them.

Commands: ``queue`` (the jobs, one a line), ``job`` (one run and the programs that read it), ``band`` (every finished run
and pair measured: ``band.json`` with ``--write``), ``tables``, ``limits`` (the judging rule's), ``chance`` (how often a
program as good as FreeSurfer passes), ``candidate`` (one run), ``trial`` (the rule), ``forms``, ``cli`` (short command
lines), ``speed``.
"""

from __future__ import annotations

import argparse
import itertools
import json
import math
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
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-sphere-compare"))

sys.path.insert(0, str(HERE.parent / "freesurfer-mris-inflate-compare"))

import inflate as inf  # noqa: E402
import sphere as sp  # noqa: E402
from compare import HEADS, fs_home, official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

HEMIS = sp.HEMIS
BAND_FILE = HERE / "band.json"
ATLAS = "{average}/" + sp.FOLDING
CALL = ["-curv", "-threads", "{n}", "../surf/{h}.sphere", ATLAS, "../surf/{h}.sphere.reg"]
#: The programs that read the registered sphere: recon-all's, and the atlas painted at its vertices.
AFTER = sp.AFTER["full"][1:]
TURN = 5.0
EXACT = "FREESURFER_fastApproxAtan2f_use_atanf2"
#: FreeSurfer's runs of a surface that the rule knows (the spec's section 6.3).
RUNS_OF = ("recorded", *(f"e{k}" for k in range(1, 7)), *(f"a{k}" for k in range(1, 6)))
#: FreeSurfer's run whose place the runs ``b<k>`` begin at.
OTHER = "s1"


# ---------------------------------------------------------------- places


def like(variant: str) -> str:
    """The run of ``RUNS_OF`` whose input and arithmetic a run ``b<k>`` or ``t<k>`` has, begun elsewhere; any other variant itself."""
    return RUNS_OF[int(variant[1:]) - 1] if re.fullmatch(r"[bt]\d+", variant) else variant


def call_of(variant: str) -> list[str]:
    """recon-all's arguments; ``b<k>`` leaves out the search, which would turn the sphere back."""
    return ["-norot", *CALL] if variant[0] == "b" else CALL


def home_of(head: str, variant: str, hemi: str) -> Path:
    """The run's folder (``SUBJECTS_DIR`` of its programs)."""
    if variant == "recorded" or re.fullmatch(r"s\d+", variant):
        return sp.folder(head, variant, "full", hemi)
    return ws() / "oracles" / "inputs" / "fs-register-compare" / head / variant / hemi


def subject(head: str, variant: str, hemi: str) -> Path:
    if variant == "recorded":
        return sp.recorded(head)
    return home_of(head, variant, hemi) / HEADS[head]


def turn_file(path: Path, m: np.ndarray) -> None:
    """A surface file's vertices multiplied by the matrix ``m``."""
    raw = bytearray(path.read_bytes())
    at = raw.index(b"\n\n") + 2
    n = int.from_bytes(raw[at : at + 4], "big")
    first = at + 8
    xyz = np.frombuffer(bytes(raw[first : first + 12 * n]), dtype=">f4").reshape(n, 3)
    raw[first : first + 12 * n] = (xyz.astype(np.float64) @ m.T).astype(">f4").tobytes()
    path.write_bytes(bytes(raw))


def turned(path: Path, seed: int) -> None:
    """A surface file's vertices turned about 0 by ``TURN`` degrees around an axis drawn evenly."""
    axis = np.random.default_rng(seed).standard_normal(3)
    x, y, z = axis / np.sqrt((axis**2).sum())
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    t = np.deg2rad(TURN)
    turn_file(path, np.eye(3) + np.sin(t) * k + (1 - np.cos(t)) * (k @ k))


def begun_elsewhere(path: Path, head: str, hemi: str) -> None:
    """A sphere's vertices turned as a whole to where FreeSurfer's run ``OTHER`` registered the same vertices (the rotation
    of least squares from the recorded sphere): the descent then begins there."""
    a, _ = sp.read_surface(subject(head, "recorded", hemi) / "surf" / f"{hemi}.sphere")
    b, _ = sp.read_surface(subject(head, OTHER, hemi) / "surf" / f"{hemi}.sphere.reg")
    u, _, v = np.linalg.svd(b.astype(np.float64).T @ a.astype(np.float64))
    turn_file(path, u @ np.diag([1, 1, np.sign(np.linalg.det(u @ v))]) @ v)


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
    of = like(given)
    nudged = int(of[1:]) - (of[0] == "a") if of[0] in "ea" else 0
    if nudged:
        sp.nudge(ball, nudged)
    if given != of:
        begun_elsewhere(ball, head, hemi)
    if re.fullmatch(r"r\d+", given):
        turned(ball, int(given[1:]))
    return sub


def job(args: argparse.Namespace) -> int:
    """One variant on one hemisphere, then the programs that read the registered sphere."""
    head, variant, hemi, n = args.head, args.variant, args.hemi, args.threads
    if not re.fullmatch(r"[aebrt]\d+", variant):
        raise SystemExit(f"{variant}: not a variant this tool runs")
    home = home_of(head, variant, hemi)
    if not (home / "DONE").is_file():
        sub = prepare(head, variant, hemi)
        for where, argv in (("scripts", ["mris_register", *call_of(variant)]), *AFTER):
            more = {EXACT: "1"} if like(variant)[0] == "a" and argv[0] == "mris_register" else {}
            sp.official(sub, where, sp.fill(argv, head, hemi, n), n, home / "run.log", **more)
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
#: Pairs measured besides every run against the recorded one.
PAIRED = {"own": RUNS_OF[1:], "s": ("s1", "s2", "s3", "s4"), "r": ("r1", "r2")}
#: Runs begun at the other place of a surface with two minima, without and with the search: measured against the recorded run
#: and against ``OTHER``.
BEGUN = tuple(f"b{k}" for k in range(1, len(RUNS_OF) + 1))
TURNED = tuple(f"t{k}" for k in range(1, 9))


def pairs_there(head: str, hemi: str) -> list[tuple[str, str]]:
    runs = [v for group in PAIRED.values() for v in group if done(head, v, hemi)]
    out = [(v, "recorded") for v in runs]
    for group in PAIRED.values():
        there = [v for v in group if v in runs]
        out += [(b, a) for i, a in enumerate(there) for b in there[i + 1 :]]
    return out + [
        (b, a) for b in (*BEGUN, *TURNED) if done(head, b, hemi) for a in ("recorded", OTHER)
    ]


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
        # one pair of runs a line
        text = [f' "{s}": {{\n' + ",\n".join(f'  "{k}": {json.dumps(by[k], sort_keys=True)}' for k in sorted(by)) + "\n }" for s, by in sorted(sp.rounded(data).items())]  # fmt: skip
        BAND_FILE.write_text("{\n" + ",\n".join(text) + "\n}\n")
    return 0


# ---------------------------------------------------------------- the rule (the spec's section 6.3)

#: The seven inputs of a trial, each beside FreeSurfer's own run on it, by the version of the rule (its item 5): two trials
#: were judged by version 1; a new one has inputs no candidate has run on.
INPUTS = {1: RUNS_OF[:7], 2: tuple(f"e{k}" for k in range(21, 28))}
TRIAL = INPUTS[1]
#: FreeSurfer's runs on version 2's inputs (``band --new``): each pair's distances (``POOLED``), each run's own measures (``OWN``).
NEW_FILE = HERE / "band-new.json"
#: Averaged measures of a run against FreeSurfer's on the same input, and which way is better.
POOLED = (("registered.mean", "less"), ("registered.p95", "less"), ("labels.aparc.agree", "more"), ("labels.aparc.dice", "more"),
          ("labels.aparc.a2009s.agree", "more"), ("jacobian", "less"))  # fmt: skip
#: Measures of a registered sphere by itself: the candidate's less FreeSurfer's on the same input.
OWN = (("atlas.sulc_r", "more"), ("atlas.curv_r", "more"), ("sphere.folded", "less"), ("sphere.distance_error", "less"),
       ("sphere.area_error", "less"))  # fmt: skip
#: One-sided 99 % margins: eleven measures at once.
Z = 2.3263
#: A registration in another place: more than this from another of FreeSurfer's, on average (mm).
ELSEWHERE = 5.0
#: What the 66 pairs of FreeSurfer's twelve runs, and its eleven differences from the recorded one, count for in a margin
#: (``chance``: the largest that keep a program exactly as good as FreeSurfer within each limit in 98 % of trials).
COUNT = {"pairs": 6.0, "runs": 11.0}


def table_of(surface: str, name: str, own: bool) -> np.ndarray | None:
    """A measure of every run of ``RUNS_OF`` (row) against every other (column); a difference: the row's less the column's."""
    by, m = json.loads(BAND_FILE.read_text()).get(surface, {}), len(RUNS_OF)
    t = np.zeros((m, m))
    for i in range(m):
        for j in range(i):
            key = RUNS_OF[i] + ("" if j == 0 else f"~{RUNS_OF[j]}")
            if key not in by:
                return None
            t[i, j] = sp.difference(by[key], name) if own else sp.leaf_of(by[key], name)
            t[j, i] = -t[i, j] if own else t[i, j]
    return t


def tables_of(name: str, own: bool) -> dict[str, np.ndarray]:
    found = {f"{h} {x}": table_of(f"{h} {x}", name, own) for h in HEADS for x in HEMIS}
    return {s: t for s, t in found.items() if t is not None}


def elsewhere() -> set[str]:
    """The surfaces that one of FreeSurfer's own runs registers somewhere else than another (its runs on the same sphere and on
    those of other random numbers): left out of the averages, watched by item 6."""
    data = json.loads(BAND_FILE.read_text())
    return {
        s
        for s, by in data.items()
        if any(sp.leaf_of(r, "registered.mean") > ELSEWHERE for r in by.values())
    }


def places(surface: str) -> list[list[str]]:
    """FreeSurfer's runs of a surface by the place they end in: two runs within ``ELSEWHERE`` of each other share a place."""
    by = json.loads(BAND_FILE.read_text())[surface]
    place = {v: {v} for key in by for v in (*key.split("~"), "recorded")}
    for key, r in by.items():
        a, b = (*key.split("~"), "recorded")[:2]
        if sp.leaf_of(r, "registered.mean") <= ELSEWHERE and place[a] is not place[b]:
            place[a] |= place[b]
            for v in place[b]:
                place[v] = place[a]
    return sorted(
        (sorted(x) for x in {id(x): x for x in place.values()}.values()),
        key=lambda x: "recorded" not in x,
    )


def sulc_of(surface: str, runs: list[str]) -> np.ndarray:
    """The correlation of the sulcal depth with the atlas of FreeSurfer's runs on the recorded sphere, a last bit changed or not
    (``RUNS_OF`` and ``BEGUN``; the runs on other spheres and on turned ones only show where a place is)."""
    by = json.loads(BAND_FILE.read_text())[surface]
    return np.array([(by["e1"]["atlas_reference"] if v == "recorded" else by[v]["atlas"])["sulc_r"]
                     for v in runs if v in (*RUNS_OF, *BEGUN)])  # fmt: skip


def least_in(v: np.ndarray, k: int) -> float:
    """What the average of ``k`` of a candidate's runs in a place may not fall below (item 5, version 2): the average of
    FreeSurfer's runs there less a one-sided 99 % margin (Student's: the spread is known from these runs only)."""
    from scipy import stats

    return float(
        v.mean() - stats.t.ppf(0.99, len(v) - 1) * v.std(ddof=1) * math.sqrt(1 / len(v) + 1 / k)
    )


def values_of(t: np.ndarray, own: bool) -> np.ndarray:
    """FreeSurfer's own values of a surface: every pair of its runs, or the others less the recorded one."""
    return t[1:, 0] if own else t[np.tril_indices(len(t), -1)]


def limit_of(name: str, better: str, own: bool) -> dict | None:
    out = elsewhere()
    v = [values_of(t, own) for s, t in tables_of(name, own).items() if s not in out]
    if not v:
        return None
    var = (
        sum(x.var(ddof=1) for x in v)
        * (1 / COUNT["runs" if own else "pairs"] + 1 / len(TRIAL))
        / len(v) ** 2
    )
    mean, margin = float(np.mean([x.mean() for x in v])), Z * math.sqrt(var)
    at = (0.0 if own else mean) + (margin if better == "less" else -margin)
    return {"surfaces": len(v), "mean": mean, "margin": margin, "limit": at,
            "least": float(min(x.min() for x in v)), "largest": float(max(x.max() for x in v))}  # fmt: skip


def names() -> list[tuple[str, str, bool]]:
    return [(n, b, False) for n, b in POOLED] + [(n, b, True) for n, b in OWN]


def limits(_args: argparse.Namespace) -> int:
    print(f"left out: {', '.join(sorted(elsewhere())) or 'none'}")
    print(
        "| measure | surfaces | FreeSurfer's own: average (least to largest) | limit |\n|---|---|---|---|"
    )
    for name, better, own in names():
        if q := limit_of(name, better, own):
            print(f"| {name}{', less its own' if own else ''} | {q['surfaces']} | {q['mean']:.4g} ({q['least']:.4g} to {q['largest']:.4g}) | "
                  f"{'<=' if better == 'less' else '>='} {q['limit']:.4g} |")  # fmt: skip
    for s in sorted(elsewhere()):
        for i, runs in enumerate(places(s), 1):
            v = sulc_of(s, runs)
            print(f"{s}, place {i} ({' '.join(runs)}): the sulcal depth's correlation of {len(v)} runs {v.mean():.4f} (sd {v.std(ddof=1):.4f}, "
                  f"{v.min():.4f} to {v.max():.4f}); a candidate's average at least " + ", ".join(f"{least_in(v, k):.4f} ({k})" for k in range(7, 0, -1)))  # fmt: skip
    return 0


def band_new(_args: argparse.Namespace) -> int:
    """FreeSurfer's runs on version 2's inputs measured against its twelve and each other: ``band-new.json``. They set no limit; they
    tell how often FreeSurfer's own runs pass on inputs that are not among the twelve (``chance``)."""
    data = json.loads(NEW_FILE.read_text()) if NEW_FILE.is_file() else {}
    for s in (f"{h} {x}" for h in HEADS for x in HEMIS):
        by = data.setdefault(s, {"pairs": {}, "runs": {}})
        for i, a in enumerate(INPUTS[2]):
            for b in (*RUNS_OF, *INPUTS[2][:i]):
                if f"{a}~{b}" not in by["pairs"] and (r := one(*s.split(" "), a, b)):
                    by["pairs"][f"{a}~{b}"] = [float(f"{sp.leaf_of(r, n):.6g}") for n, _ in POOLED]
                    by["runs"][a] = [float(f"{sp.leaf_of(r, n):.7g}") for n, _ in OWN]
                    by["runs"][b] = [float(f"{sp.leaf_of(r, n) - sp.difference(r, n):.7g}") for n, _ in OWN]  # fmt: skip
        print(f"{s}: {len(by['pairs'])} pairs", flush=True)
    text = [f' "{s}": {{\n' + ",\n".join(f'  "{k}": {{' + ", ".join(f'"{v}": {json.dumps(x)}' for v, x in sorted(d.items())) + "}" for k, d in by.items()) + "\n }" for s, by in sorted(data.items())]  # fmt: skip
    NEW_FILE.write_text("{\n" + ",\n".join(text) + "\n}\n")
    return 0


def chance_on_new_inputs(draws: int, rng: np.random.Generator) -> float:
    """How often FreeSurfer's own other runs, one drawn for each of version 2's inputs, pass items 2 to 4 beside its runs on those inputs."""
    data, out = json.loads(NEW_FILE.read_text()), elsewhere()
    new, runs = INPUTS[2], (*RUNS_OF, *INPUTS[2])
    each: dict[str, list] = {n: [] for n, _, _ in names()}
    near = np.ones(draws, bool)
    top = 2 * limit_of("registered.mean", "less", False)["largest"]
    for s, by in data.items():
        if s in out:
            continue
        others = np.array([[i for i, v in enumerate(runs) if v != g] for g in new])
        pick = others[np.arange(len(new)), rng.integers(0, len(runs) - 1, (draws, len(new)))]
        far = np.array([[by["pairs"].get(f"{a}~{b}") or by["pairs"].get(f"{b}~{a}") or [0] * len(POOLED) for b in runs] for a in new])  # fmt: skip
        own = np.array([by["runs"][v] for v in runs])
        at = np.arange(len(new))
        for k, (n, _) in enumerate(POOLED):
            each[n].append(far[at, pick, k].mean(axis=1))
        for k, (n, _) in enumerate(OWN):
            each[n].append((own[pick, k] - own[len(RUNS_OF) + at, k]).mean(axis=1))
        near &= each["registered.mean"][-1] <= top
    ok = near
    for name, better, own_ in names():
        mean, limit = np.mean(each[name], axis=0), limit_of(name, better, own_)["limit"]
        good = mean <= limit if better == "less" else mean >= limit
        ok = ok & good
    return float(ok.mean())


GROUPS = {
    "a last bit of the sphere": (
        *(f"e{k}" for k in range(1, 7)),
        *(f"e{j}~e{i}" for i in range(1, 7) for j in range(i + 1, 7)),
    ),
    "its exact arctangent": ("a1", *(f"a{k}~e{k - 1}" for k in range(2, 6))),
    "the sphere turned 5 degrees": ("r1", "r2"),
    "another sphere (mris_sphere's seeds)": ("s1", "s2", "s3", "s4"),
}


def tables(_args: argparse.Namespace) -> int:
    """FreeSurfer's runs by kind of change, averaged over the surfaces; then each surface's first rotations and distances."""
    data = json.loads(BAND_FILE.read_text())
    out = elsewhere()
    print("| what changes | runs | " + " | ".join(SHOWN) + " |\n|---|---|" + "---|" * len(SHOWN))
    for what, keys in GROUPS.items():
        got = [
            [sp.leaf_of(by[k], n) for n in SHOWN]
            for s, by in data.items()
            if s not in out
            for k in keys
            if k in by
        ]
        if got:
            print(
                f"| {what} | {len(got)} | "
                + " | ".join(f"{v:.4g}" for v in np.mean(got, axis=0))
                + " |"
            )
    print("\n| surface | recorded: first rotation | the eleven others: first rotation; mm from the recorded one, least to largest (average) | "
          + " | ".join(f"{k}: first rotation, mm" for k in ("r1", *PAIRED["s"])) + " |\n" + "|---" * (4 + len(PAIRED["s"])) + "|")  # fmt: skip
    turn = lambda a: f"({', '.join(f'{v:g}' for v in a[:3])})"  # noqa: E731
    for s, by in data.items():
        first = next(iter(by.values()))["rotation_reference"]
        own = [by[k] for k in PAIRED["own"] if k in by]
        same = {turn(r["rotation"]) for r in own}
        d = [sp.leaf_of(r, "registered.mean") for r in own]
        cells = [turn(first), ("the same" if same == {turn(first)} else ", ".join(sorted(same))) + f"; {min(d):.2f} to {max(d):.2f} ({statistics.mean(d):.2f}, {len(d)} runs)"]  # fmt: skip
        for k in ("r1", *PAIRED["s"]):
            cells.append(f"{turn(by[k]['rotation'])}, {sp.leaf_of(by[k], 'registered.mean'):.2f}" if k in by else "")  # fmt: skip
        print(f"| {s} | " + " | ".join(cells) + " |")
    return 0


# ---------------------------------------------------------------- how often a program as good as FreeSurfer passes


def fitted(v: np.ndarray, rng: np.random.Generator, m: int) -> float:
    """The spread of the runs' distances from their surface's centre (log-normal) that gives the pairs' scatter."""
    scatter = math.sqrt((v.var(axis=1, ddof=1) / v.mean(axis=1) ** 2).mean())
    lo, hi = 0.0, 3.0
    for _ in range(30):
        sigma = (lo + hi) / 2
        q = apart(np.exp(sigma * rng.standard_normal((3000, len(v), m))))
        less = math.sqrt((q.var(-1, ddof=1) / q.mean(-1) ** 2).mean()) < scatter
        lo, hi = (sigma, hi) if less else (lo, sigma)
    return sigma


def apart(r: np.ndarray) -> np.ndarray:
    """The distances between every two runs that lie ``r`` from their surface's centre, in directions of their own."""
    m = r.shape[-1]
    return np.stack([np.hypot(r[..., i], r[..., j]) for i in range(m) for j in range(i)], -1)


def chance(args: argparse.Namespace) -> int:
    """Each averaged distance's limit simulated whole for several counts of the pairs, the differences' alike; then every
    measure at once, FreeSurfer's own other runs drawn in the candidate's place; then a program a factor further away."""
    rng, m, runs, out = np.random.default_rng(1), len(RUNS_OF), len(TRIAL), elsewhere()
    counts, low = (66, 20, 12, 10, 8, 7, 6, 5, 4.5, 4, 3.5, 3, 2.5, 2, 1.5, 1, 0.5), {}
    for name, better in POOLED:
        v = np.array(
            [values_of(t, False) for s, t in tables_of(name, False).items() if s not in out]
        )
        v = v if better == "less" else 1 - v
        n, sigma, centre = len(v), fitted(v, rng, m), v.mean(axis=1)
        weight = centre / centre.mean()
        theirs = np.exp(
            sigma * rng.standard_normal((args.draws, n, m))
        )  # FreeSurfer's runs; the first seven are the trial's
        q = apart(theirs)
        mine = np.exp(sigma * rng.standard_normal((args.draws, n, runs)))
        mine = (np.hypot(mine, theirs[..., :runs]).mean(-1) * weight).mean(-1)
        mean, var = (q.mean(-1) * weight).mean(-1), (q.var(-1, ddof=1) * weight**2).sum(-1)
        text = []
        for c in counts:
            share = float((mine <= mean + Z * np.sqrt(var * (1 / c + 1 / runs)) / n).mean())
            low[c] = min(low.get(c, 1.0), share)
            text.append(f"{c:g} {share:.3f}")
        print(f"{name:26s} within its limit, the pairs counted as " + ", ".join(text))
    best = max((c for c in counts if low[c] >= 0.98), default=None)
    print(f"the largest count that keeps every distance at 98 %: {best} (used: {COUNT['pairs']:g})")
    n = 12 - len(out)
    x = rng.standard_normal((args.draws, n, m))
    own = x[..., 1:] - x[..., :1]
    mine = (rng.standard_normal((args.draws, n, runs)) - x[..., :runs]).mean(-1).mean(-1)
    text, best = [], None
    for c in (11, 10, 9, 8, 7, 6, 5, 4, 3, 2.5, 2, 1.5, 1):
        share = float(
            (mine <= Z * np.sqrt(own.var(-1, ddof=1).sum(-1) * (1 / c + 1 / runs)) / n).mean()
        )
        best = c if best is None and share >= 0.98 else best
        text.append(f"{c:g} {share:.3f}")
    print("a difference within its limit, FreeSurfer's eleven counted as " + ", ".join(text) + f"; the largest at 98 %: {best} (used: {COUNT['runs']:g})")  # fmt: skip
    ok, picks = np.ones(args.draws, bool), {}
    for name, better, own_ in names():
        q, got = limit_of(name, better, own_), []
        for s, t in tables_of(name, own_).items():
            if s in out:
                continue
            at = picks.setdefault(
                s, (np.arange(runs) + rng.integers(1, m, size=(args.draws, runs))) % m
            )
            got.append(t[at, np.arange(runs)].mean(axis=1))
        mean = np.mean(got, axis=0)
        ok &= mean <= q["limit"] if better == "less" else mean >= q["limit"]
    print(
        f"every measure at once: FreeSurfer's own other runs in the candidate's place pass {ok.mean():.3f}"
    )
    fresh = chance_on_new_inputs(args.draws, rng)
    print(
        f"on version 2's inputs, FreeSurfer's own runs beside them: items 2 to 4 pass {fresh:.3f}"
    )
    chance_of_places(args.draws, rng, {1: ok.mean(), 2: fresh})
    for name, better in POOLED:
        q, v = (
            limit_of(name, better, False),
            [values_of(t, False) for s, t in tables_of(name, False).items() if s not in out],
        )
        base, top = (0.0, q["limit"]) if better == "less" else (1.0, 1 - q["limit"])
        text = []
        for factor in (1.0, 1.1, 1.25, 1.5, 2.0):
            mean = np.mean(
                [np.abs(base - rng.choice(x, size=(args.draws, runs))).mean(axis=1) for x in v],
                axis=0,
            )
            text.append(f"{factor:g} times {np.mean(factor * mean <= top):.2f}")
        print(f"{name:26s} limit {q['limit']:.4g}: " + ", ".join(text))
    return 0


def chance_of_places(draws: int, rng: np.random.Generator, others: dict[int, float]) -> None:
    """Item 5 on a surface with two minima, by both versions: how often FreeSurfer's own runs fail it in a candidate's place, and
    a program whose correlation is truly lower. The runs are drawn from the runs' distances to their surface's average, in
    standard deviations, of all twelve surfaces together."""
    data = json.loads(BAND_FILE.read_text())
    own = {s: sulc_of(s, list(RUNS_OF)) for s in data}
    m, k = len(RUNS_OF), len(TRIAL)
    pool = np.concatenate([(v - v.mean()) / v.std(ddof=1) for v in own.values()]) * math.sqrt(
        m / (m - 1)
    )
    old = new = n = 0
    for v in own.values():
        for c in itertools.combinations(range(m), k):
            mine, theirs = v[list(c)], np.delete(v, c)
            old, new, n = (
                old + (mine.min() < theirs.min()),
                new + (mine.mean() < least_in(theirs, k)),
                n + 1,
            )
    print(f"item 5, every way to take seven of a surface's twelve runs as the candidate's beside the other five: version 1 fails {old / n:.3f}, version 2 {new / n:.3f}")  # fmt: skip
    theirs, mine = rng.choice(pool, (draws, m)), rng.choice(pool, (draws, k))
    from scipy import stats

    t = stats.t.ppf(0.99, m - 1) * theirs.std(axis=1, ddof=1) * math.sqrt(1 / m + 1 / k)
    fails = {1: lambda x: x.min(1) < theirs.min(1), 2: lambda x: x.mean(1) < theirs.mean(1) - t}
    for version, f in fails.items():
        share = f(mine).mean()
        print(f"item 5, seven new runs of FreeSurfer's against twelve: version {version} fails {share:.3f}; the whole rule passes {others[version] * (1 - share):.3f}")  # fmt: skip
    for s in sorted(elsewhere()):
        for i, runs in enumerate(places(s), 1):
            sd = sulc_of(s, runs).std(ddof=1)
            for version, f in fails.items():
                print(f"{s}, place {i}: a program whose correlation is truly lower fails version {version}: "
                      + ", ".join(f"by {less:g} {f(mine - less / sd).mean():.3f}" for less in (0.005, 0.01, 0.02, 0.05)))  # fmt: skip


# ---------------------------------------------------------------- a candidate


def run_candidate(head: str, hemi: str, given: str, tag: str, command: str, threads: int) -> bool:
    """The candidate on the variant ``given``, then the official programs that read its sphere. False when it fails."""
    variant = f"cand-{tag}-{given}"
    home = home_of(head, variant, hemi)
    if (home / "DONE").is_file():
        return True
    sub = prepare(head, variant, hemi)
    argv = [*shlex.split(command), *sp.fill(CALL, head, hemi, threads)]
    t0 = time.monotonic()
    ran = subprocess.run(argv, cwd=sub / "scripts", capture_output=True, text=True, errors="replace",
                         env={**os.environ, "SUBJECTS_DIR": str(home)})  # fmt: skip
    with (home / "run.log").open("a") as fh:
        fh.write(f"== mris_register (candidate: {shlex.join(argv)})\n{ran.stdout}{ran.stderr}"
                 f"== status {ran.returncode}, {time.monotonic() - t0:.1f} s, served False\n")  # fmt: skip
    if ran.returncode != 0 or not (sub / "surf" / f"{hemi}.sphere.reg").is_file():
        print(f"{head} {hemi} {given}: status {ran.returncode} ({home / 'run.log'})")
        return False
    for where, argv in AFTER:
        sp.official(sub, where, sp.fill(argv, head, hemi, 1), 1, home / "run.log")
    (home / "DONE").write_text("\n")
    return True


def show(head: str, hemi: str, tag: str, given: str) -> dict | None:
    r = one(head, hemi, f"cand-{tag}-{given}", given)
    if r:
        print(f"{head} {hemi} {given}: " + ", ".join(f"{n} {sp.leaf_of(r, n):.4g}" for n in SHOWN)
              + f"; first rotation {r['rotation']}, FreeSurfer's {r['rotation_reference']}; forms "
              + forms_text(head, hemi, f"cand-{tag}-{given}", given), flush=True)  # fmt: skip
    return r


def candidate(args: argparse.Namespace) -> int:
    if not run_candidate(args.head, args.hemi, args.input, args.tag, args.candidate, args.threads):
        return 1
    show(args.head, args.hemi, args.tag, args.input)
    return 0


def trial(args: argparse.Namespace) -> int:
    """A candidate on every hemisphere and input, and the rule item by item."""
    ok, rows = True, []
    inputs = tuple(args.inputs.split(",")) if args.inputs else INPUTS[args.rule]
    if missing := [
        f"{h} {x} {v}"
        for h in args.heads.split(",")
        for x in HEMIS
        for v in inputs
        if not done(h, v, x)
    ]:
        print(
            f"{len(missing)} of FreeSurfer's own runs on these inputs are not there (queue, job): {', '.join(missing[:7])} ..."
        )
    for head in args.heads.split(","):
        for hemi in HEMIS:
            for given in inputs:
                if args.candidate:
                    ok &= run_candidate(head, hemi, given, args.tag, args.candidate, args.threads)
                if r := show(head, hemi, args.tag, given):
                    rows.append((f"{head} {hemi}", given, r))
    whole = inputs == INPUTS[args.rule] and len(rows) == len(HEADS) * len(HEMIS) * len(TRIAL)
    print(
        f"{len(rows)} runs, judged by version {args.rule} of the rule"
        + ("" if whole else " (not its whole trial: information, no verdict)")
    )
    if not rows:
        return 1
    print(f"  equal to FreeSurfer's, every coordinate: {sum(r['equal'] for _, _, r in rows)} runs")
    out = elsewhere()
    ok &= sp.verdict(
        whole, "the same faces in the same order", all(r["same_faces"] for _, _, r in rows), ""
    )
    if args.rule > 1:  # item 1 whole
        far = [f"{s} {g}: {r['sphere']['radius']}" for s, g, r in rows if any(abs(x - 100) > 0.001 for x in r["sphere"]["radius"])]  # fmt: skip
        ok &= sp.verdict(whole, "every vertex at 100 mm within 0.001", not far, ", ".join(far[:3]))
        for what, of in (("the file's other contents are FreeSurfer's", other_contents), ("the same kinds of lines", lambda *a: forms_text(*a).replace("the same", ""))):  # fmt: skip
            other = [f"{s} {g}: {t}" for s, g, _ in rows if (t := of(*s.split(" "), f"cand-{args.tag}-{g}", g))]  # fmt: skip
            ok &= sp.verdict(whole, what, not other, f"{len(other)} runs, " + "; ".join(other[:3]) if other else "")  # fmt: skip
    for name, better, own in names():
        q, per = limit_of(name, better, own), {}
        for s, _, r in rows:
            if s not in out:
                per.setdefault(s, []).append(sp.difference(r, name) if own else sp.leaf_of(r, name))
        if q is None or not per:
            continue
        mean = statistics.mean(statistics.mean(v) for v in per.values())
        ok &= sp.verdict(whole, f"{name}{' less FreeSurfer' if own else ''}, average", mean <= q["limit"] if better == "less" else mean >= q["limit"],
                         f"{mean:.5g}, limit {q['limit']:.5g} (FreeSurfer's own {q['mean']:.5g})")  # fmt: skip
    far = {}
    for s, _, r in rows:
        if s not in out:
            far.setdefault(s, []).append(sp.leaf_of(r, "registered.mean"))
    if far:
        s, v = max(((s, statistics.mean(v)) for s, v in far.items()), key=lambda x: x[1])
        top = 2 * limit_of("registered.mean", "less", False)["largest"]
        ok &= sp.verdict(whole, "no surface far off", v <= top, f"{s} {v:.4g} mm, limit {top:.4g}")
    for s in sorted(out & {s for s, _, _ in rows}):
        head, hemi = s.split(" ")
        known = [
            v for v in ("recorded", *PAIRED["own"], *PAIRED["s"], *BEGUN) if done(head, v, hemi)
        ]
        sulc = {g: r["atlas"]["sulc_r"] for x, g, r in rows if x == s}
        near = {}
        for given in sulc:
            b, _ = sp.read_surface(
                subject(head, f"cand-{args.tag}-{given}", hemi) / "surf" / f"{hemi}.sphere.reg"
            )
            d = {k: sp.displacement(sp.read_surface(subject(head, k, hemi) / "surf" / f"{hemi}.sphere.reg")[0], b)["mean"]
                 for k in known}  # fmt: skip
            near[given] = min(d.items(), key=lambda x: x[1])
        text = ", ".join(
            f"{g} {mm:.3g} mm from {k}, correlation {sulc[g]:.4f}" for g, (k, mm) in near.items()
        )
        ok &= sp.verdict(whole, f"{s} (left out): each within {ELSEWHERE:g} mm of one of FreeSurfer's", all(mm <= ELSEWHERE for _, mm in near.values()), text)  # fmt: skip
        if args.rule == 1:
            by = json.loads(BAND_FILE.read_text())[s]
            least = min(
                r[k]["sulc_r"]
                for v, r in by.items()
                if v[0] not in "bt"
                for k in ("atlas", "atlas_reference")
            )
            ok &= sp.verdict(whole, f"{s}: each run's correlation at least {least:.4f}", min(sulc.values()) >= least, f"the lowest {min(sulc.values()):.4f}")  # fmt: skip
            continue
        for i, runs in enumerate(places(s), 1):
            if here := [sulc[g] for g, (k, _) in near.items() if k in runs]:
                v = sulc_of(s, runs)
                at, mean = least_in(v, len(here)), statistics.mean(here)
                ok &= sp.verdict(whole, f"{s}, place {i} ({len(here)} runs): the correlation, average", mean >= at,
                                 f"{mean:.4f}, limit {at:.4f} (FreeSurfer's own {v.mean():.4f}, {len(v)} runs)")  # fmt: skip
    return 0 if ok else 1


# ---------------------------------------------------------------- the lines printed, short command lines, speed

#: The lines that follow the descent (the spec's section 5: search).
FREE_LINES = re.compile(
    r"^(<n>: dt=<n>,\s+<n> negative triangles|expanding nbhd size|<n>: <n> negative triangles|singular matrix in)"
)


def own_output(log: Path) -> str:
    text = log.read_text(errors="replace")
    at = text.rfind("== mris_register")
    return text[text.index("\n", at) + 1 : text.index("\n== status", at) + 1]


def line_forms(text: str) -> list[str]:
    out = []
    for line in text.splitlines():
        line = re.sub(
            r"host=\S+",
            "host=<h>",
            re.sub(r"(writing registered surface to|cwd|cmdline) .*", r"\1 <name>", line),
        )
        form = sp.NUMBER.sub(
            "<n>", re.sub(r"(from|surface) \S+\.\.\.", r"\1 <name>...", line.rstrip())
        )
        if not FREE_LINES.match(form) and not form.startswith("larmorx: "):
            out.append(form)
    return out


def other_contents(head: str, hemi: str, variant: str, against: str) -> str:
    """What a run's file holds otherwise than another's besides the coordinates: the counts, the faces, the tags, the command
    lines (the program's name, the time and the thread count aside)."""
    p, q = (
        inf.parts(subject(head, v, hemi) / "surf" / f"{hemi}.sphere.reg")
        for v in (against, variant)
    )
    for x in (p, q):
        x["command lines"] = [
            re.sub(r"-threads \d+", "", line) for line in x.get("command lines", [])
        ]  # type: ignore[attr-defined]
    return ", ".join(
        sorted(k for k in p.keys() | q.keys() if k != "coordinates" and p.get(k) != q.get(k))
    )


def forms_text(head: str, hemi: str, variant: str, against: str, show_: int = 0) -> str:
    logs = [
        home_of(head, v, hemi) / "run.log"
        for v in (against if against != "recorded" else "e1", variant)
    ]
    if not all(x.is_file() for x in logs):
        return "-"
    a, b = (line_forms(own_output(x)) for x in logs)
    ops = [
        o
        for o in sp.difflib.SequenceMatcher(a=a, b=b, autojunk=False).get_opcodes()
        if o[0] != "equal"
    ]
    text = "the same" if not ops else f"{len(ops)} differences"
    for tag, i1, i2, j1, j2 in ops[:show_]:
        text += f"\n    {tag}: {a[i1:i2][:3]} -> {b[j1:j2][:3]}"
    return text


def forms(args: argparse.Namespace) -> int:
    for variant in args.variants.split(","):
        print(
            args.head,
            args.hemi,
            variant,
            forms_text(args.head, args.hemi, variant, args.against, args.show),
        )
    return 0


def cli_cases() -> list[tuple[str, list[str]]]:
    """Short command lines on fsaverage4's left hemisphere (2,562 vertices); every one that runs on ends its search early
    (``-norot``) or its descent (``-n 0``), but the last."""
    run = ["surf/lh.sphere", "atlas.tif", "surf/lh.out"]
    return [
        ("no-arguments", []), ("two-arguments", run[:2]), ("help", ["--help"]), ("usage", ["-u"]), ("version", ["--version"]),
        ("unknown", ["-zzz", *run]), ("tol-no-number", ["-tol", "x", *run]), ("surface-missing", ["surf/lh.none", *run[1:]]),
        ("template-missing", [run[0], "none.tif", run[2]]), ("missing-value", ["-dist"]), ("no-sulc", ["-curv", "-sulc", "none", *run]),
        ("only-rigid", ["-curv", "-n", "0", *run]), ("no-rotation", ["-curv", "-norot", *run]), ("sulc-only", ["-nocurv", *run]),
        ("recon-all", ["-curv", "-threads", "1", *run]),
    ]  # fmt: skip


def cli(args: argparse.Namespace) -> int:
    d = ws() / "oracles" / "inputs" / "fs-register-compare" / "cli"
    (d / "surf").mkdir(parents=True, exist_ok=True)
    for name in ("sphere", "smoothwm", "sulc"):
        shutil.copyfile(
            fs_home() / "subjects" / "fsaverage4" / "surf" / f"lh.{name}", d / "surf" / f"lh.{name}"
        )
    shutil.copyfile(fs_home() / "average" / sp.FOLDING.replace("{h}", "lh"), d / "atlas.tif")
    differ = 0
    for name, argv in cli_cases():
        if args.only and name not in args.only.split(","):
            continue
        out = d / "surf" / "lh.out"
        out.unlink(missing_ok=True)
        ran = oracle_cache.run(["mris_register", *argv], env=official_env(1, d), cwd=d, outputs=[d], policy=sp.policy(1), timeout=900,
                               runner="fs-register-cli", inputs=[*sorted((d / "surf").glob("lh.*")), d / "atlas.tif"])  # fmt: skip
        made = sp.read_surface(out)[0] if out.is_file() else None
        text = f"{name}: status {ran.returncode}, {'an' if made is not None else 'no'} output"
        if args.show:
            for label, s in (("out", ran.stdout), ("err", ran.stderr)):
                text += "".join(f"\n    {label}| {x}" for x in s.splitlines()[-args.show :])
        if args.candidate:
            out.unlink(missing_ok=True)
            c = subprocess.run(
                [*shlex.split(args.candidate), *argv],
                cwd=d,
                capture_output=True,
                text=True,
                errors="replace",
                timeout=900,
            )
            theirs = sp.read_surface(out)[0] if out.is_file() else None
            streams = [
                line_forms(a) == line_forms(b)
                for a, b in ((ran.stdout, c.stdout), (ran.stderr, c.stderr))
            ]
            same = c.returncode == ran.returncode and (made is None) == (theirs is None)
            differ += not (same and all(streams))
            text += f"; the candidate: status {c.returncode}, {'an' if theirs is not None else 'no'} output, standard output " \
                    f"{'the same' if streams[0] else 'DIFFERS'}, standard error {'the same' if streams[1] else 'DIFFERS'}"  # fmt: skip
            if made is not None and theirs is not None:
                text += f", {sp.displacement(made, theirs)['mean']:.3g} mm apart"
        print(text, flush=True)
    return 1 if differ else 0


def speed(args: argparse.Namespace) -> int:
    """FreeSurfer's program (never served from the cache) and the candidate in turns."""
    for n in (int(x) for x in args.threads.split(",")):
        times: dict[str, list[float]] = {"FreeSurfer": [], "candidate": []}
        for _ in range(args.repeats):
            for who in times:
                sub = prepare(args.head, f"cand-speed{who}-recorded", args.hemi)
                program = (
                    [str(fs_home() / "bin" / "mris_register")]
                    if who == "FreeSurfer"
                    else shlex.split(args.candidate)
                )
                env = official_env(n, sub.parent) if who == "FreeSurfer" else dict(os.environ)
                t0 = time.monotonic()
                subprocess.run(
                    [*program, *sp.fill(CALL, args.head, args.hemi, n)],
                    cwd=sub / "scripts",
                    env=env,
                    capture_output=True,
                    check=True,
                )
                times[who].append(time.monotonic() - t0)
        a, b = (statistics.median(t) for t in times.values())
        print(
            f"{args.head} {args.hemi} {n} threads: FreeSurfer {a:.1f} s, candidate {b:.1f} s ({a / b:.2f} times)",
            flush=True,
        )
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
    b.add_argument(
        "--new", action="store_true", help="FreeSurfer's runs on version 2's inputs: band-new.json"
    )
    b.set_defaults(run=lambda a: band_new(a) if a.new else band(a))
    s.add_parser("limits").set_defaults(run=limits)
    s.add_parser("tables").set_defaults(run=tables)
    h = s.add_parser("chance")
    h.add_argument("--draws", type=int, default=40000)
    h.set_defaults(run=chance)
    c, t = s.add_parser("candidate"), s.add_parser("trial")
    c.add_argument("--head", required=True, choices=list(HEADS))
    c.add_argument("--hemi", choices=HEMIS, required=True)
    c.add_argument("--input", default="recorded")
    t.add_argument("--heads", default=",".join(HEADS))
    t.add_argument(
        "--rule",
        type=int,
        choices=list(INPUTS),
        default=2,
        help="the version of the rule's item 5, with its inputs",
    )
    t.add_argument("--inputs", help="other inputs than the rule's: information, no verdict")
    for x, needed in ((c, True), (t, False)):
        x.add_argument("--tag", required=True)
        x.add_argument("--candidate", required=needed)
        x.add_argument("--threads", type=int, default=4)
    c.set_defaults(run=candidate)
    t.set_defaults(run=trial)
    f = s.add_parser("forms")
    f.add_argument("--head", required=True, choices=list(HEADS))
    f.add_argument("--hemi", choices=HEMIS, required=True)
    f.add_argument("--variants", required=True)
    f.add_argument("--against", default="e1")
    f.add_argument("--show", type=int, default=0)
    f.set_defaults(run=forms)
    i = s.add_parser("cli")
    i.add_argument("--candidate")
    i.add_argument("--only")
    i.add_argument("--show", type=int, default=0)
    i.set_defaults(run=cli)
    v = s.add_parser("speed")
    v.add_argument("--head", required=True, choices=list(HEADS))
    v.add_argument("--hemi", choices=HEMIS, required=True)
    v.add_argument("--threads", default="1,4,8")
    v.add_argument("--repeats", type=int, default=3)
    v.add_argument("--candidate", required=True)
    v.set_defaults(run=speed)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
