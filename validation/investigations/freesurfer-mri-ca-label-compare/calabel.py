# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_label`` as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the spec is ``specs/mri_ca_label.md``). It holds no FreeSurfer code: the
official program is run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``). Inputs are
the six recorded heads' ``norm.mgz`` and ``transforms/talairach.m3z``
(``<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/<subject>/mri``), copied first; the heads,
the changed images and the label measures are ``../freesurfer-mri-ca-register-compare/compare.py``'s.

Variants of the inputs:

- ``recorded``: the recorded files;
- ``n<k>``: one unit of noise in the image: every nonzero voxel of ``norm.mgz`` moved by +1 with probability 1/8 and by
  -1 with probability 1/8, kept within 1 to 255 (seed ``k``), the recorded morph;
- ``b<k>``: one last bit in the morph: in 1 % of its nodes the three coordinates of the current position moved to the
  next larger or smaller 32-bit number (seed ``k``), the recorded image;
- ``steps``: the recorded files with ``STEPS`` before recon-all's arguments: the labels after each step of the method as
  volumes beside the output (the spec's section 6.3) and the renormalised atlas; the labels are the recorded ones;
- ``o<k>``: the recorded files, FreeSurfer's rules with other random orders of the visits (the spec's sections 4.6 and 4.10): the
  program has no option for its seed, so these labels come from the spec writer's model of the text, which gives
  FreeSurfer's labels bit for bit with FreeSurfer's own orders (``../freesurfer-mri-ca-label-spec-check/``, closed);
- ``p<k>``: the recorded image with the morph FreeSurfer's ``mri_ca_register`` gives for the image ``n<k>``: runs of that
  program's own comparison tool, read where it left them.

Commands: ``heads``, ``queue``, ``job`` (one run), ``band`` (every finished run and pair measured: ``band.json`` with
``--write``), ``tables``, ``limits`` (the judging rule's), ``chance`` (how often a program as good as FreeSurfer passes),
``candidate`` (one run), ``trial`` (the rule), ``forms``, ``cli`` (short command lines), ``speed``.

    python -P calabel.py job --head ds005454-sub-16 --variant n1
    python -P calabel.py candidate --head ds005454-sub-16 --input recorded --tag <tag> --candidate '<program>' --threads 4
    python -P calabel.py trial --tag <tag> --candidate '<program>' --threads 4
"""

from __future__ import annotations

import argparse
import difflib
import gzip
import itertools
import json
import math
import os
import re
import shlex
import shutil
import statistics
import struct
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-register-compare"))

import compare as careg  # noqa: E402
from compare import (  # noqa: E402
    HEADS,
    NUMBER,
    fs_home,
    official_env,
    perturb_mgz,
    read_mgz,
    subject_mri,
    unzip,
    ws,
)
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.parity.freesurfer_words import refuse  # noqa: E402

BAND_FILE = HERE / "band.json"
OUT = "aseg.auto_noCCseg.mgz"
INTENSITIES = "aseg.auto_noCCseg.label_intensities.txt"
#: The program's own options that write what each step leaves (the spec's sections 2.1 and 6.3).
STEPS = ["-w", "1", "step", "-write_renorm", "renorm.gca"]
#: The structures judged: those of at least this many voxels in FreeSurfer's labels on the recorded input.
MIN_VOXELS = 100


def work(head: str, variant: str) -> Path:
    return ws() / "oracles" / "inputs" / "fs-ca-label-compare" / head / variant


# ---------------------------------------------------------------- runs


def nudge_morph(src: Path, dst: Path, seed: int) -> int:
    """``src`` with the current position of 1 % of its nodes moved by one last bit per coordinate (up or down at
    random); written to ``dst``. The count of nodes changed."""
    raw = bytearray(unzip(src))
    w, h, d = struct.unpack(">3i", raw[4:16])
    n = w * h * d
    rec = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
    nodes = np.frombuffer(raw, dtype=rec, count=n, offset=24).copy()
    rng = np.random.default_rng(seed)
    at = np.flatnonzero(rng.random(n) < 0.01)
    old = nodes["pos"][at].astype(np.float32)
    towards = np.where(rng.random(old.shape) < 0.5, -np.inf, np.inf).astype(np.float32)
    nodes["pos"][at] = np.nextafter(old, towards)
    raw[24 : 24 + nodes.nbytes] = nodes.tobytes()
    dst.write_bytes(gzip.compress(bytes(raw), compresslevel=6, mtime=0))
    return len(at)


def prepare(head: str, variant: str) -> Path:
    """The run's folder: the image and the morph, copied or changed."""
    src, mri = subject_mri(head), work(head, variant) / "mri"
    if mri.exists():
        shutil.rmtree(mri)
    (mri / "transforms").mkdir(parents=True)
    kind, k = variant[0], int(re.sub(r"\D", "", variant) or 0)
    note = "nothing changed\n"
    if kind == "n":
        note = f"norm.mgz: seed {k}, {perturb_mgz(src / 'norm.mgz', mri / 'norm.mgz', k)} voxels moved by one unit\n"
    else:
        shutil.copyfile(src / "norm.mgz", mri / "norm.mgz")
    morph = mri / "transforms" / "talairach.m3z"
    if kind == "b":
        note = f"talairach.m3z: seed {k}, {nudge_morph(src / 'transforms' / 'talairach.m3z', morph, k)} nodes moved by one last bit\n"  # fmt: skip
    else:
        shutil.copyfile(src / "transforms" / "talairach.m3z", morph)
    (mri.parent / "CHANGED.txt").write_text(note)
    return mri


def policy(threads: int) -> oracle_cache.Policy:
    return oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=careg.VOLATILE
    )


def job(args: argparse.Namespace) -> int:
    home = work(args.head, args.variant)
    done = home / "DONE.json"
    if done.is_file():
        print(done.read_text().strip())
        return 0
    mri = prepare(args.head, args.variant)
    t0 = time.monotonic()
    p = oracle_cache.run(
        [
            "mri_ca_label",
            *(STEPS if args.variant == "steps" else []),
            *careg.fill(careg.LABEL_ARGS),
        ],
        env=official_env(args.threads, home),
        cwd=mri,
        outputs=[mri],
        policy=policy(args.threads),
        timeout=5 * 3600,
        runner="fs-ca-label-band",
        inputs=careg.xfm_input(args.head),
    )
    (home / "run.log").write_text(p.stdout + p.stderr)
    row = {"head": args.head, "variant": args.variant, "status": p.returncode, "served": p.cached,
           "seconds": round(time.monotonic() - t0, 1)}  # fmt: skip
    print(json.dumps(row), flush=True)
    if p.returncode == 0:
        done.write_text(json.dumps(row) + "\n")
    return 0 if p.returncode == 0 else 1


def queue(args: argparse.Namespace) -> int:
    for v in args.variants.split(","):
        for h in args.heads.split(","):
            print(f"job --head {h} --variant {v} --threads {args.threads}")
    return 0


# ---------------------------------------------------------------- measures


def labels_of(head: str, variant: str) -> Path | None:
    """A run's label volume, where it is there."""
    if variant == "recorded":
        return subject_mri(head) / OUT
    if re.fullmatch(r"p\d+", variant):  # mri_ca_register's band: its morph, the recorded image
        p = careg.work(head, variant) / "label" / "mri" / OUT
        return p if p.is_file() else None
    p = work(head, variant)
    return p / "mri" / OUT if (p / "DONE.json").is_file() else None


def measures(ref: np.ndarray, other: np.ndarray, judged: list[int]) -> dict:
    """Two label volumes: the share of the labelled voxels (in either) that agree, and per judged structure the
    Dice and the volume's signed change in per cent of the reference's."""
    n = int(max(ref.max(), other.max())) + 1
    table = np.bincount(ref.ravel().astype(np.int64) * n + other.ravel(), minlength=n * n).reshape(
        n, n
    )
    a, b, both = table.sum(axis=1), table.sum(axis=0), np.diag(table)
    dice = [2 * int(both[k]) / int(a[k] + b[k]) for k in judged]
    change = [100 * (int(b[k]) - int(a[k])) / max(int(a[k]), 1) for k in judged]
    return {
        "agree": float((both.sum() - both[0]) / (table.sum() - both[0])),
        "changed": int(table.sum() - both.sum()),
        "dice_mean": float(np.mean(dice)),
        "dice_min": float(min(dice)),
        "volume_abs": float(np.mean(np.abs(change))),
        "dice": [round(v, 5) for v in dice],
        "volume": [round(v, 4) for v in change],
    }


def judged(ref: np.ndarray) -> list[int]:
    n = np.bincount(ref.ravel())
    return [int(k) for k in np.flatnonzero(n >= MIN_VOXELS) if k != 0]


def band(args: argparse.Namespace) -> int:
    data = json.loads(BAND_FILE.read_text()) if BAND_FILE.is_file() else {}
    for head in args.heads.split(","):
        found = ["recorded"] + [v for v in args.variants.split(",") if labels_of(head, v)]
        vols = {}
        for v in found:
            path = labels_of(head, v)
            assert path is not None
            vols[v] = read_mgz(path)[0].astype(np.int32)
        known = data.setdefault(head, {"judged": judged(vols["recorded"]), "runs": {}})
        for a, b in itertools.combinations(found, 2):
            if a != "recorded" and a[0] != b[0]:
                continue  # pairs of one kind only
            key = b if a == "recorded" else f"{b}~{a}"
            r = measures(vols[a], vols[b], known["judged"])
            known["runs"][key] = r
            print(f"{head:22s} {key:9s} agree {r['agree']:.5f} changed {r['changed']:6d} Dice mean {r['dice_mean']:.4f} least {r['dice_min']:.4f} "
                  f"volume {r['volume_abs']:.2f} %", flush=True)  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(data, sort_keys=True).replace('}, "', '},\n "') + "\n")
    return 0


def tables(_args: argparse.Namespace) -> int:
    data = json.loads(BAND_FILE.read_text())
    kinds = {"o": "none: other orders of the visits", "b": "one last bit in the morph", "n": "one unit of noise in the image",
             "p": "FreeSurfer's morph for that noise"}  # fmt: skip
    print(
        "| head | changed input | runs, pairs | voxels that agree | mean Dice | least Dice | volume change, % |"
    )
    print("|---|---|---|---|---|---|---|")
    for head, h in data.items():
        for k, text in kinds.items():
            rs = [r for name, r in h["runs"].items() if name[0] == k]
            if not rs:
                continue
            own = sum("~" not in name for name in h["runs"] if name[0] == k)
            mean = [statistics.mean(r[q] for r in rs) for q in ("agree", "dice_mean", "volume_abs")]
            print(f"| {head} | {text} | {own}, {len(rs)} | {mean[0]:.4f} | {mean[1]:.4f} | {min(r['dice_min'] for r in rs):.3f} | {mean[2]:.2f} |")  # fmt: skip
    return 0


# ---------------------------------------------------------------- a candidate


def cand_variant(tag: str, given: str) -> str:
    return f"cand-{tag}-{given}"


def run_candidate(head: str, given: str, tag: str, command: str, threads: int) -> bool:
    """The candidate on FreeSurfer's inputs of the variant ``given``, recon-all's arguments after its own."""
    home = work(head, cand_variant(tag, given))
    if (home / "DONE.json").is_file():
        return True
    src, mri = subject_mri(head) if given == "recorded" else work(head, given) / "mri", home / "mri"
    if home.exists():
        shutil.rmtree(home)
    (mri / "transforms").mkdir(parents=True)
    for name in ("norm.mgz", "transforms/talairach.m3z"):
        shutil.copyfile(src / name, mri / name)
    argv = [*shlex.split(command), *careg.fill(careg.LABEL_ARGS)]
    env = {**os.environ, "OMP_NUM_THREADS": str(threads)}
    t0 = time.monotonic()
    p = subprocess.run(argv, cwd=mri, env=env, capture_output=True, text=True, errors="replace")
    row = {"head": head, "variant": home.name, "status": p.returncode, "seconds": round(time.monotonic() - t0, 1),
           "threads": threads, "command": command}  # fmt: skip
    (home / "run.log").write_text(p.stdout + p.stderr)
    print(json.dumps(row), flush=True)
    if p.returncode != 0 or not (mri / OUT).is_file():
        return False
    (home / "DONE.json").write_text(json.dumps(row) + "\n")
    return True


def one(head: str, tag: str, given: str) -> dict | None:
    """A candidate's run against FreeSurfer's on the same input."""
    mine, theirs = labels_of(head, cand_variant(tag, given)), labels_of(head, given)
    if mine is None or theirs is None:
        return None
    reference = read_mgz(subject_mri(head) / OUT)[0].astype(np.int32)
    a, b = (read_mgz(p)[0].astype(np.int32) for p in (theirs, mine))
    r = measures(a, b, judged(reference))
    r["same"] = r["changed"] == 0
    r["header"] = unzip(theirs)[:284] == unzip(mine)[:284]
    r["intensities"] = intensities_apart(theirs.parent / INTENSITIES, mine.parent / INTENSITIES)
    print(f"{head} {given}: agree {r['agree']:.5f}, {r['changed']} voxels, Dice mean {r['dice_mean']:.4f} least {r['dice_min']:.4f}, "
          f"volume {r['volume_abs']:.2f} %; header {'the same' if r['header'] else 'DIFFERS'}; intensities {r['intensities']}; "
          f"forms {forms_text(head, cand_variant(tag, given), given)}", flush=True)  # fmt: skip
    return r


def intensities_apart(a: Path, b: Path) -> str:
    if not (a.is_file() and b.is_file()):
        return "-"
    x, y = careg.read_intensities(a), careg.read_intensities(b)
    if set(x) != set(y):
        return "other labels"
    return f"{max(abs(p - q) for k in x for p, q in zip(x[k], y[k], strict=False)):.3g} apart"


def candidate(args: argparse.Namespace) -> int:
    ok = run_candidate(args.head, args.input, args.tag, args.candidate, args.threads)
    r = one(args.head, args.tag, args.input) if ok else None
    return 0 if r else 1


# ---------------------------------------------------------------- the rule (the spec's section 7.3)

#: The averaged measures, whether less or more is better.
POOLED = (("agree", "more"), ("dice_mean", "more"), ("volume_abs", "less"))
#: The inputs of a trial, a run on each per head.
TRIAL = ("recorded", "n1", "n2")
#: FreeSurfer's own runs that the limits are taken from: the same input, other orders of the visits.
OWN = ("o1", "o2", "o3")
#: One-sided margin of an average, 99 %.
Z = 2.3263
#: A single structure's margins, in its own deviations: the smallest multiples of a quarter with which a program exactly as
#: good as FreeSurfer keeps every structure at once within them in at least 98 % of simulated trials (``chance``).
K = {"volume": 4.0, "dice": 7.0}
#: What FreeSurfer's six pairs of its four runs a head count for in a margin (``chance``: at least 98 % per measure).
COUNT = 0.5


def own_pairs(head: str) -> list[dict]:
    runs = json.loads(BAND_FILE.read_text())[head]["runs"]
    return [r for k, r in runs.items() if set(k.split("~")) <= set(OWN)]


def limits_of() -> dict[str, dict]:
    """Per averaged measure FreeSurfer's own average over the heads' pairs, the margin and the limit."""
    out = {}
    per = {h: own_pairs(h) for h in HEADS}
    for name, better in POOLED:
        v = [[r[name] for r in rs] for rs in per.values()]
        mean = statistics.mean(statistics.mean(x) for x in v)
        var = sum(statistics.variance(x) for x in v) * (1 / COUNT + 1 / len(TRIAL)) / len(v) ** 2
        margin = Z * math.sqrt(var)
        out[name] = {"mean": mean, "margin": margin, "limit": mean + (margin if better == "less" else -margin),
                     "least": min(map(min, v)), "largest": max(map(max, v))}  # fmt: skip
    return out


def structure_limits() -> dict[int, dict]:
    """Per structure, over the heads where it is judged: FreeSurfer's own average ``1 - Dice`` over its pairs, and the largest
    ``1 - Dice`` and signed volume change (per cent, either way) a candidate's average may have."""
    data = json.loads(BAND_FILE.read_text())
    out: dict[int, dict] = {}
    for k in sorted({x for h in HEADS for x in data[h]["judged"]}):
        dice, change = [], []
        for h in HEADS:
            if k not in data[h]["judged"]:
                continue
            i = data[h]["judged"].index(k)
            dice.append([1 - r["dice"][i] for r in own_pairs(h)])
            change.append([data[h]["runs"][o]["volume"][i] for o in OWN])
        spread_d, spread_v = (
            math.sqrt(sum(statistics.variance(x) for x in v)) / len(v) for v in (dice, change)
        )
        mean = statistics.mean(statistics.mean(x) for x in dice)
        out[k] = {"heads": len(dice), "dice": mean, "dice_limit": mean + K["dice"] * spread_d, "volume_limit": K["volume"] * spread_v}  # fmt: skip
    return out


def structures(rows: list[tuple[str, str, dict]]) -> dict[int, tuple[float, float]]:
    """A candidate's average ``1 - Dice`` and signed volume change per structure, over its heads and runs."""
    data = json.loads(BAND_FILE.read_text())
    got: dict[int, dict[str, list[tuple[float, float]]]] = {}
    for head, _, r in rows:
        for k, d, v in zip(data[head]["judged"], r["dice"], r["volume"], strict=True):
            got.setdefault(k, {}).setdefault(head, []).append((1 - d, v))
    return {k: tuple(statistics.mean(statistics.mean(x[i] for x in v) for v in per.values()) for i in (0, 1))
            for k, per in got.items()}  # type: ignore[misc]  # fmt: skip


def limits(_args: argparse.Namespace) -> int:
    for k, q in structure_limits().items():
        print(
            f"structure {k}: {q['heads']} heads, Dice {1 - q['dice']:.4f}, at least {1 - q['dice_limit']:.4f}; volume within {q['volume_limit']:.2f} %"
        )
    for name, q in limits_of().items():
        print(
            f"{name}: FreeSurfer with other orders {q['mean']:.5f} ({q['least']:.5f} to {q['largest']:.5f}), margin {q['margin']:.5f}, limit {q['limit']:.5f}"
        )
    return 0


def distance(r: dict, name: str) -> float:
    """A measure as a distance: 0 for equal labels."""
    return r[name] if name == "volume_abs" else 1 - r[name]


def covered(rng: np.random.Generator, draws: int) -> None:
    """How often a program exactly as good as FreeSurfer stays within one measure's limit, the limit's own procedure
    simulated: each run lies ``r`` from its head's centre (log-normal, its spread fitted to the scatter of FreeSurfer's six
    pairs), two runs ``sqrt(r1^2 + r2^2)`` apart; four of FreeSurfer's runs a head set the limit, the candidate's runs are each
    compared with another run of FreeSurfer's (its run on that input)."""

    def apart(a, b):
        return np.sqrt(a * a + b * b)

    m, runs, n = len(OWN) + 1, len(TRIAL), len(HEADS)
    two = [(i, j) for i in range(m) for j in range(i)]
    counts, low = (6, 4, 3, 2, 1.5, 1, 0.5), {}
    for name, _ in POOLED:
        v = np.array([[distance(r, name) for r in own_pairs(h)] for h in HEADS])
        centre = v.mean(axis=1)
        scatter = math.sqrt((v.var(axis=1, ddof=1) / centre**2).mean())

        def pairs(sigma: float, k: int):
            r = np.exp(sigma * rng.standard_normal((k, n, m)))
            return np.stack([apart(r[..., i], r[..., j]) for i, j in two], -1)

        lo, hi = 0.0, 3.0
        for _ in range(30):
            sigma = (lo + hi) / 2
            q = pairs(sigma, 3000)
            less = math.sqrt((q.var(-1, ddof=1) / q.mean(-1) ** 2).mean()) < scatter
            lo, hi = (sigma, hi) if less else (lo, sigma)
        weight, q = centre / centre.mean(), pairs(sigma, draws)
        a, b = (np.exp(sigma * rng.standard_normal((draws, n, runs))) for _ in range(2))
        mine = (apart(a, b).mean(-1) * weight).mean(-1)
        mean, var = (q.mean(-1) * weight).mean(-1), (q.var(-1, ddof=1) * weight**2).sum(-1)
        text = []
        for c in counts:
            share = float((mine <= mean + Z * np.sqrt(var * (1 / c + 1 / runs)) / n).mean())
            low[c] = min(low.get(c, 1.0), share)
            text.append(f"{c:g} {share:.3f}")
        print(f"{name:11s} within its limit, FreeSurfer's six pairs counted as " + ", ".join(text))
    best = max((c for c in counts if low[c] >= 0.98), default=None)
    print(f"the largest count that keeps every measure at 98 %: {best} (used: {COUNT:g})")
    # every structure at once: the volume's signed change normal, 1 - Dice as the distances above, its spread fitted likewise
    data, few = json.loads(BAND_FILE.read_text()), min(draws, 10000)
    n_struct = max(len(data[h]["judged"]) for h in HEADS)
    x = rng.standard_normal((few, n_struct, n, m))
    own = x[..., 1:] - x[..., :1]
    mine = (
        (
            rng.standard_normal((few, n_struct, n, runs))
            - rng.standard_normal((few, n_struct, n, runs))
        )
        .mean(-1)
        .mean(-1)
    )
    ratio = np.abs(mine) / (np.sqrt(own.var(-1, ddof=1).sum(-1)) / n)
    steps = np.arange(1, 13, 0.25)
    need = next(float(c) for c in steps if (ratio.max(-1) <= c).mean() >= 0.98)
    print(
        f"every volume within its margin in 98 % of trials: {need:g} deviations (used: {K['volume']:g})"
    )
    v = [
        [1 - r["dice"][i] for r in own_pairs(h)]
        for h in HEADS
        for i in range(len(data[h]["judged"]))
    ]
    v = np.array([y for y in v if min(y) > 0])
    scatter = math.sqrt((v.var(axis=1, ddof=1) / v.mean(axis=1) ** 2).mean())
    lo, hi = 0.0, 3.0
    for _ in range(30):
        sigma = (lo + hi) / 2
        q = pairs(sigma, 3000)
        less = math.sqrt((q.var(-1, ddof=1) / q.mean(-1) ** 2).mean()) < scatter
        lo, hi = (sigma, hi) if less else (lo, sigma)
    top = []
    for _ in range(n_struct):
        q = pairs(sigma, few)
        a, b = (np.exp(sigma * rng.standard_normal((few, n, runs))) for _ in range(2))
        top.append(
            (apart(a, b).mean(-1).mean(-1) - q.mean(-1).mean(-1))
            / (np.sqrt(q.var(-1, ddof=1).sum(-1)) / n)
        )
    worst = np.max(top, axis=0)
    need = next(float(c) for c in steps if (worst <= c).mean() >= 0.98)
    print(
        f"every structure's Dice within its margin in 98 % of trials: {need:g} deviations (used: {K['dice']:g})"
    )


def chance(args: argparse.Namespace) -> int:
    """The averaged measures at once: a program as good as FreeSurfer (each run as far from FreeSurfer's as two of
    FreeSurfer's orders are from each other, all measures of a pair together), and one a factor further."""
    rng = np.random.default_rng(1)
    covered(rng, min(args.draws, 40000))
    q = limits_of()
    got: dict[str, list] = {name: [] for name, _ in POOLED}
    for h in HEADS:
        rs = own_pairs(h)
        at = rng.integers(0, len(rs), size=(args.draws, len(TRIAL)))
        for name in got:
            got[name].append(np.array([distance(r, name) for r in rs])[at].mean(axis=1))
    mean = {name: np.mean(v, axis=0) for name, v in got.items()}
    top = {name: q[name]["limit"] if name == "volume_abs" else 1 - q[name]["limit"] for name in got}
    for factor in (1.0, 1.1, 1.25, 1.5, 2.0):
        each = {name: factor * v <= top[name] for name, v in mean.items()}
        print(f"{factor:g} times as far as FreeSurfer with other orders: all {np.all(list(each.values()), axis=0).mean():.3f}; "
              + ", ".join(f"{k} {v.mean():.3f}" for k, v in each.items()))  # fmt: skip
    return 0


def verdict(whole: bool, what: str, good: bool, text: str) -> bool:
    print(f"  {('pass' if good else 'FAIL') if whole else '-':4s} {what}: {text}")
    return good or not whole


def trial(args: argparse.Namespace) -> int:
    rows = []
    for head in args.heads.split(","):
        for given in TRIAL:
            if args.candidate and not run_candidate(
                head, given, args.tag, args.candidate, args.threads
            ):
                print(f"{head} {given}: no labels")
            r = one(head, args.tag, given)
            if r:
                rows.append((head, given, r))
    whole = len(rows) == len(HEADS) * len(TRIAL)
    print(f"{len(rows)} runs" + ("" if whole else " (not the whole trial: no verdict)"))
    if not rows:
        return 1
    equal = [f"{h} {g}" for h, g, r in rows if not r["same"]]
    verdict(whole, "EQUALITY FIRST: every label volume is FreeSurfer's, voxel for voxel", not equal,
            f"{len(rows) - len(equal)} of {len(rows)} runs" + (f"; not {', '.join(equal[:4])}" if equal else ""))  # fmt: skip
    ok = verdict(whole, "the header", all(r["header"] for _, _, r in rows), "")
    if not equal:
        return 0 if ok else 1
    print("  the statistical way (only with the orchestrator's word: the spec's section 7.3):")
    for name, q in limits_of().items():
        mean = statistics.mean(r[name] for _, _, r in rows)
        good = mean <= q["limit"] if name == "volume_abs" else mean >= q["limit"]
        ok &= verdict(whole, f"{name}, average", good, f"{mean:.5f}, limit {q['limit']:.5f} (FreeSurfer's own {q['mean']:.5f})")  # fmt: skip
    mine, off = structures(rows), []
    for k, q in structure_limits().items():
        d, v = mine.get(k, (0.0, 0.0))
        if d > q["dice_limit"] or abs(v) > q["volume_limit"]:
            off.append(
                f"{k}: Dice {1 - d:.4f} (at least {1 - q['dice_limit']:.4f}), volume {v:+.2f} % (within {q['volume_limit']:.2f})"
            )
    ok &= verdict(
        whole,
        "no structure off",
        not off,
        "; ".join(off) or "every structure's Dice and volume within its margins",
    )
    return 0 if ok else 1


# ---------------------------------------------------------------- the lines printed, short command lines, speed

#: The lines whose number follows the search for labels, or the machine.
FREE_LINES = re.compile(r"^(sysname|hostname|machine|setenv|cd |mri_ca_label |<n> voxels changed in iteration| !!!!!!!!! ventricle segment"
                        r"|mri_ca_label (utimesec|stimesec|ru_)|pass <n>|FSRUNTIME|mri_ca_label took)")  # fmt: skip


def line_forms(text: str) -> list[str]:
    out = []
    for line in text.splitlines():
        f = NUMBER.sub("<n>", re.sub(r"/\S+", "<path>", line.rstrip()))
        if f and not FREE_LINES.match(f):
            out.append(f)
    return out


def forms_text(head: str, variant: str, against: str, show: int = 0) -> str:
    if against == "recorded":  # the program's own output in recon-all's log
        lines = (
            (subject_mri(head).parent / "scripts" / "recon-all.log")
            .read_text(errors="replace")
            .splitlines()
        )
        start = next(
            i
            for i, x in enumerate(lines)
            if x.startswith("== Number of threads available to for OpenMP")
        )
        end = next(i for i in range(start, len(lines)) if lines[i].startswith("mri_ca_label done"))
        a = "\n".join(lines[start : end + 1])
    else:
        a = (work(head, against) / "run.log").read_text(errors="replace")
    b = (work(head, variant) / "run.log").read_text(errors="replace")
    a, b = (x[max(x.find("== Number of threads"), 0) :] for x in (a, b))
    x, y = line_forms(a), line_forms(b)
    ops = [
        o
        for o in difflib.SequenceMatcher(a=x, b=y, autojunk=False).get_opcodes()
        if o[0] != "equal"
    ]
    text = "the same" if not ops else f"{len(ops)} differences"
    for tag, i1, i2, j1, j2 in ops[:show]:
        text += f"\n    {tag}: {x[i1:i2][:3]} -> {y[j1:j2][:3]}"
    return text


def forms(args: argparse.Namespace) -> int:
    for v in args.variants.split(","):
        print(args.head, v, forms_text(args.head, v, args.against, args.show))
    return 0


def cli_cases() -> list[tuple[str, list[str]]]:
    """Short command lines: the ends before and at the reading of the files."""
    good = ["norm.mgz", "transforms/talairach.m3z", "{atlas}", "out.mgz"]
    return [
        ("no-arguments", []), ("one-argument", good[:1]), ("three-arguments", good[:3]), ("help", ["--help"]),
        ("usage", ["--usage"]), ("question", ["-?"]), ("letter-u", ["-u"]), ("version", ["--version"]),
        ("unknown", ["-zzz", *good]), ("align-alone", ["-align"]), ("options-alone", ["-prior", "0.5", "-relabel_unlikely", "9", ".3"]),
        ("any-case", ["-PRIOR", "0.25", "-Threads", "2"]), ("no-atlas", [*good[:2], "none.gca", "out.mgz"]),
        ("not-an-atlas", [*good[:2], "norm.mgz", "out.mgz"]), ("no-input", ["none.mgz", *good[1:]]),
        ("no-transform", [good[0], "none.m3z", *good[2:]]), ("two-inputs", [good[0], *good]),
        ("letter-l", ["-l", "a", "b", *good]), ("messages", ["-nogibbs", "-lh", "-nowmsa", "-novar", "-a", "3", "-n", "7", "-e", "1", "-bigventricles"]),
    ]  # fmt: skip


def cli(args: argparse.Namespace) -> int:
    d = ws() / "oracles" / "inputs" / "fs-ca-label-compare" / "cli"
    (d / "transforms").mkdir(parents=True, exist_ok=True)
    src = subject_mri("ds005454-sub-16")
    for name in ("norm.mgz", "transforms/talairach.m3z"):
        if not (d / name).is_file():
            shutil.copyfile(src / name, d / name)
    differ = 0
    for name, argv in cli_cases():
        if args.only and name not in args.only.split(","):
            continue
        argv = careg.fill(argv)
        refuse(argv)
        done = oracle_cache.run(["mri_ca_label", *argv], env=official_env(1, d), cwd=d, outputs=[d], policy=policy(1),
                                timeout=900, runner="fs-ca-label-cli", inputs=[d / "norm.mgz", d / "transforms" / "talairach.m3z"])  # fmt: skip
        text = f"{name}: status {done.returncode}"
        if args.show:
            for label, t in (("out", done.stdout), ("err", done.stderr)):
                text += "".join(f"\n    {label}| {x}" for x in t.splitlines()[-args.show :])
        if args.candidate:
            c = subprocess.run([*shlex.split(args.candidate), *argv], cwd=d, capture_output=True, text=True, errors="replace", timeout=900)  # fmt: skip
            streams = [
                line_forms(a) == line_forms(b)
                for a, b in ((done.stdout, c.stdout), (done.stderr, c.stderr))
            ]
            differ += not (c.returncode == done.returncode and all(streams))
            text += f"; the candidate: status {c.returncode}, standard output {'the same' if streams[0] else 'DIFFERS'}, " \
                    f"standard error {'the same' if streams[1] else 'DIFFERS'}"  # fmt: skip
        print(text, flush=True)
    return 1 if differ else 0


def speed(args: argparse.Namespace) -> int:
    """FreeSurfer's program (never served from the cache) and the candidate in turns on the recorded files."""
    src = subject_mri(args.head)
    for n in (int(x) for x in args.threads.split(",")):
        times: dict[str, list[float]] = {"FreeSurfer": [], "candidate": []}
        for _ in range(args.repeats):
            for who in times:
                d = work(args.head, f"speed-{who}") / "mri"
                (d / "transforms").mkdir(parents=True, exist_ok=True)
                for name in ("norm.mgz", "transforms/talairach.m3z"):
                    shutil.copyfile(src / name, d / name)
                env = official_env(n, d.parent)
                first = (
                    [str(fs_home() / "bin" / "mri_ca_label")]
                    if who == "FreeSurfer"
                    else shlex.split(args.candidate)
                )
                t0 = time.monotonic()
                p = subprocess.run(
                    [*first, *careg.fill(careg.LABEL_ARGS)], cwd=d, env=env, capture_output=True
                )
                times[who].append(time.monotonic() - t0)
                if p.returncode:
                    raise SystemExit(f"{who}: status {p.returncode}")
        a, b = (statistics.median(v) for v in times.values())
        print(
            f"{args.head} {n} threads: FreeSurfer {a:.1f} s, the candidate {b:.1f} s ({a / b:.1f} times faster)",
            flush=True,
        )
    return 0


def heads(_args: argparse.Namespace) -> int:
    for head in HEADS:
        need = [
            subject_mri(head) / f
            for f in ("norm.mgz", "transforms/talairach.m3z", OUT, INTENSITIES)
        ]
        missing = [p.name for p in need if not p.is_file()]
        print(head, "missing: " + ", ".join(missing) if missing else "complete")
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    s = p.add_subparsers(dest="command", required=True)
    s.add_parser("heads").set_defaults(run=heads)
    q = s.add_parser("queue")
    q.add_argument("--variants", required=True)
    q.add_argument("--heads", default=",".join(HEADS))
    q.add_argument("--threads", type=int, default=1)
    q.set_defaults(run=queue)
    j = s.add_parser("job")
    j.add_argument("--head", required=True, choices=list(HEADS))
    j.add_argument("--variant", required=True)
    j.add_argument("--threads", type=int, default=1)
    j.set_defaults(run=job)
    b = s.add_parser("band")
    b.add_argument("--heads", default=",".join(HEADS))
    b.add_argument("--variants", default="o1,o2,o3,b1,n1,n2,n3,p1,p2,p3,p4,p5,p6")
    b.add_argument("--write", action="store_true")
    b.set_defaults(run=band)
    s.add_parser("tables").set_defaults(run=tables)
    s.add_parser("limits").set_defaults(run=limits)
    h = s.add_parser("chance")
    h.add_argument("--draws", type=int, default=100000)
    h.set_defaults(run=chance)
    c = s.add_parser("candidate")
    c.add_argument("--head", required=True, choices=list(HEADS))
    c.add_argument("--input", default="recorded")
    t = s.add_parser("trial")
    t.add_argument("--heads", default=",".join(HEADS))
    for x, needed in ((c, True), (t, False)):
        x.add_argument("--tag", required=True)
        x.add_argument("--candidate", required=needed)
        x.add_argument("--threads", type=int, default=4)
    c.set_defaults(run=candidate)
    t.set_defaults(run=trial)
    f = s.add_parser("forms")
    f.add_argument("--head", required=True, choices=list(HEADS))
    f.add_argument("--variants", required=True)
    f.add_argument("--against", default="recorded")
    f.add_argument("--show", type=int, default=0)
    f.set_defaults(run=forms)
    i = s.add_parser("cli")
    i.add_argument("--candidate")
    i.add_argument("--only")
    i.add_argument("--show", type=int, default=0)
    i.set_defaults(run=cli)
    v = s.add_parser("speed")
    v.add_argument("--head", required=True, choices=list(HEADS))
    v.add_argument("--threads", default="1,4,8")
    v.add_argument("--repeats", type=int, default=3)
    v.add_argument("--candidate", required=True)
    v.set_defaults(run=speed)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
