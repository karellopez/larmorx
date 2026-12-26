# SPDX-License-Identifier: Apache-2.0
"""mri_ca_register as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the spec is ``specs/freesurfer-mri-ca-register.md``). It
holds no FreeSurfer code: the official programs are run, never read, through the oracle-output
cache (``docs/validation/oracle-cache.md``). Inputs are the recorded heads' files
(``<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/<subject>/mri``: the
``norm.mgz``, ``brainmask.mgz`` and ``transforms/talairach.lta`` recon-all gave the program, and its
outputs there, the reference). Commands:

- ``heads``: the heads and whether their files are there;
- ``runs``: FreeSurfer's runs that measure its spread (perturbed inputs, other thread counts), as
  jobs under a thread budget, each followed by ``mri_ca_label`` on the head's own ``norm.mgz``;
- ``band``: the measures of those runs against the reference, per head, and the displacement
  limits they give (their average plus a one-sided 95 % margin; ``band.json``);
- ``candidate``: a candidate program on a head's inputs (recorded or a perturbed realisation), its
  labels, its measures beside the band;
- ``trial``: the several-runs rule (the spec's §6.3): a candidate's seven runs per head (recorded
  inputs and ``p1`` to ``p6``), each against FreeSurfer's run on the same inputs, judged by their
  mean against the band's limits (``--freesurfer``: FreeSurfer's own runs, each against itself, so only the
  per-run checks remain; ``--observe``: the means over the runs there, no verdict);
- ``speed``: FreeSurfer and a candidate timed in turns at the same thread counts;
- ``experiment``: FreeSurfer itself with extra options before recon-all's arguments (variant
  ``exp-<tag>``): what one documented setting changes, measured like a candidate (and its step
  counts with ``steps --variants recorded,exp-<tag>``);
- ``job``: one run (the ``runs`` command starts these).

    python -P compare.py heads
    python -P compare.py runs --heads ds000005-sub-01,ds000228-sub-pixar008 --seeds 1,2,3 \\
        --threads 4 --t8 ds000005-sub-01 --budget 8 --log <log>
    python -P compare.py runs --heads ds000005-sub-01,ds000228-sub-pixar008,ds005003-sub-RS001 \\
        --seeds 4,5,6 --threads 4 --budget 12 --log <log>
    python -P compare.py band [--write]
    python -P compare.py candidate --head ds000005-sub-01 --candidate '<command line>' --threads 1 \\
        [--realisation p1]
    python -P compare.py trial --tag <tag> [--candidate '<command line>' --threads 8] [--freesurfer]
        [--observe]
    python -P compare.py speed --heads ds000005-sub-01 --candidate '<command line>' --threads 1,4,8
    python -P compare.py experiment --head ds000228-sub-pixar008 --tag maxgrad-off \\
        --extra '-MAX_GRAD 1e30' --threads 8
"""

from __future__ import annotations

import argparse
import gzip
import json
import re
import shlex
import shutil
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402
from larmorx_validation.parity.freesurfer_words import refuse  # noqa: E402

#: The recorded heads (dataset and subject) and their subject names.
HEADS = {
    "ds000005-sub-01": "sub-01",
    "ds000228-sub-pixar008": "sub-pixar008",
    "ds002422-sub-02": "sub-02",
    "ds004173-sub-603309": "sub-603309",
    "ds005003-sub-RS001": "sub-RS001",
    "ds005454-sub-16": "sub-16",
}
ATLAS = "RB_all_2020-01-02.gca"
#: recon-all's call (classic stream), the atlas's place filled in at run time.
ARGS = ["-nobigventricles", "-T", "transforms/talairach.lta", "-align-after", "-mask",
        "brainmask.mgz", "norm.mgz", "{atlas}", "transforms/talairach.m3z"]  # fmt: skip
#: recon-all's next step, which turns the morph into labels.
LABEL_ARGS = ["-relabel_unlikely", "9", ".3", "-prior", "0.5", "-align", "norm.mgz",
              "transforms/talairach.m3z", "{atlas}", "aseg.auto_noCCseg.mgz"]  # fmt: skip
#: The file in a run's ``label`` folder that names the program that made its labels, when that is not FreeSurfer's
#: (``--labeller``; the orchestrator's decision of 2026-12-23: the clean room's ``mri_ca_label`` gives FreeSurfer's
#: labels voxel for voxel, in seconds, so it may label a trial's runs, with FreeSurfer's program on some of them
#: chosen before the trial).
LABELLER = "LABELLER.txt"
LABELLER_HELP = "a program that takes mri_ca_label's arguments, run in place of FreeSurfer's"
#: What the official programs print that changes from run to run without changing the result.
VOLATILE = (
    r"#GCAMreg# pass \d+ level1 \d+ level2 \d+ tsec [0-9.e+-]+ sigma [0-9.]+",
    r"GCAMregister done in [0-9.e+-]+ min",
    r"GCAmapRenormalizeWithAlignment\(\) took [0-9.e+-]+ min",
    r"mri_ca_register took \d+ hours, \d+ minutes and \d+ seconds\.",
    r"mri_ca_label took \d+ hours, \d+ minutes and \d+ seconds\.",
    r"FSRUNTIME@ \S+ +[0-9.]+ hours \d+ threads",
    r"#VMPC# \S+ VmPeak +-?\d+",
    # `Calls to <function> <count> tmin = <CPU minutes>`
    r"tmin = [0-9.e+-]+",
)
#: PLAN.md section 11.3's rows used as the floor of the acceptance band: registration in general
#: (displacement in the mask, mean and 95th percentile, mm) and segmentation (Dice).
FLOOR = {"disp_mean_mm": 0.2, "disp_p95_mm": 0.5, "dice": 0.95}
BAND_FILE = HERE / "band.json"
#: The inputs a candidate runs on for the several-runs rule (the spec's §6.3): the head's recorded
#: inputs and the band's six perturbed realisations of ``norm.mgz`` (seeds 1 to 6, §6.4; seeds 4 to
#: 6 added by the user's decision of 2026-12-15: seven runs per head, the band on six).
REALISATIONS = ("recorded", "p1", "p2", "p3", "p4", "p5", "p6")
#: The heads the trial judges (the spec's §6.3 item 8): the six recorded heads, each with its band
#: (the user's decision of 2026-12-17; the first three until then).
TRIAL_HEADS = tuple(HEADS)
#: The one-sided 95 % quantile of Student's t by degrees of freedom (n - 1 for n runs), four
#: decimals, as the tables give it. The displacement limits (the user's decision of 2026-12-16, the
#: spec's §6.3 item 5): the average of FreeSurfer's perturbed runs plus t(0.95, n - 1) x sd / sqrt(n),
#: sd the sample standard deviation (n - 1); six runs: t(0.95, 5) = 2.0150 (2.01505 to five digits:
#: the limits move by less than 1e-5 mm).
T_ONE_SIDED_95 = {1: 6.3138, 2: 2.9200, 3: 2.3534, 4: 2.1318, 5: 2.0150, 6: 1.9432, 7: 1.8946,
                  8: 1.8595, 9: 1.8331}  # fmt: skip
#: The whole-trial rule (the user's decision of 2026-12-17 evening, "Whole trial at 95 %"; designed in
#: relay 37 with ``trial_rule.py``, the spec's §6.3 item 11): every check of §6.3 is made and shown, and the
#: trial passes when (1) both displacement measures are within rule B's limit on all heads but at most
#: ``heads_outside_rule_b`` and within the wide limit (average + ``t(wide_level, 5) x sqrt(1/6 + 1/7) x
#: sd``, 3.8215 x sd) on every head; (2) every head has at most ``misses_per_head`` judged structures with
#: a miss (Dice below its limit or volume outside its limit, a structure counted once); (3) no structure
#: has a miss on ``repeat_heads`` or more heads; (4) the first steps agree and every run keeps its own
#: checks on every head. A program as good as FreeSurfer passes it with 0.957 (independent checks) and
#: 0.952 (one common factor); see ``trial_rule.py``.
WHOLE_RULE = {
    "heads_outside_rule_b": 2,
    "wide_level": 0.9995,
    "misses_per_head": 11,
    "repeat_heads": 4,
}
#: t(0.9995, 5), four decimals (6.86883), for the wide displacement limit.
T_ONE_SIDED_9995_5 = 6.8688


# ---------------------------------------------------------------- places


def ws() -> Path:
    w = workspace()
    if w is None:
        raise SystemExit("no workspace with oracles/")
    return w


def fs_home() -> Path:
    home = freesurfer_env().get("FREESURFER_HOME")
    if not home:
        raise SystemExit("FreeSurfer 8.2.0's package is not found")
    return Path(home)


def subject_mri(head: str) -> Path:
    return (ws() / "oracles" / "freesurfer-8.2.0" / "runs" / f"{head}-classic-1thread" / "subjects"
            / HEADS[head] / "mri")  # fmt: skip


def work(head: str, variant: str) -> Path:
    return ws() / "oracles" / "inputs" / "fs-ca-register" / head / variant


def official_env(threads: int, home: Path) -> dict[str, str]:
    env = {"PATH": f"{fs_home() / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": str(threads), "FS_OMP_NUM_THREADS": str(threads),
           "HOME": str(home), "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting would print the licence file")
    return env


def fill(args: list[str]) -> list[str]:
    return [a.replace("{atlas}", str(fs_home() / "average" / ATLAS)) for a in args]


# ---------------------------------------------------------------- files


def unzip(path: Path) -> bytes:
    with gzip.open(path) as fh:
        return fh.read()


def read_mgz(path: Path) -> tuple[np.ndarray, np.ndarray, bytes]:
    """An MGH/MGZ volume: its voxels as ``[x, y, z]`` (one frame), its voxel sizes and the whole
    file's bytes (uncompressed)."""
    raw = unzip(path) if path.suffix == ".mgz" else path.read_bytes()
    _v, w, h, d, _f, kind = struct.unpack(">6i", raw[0:24])
    sizes = np.array(struct.unpack(">3f", raw[30:42]), dtype=np.float64)
    dtype = {0: ">u1", 1: ">i4", 3: ">f4", 4: ">i2", 10: ">u2"}[kind]
    n = w * h * d
    data = np.frombuffer(raw, dtype=dtype, count=n, offset=284)
    return data.reshape(d, h, w).transpose(2, 1, 0), sizes, raw


def perturb_mgz(src: Path, dst: Path, seed: int) -> int:
    """``src`` (one frame of bytes) with every nonzero voxel moved by +1 with probability 1/8 and by
    -1 with probability 1/8 (kept within 1 to 255), everything else unchanged; written to ``dst``.
    The count of voxels changed."""
    raw = bytearray(unzip(src))
    _v, w, h, d, f, kind = struct.unpack(">6i", raw[0:24])
    if kind != 0 or f != 1:
        raise SystemExit(f"{src}: only one-frame byte volumes are perturbed")
    n = w * h * d
    v = np.frombuffer(bytes(raw[284 : 284 + n]), dtype=np.uint8).astype(np.int16)
    u = np.random.default_rng(seed).random(n)
    step = np.where(u < 0.125, 1, np.where(u >= 0.875, -1, 0)).astype(np.int16)
    step[v == 0] = 0
    new = np.clip(v + step, 1, 255)
    new[v == 0] = 0
    raw[284 : 284 + n] = new.astype(np.uint8).tobytes()
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(gzip.compress(bytes(raw), compresslevel=6, mtime=0))
    return int((new != v).sum())


def read_m3z(path: Path) -> dict:
    """A morph file (its layout: the spec's section on the morph file)."""
    raw = unzip(path) if path.suffix == ".m3z" else path.read_bytes()
    (version,) = struct.unpack(">f", raw[:4])
    w, h, d, spacing = struct.unpack(">4i", raw[4:20])
    (exp_k,) = struct.unpack(">f", raw[20:24])
    n = w * h * d
    rec = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
    nodes = np.frombuffer(raw, dtype=rec, count=n, offset=24)
    off = 24 + 36 * n
    tags: dict[int, bytes] = {}
    while off + 4 <= len(raw):
        (tag,) = struct.unpack(">i", raw[off : off + 4])
        off += 4
        if tag == 10:
            size = 2 * 588
        elif tag == 11:
            size = 4
        elif tag == 12:
            size = 4 * n
        elif tag == 31:
            (length,) = struct.unpack(">q", raw[off + 4 : off + 12])
            size = 12 + length
        else:
            tags[tag] = raw[off:]
            break
        tags[tag] = raw[off : off + size]
        off += size
    return {"version": version, "dims": (w, h, d), "spacing": spacing, "exp_k": exp_k,
            "orig": nodes["orig"].astype(np.float64).reshape(w, h, d, 3),
            "pos": nodes["pos"].astype(np.float64).reshape(w, h, d, 3),
            "node": nodes["node"].astype(np.int64).reshape(w, h, d, 3), "tags": tags}  # fmt: skip


def read_intensities(path: Path) -> dict[int, tuple[float, ...]]:
    out = {}
    for line in path.read_text().splitlines():
        t = line.split()
        if len(t) >= 3:
            out[int(t[0])] = tuple(float(x) for x in t[2:])
    return out


# ---------------------------------------------------------------- runs


def perturb_lta(path: Path, seed: int) -> int:
    """The affine's last single-precision digit (the first-steps check's sensitivity runs, the spec's
    §6.3 item 9): every entry of the matrix's first three rows multiplied by ``1 + s x 2^-23`` with
    ``s`` = +1 or -1 at random (seeded), rewritten in place in the file's own number format
    (``%.15e``); the rest of the file unchanged. The count of entries whose value changed."""
    lines = path.read_text().splitlines(keepends=True)
    at = next(i for i, s in enumerate(lines) if s.split() == ["1", "4", "4"]) + 1
    signs = np.random.default_rng(seed).choice((-1.0, 1.0), size=12)
    changed = 0
    for r in range(3):
        vals = [float(x) for x in lines[at + r].split()]
        new = [v * (1.0 + signs[4 * r + c] * 2.0**-23) for c, v in enumerate(vals)]
        changed += sum(a != b for a, b in zip(vals, new, strict=True))
        lines[at + r] = "".join(f"{v:.15e} " for v in new) + "\n"
    path.write_text("".join(lines))
    return changed


def prepare(head: str, variant: str, seed: int | None, affine_seed: int | None = None) -> Path:
    """The variant's folder: ``mri/`` with the head's three inputs (``norm.mgz`` perturbed with
    ``seed``; the affine's last digit with ``affine_seed``)."""
    src = subject_mri(head)
    mri = work(head, variant) / "mri"
    (mri / "transforms").mkdir(parents=True, exist_ok=True)
    for name in ("brainmask.mgz", "transforms/talairach.lta"):
        shutil.copyfile(src / name, mri / name)
    if seed is None:
        shutil.copyfile(src / "norm.mgz", mri / "norm.mgz")
    else:
        changed = perturb_mgz(src / "norm.mgz", mri / "norm.mgz", seed)
        (mri.parent / "PERTURBED.txt").write_text(
            f"norm.mgz: seed {seed}, {changed} voxels moved by one unit\n"
        )
    if affine_seed is not None:
        changed = perturb_lta(mri / "transforms" / "talairach.lta", affine_seed)
        (mri.parent / "PERTURBED.txt").write_text(
            f"talairach.lta: seed {affine_seed}, {changed} of 12 entries moved by 2^-23 of "
            "their value\n"
        )
    return mri


def xfm_input(head: str) -> list[Path]:
    """The linear transform the volumes' headers name (read by the programs, not an argument)."""
    p = subject_mri(head) / "transforms" / "talairach.xfm"
    return [p] if p.is_file() else []


def to_ushort(path: Path) -> None:
    """Rewrite a one-frame byte MGZ volume in place as unsigned 16-bit voxels (type 10), the same
    values, header and tags (an input of another type for the program, ``ushort_blur.py``)."""
    raw = unzip(path)
    _v, w, h, d, f, kind = struct.unpack(">6i", raw[0:24])
    if kind != 0 or f != 1:
        raise SystemExit(f"{path}: only one-frame byte volumes are converted")
    n = w * h * d
    data = np.frombuffer(raw, dtype=np.uint8, count=n, offset=284).astype(">u2").tobytes()
    out = raw[0:20] + struct.pack(">i", 10) + raw[24:284] + data + raw[284 + n :]
    path.write_bytes(gzip.compress(out, compresslevel=6, mtime=0))


def register(
    head: str,
    variant: str,
    threads: int,
    seed: int | None,
    extra: tuple[str, ...] = (),
    ushort: bool = False,
    affine_seed: int | None = None,
    drop: tuple[str, ...] = (),
) -> dict:
    """FreeSurfer's ``mri_ca_register`` through the cache on the variant's inputs: ``extra`` before
    recon-all's arguments, the flags in ``drop`` left out of them."""
    mri = prepare(head, variant, seed, affine_seed)
    if ushort:  # the same values as unsigned 16-bit voxels
        to_ushort(mri / "norm.mgz")
    (mri / "transforms" / "talairach.m3z").unlink(missing_ok=True)
    t0 = time.monotonic()
    refuse(extra)
    done = oracle_cache.run(
        ["mri_ca_register", *extra, *(a for a in fill(ARGS) if a not in drop)],
        env=official_env(threads, mri.parent),
        cwd=mri,
        outputs=[mri],
        policy=oracle_cache.Policy(
            threads=threads, family="freesurfer", formats="freesurfer", volatile=VOLATILE
        ),
        timeout=6 * 3600,
        runner="fs-ca-register-band",
        inputs=xfm_input(head),
    )
    (mri.parent / "register.log").write_text(done.stdout + done.stderr)
    return {"status": done.returncode, "served": done.cached,
            "seconds": round(time.monotonic() - t0, 1)}  # fmt: skip


def label(head: str, morph: Path, folder: Path, labeller: str = "") -> dict:
    """``mri_ca_label`` (recon-all's call, one thread) on the head's own ``norm.mgz`` with ``morph``.

    ``labeller``: the command of another program that takes ``mri_ca_label``'s arguments, run instead of
    FreeSurfer's; the folder's ``LABELLER.txt`` then names it (a folder without that file holds FreeSurfer's
    labels)."""
    mri = folder / "mri"
    (mri / "transforms").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(subject_mri(head) / "norm.mgz", mri / "norm.mgz")
    shutil.copyfile(morph, mri / "transforms" / "talairach.m3z")
    (mri / "aseg.auto_noCCseg.mgz").unlink(missing_ok=True)
    (folder / LABELLER).unlink(missing_ok=True)
    t0 = time.monotonic()
    if labeller:
        env = official_env(1, folder) | {"PATH": "/usr/bin:/bin"}
        p = subprocess.run([*shlex.split(labeller), *fill(LABEL_ARGS)], cwd=mri, env=env,
                           capture_output=True, text=True, timeout=3600)  # fmt: skip
        (folder / LABELLER).write_text(f"{labeller}\n")
        (folder / "label.log").write_text(p.stdout + p.stderr)
        return {"status": p.returncode, "served": False,
                "seconds": round(time.monotonic() - t0, 1)}  # fmt: skip
    done = oracle_cache.run(
        ["mri_ca_label", *fill(LABEL_ARGS)],
        env=official_env(1, folder),
        cwd=mri,
        outputs=[mri],
        policy=oracle_cache.Policy(
            threads=1, family="freesurfer", formats="freesurfer", volatile=VOLATILE
        ),
        timeout=4 * 3600,
        runner="fs-ca-register-label",
        inputs=xfm_input(head),
    )
    (folder / "label.log").write_text(done.stdout + done.stderr)
    return {"status": done.returncode, "served": done.cached,
            "seconds": round(time.monotonic() - t0, 1)}  # fmt: skip


def job(args: argparse.Namespace) -> int:
    head, variant = args.head, args.variant
    done = work(head, variant) / f"DONE-{args.kind}.json"
    if done.is_file() and not args.again:  # finished in an earlier session: kept, not run again
        print(done.read_text().strip(), flush=True)
        return 0
    if args.kind == "register":
        seed = int(variant[1:]) if variant.startswith("p") else None
        # ``aff<k>``: the recorded inputs with the affine's last digit changed (seed k), a whole run
        affine = int(variant[3:]) if variant.startswith("aff") else None
        r = register(head, variant, args.threads, seed, affine_seed=affine)
        text = json.dumps({"head": head, "variant": variant, "register": r})
        print(text, flush=True)
        if r["status"] == 0:
            done.write_text(text + "\n")
        return 0 if r["status"] == 0 else 1
    morph = (subject_mri(head) / "transforms" / "talairach.m3z" if variant == "ref"
             else work(head, variant) / "mri" / "transforms" / "talairach.m3z")  # fmt: skip
    r = label(head, morph, work(head, variant) / "label", args.labeller)
    text = json.dumps({"head": head, "variant": variant, "label": r})
    print(text, flush=True)
    if r["status"] == 0:
        done.write_text(text + "\n")
    return 0 if r["status"] == 0 else 1


def runs(args: argparse.Namespace) -> int:
    """The band's runs as jobs under a thread budget: the reference's labels, each perturbed
    realisation (``p<seed>``) at ``--threads``, and the unperturbed inputs at 8 threads (``t8``);
    ``--affine-seeds``: whole runs on the recorded inputs with the affine's last digit changed
    (``aff<seed>``, ``perturb_lta``; the asymmetry check, ``asymmetry.py``), after the band's."""
    heads = args.heads.split(",")
    seeds = [int(s) for s in args.seeds.split(",")] if args.seeds else []
    affine = [int(s) for s in args.affine_seeds.split(",")] if args.affine_seeds else []
    t8 = args.t8.split(",") if args.t8 else []
    jobs: list[tuple[str, str, str, int]] = [(h, "ref", "label", 1) for h in heads]
    for i, s in enumerate(seeds):
        jobs += [(h, f"p{s}", "register", args.threads) for h in heads]
        if i == 0 and t8:  # the first 8-thread check after the first round
            jobs.append((t8[0], "t8", "register", 8))
    jobs += [(h, "t8", "register", 8) for h in t8[1 if seeds else 0 :]]
    for s in affine:
        jobs += [(h, f"aff{s}", "register", args.threads) for h in heads]
    free = [args.budget]
    cond = threading.Condition()
    log = Path(args.log) if args.log else None

    def say(text: str) -> None:
        line = f"{time.strftime('%Y-%m-%dT%H:%M:%S')} {text}"
        print(line, flush=True)
        if log:
            with log.open("a") as fh:
                fh.write(line + "\n")

    waiting: list[int] = []  # the registers waiting, in the list's order (labels may pass them)

    def step(head: str, variant: str, kind: str, threads: int, order: int = -1) -> int:
        need = min(threads, args.budget)
        with cond:
            if kind == "register":
                waiting.append(order)
                waiting.sort()
            cond.wait_for(lambda: free[0] >= need and (kind != "register" or waiting[0] == order))
            if kind == "register":
                waiting.remove(order)
            free[0] -= need
            cond.notify_all()
        say(f"START {head} {variant} {kind} threads {threads}")
        cmd = [sys.executable, "-P", str(Path(__file__)), "job", "--head", head, "--variant",
               variant, "--kind", kind, "--threads", str(threads)]  # fmt: skip
        p = subprocess.run(cmd, capture_output=True, text=True)
        tail = " | ".join(p.stdout.strip().splitlines()[-2:])
        say(f"END {head} {variant} {kind} exit {p.returncode} {tail} {p.stderr.strip()[-300:]}")
        with cond:
            free[0] += need
            cond.notify_all()
        return p.returncode

    def one(head: str, variant: str, kind: str, threads: int, order: int) -> None:
        if step(head, variant, kind, threads, order) == 0 and kind == "register":
            step(head, variant, "label", 1)  # the labels on one thread, the register's freed

    workers = [threading.Thread(target=one, args=(*j, i)) for i, j in enumerate(jobs)]
    say(f"RUNS {len(jobs)} jobs, budget {args.budget} threads")
    for t in workers:
        t.start()
        time.sleep(0.5)  # starts in the list's order
    for t in workers:
        t.join()
    say("RUNS-DONE")
    return 0


# ---------------------------------------------------------------- measures


def morph_measures(ref: dict, other: dict, mask: np.ndarray, sizes: np.ndarray) -> dict:
    """The candidate morph's nodes against the reference's: where each node maps to in the image
    (mm), in the brain (the reference position inside the mask) and over every node; and the
    file's other fields."""
    valid = np.any(ref["pos"] != 0, axis=-1) | np.any(ref["orig"] != 0, axis=-1)
    dist = np.linalg.norm((other["pos"] - ref["pos"]) * sizes, axis=-1)
    idx = np.rint(ref["pos"]).astype(np.int64)
    inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1)
    brain = np.zeros(valid.shape, dtype=bool)
    sel = np.nonzero(inside & valid)
    brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0

    def stats(m: np.ndarray) -> dict:
        x = dist[m]
        return {"nodes": int(m.sum()), "mean_mm": float(x.mean()),
                "p95_mm": float(np.percentile(x, 95)), "max_mm": float(x.max())}  # fmt: skip

    t_ref, t_oth = ref["tags"], other["tags"]
    lab_r = np.frombuffer(t_ref.get(12, b""), dtype=">i4")
    lab_o = np.frombuffer(t_oth.get(12, b""), dtype=">i4")
    return {
        "brain": stats(brain),
        "all": stats(valid),
        "header_same": all(ref[k] == other[k] for k in ("version", "dims", "spacing", "exp_k")),
        "orig_max_diff": float(np.abs(other["orig"] - ref["orig"]).max()),
        "node_coords_differ": int(np.any(other["node"] != ref["node"], axis=-1).sum()),
        "labels_differ": int((lab_r != lab_o).sum()) if lab_r.size == lab_o.size else -1,
        "geometries_same": t_ref.get(10) == t_oth.get(10),
        "type_same": t_ref.get(11) == t_oth.get(11),
        "affine_same": t_ref.get(31) == t_oth.get(31),
    }


def label_measures(ref: np.ndarray, other: np.ndarray, voxel_mm3: float = 1.0) -> dict:
    """The labels against the reference's: the voxels that agree, Dice per structure, and each
    structure's volume on both sides (mm3: voxels times ``voxel_mm3``) with their absolute
    difference (the spec's §6.3 item 10)."""
    # the structures (the background, label 0, left out: until relay 36 the operators' order kept it in the Dice
    # mean, which it raised by about 0.002, and in the volumes; never in a judged set)
    labels = sorted((set(np.unique(ref).tolist()) | set(np.unique(other).tolist())) - {0})
    dice, vol_ref, vol, vol_diff = {}, {}, {}, {}
    for lab in labels:
        a, b = ref == lab, other == lab
        na, nb = int(a.sum()), int(b.sum())
        s = na + nb
        dice[str(lab)] = 2.0 * int((a & b).sum()) / s if s else 1.0
        vol_ref[str(lab)], vol[str(lab)] = na * voxel_mm3, nb * voxel_mm3
        vol_diff[str(lab)] = abs(nb - na) * voxel_mm3
    big = {k: v for k, v in dice.items() if int((ref == int(k)).sum()) >= 100}
    return {"agree": float((ref == other).mean()), "dice": dice,
            "dice_min": min(big.values()) if big else 1.0,
            "dice_mean": float(np.mean(list(big.values()))) if big else 1.0,
            "volume_ref_mm3": vol_ref, "volume_mm3": vol, "volume_diff_mm3": vol_diff}  # fmt: skip


def intensity_measures(ref: dict, other: dict) -> dict:
    keys = sorted(set(ref) & set(other))
    diff = [max(abs(a - b) for a, b in zip(ref[k], other[k], strict=False)) for k in keys]
    return {"labels": len(keys), "missing": len(set(ref) ^ set(other)),
            "max_diff": max(diff) if diff else 0.0}  # fmt: skip


def fold_measures(m: dict) -> dict:
    """The morph's parallelepipeds (the spec's section on the energies): each node's two signed
    volumes from its current positions against the same from the file's original positions (the
    start of the last level). A node is negative when a volume is 0 or below while its original one
    is above 0; ``below_m10`` counts the volumes whose ratio is below -10 (the Jacobian barrier's
    range of FS-272 with exp_k 20)."""
    pos, orig = m["pos"], m["orig"]

    def vols(p: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        c = p[:-1, :-1, :-1]
        a1 = np.einsum("...i,...i", np.cross(p[:-1, 1:, :-1] - c, p[:-1, :-1, 1:] - c),
                       p[1:, :-1, :-1] - c)  # fmt: skip
        c = p[1:, 1:, 1:]
        a2 = np.einsum("...i,...i", np.cross(p[1:, :-1, 1:] - c, p[1:, 1:, :-1] - c),
                       c - p[:-1, 1:, 1:])  # fmt: skip
        return a1, a2

    out = {"negative_nodes": 0, "min_ratio": float("inf"), "below_m10": 0}
    neg = np.zeros(pos.shape[:3], dtype=bool)
    for k, (a, a0) in enumerate(zip(vols(pos), vols(orig), strict=True)):
        ok = a0 > 0
        n = a <= 0
        sl = (slice(None, -1),) * 3 if k == 0 else (slice(1, None),) * 3
        neg[sl] |= ok & n
        r = a[ok] / a0[ok]
        if r.size:
            out["min_ratio"] = min(out["min_ratio"], float(r.min()))
            out["below_m10"] += int((r < -10).sum())
    out["negative_nodes"] = int(neg.sum())
    return out


def reference_files(head: str, against: str = "recorded") -> tuple[Path, Path, Path]:
    """FreeSurfer's run a run is measured against: its morph, its labels (``mri_ca_label`` on the
    head's own ``norm.mgz``, made by this tool) and its label intensities. ``recorded``: the recorded
    run (the band's reference); ``p<k>``: the band's run on the perturbed realisation ``p<k>``, the
    reference of a candidate's run on the same inputs (the spec's §6.3, item 1)."""
    if against == "recorded":
        mri = subject_mri(head)
        return (mri / "transforms" / "talairach.m3z",
                work(head, "ref") / "label" / "mri" / "aseg.auto_noCCseg.mgz",
                mri / "talairach.label_intensities.txt")  # fmt: skip
    d = work(head, against)
    return (d / "mri" / "transforms" / "talairach.m3z",
            d / "label" / "mri" / "aseg.auto_noCCseg.mgz",
            d / "mri" / "talairach.label_intensities.txt")  # fmt: skip


def measures(
    head: str, morph: Path, aseg: Path, intens: Path | None, against: str = "recorded"
) -> dict:
    """A morph and its labels against FreeSurfer's run ``against`` (``reference_files``)."""
    ref_morph, ref_aseg, ref_intens = reference_files(head, against)
    mask, sizes, _ = read_mgz(subject_mri(head) / "brainmask.mgz")
    cand = read_m3z(morph)
    out = {"morph": morph_measures(read_m3z(ref_morph), cand, mask, sizes),
           "folds": fold_measures(cand), "against": against}  # fmt: skip
    ref_labels, ref_sizes, _ = read_mgz(ref_aseg)
    out["labels"] = label_measures(ref_labels, read_mgz(aseg)[0], float(np.prod(ref_sizes)))
    if intens is not None and intens.is_file():
        out["intensities"] = intensity_measures(
            read_intensities(ref_intens), read_intensities(intens)
        )
    return out


def variant_measures(head: str, variant: str, against: str = "recorded") -> dict | None:
    d = work(head, variant)
    morph = d / "mri" / "transforms" / "talairach.m3z"
    aseg = d / "label" / "mri" / "aseg.auto_noCCseg.mgz"
    if not (morph.is_file() and aseg.is_file()):
        return None
    if not all(p.is_file() for p in reference_files(head, against)[:2]):
        return None
    return measures(head, morph, aseg, d / "mri" / "talairach.label_intensities.txt", against)


#: The structures the Dice checks judge: those holding at least this many voxels in FreeSurfer's
#: labels on the head's recorded inputs, the set the band's own ``dice_min`` was measured over.
MIN_VOXELS = 100


def big_labels(labels: Path) -> list[str]:
    """The labels of at least ``MIN_VOXELS`` voxels in a label volume."""
    labs, counts = np.unique(read_mgz(labels)[0], return_counts=True)
    return [str(int(k)) for k, n in zip(labs, counts, strict=True) if k != 0 and n >= MIN_VOXELS]


def judged_structures(head: str) -> list[str]:
    """The labels of at least ``MIN_VOXELS`` voxels in the reference labels (the recorded morph's)."""
    return big_labels(reference_files(head)[1])


def judged_same_in_band(head: str) -> dict[str, bool]:
    """Whether FreeSurfer's labels on each perturbed realisation hold the same judged set (labels of
    at least ``MIN_VOXELS`` voxels) as on the recorded inputs."""
    want = judged_structures(head)
    out = {}
    for r in REALISATIONS[1:]:
        f = reference_files(head, r)[1]
        if f.is_file():
            out[r] = big_labels(f) == want
    return out


def reference_check(head: str) -> dict:
    """The reference labels this tool makes (the recorded morph, recon-all's ``mri_ca_label`` call)
    against the labels recorded in the run: the voxels must agree."""
    mine = work(head, "ref") / "label" / "mri" / "aseg.auto_noCCseg.mgz"
    if not mine.is_file():
        return {"ready": False}
    rec = read_mgz(subject_mri(head) / "aseg.auto_noCCseg.mgz")[0]
    return {"ready": True, "voxels_same": bool(np.array_equal(rec, read_mgz(mine)[0]))}


def band(args: argparse.Namespace) -> int:
    result: dict = {"heads": {}}
    for head in HEADS:
        root = ws() / "oracles" / "inputs" / "fs-ca-register" / head
        if not root.is_dir():
            continue
        per: dict = {"reference_check": reference_check(head), "variants": {},
                     "reference_folds": fold_measures(
                         read_m3z(subject_mri(head) / "transforms" / "talairach.m3z"))}  # fmt: skip
        if reference_files(head)[1].is_file():  # the judged structures (§6.3 item 4)
            per["judged"] = judged_structures(head)
        # FreeSurfer's own runs with recon-all's arguments only: the perturbed realisations and the
        # eight-thread run (candidates, experiments and runs with other options are not the band);
        # the whole runs with the affine's last digit changed (``aff<k>``) are kept beside them, never
        # in the band's limits.
        for d in sorted(p for p in root.iterdir() if p.is_dir()):
            if d.name not in (*REALISATIONS[1:], "t8") and not re.fullmatch(r"aff\d+", d.name):
                continue
            m = variant_measures(head, d.name)
            if m is not None:
                per["variants"][d.name] = m
        pert = [v for k, v in per["variants"].items() if k in REALISATIONS[1:]]
        if pert:
            dice: dict[str, float] = {}
            for v in pert:
                for k, x in v["labels"]["dice"].items():
                    dice[k] = min(dice.get(k, 1.0), x)
            per["band"] = {
                "realisations": len(pert),
                "names": [k for k in per["variants"] if k in REALISATIONS[1:]],
                # The largest over the runs (the limits until 2026-12-16; kept for reference).
                "disp_mean_mm": max(v["morph"]["brain"]["mean_mm"] for v in pert),
                "disp_p95_mm": max(v["morph"]["brain"]["p95_mm"] for v in pert),
                "disp_max_mm": max(v["morph"]["brain"]["max_mm"] for v in pert),
                "agree": min(v["labels"]["agree"] for v in pert),
                "dice_min": min(v["labels"]["dice_min"] for v in pert),
                "dice": dice,
                **displacement_limits(pert),
                "volume": volume_limits(pert),
            }
        result["heads"][head] = per
    for head, per in result["heads"].items():
        b = per.get("band")
        print(f"{head}: reference {per['reference_check']}, folds {per['reference_folds']}, "
              f"variants {','.join(per['variants'])}")  # fmt: skip
        for name, v in per["variants"].items():
            m, lab = v["morph"]["brain"], v["labels"]
            print(f"  {name}: brain nodes {m['nodes']} mean {m['mean_mm']:.4f} p95 "
                  f"{m['p95_mm']:.4f} max {m['max_mm']:.3f} mm; labels agree {lab['agree']:.5f} "
                  f"Dice min {lab['dice_min']:.4f} mean {lab['dice_mean']:.4f}; folds "
                  f"{v['folds']}")  # fmt: skip
        if b:
            print(f"  BAND ({b['realisations']}): largest mean {b['disp_mean_mm']:.4f} p95 "
                  f"{b['disp_p95_mm']:.4f} mm; Dice min {b['dice_min']:.4f}")  # fmt: skip
            if "limit_mean_mm" in b:
                print(f"  LIMITS (rule B: average + {b['limit_factor']:.4f} x sd): mean "
                      f"{b['limit_mean_mm']:.6f} (average {b['disp_mean_avg_mm']:.6f}, sd "
                      f"{b['disp_mean_sd_mm']:.6f}) p95 {b['limit_p95_mm']:.6f} (average "
                      f"{b['disp_p95_avg_mm']:.6f}, sd {b['disp_p95_sd_mm']:.6f}) mm")  # fmt: skip
                judged = set(judged_structures(head))
                vol = {k: x for k, x in b["volume"].items() if k in judged}
                print(f"  VOLUMES ({len(vol)} judged structures): limits " + ", ".join(
                    f"{k} {x['limit']:.1f}" for k, x in vol.items()) + " mm3")  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(result, indent=1, sort_keys=True) + "\n")
    return 0


def limit_factor(n: int, m: int = len(REALISATIONS)) -> float:
    """Rule B's factor (the user's decision of 2026-12-17, the spec's §6.3 item 5): the limit is the
    average of FreeSurfer's ``n`` perturbed runs plus ``t(0.95, n - 1) x sqrt(1/n + 1/m) x sd``, sd the
    sample standard deviation (divisor n - 1), for a candidate judged by its mean over ``m`` runs:
    the one-sided 95 % bound of the difference between two averages (n = 6, m = 7: 1.1210)."""
    return T_ONE_SIDED_95[n - 1] * float(np.sqrt(1.0 / n + 1.0 / m))


def rule_b(values: list[float]) -> dict:
    """FreeSurfer's ``n`` values of one measure: their average, sd (divisor n - 1) and rule B's limit."""
    x = np.array(values, dtype=float)
    avg, sd = float(x.mean()), float(x.std(ddof=1))
    return {"avg": avg, "sd": sd, "limit": avg + limit_factor(len(x)) * sd}


def displacement_limits(pert: list[dict]) -> dict:
    """The displacement limits from FreeSurfer's perturbed runs (rule B, the user's decision of
    2026-12-17, the spec's §6.3 item 5): per measure (the brain's mean and 95th percentile) the
    average over the runs plus ``limit_factor`` times their sd; none for fewer than two runs."""
    n = len(pert)
    if n < 2 or n - 1 not in T_ONE_SIDED_95:
        return {}
    out: dict = {"limit_rule": "average + t(0.95, n - 1) x sqrt(1/n + 1/m) x sd (rule B, 2026-12-17)",
                 "t_one_sided_95": T_ONE_SIDED_95[n - 1], "candidate_runs": len(REALISATIONS),
                 "limit_factor": limit_factor(n)}  # fmt: skip
    for q, key in (("mean_mm", "mean"), ("p95_mm", "p95")):
        r = rule_b([v["morph"]["brain"][q] for v in pert])
        out[f"disp_{key}_avg_mm"] = r["avg"]
        out[f"disp_{key}_sd_mm"] = r["sd"]
        out[f"limit_{key}_mm"] = r["limit"]
    return out


def volume_limits(pert: list[dict]) -> dict:
    """Per structure (every label in FreeSurfer's labels on the recorded inputs or on a perturbed
    run), rule B's limit on the absolute volume difference (mm3) from FreeSurfer's six perturbed
    runs, each against the recorded run (the spec's §6.3 item 10)."""
    if len(pert) < 2:
        return {}
    keys = sorted({k for v in pert for k in v["labels"]["volume_diff_mm3"]}, key=int)
    out = {}
    for k in keys:
        vals = [v["labels"]["volume_diff_mm3"].get(k, 0.0) for v in pert]
        ref = max(v["labels"]["volume_ref_mm3"].get(k, 0.0) for v in pert)
        out[k] = {"ref_mm3": ref, "values_mm3": vals, **rule_b(vals)}
    return out


def limits(b: dict | None) -> tuple[float, float]:
    """The head's displacement limits (mean, 95th percentile; mm): the band's average plus its
    one-sided 95 % margin, widened to PLAN.md's floor (the spec's §6.3 item 5). A band without them
    (a band.json written before 2026-12-16) has none: rewrite it with ``band --write``."""
    if b is not None and "limit_mean_mm" not in b:
        raise SystemExit(
            "band.json has no limits (average + margin): run `compare.py band --write`"
        )
    return (max(FLOOR["disp_mean_mm"], b["limit_mean_mm"] if b else 0.0),
            max(FLOOR["disp_p95_mm"], b["limit_p95_mm"] if b else 0.0))  # fmt: skip


def judge(m: dict, b: dict | None, judged: list[str] | None = None) -> list[str]:
    """The candidate's measures against the head's limits (one run: a diagnostic), widened to
    PLAN.md's floor, the band's largest printed beside them; the Dice check on the ``judged``
    structures (every structure when None)."""
    lim_mean, lim_p95 = limits(b)
    lines = []
    brain = m["morph"]["brain"]
    lines.append(f"displacement in the brain: mean {brain['mean_mm']:.4f} mm (band's largest "
                 f"{b['disp_mean_mm'] if b else float('nan'):.4f}, limit {lim_mean:.4f}) "
                 f"{'ok' if brain['mean_mm'] <= lim_mean else 'OUTSIDE'}")  # fmt: skip
    lines.append(f"displacement in the brain: p95 {brain['p95_mm']:.4f} mm (band's largest "
                 f"{b['disp_p95_mm'] if b else float('nan'):.4f}, limit {lim_p95:.4f}) "
                 f"{'ok' if brain['p95_mm'] <= lim_p95 else 'OUTSIDE'}")  # fmt: skip
    outside = []
    for k, x in m["labels"]["dice"].items():
        if judged is not None and k not in judged:
            continue
        lim = min(FLOOR["dice"], b["dice"].get(k, 1.0) if b else 1.0)
        if x < lim:
            outside.append(f"{k}: {x:.4f} < {lim:.4f}")
    lines.append(f"labels (against {m.get('against', 'recorded')}): agree {m['labels']['agree']:.5f}, Dice min {m['labels']['dice_min']:.4f};"
                 f" structures outside {len(outside)}" + (f" ({'; '.join(outside)})" if outside
                                                           else ""))  # fmt: skip
    vlim = (b or {}).get("volume", {})
    vol_out = [f"{k}: {x:.0f} > {vlim[k]['limit']:.1f}"
               for k, x in m["labels"]["volume_diff_mm3"].items()
               if (judged is None or k in judged) and k in vlim and x > vlim[k]["limit"]]  # fmt: skip
    lines.append(f"volumes (one run, absolute difference against rule B's limit): structures outside "
                 f"{len(vol_out)}" + (f" ({'; '.join(vol_out)})" if vol_out else ""))  # fmt: skip
    f = m["morph"]
    lines.append(f"morph fields: header same {f['header_same']}, original positions max diff "
                 f"{f['orig_max_diff']:.3g}, node coordinates differ {f['node_coords_differ']}, "
                 f"labels differ {f['labels_differ']}, geometries same {f['geometries_same']}, "
                 f"type same {f['type_same']}, affine same {f['affine_same']}")  # fmt: skip
    if "folds" in m:
        g = m["folds"]
        lines.append(f"folds: negative nodes {g['negative_nodes']}, smallest volume ratio "
                     f"{g['min_ratio']:.4f}, ratios below -10 {g['below_m10']} (FreeSurfer's: none "
                     "on the recorded heads)")  # fmt: skip
    if "intensities" in m:
        i = m["intensities"]
        lines.append(f"label intensities: {i['labels']} labels, {i['missing']} missing, max diff "
                     f"{i['max_diff']:.3g}")  # fmt: skip
    return lines


def cand_variant(tag: str, realisation: str) -> str:
    """A candidate run's work folder: ``cand-<tag>`` on the recorded inputs, ``cand-<tag>-p<k>`` on
    the perturbed realisation ``p<k>``."""
    return f"cand-{tag}" if realisation == "recorded" else f"cand-{tag}-{realisation}"


def realisation_seed(realisation: str) -> int | None:
    if realisation == "recorded":
        return None
    if realisation not in REALISATIONS:
        raise SystemExit(f"unknown realisation {realisation} (one of {', '.join(REALISATIONS)})")
    return int(realisation[1:])


def run_candidate(
    head: str, variant: str, seed: int | None, command: str, threads: int, labeller: str = ""
) -> bool:
    """The candidate on a head's inputs (``norm.mgz`` perturbed with ``seed``) in ``<variant>/mri/``
    with recon-all's arguments after its own, then FreeSurfer's ``mri_ca_label`` (or ``labeller``, see
    ``label``) on its morph. Whether a morph and its labels were made."""
    mri = prepare(head, variant, seed)
    (mri / "transforms" / "talairach.m3z").unlink(missing_ok=True)
    env = official_env(threads, mri.parent)
    env["PATH"] = "/usr/bin:/bin"
    cmd = [*shlex.split(command), *fill(ARGS)]
    t0 = time.monotonic()
    p = subprocess.run(cmd, cwd=mri, env=env, capture_output=True, text=True, timeout=12 * 3600)
    secs = time.monotonic() - t0
    (mri.parent / "register.log").write_text(p.stdout + p.stderr)
    (mri.parent / "CANDIDATE.txt").write_text(
        f"command {command}\nthreads {threads}\nseed {seed}\nexit {p.returncode}\nseconds {secs:.1f}\n"
    )
    print(f"{head} {variant}: candidate exit {p.returncode}, {secs:.1f} s at {threads} threads",
          flush=True)  # fmt: skip
    morph = mri / "transforms" / "talairach.m3z"
    if p.returncode != 0 or not morph.is_file():
        print("  no morph written")
        return False
    r = label(head, morph, mri.parent / "label", labeller)
    print(f"  labels: exit {r['status']} ({'served' if r['served'] else 'run'})", flush=True)
    return r["status"] == 0


def head_band(head: str) -> dict | None:
    if not BAND_FILE.is_file():
        return None
    return json.loads(BAND_FILE.read_text())["heads"].get(head, {}).get("band")


def candidate(args: argparse.Namespace) -> int:
    head = args.head
    variant = cand_variant(args.tag, args.realisation)
    if not run_candidate(head, variant, realisation_seed(args.realisation), args.candidate,
                         args.threads, args.labeller):  # fmt: skip
        return 1
    m = variant_measures(head, variant, args.realisation)
    if m is None:
        return 1
    for line in judge(m, head_band(head), judged_structures(head)):
        print("  " + line)
    mine = log_forms(
        (work(head, variant) / "register.log").read_text(errors="replace").splitlines()
    )
    print("  line forms: " + compare_forms(log_forms(reference_log(head, args.realisation)),
                                           mine)[1][0])  # fmt: skip
    if args.json:
        Path(args.json).write_text(json.dumps(m, indent=1, sort_keys=True) + "\n")
    return 0


def reference_log(head: str, realisation: str) -> list[str]:
    """The output of FreeSurfer's run on the same inputs as ``realisation``."""
    if realisation == "recorded":
        return recorded_log(head)
    return (work(head, realisation) / "register.log").read_text(errors="replace").splitlines()


def freesurfer_runs(head: str) -> dict[str, tuple[dict, list[str]]]:
    """FreeSurfer's own seven runs as a candidate's (the rule's self-check): on the recorded inputs
    its recorded morph, on ``p1`` to ``p6`` the band's runs; each with its output. Each is measured
    against FreeSurfer's run on the same inputs, that is itself: distance 0 and Dice 1 by
    construction (what remains are each run's own checks: fixed fields, folds, line forms)."""
    out: dict[str, tuple[dict, list[str]]] = {}
    for r in REALISATIONS:
        morph, aseg, intens = reference_files(head, r)
        if morph.is_file() and aseg.is_file():
            out[r] = (measures(head, morph, aseg, intens, r), reference_log(head, r))
    return out


def trial_judge(
    head: str,
    runs: dict[str, tuple[dict, list[str]]],
    b: dict | None,
    observe: bool = False,
    first: tuple[bool | None, list[str]] = (None, []),
) -> tuple[bool, list[str], dict]:
    """The several-runs rule (the spec's §6.3) on one head: each run measured against FreeSurfer's
    run on the same inputs; per measure the mean over the runs against the band's limit (its average
    displacement plus a one-sided 95 % margin, the user's decision of 2026-12-16; its smallest Dice per
    structure; each widened to PLAN.md's floor), the Dice on the
    structures of at least ``MIN_VOXELS`` voxels in the recorded labels; per run the fixed fields,
    the folds and the line forms; the volumes of the judged structures (the mean absolute difference
    against rule B's limit, item 10) and the first steps (``first``: ``first_judge``'s verdict and
    lines, item 9). No verdict while a run is missing (the missing ones named, first-steps runs
    included); ``observe``: the means over the runs there all the same, printed as an observation,
    never a verdict."""
    lines = []
    missing = [r for r in REALISATIONS if r not in runs]
    lim_mean, lim_p95 = limits(b)
    summary: dict = {"complete": False}
    run_ok = True
    for r in REALISATIONS:
        if r not in runs:
            lines.append(f"{r}: MISSING")
            continue
        m, log = runs[r]
        f, g, lab = m["morph"], m["folds"], m["labels"]
        fixed = (f["header_same"] and f["geometries_same"] and f["type_same"] and f["affine_same"]
                 and f["node_coords_differ"] == 0)  # fmt: skip
        differ = compare_forms(log_forms(reference_log(head, r)), log_forms(log))[0]
        ok = fixed and g["negative_nodes"] == 0 and not differ
        run_ok &= ok
        lines.append(f"{r}: mean {f['brain']['mean_mm']:.4f} p95 {f['brain']['p95_mm']:.4f} mm; "
                     f"agree {lab['agree']:.5f} Dice min {lab['dice_min']:.4f}; fixed fields "
                     f"{'same' if fixed else 'DIFFER'}, negative nodes {g['negative_nodes']}, line "
                     f"forms {'same' if not differ else 'DIFFER'}")  # fmt: skip
    lines += first[1]
    if missing and (not observe or not runs):
        lines.append(f"verdict: none, INCOMPLETE ({len(runs)} of {len(REALISATIONS)} runs; missing "
                     f"{', '.join(missing)})")  # fmt: skip
        return False, lines, summary
    vals = [v for v, _ in runs.values()]
    mean_mean = float(np.mean([v["morph"]["brain"]["mean_mm"] for v in vals]))
    mean_p95 = float(np.mean([v["morph"]["brain"]["p95_mm"] for v in vals]))
    keys = judged_structures(head)
    same = judged_same_in_band(head)
    lines.append(f"judged structures: {len(keys)} (at least {MIN_VOXELS} voxels in the recorded "
                 "labels; the same set in FreeSurfer's labels on "
                 + ", ".join(f"{r} {'yes' if v else 'NO'}" for r, v in same.items()) + ")")  # fmt: skip
    # A structure absent from a run's labels and its reference's agrees there (Dice 1).
    dice = {k: float(np.mean([v["labels"]["dice"].get(k, 1.0) for v in vals])) for k in keys}
    outside = []
    for k, x in dice.items():
        lim = min(FLOOR["dice"], b["dice"].get(k, 1.0) if b else 1.0)
        if x < lim:
            outside.append(f"{k}: {x:.4f} < {lim:.4f}")
    ok_mean, ok_p95 = mean_mean <= lim_mean, mean_p95 <= lim_p95
    lines.append(f"mean of the {len(vals)} runs: displacement mean {mean_mean:.4f} mm (limit {lim_mean:.4f}) "
                 f"{'ok' if ok_mean else 'OUTSIDE'}; p95 {mean_p95:.4f} mm (limit {lim_p95:.4f}) "
                 f"{'ok' if ok_p95 else 'OUTSIDE'}; structures below their Dice limit {len(outside)}"
                 + (f" ({'; '.join(outside)})" if outside else ""))  # fmt: skip
    # The volumes (item 10): the mean absolute difference over the runs against rule B's limit; a
    # judged structure absent from a run's labels and its reference's differs by 0 there.
    vlim = (b or {}).get("volume", {})
    vol_out = []
    for k in keys:
        x = float(np.mean([v["labels"]["volume_diff_mm3"].get(k, 0.0) for v in vals]))
        if k not in vlim or x > vlim[k]["limit"]:
            vol_out.append(
                f"{k}: {x:.1f} > {vlim[k]['limit']:.1f}" if k in vlim else f"{k}: no limit"
            )
    lines.append(f"volumes: {len(keys) - len(vol_out)} of {len(keys)} judged structures within their "
                 f"limit (mean absolute difference, mm3)" + (f"; outside: {'; '.join(vol_out)}"
                                                             if vol_out else ""))  # fmt: skip
    if b:  # the limits until 2026-12-16 (the band's largest), for reference only
        old_mean = max(FLOOR["disp_mean_mm"], b["disp_mean_mm"])
        old_p95 = max(FLOOR["disp_p95_mm"], b["disp_p95_mm"])
        lines.append(f"for reference, under the band's largest (the limits until 2026-12-16): mean "
                     f"{old_mean:.4f} {'ok' if mean_mean <= old_mean else 'OUTSIDE'}, p95 "
                     f"{old_p95:.4f} {'ok' if mean_p95 <= old_p95 else 'OUTSIDE'}")  # fmt: skip
    if missing:  # observe: the figures above are an observation on fewer runs than the rule's
        lines.append(f"verdict: none, an observation on {len(runs)} of {len(REALISATIONS)} runs "
                     f"(missing {', '.join(missing)})")  # fmt: skip
        return False, lines, summary
    if first[0] is None:  # the first-steps runs are missing: no verdict
        lines.append("verdict: none, INCOMPLETE (the first-steps runs)")
        return False, lines, summary
    wide = wide_limits(b)
    summary = {
        "complete": True,
        "rule_b_ok": ok_mean and ok_p95,
        "wide_ok": mean_mean <= wide[0] and mean_p95 <= wide[1],
        "wide": wide,
        "dice_misses": [x.split(":")[0] for x in outside],
        "volume_misses": [x.split(":")[0] for x in vol_out],
        "first": bool(first[0]),
        "runs_ok": run_ok,
    }
    summary["misses"] = sorted(set(summary["dice_misses"]) | set(summary["volume_misses"]), key=int)
    lines.append(f"for the whole-trial rule: displacement within rule B {'yes' if summary['rule_b_ok'] else 'NO'}"
                 f", within the wide limit (mean {wide[0]:.4f}, p95 {wide[1]:.4f} mm) "
                 f"{'yes' if summary['wide_ok'] else 'NO'}; structures with a miss "
                 f"{len(summary['misses'])}" + (f" ({', '.join(summary['misses'])})" if summary["misses"]
                                                 else ""))  # fmt: skip
    ok = ok_mean and ok_p95 and not outside and not vol_out and first[0] and run_ok
    why = [w for w, bad in (("displacement", not (ok_mean and ok_p95)), ("Dice", bool(outside)),
                            ("volumes", bool(vol_out)), ("first steps", not first[0]),
                            ("a run's fixed fields, folds or line forms", not run_ok)) if bad]  # fmt: skip
    lines.append(
        f"every check: {'PASS' if ok else 'FAIL'}" + (f" ({', '.join(why)})" if why else "")
    )
    return ok, lines, summary


def wide_limits(b: dict | None) -> tuple[float, float]:
    """The head's wide displacement limits (mean, 95th percentile; mm) for the whole-trial rule: the
    band's average plus ``t(0.9995, 5) x sqrt(1/6 + 1/7) x sd``, at least PLAN.md's floor."""
    if not b or "disp_mean_avg_mm" not in b:
        return limits(b)
    f = T_ONE_SIDED_9995_5 * float(np.sqrt(1 / 6 + 1 / len(REALISATIONS)))
    return (max(FLOOR["disp_mean_mm"], b["disp_mean_avg_mm"] + f * b["disp_mean_sd_mm"]),
            max(FLOOR["disp_p95_mm"], b["disp_p95_avg_mm"] + f * b["disp_p95_sd_mm"]))  # fmt: skip


#: The left-hemisphere structures of the judged set and their right homologues (FreeSurfer's colour
#: table: Left-* and Right-*), for the sides line of the whole-trial verdict.
HOMOLOGUES = {2: 41, 3: 42, 4: 43, 5: 44, 7: 46, 8: 47, 10: 49, 11: 50, 12: 51, 13: 52, 17: 53, 18: 54,
              26: 58, 28: 60, 30: 62, 31: 63}  # fmt: skip


def side_of(key: str) -> str:
    k = int(key)
    return "left" if k in HOMOLOGUES else "right" if k in HOMOLOGUES.values() else "midline"


def whole_trial(summaries: dict[str, dict]) -> tuple[bool | None, list[str]]:
    """The whole-trial rule (``WHOLE_RULE``, the spec's §6.3 item 11) on the heads' summaries; None (no
    verdict) while a head is incomplete or fewer than the six trial heads are judged."""
    rule = WHOLE_RULE
    incomplete = [h for h, s in summaries.items() if not s.get("complete")]
    absent = [h for h in TRIAL_HEADS if h not in summaries]
    if incomplete or absent:
        return None, [f"WHOLE TRIAL: none, INCOMPLETE (heads without a verdict: "
                      f"{', '.join(incomplete + absent)})"]  # fmt: skip
    out_b = [h for h, s in summaries.items() if not s["rule_b_ok"]]
    out_w = [h for h, s in summaries.items() if not s["wide_ok"]]
    many = {
        h: len(s["misses"])
        for h, s in summaries.items()
        if len(s["misses"]) > rule["misses_per_head"]
    }
    heads_of: dict[str, list[str]] = {}
    for h, s in summaries.items():
        for k in s["misses"]:
            heads_of.setdefault(k, []).append(h)
    repeat = {k: v for k, v in heads_of.items() if len(v) >= rule["repeat_heads"]}
    first = [h for h, s in summaries.items() if not s["first"]]
    runs = [h for h, s in summaries.items() if not s["runs_ok"]]
    checks = [
        (f"displacement: heads outside rule B {len(out_b)} (at most {rule['heads_outside_rule_b']})"
         + (f": {', '.join(out_b)}" if out_b else ""), len(out_b) <= rule["heads_outside_rule_b"]),
        (f"displacement: heads outside the wide limit {len(out_w)} (none allowed)"
         + (f": {', '.join(out_w)}" if out_w else ""), not out_w),
        ("structures with a miss per head: " + ", ".join(f"{h} {len(s['misses'])}" for h, s in summaries.items())
         + f" (at most {rule['misses_per_head']})", not many),
        (f"structures with a miss on {rule['repeat_heads']} or more heads: {len(repeat)}"
         + (": " + "; ".join(f"{k} on {len(v)}" for k, v in repeat.items()) if repeat else "")
         + "; on two or three: " + (", ".join(f"{k} ({len(v)})" for k, v in sorted(
             heads_of.items(), key=lambda kv: int(kv[0])) if 2 <= len(v) < rule["repeat_heads"]) or "none"),
         not repeat),
        (f"first steps: heads outside {len(first)}" + (f": {', '.join(first)}" if first else ""), not first),
        (f"each run's own checks: heads with a failing run {len(runs)}" + (f": {', '.join(runs)}" if runs else ""),
         not runs),
    ]  # fmt: skip
    ok = all(c for _, c in checks)
    lines = [f"  {'ok' if c else 'FAILS'}: {t}" for t, c in checks]
    # For information, not the verdict: the misses' sides (the spec's §6.3 item 11, relay 37: a program as
    # good as FreeSurfer puts about 41 % of its volume misses on left structures, ``asymmetry.py``).
    sides = {"left": 0, "right": 0, "midline": 0}
    for s in summaries.values():
        for k in s["misses"]:
            sides[side_of(k)] += 1
    lines.append("  for information: structures with a miss by side: "
                 + ", ".join(f"{k} {v}" for k, v in sides.items()))  # fmt: skip
    why = [t.split(":")[0] for t, c in checks if not c]
    return ok, [f"WHOLE TRIAL (the rule of §6.3 item 11): {'PASS' if ok else 'FAIL'}"
                + (f" ({'; '.join(why)})" if why else ""), *lines]  # fmt: skip


def labelled_by(head: str, variants: list[str]) -> str:
    """Which program made the runs' labels, in words."""
    other = [v for v in variants if (work(head, v) / "label" / LABELLER).is_file()]
    fs = [v for v in variants if v not in other]
    text = f"labels: FreeSurfer's mri_ca_label on {len(fs)} runs"
    return text + (f" ({', '.join(fs)}), another labeller on {len(other)}" if other and fs else
                   f", another labeller on {len(other)}" if other else "")  # fmt: skip


def trial(args: argparse.Namespace) -> int:
    """The several-runs rule (the spec's §6.3) for a candidate ``--tag`` on each head: its runs on the
    recorded inputs and on ``p1`` to ``p6`` (made first with ``--candidate`` where missing), each
    measured against FreeSurfer's run on the same inputs (the recorded run, the band's ``p<k>``),
    judged by their mean against the band's limits; no verdict for a head with fewer than seven runs
    (``--observe`` prints the means over the runs there as an observation); ``--freesurfer`` judges
    FreeSurfer's own runs the same way (each against itself: distance 0 by construction; its per-run
    checks remain)."""
    heads = args.heads.split(",") if args.heads else list(TRIAL_HEADS)
    result: dict = {}
    summaries: dict[str, dict] = {}
    passed = 0
    for head in heads:
        if args.freesurfer:
            runs = freesurfer_runs(head)
        else:
            runs = {}
            for r in REALISATIONS:
                variant = cand_variant(args.tag, r)
                m = variant_measures(head, variant, r)
                if m is None and args.candidate:
                    run_candidate(head, variant, realisation_seed(r), args.candidate, args.threads)
                    m = variant_measures(head, variant, r)
                if m is not None:
                    log = (work(head, variant) / "register.log").read_text(errors="replace")
                    runs[r] = (m, log.splitlines())
        if args.candidate and not args.freesurfer:
            for k in FIRST_KS:
                if first_values(head, cand_first_variant(args.tag, k)) is None:
                    run_candidate_first(head, args.tag, k, args.candidate, args.threads)
        first = first_judge(head, None if args.freesurfer else args.tag)
        ok, lines, summaries[head] = trial_judge(head, runs, head_band(head), args.observe, first)
        passed += ok
        who = "FreeSurfer" if args.freesurfer else f"cand-{args.tag}"
        print(f"{head} ({who}):")
        if not args.freesurfer:
            print("  " + labelled_by(head, [cand_variant(args.tag, r) for r in runs]))
        for line in lines:
            print("  " + line)
        result[head] = {"pass": ok, "summary": summaries[head],
                        "runs": {r: v for r, (v, _) in runs.items()}}  # fmt: skip
    print(f"heads passing every check: {passed} of {len(heads)}")
    whole, lines = whole_trial(summaries)
    for line in lines:
        print(line)
    if args.json:
        result["whole_trial"] = whole
        Path(args.json).write_text(json.dumps(result, indent=1, sort_keys=True) + "\n")
    return 0 if whole else 1


def log_summary(lines: list[str]) -> list[str]:
    """A run's own counts from its output: the gradients and the energies computed (its ``Calls to``
    lines, the spec's standard-output section), and the last descent's initial RMS."""
    calls = {}
    for s in lines:
        m = re.match(r"^Calls to (\w+) +(\d+)", s)
        if m:
            calls[m.group(1)] = int(m.group(2))
    inits = [s.split()[-1] for s in lines if s.startswith("GCAMRegisterLevel(): init RMS")]
    return [
        f"gradients {calls.get('gcamComputeGradient', '-')}, likelihood energies "
        f"{calls.get('gcamLogLikelihoodEnergy', '-')}, descents {len(inits)}, last init RMS "
        f"{inits[-1] if inits else '-'}"
    ]


def experiment(args: argparse.Namespace) -> int:
    """FreeSurfer's own program with ``--extra`` options before recon-all's arguments, through the
    cache (variant ``exp-<tag>``), its labels, and its measures beside the band, as a candidate's."""
    head, variant = args.head, f"exp-{args.tag}"
    extra = tuple(shlex.split(args.extra))
    drop = tuple(shlex.split(args.without))
    bad = [a for a in drop if a not in ("-align-after", "-nobigventricles")]
    if bad:  # recon-all's two flags without a value; the others take one
        raise SystemExit(f"--without takes -align-after or -nobigventricles only: {' '.join(bad)}")
    r = register(head, variant, args.threads, None, extra, drop=drop)
    d = work(head, variant)
    (d / "EXTRA.txt").write_text(" ".join(extra) + (f"\nwithout {' '.join(drop)}" if drop else "")
                                 + "\n")  # fmt: skip
    print(f"FreeSurfer with {' '.join(extra)}" + (f", without {' '.join(drop)}" if drop else "")
          + f": exit {r['status']} ({'served' if r['served'] else 'run'}, {r['seconds']} s at "
          f"{args.threads} threads)")  # fmt: skip
    morph = d / "mri" / "transforms" / "talairach.m3z"
    if r["status"] != 0 or not morph.is_file():
        print("no morph written")
        return 1
    # the candidate's same run (no cache), its init RMS values beside FreeSurfer's
    if args.candidate:
        cv = f"cand-{args.cand_tag}-exp-{args.tag}"
        mri = prepare(head, cv, None)
        (mri / "transforms" / "talairach.m3z").unlink(missing_ok=True)
        env = official_env(args.threads, mri.parent)
        env["PATH"] = "/usr/bin:/bin"
        cmd = [*shlex.split(args.candidate), *extra, *(a for a in fill(ARGS) if a not in drop)]
        p = subprocess.run(cmd, cwd=mri, env=env, capture_output=True, text=True, timeout=6 * 3600)
        (mri.parent / "register.log").write_text(p.stdout + p.stderr)
        (mri.parent / "CANDIDATE.txt").write_text(
            f"command {args.candidate}\nthreads {args.threads}\nextra {' '.join(extra)}\nwithout "
            f"{' '.join(drop)}\nexit {p.returncode}\n"
        )
        f = init_rms((d / "register.log").read_text(errors="replace").splitlines())
        c = init_rms((p.stdout + p.stderr).splitlines())
        print(f"candidate {args.cand_tag}: exit {p.returncode}; init RMS, FreeSurfer / candidate / "
              "relative difference:")  # fmt: skip
        for i in range(max(len(f), len(c))):
            fv = f[i] if i < len(f) else float("nan")
            cv_ = c[i] if i < len(c) else float("nan")
            print(f"  {i + 1}: {fv:g} / {cv_:g} / {abs(cv_ - fv) / fv:.2e}")
    if args.no_label:
        return 0
    lr = label(head, morph, d / "label")
    print(f"labels: exit {lr['status']} ({'served' if lr['served'] else 'run'})")
    m = variant_measures(head, variant)
    if m is None:
        return 1
    b = None
    if BAND_FILE.is_file():
        b = json.loads(BAND_FILE.read_text())["heads"].get(head, {}).get("band")
    for line in judge(m, b, judged_structures(head)):
        print("  " + line)
    mine = (d / "register.log").read_text(errors="replace").splitlines()
    for line in log_summary(recorded_log(head)):
        print("  recorded: " + line)
    for line in log_summary(mine):
        print(f"  {variant}: " + line)
    print("  line forms: " + compare_forms(log_forms(recorded_log(head)), log_forms(mine))[1][0])
    return 0


def speed(args: argparse.Namespace) -> int:
    """FreeSurfer and the candidate in turns (FreeSurfer, candidate, FreeSurfer, ...) at each
    thread count; FreeSurfer's timing runs are never served from the cache."""
    rows = []
    for head in args.heads.split(","):
        for threads in (int(t) for t in args.threads.split(",")):
            times: dict[str, list[float]] = {"freesurfer": [], "candidate": []}
            for _ in range(args.repeats):
                mri = prepare(head, f"speed-fs-{threads}", None)
                (mri / "transforms" / "talairach.m3z").unlink(missing_ok=True)
                t0 = time.monotonic()
                done = oracle_cache.run(
                    ["mri_ca_register", *fill(ARGS)], env=official_env(threads, mri.parent),
                    cwd=mri, outputs=[mri],
                    policy=oracle_cache.Policy(threads=threads, family="freesurfer",
                                               never="a timing run"),
                    timeout=12 * 3600, runner="fs-ca-register-speed", inputs=xfm_input(head),
                )  # fmt: skip
                times["freesurfer"].append(time.monotonic() - t0)
                mri = prepare(head, f"speed-cand-{threads}", None)
                env = official_env(threads, mri.parent)
                env["PATH"] = "/usr/bin:/bin"
                t0 = time.monotonic()
                p = subprocess.run([*shlex.split(args.candidate), *fill(ARGS)], cwd=mri, env=env,
                                   capture_output=True, timeout=12 * 3600)  # fmt: skip
                times["candidate"].append(time.monotonic() - t0)
                if done.returncode or p.returncode:
                    print(f"{head} {threads}: exit {done.returncode} / {p.returncode}")
            med = {k: float(np.median(v)) for k, v in times.items()}
            rows.append((head, threads, med, times))
            print(f"{head} threads {threads}: FreeSurfer {med['freesurfer']:.1f} s, candidate "
                  f"{med['candidate']:.1f} s (medians of {args.repeats})", flush=True)  # fmt: skip
    return 0


def cli_cases(d: Path) -> list[tuple[str, list[str]]]:
    """Short command lines (no registration runs): the help, the options' parsing, the failures."""
    atlas = str(fs_home() / "average" / ATLAS)
    ras = d / "ras2ras.lta"
    ras.write_text(
        "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0 0.0 0.0\n"
        "sigma     = 1.0\n1 4 4\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n"
    )
    out = "out.m3z"
    ins = []
    for i in range(21):
        ins += ["-INSERT", "17", "60", str(i), "1", "1", "1"]
    ris = []
    for _ in range(101):
        ris += ["-ri", "none.txt"]
    return [
        ("no-arguments", []),
        ("help-letter", ["-help"]),
        ("usage-letter", ["-u"]),
        ("question", ["-?"]),
        ("double-dash-help", ["--help"]),
        ("unknown", ["-qqq"]),
        ("version", ["--version"]),
        ("letter-of-unknown", ["-nonsense", "3"]),
        ("dt-missing", ["-dt"]),
        ("mask-missing", ["-mask"]),
        ("t-missing", ["-T"]),
        ("l-one-argument", ["-L", "a.m3z"]),
        ("t-unreadable", ["-T", "missing.lta", "norm.mgz", atlas, out]),
        ("t-ras2ras", ["-T", "ras2ras.lta", "norm.mgz", atlas, out]),
        ("input-missing", ["missing.mgz", atlas, out]),
        ("mask-unreadable", ["-mask", "missing.mgz", "norm.mgz", atlas, out]),
        ("atlas-missing", ["norm.mgz", "missing.gca", out]),
        ("two-inputs", ["norm.mgz", "norm.mgz", atlas, out]),
        ("insert-21", ins),
        ("ri-101", ris),
        ("invert-missing", ["-invert-and-save", "missing.m3z", "inv.m3z"]),
        (
            "options-only",
            [
                "-dt",
                "0.1",
                "-tol",
                "0.5",
                "-levels",
                "2",
                "-n",
                "3",
                "-a",
                "16",
                "-k",
                "10",
                "-m",
                "0.5",
                "-smooth",
                "1",
                "-ll",
                "0.3",
                "-label",
                "0",
                "-ldist",
                "5",
                "-j",
                "2",
                "-s",
                "1",
                "-regularize",
                "0.2",
                "-regularize_mean",
                "0.3",
                "-align-after",
                "-nobigventricles",
            ],
        ),
    ]


def cli(args: argparse.Namespace) -> int:
    """The command-line cases of ``cli_cases``: FreeSurfer's status and output, and a candidate's beside them."""
    d = ws() / "oracles" / "inputs" / "fs-ca-register" / "cli"
    d.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(subject_mri(args.head) / "norm.mgz", d / "norm.mgz")
    cases = cli_cases(d)
    differ = 0
    for name, argv in cases:
        if args.only and name not in args.only.split(","):
            continue
        for f in ("out.m3z", "inv.m3z", "talairach.label_intensities.txt"):
            (d / f).unlink(missing_ok=True)
        refuse(argv)
        done = oracle_cache.run(
            ["mri_ca_register", *argv],
            env=official_env(1, d),
            cwd=d,
            outputs=[d],
            policy=oracle_cache.Policy(
                threads=1, family="freesurfer", formats="freesurfer", volatile=VOLATILE
            ),
            timeout=600,
            runner="fs-ca-register-cli",
        )
        fs = (done.returncode, done.stdout, done.stderr)
        line = f"{name}: FreeSurfer status {fs[0]}, {len(fs[1].splitlines())} + {len(fs[2].splitlines())} lines"
        if args.candidate:
            env = official_env(1, d)
            env["PATH"] = "/usr/bin:/bin"
            p = subprocess.run(
                [*shlex.split(args.candidate), *argv],
                cwd=d,
                env=env,
                capture_output=True,
                text=True,
                timeout=600,
            )
            same = (p.returncode, p.stdout, p.stderr) == fs
            differ += not same
            line += f"; candidate status {p.returncode}, {'same' if same else 'DIFFERENT'}"
        print(line)
        if args.show:
            for stream, text in (("out", fs[1]), ("err", fs[2])):
                for t in text.splitlines()[: args.show]:
                    print(f"    {stream}| {t[:160]}")
    if args.candidate:
        print(f"{differ} cases differ")
    return 1 if differ else 0


#: A number inside a line (not one glued to a word such as ``level1``).
NUMBER = re.compile(r"(?<![A-Za-z_])[-+]?(?:\d+\.\d*|\.\d+|\d+)(?:[eE][-+]?\d+)?|\b(?:nan|inf)\b")
#: The unfolding's lines, whose count depends on the descent (the spec's standard-output section).
UNFOLD_FORMS = ("iter <n>, gcam->neg = <n>", "after <n> iterations, nbhd size=<n>, neg = <n>")
#: The line the program prints on standard error.
STDERR_FORM = "label assignment complete, <n> changed (<n>%)"


def line_form(line: str) -> str:
    line = re.sub(r"'[^']*" + re.escape(ATLAS) + "'", "'<atlas>'", line.rstrip())
    return NUMBER.sub("<n>", line)


def recorded_log(head: str, stream: str = "classic-1thread") -> list[str]:
    """FreeSurfer's own output in the recorded recon-all log (the reference morph's run; ``stream``
    ``classic``: recon-all's four-thread run of the same head)."""
    log = (ws() / "oracles" / "freesurfer-8.2.0" / "runs" / f"{head}-{stream}" / "subjects" / HEADS[head]
           / "scripts" / "recon-all.log")  # fmt: skip
    lines = log.read_text(errors="replace").splitlines()
    start = next(i for i, s in enumerate(lines) if s.lstrip().startswith("mri_ca_register -nobig"))
    tail = "FSRUNTIME@ mri_ca_register"
    end = next(i for i in range(start, len(lines)) if lines[i].startswith(tail))
    return lines[start + 1 : end + 1]


def log_forms(lines: list[str]) -> dict:
    """A run's output as the spec compares it: the line forms in order, without the unfolding lines
    and the standard-error lines (counted instead), and the renormalisation's block as its first
    and last lines plus the labels it fitted and the rejection lines."""
    out: dict = {"forms": [], "unfold": 0, "stderr": 0, "fits": [], "rejects": []}
    block = False
    for s in lines:
        f = line_form(s)
        if not out["forms"] and not f:
            continue
        if f == STDERR_FORM:
            out["stderr"] += 1
        elif f in UNFOLD_FORMS:
            out["unfold"] += 1
        elif s.startswith("renormalizing by structure alignment"):
            block = True
            out["forms"].append(f)
        elif block and s.startswith("GCAmapRenormalizeWithAlignment() took"):
            block = False
            out["forms"].append(f)
        elif block:
            m = re.match(r"^(\S+) \((\d+)\): linear fit = .*overlap=", s)
            if m:
                out["fits"].append(int(m.group(2)))
            elif "rejecting" in s:
                out["rejects"].append(f)
        else:
            out["forms"].append(f)
    # Every step of a descent prints an empty line: their count follows the descent, so the empty
    # lines are left out of the forms and their total is reported on its own.
    out["blank"] = out["forms"].count("")
    out["forms"] = [f for f in out["forms"] if f]
    return out


def compare_forms(ref: dict, o: dict, show: int = 0) -> tuple[bool, list[str]]:
    """One run's line forms against the reference's: whether they differ, and the report."""
    import difflib

    sm = difflib.SequenceMatcher(a=ref["forms"], b=o["forms"], autojunk=False)
    ops = [op for op in sm.get_opcodes() if op[0] != "equal"]
    lines = [f"{len(o['forms'])} forms ({len(ref['forms'])}), "
             f"{'same order' if not ops else str(len(ops)) + ' differences'}; empty lines "
             f"{o['blank']} ({ref['blank']}); unfolding lines "
             f"{o['unfold']} ({ref['unfold']}); standard error {o['stderr']} ({ref['stderr']}); "
             f"fitted labels {len(o['fits'])} ({len(ref['fits'])}), only here "
             f"{sorted(set(o['fits']) - set(ref['fits']))}, only there "
             f"{sorted(set(ref['fits']) - set(o['fits']))}; rejections {len(o['rejects'])} "
             f"({len(ref['rejects'])})"]  # fmt: skip
    for tag, i1, i2, j1, j2 in ops[:show]:
        lines.append(f"  {tag}: {ref['forms'][i1:i2][:3]} -> {o['forms'][j1:j2][:3]}")
    return bool(ops), lines


def forms(args: argparse.Namespace) -> int:
    """The line forms of runs against the recorded run's (or another run's), the spec's section on
    standard output: equal forms in order apart from the counted lines and the renormalisation's
    fitted labels."""

    def read(variant: str) -> list[str]:
        if variant == "recorded":
            return recorded_log(args.head)
        return (work(args.head, variant) / "register.log").read_text(errors="replace").splitlines()

    ref = log_forms(read(args.against))
    variants = args.variants.split(",") if args.variants else sorted(
        p.name for p in (work(args.head, "ref").parent).iterdir()
        if (p / "register.log").is_file())  # fmt: skip
    bad = 0
    for v in variants:
        differ, lines = compare_forms(ref, log_forms(read(v)), args.show)
        bad += differ
        print(f"{args.head} {v} against {args.against}: {lines[0]}")
        for line in lines[1:]:
            print(line)
    return 1 if bad else 0


#: Lines a step may print besides its empty line (the unfolding, the fold descent, a failed unfolding).
STEP_LINES = ("iter ", "after ", "starting rms=", "neg @ (", "---------- unfolding failed")


def log_descents(lines: list[str]) -> list[dict]:
    """Each descent of a run's output (the spec's descent section): its registration (1 to 4), its
    level and sub-level, its initial RMS and its step count. Every step but the one that ends the
    descent prints an empty line (the spec's standard-output section), so the count is the empty
    lines after the initial RMS, up to the next other line, plus one (500 empty lines: the limit of
    500 steps, each printed); the empty line that opens the next sub-level's ``#GCAMreg#`` line is
    not a step's."""
    out: list[dict] = []
    reg, lev = 0, ("?", "?")
    i = 0
    while i < len(lines):
        s = lines[i]
        if s.startswith("Starting GCAMregister()"):
            reg += 1
        m = re.match(r"^#GCAMreg# pass \d+ level1 (\d+) level2 (\d+)", s)
        if m:
            lev = (m.group(1), m.group(2))
        if s.startswith("GCAMRegisterLevel(): init RMS"):
            blank, j = 0, i + 1
            while j < len(lines) and (not lines[j].strip() or lines[j].startswith(STEP_LINES)):
                blank += not lines[j].strip()
                j += 1
            if j < len(lines) and lines[j].startswith("#GCAMreg#") and blank:
                blank -= 1
            steps = blank if blank >= 500 else blank + 1
            end = line_form(lines[j]) if j < len(lines) else "<end of output>"
            out.append(
                {"reg": reg, "level": lev, "init": s.split()[-1], "steps": steps, "next": end}
            )
            i = j
            continue
        i += 1
    return out


def steps(args: argparse.Namespace) -> int:
    """FreeSurfer's step count per descent on one head (the recorded run and the perturbed and
    threaded runs of the band), and a candidate's beside them (its ``register.log`` or any file
    holding its standard output): where a candidate's descents end earlier or later than
    FreeSurfer's own spread."""

    def read(variant: str) -> list[str]:
        if variant == "recorded":
            return recorded_log(args.head)
        return (work(args.head, variant) / "register.log").read_text(errors="replace").splitlines()

    found = sorted(  # FreeSurfer's own band runs only (recon-all's arguments)
        p.name for p in work(args.head, "ref").parent.iterdir()
        if (p / "register.log").is_file() and p.name in (*REALISATIONS[1:], "t8"))  # fmt: skip
    names = args.variants.split(",") if args.variants else ["recorded", *found]
    runs_ = {v: log_descents(read(v)) for v in names}
    cand = None
    if args.log:
        path = Path(args.log)
        if not path.is_file():
            path = work(args.head, args.log) / "register.log"
        cand = log_descents(path.read_text(errors="replace").splitlines())
    ref = runs_[names[0]]
    print(f"{args.head}: {len(ref)} descents in {names[0]}; columns: {', '.join(names)}"
          + ("; candidate" if cand is not None else ""))  # fmt: skip
    outside = 0
    for k, d in enumerate(ref):
        counts = [r[k]["steps"] if k < len(r) else None for r in runs_.values()]
        known = [c for c in counts if c is not None]
        line = (f"{k + 1:2d} reg {d['reg']} level {d['level'][0]}.{d['level'][1]} "
                f"init {d['init']}: {' '.join('-' if c is None else str(c) for c in counts)}")  # fmt: skip
        if cand is not None:
            c = cand[k] if k < len(cand) else None
            mark = ""
            if c is None:
                mark = " (missing)"
            elif known and not min(known) <= c["steps"] <= max(known):
                mark = " OUTSIDE"
                outside += 1
            line += f" | candidate {'-' if c is None else c['steps']}" + (
                f" init {c['init']}" if c is not None else "") + mark  # fmt: skip
        print(line)
    totals = [sum(d["steps"] for d in r) for r in runs_.values()]
    print("totals: " + " ".join(str(t) for t in totals)
          + (f" | candidate {sum(d['steps'] for d in cand)}, {outside} descents outside FreeSurfer's"
             " range" if cand is not None else ""))  # fmt: skip
    return 0


# ---------------------------------------------------------------- the first steps

#: The first steps (the spec's §6.3 item 9, the user's decision of 2026-12-17): runs with one level
#: and ``k`` steps per descent (``-levels 1 -N k`` before recon-all's arguments) on a head's recorded
#: inputs; each registration's ``init RMS`` line then holds the energy after the previous
#: registration's first ``k`` steps. The judged run: ``k`` = 1 (``first-steps --ks`` shows others: ``k``
#: = 2 moves by up to 8.9e-5 in FreeSurfer's own runs when the affine's last digit changes, the spec's
#: §6.4, so it is shown, never judged).
FIRST_KS = (1,)
#: The largest relative difference allowed between a candidate's value and FreeSurfer's (about four
#: significant digits, the user's words): FreeSurfer's own value after the first step moves by up to
#: 1.12e-4 when the affine's last digit changes (ds004173-sub-603309, six realisations: the step search
#: lands on one of three nearly equal steps; the spec's §6.4), so the tolerance is 3e-4, at least twice
#: FreeSurfer's own largest movement.
FIRST_TOL = 3e-4
#: The values judged: a run's first two ``init RMS`` lines, registration 1's start and the energy after
#: its first step (with the renormalised atlas); the later lines (after registrations 2 and 3's first
#: steps) move by up to 1.6e-4 in FreeSurfer's own runs when the affine's last digit changes (the
#: spec's §6.4): printed, not judged.
FIRST_JUDGED = 2
INIT_RMS = "GCAMRegisterLevel(): init RMS"


def first_extra(k: int) -> tuple[str, ...]:
    return ("-levels", "1", "-N", str(k))


def init_rms(lines: list[str]) -> list[float]:
    """The values of a run's ``init RMS`` lines, in order."""
    return [float(s.split()[-1]) for s in lines if s.startswith(INIT_RMS)]


def fs_first_variant(k: int, affine_seed: int | None = None, threads: int = 1) -> str:
    """FreeSurfer's first-steps run: ``fs-first-n<k>`` (one thread, the recorded inputs),
    ``-a<seed>`` with the affine's last digit changed, ``-t<n>`` at ``n`` threads."""
    v = f"fs-first-n{k}"
    if affine_seed is not None:
        v += f"-a{affine_seed}"
    return v if threads == 1 else f"{v}-t{threads}"


def cand_first_variant(tag: str, k: int) -> str:
    return f"cand-{tag}-first-n{k}"


def first_values(head: str, variant: str) -> list[float] | None:
    """A first-steps run's ``init RMS`` values (none when the run is missing or printed none)."""
    p = work(head, variant) / "register.log"
    if not p.is_file():
        return None
    return init_rms(p.read_text(errors="replace").splitlines()) or None


def rel_diff(a: list[float], b: list[float]) -> float:
    """The largest relative difference of ``a`` from ``b`` (the same count of values)."""
    return max(abs(x - y) / abs(y) for x, y in zip(a, b, strict=True))


def first_judge(
    head: str, tag: str | None, show: tuple[int, ...] = ()
) -> tuple[bool | None, list[str]]:
    """The first-steps check on one head (the spec's §6.3 item 9): for each ``k`` of ``FIRST_KS``
    the candidate's ``init RMS`` values against FreeSurfer's (the same count, the first
    ``FIRST_JUDGED`` each within ``FIRST_TOL`` of FreeSurfer's, relative); the runs of ``show`` (other
    ``k``) printed the same way, never judged. ``tag`` None: FreeSurfer's own runs against themselves
    (the self-check). None when a judged run is missing."""
    lines, ok, missing = [], True, []
    for k in (*FIRST_KS, *(k for k in show if k not in FIRST_KS)):
        judged = k in FIRST_KS
        f = first_values(head, fs_first_variant(k))
        c = f if tag is None else first_values(head, cand_first_variant(tag, k))
        if f is None or c is None:
            if judged:
                missing.append(f"FreeSurfer's {fs_first_variant(k)}" if f is None
                               else cand_first_variant(tag or "", k))  # fmt: skip
            continue
        if len(c) != len(f):
            ok &= not judged
            lines.append(
                f"first steps -N {k}: {len(c)} values against FreeSurfer's {len(f)}: DIFFER"
            )
            continue
        d = rel_diff(c[:FIRST_JUDGED], f[:FIRST_JUDGED])
        later = rel_diff(c[FIRST_JUDGED:], f[FIRST_JUDGED:]) if len(f) > FIRST_JUDGED else 0.0
        if not judged:
            lines.append(f"first steps -N {k} (shown, not judged): FreeSurfer "
                         f"{' '.join(f'{x:g}' for x in f)}; "
                         f"{'itself' if tag is None else 'candidate ' + ' '.join(f'{x:g}' for x in c)}; "
                         f"the first {FIRST_JUDGED}: {d:.2e}; the later ones {later:.2e}")  # fmt: skip
            continue
        ok &= d <= FIRST_TOL
        lines.append(f"first steps -N {k}: FreeSurfer {' '.join(f'{x:g}' for x in f)}; "
                     f"{'itself' if tag is None else 'candidate ' + ' '.join(f'{x:g}' for x in c)}; "
                     f"the first {FIRST_JUDGED}: largest relative difference {d:.2e} (limit "
                     f"{FIRST_TOL:.0e}) {'ok' if d <= FIRST_TOL else 'OUTSIDE'}; the later ones (not "
                     f"judged) {later:.2e}")  # fmt: skip
    if missing:
        lines.append(f"first steps: none, missing {', '.join(missing)}")
        return None, lines
    return ok, lines


def run_candidate_first(head: str, tag: str, k: int, command: str, threads: int) -> None:
    """The candidate's first-steps run on a head's recorded inputs (``-levels 1 -N k`` after its own
    options, then recon-all's arguments), in ``cand-<tag>-first-n<k>/mri/``; no labels."""
    variant = cand_first_variant(tag, k)
    mri = prepare(head, variant, None)
    (mri / "transforms" / "talairach.m3z").unlink(missing_ok=True)
    env = official_env(threads, mri.parent)
    env["PATH"] = "/usr/bin:/bin"
    t0 = time.monotonic()
    p = subprocess.run([*shlex.split(command), *first_extra(k), *fill(ARGS)], cwd=mri, env=env,
                       capture_output=True, text=True, timeout=3 * 3600)  # fmt: skip
    (mri.parent / "register.log").write_text(p.stdout + p.stderr)
    (mri.parent / "CANDIDATE.txt").write_text(
        f"command {command}\nthreads {threads}\nextra {' '.join(first_extra(k))}\nexit "
        f"{p.returncode}\nseconds {time.monotonic() - t0:.1f}\n"
    )
    print(f"{head} {variant}: candidate exit {p.returncode}", flush=True)


def first_steps(args: argparse.Namespace) -> int:
    """The first-steps check (the spec's §6.3 item 9): FreeSurfer's runs with ``-levels 1 -N k``
    (``--fs``: made where missing, through the cache, at each of ``--fs-threads``; with
    ``--affine-seeds`` also on the affine's last-digit realisations, its own sensitivity), the
    recorded full runs' ``init RMS`` lines at one, four and eight threads, and a candidate's runs
    (``--candidate``: made where missing) judged against FreeSurfer's."""
    heads_ = args.heads.split(",") if args.heads else list(HEADS)
    seeds = [int(s) for s in args.affine_seeds.split(",")] if args.affine_seeds else []
    fs_threads = [int(t) for t in args.fs_threads.split(",")]
    ks = tuple(int(k) for k in args.ks.split(","))
    passed = judged = 0
    for head in heads_:
        print(f"{head}:", flush=True)
        one = init_rms(recorded_log(head))
        four = init_rms(recorded_log(head, "classic"))
        t8 = first_values(head, "t8")
        print(f"  full runs: {len(one)} init RMS lines at one thread; at four threads (recon-all's "
              f"run) {'the same' if four == one else 'DIFFERENT'}"
              + ("" if t8 is None else f"; at eight threads {'the same' if t8 == one else 'DIFFERENT'}"))  # fmt: skip
        for k in ks:
            for aseed in [None, *seeds]:
                for t in fs_threads if aseed is None else [1]:
                    v = fs_first_variant(k, aseed, t)
                    if args.fs and first_values(head, v) is None:
                        r = register(head, v, t, None, first_extra(k), affine_seed=aseed)
                        print(f"  {v}: exit {r['status']} ({'served' if r['served'] else 'run'}, "
                              f"{r['seconds']} s)", flush=True)  # fmt: skip
            base = first_values(head, fs_first_variant(k))
            if base is None:
                continue
            for aseed in [None, *seeds]:
                for t in fs_threads if aseed is None else [1]:
                    v = fs_first_variant(k, aseed, t)
                    x = first_values(head, v)
                    if x is None:
                        print(f"  {v}: missing")
                    elif v == fs_first_variant(k):
                        print(f"  {v}: {' '.join(f'{y:g}' for y in x)}")
                    elif len(x) != len(base):
                        print(f"  {v}: {len(x)} values against {len(base)}")
                    else:
                        print(f"  {v}: {' '.join(f'{y:g}' for y in x)}; largest relative "
                              f"difference from {fs_first_variant(k)} {rel_diff(x, base):.2e}; per "
                              "value " + " ".join(f"{abs(a - b) / abs(b):.1e}" for a, b in
                                                  zip(x, base, strict=True)))  # fmt: skip
        if args.candidate:
            for k in sorted({*FIRST_KS, *ks}):
                if first_values(head, cand_first_variant(args.tag, k)) is None:
                    run_candidate_first(head, args.tag, k, args.candidate, args.threads)
        if args.candidate or args.judge:
            ok, lines = first_judge(head, args.tag, ks)
            for line in lines:
                print("  " + line)
            if ok is not None:
                judged += 1
                passed += ok
    if args.candidate or args.judge:
        print(
            f"first steps: {passed} of {judged} heads within {FIRST_TOL:.0e} ({len(heads_)} asked)"
        )
    return 0


def heads(_args: argparse.Namespace) -> int:
    for head in HEADS:
        mri = subject_mri(head)
        have = [n for n in ("norm.mgz", "brainmask.mgz", "transforms/talairach.lta",
                            "transforms/talairach.m3z", "aseg.auto_noCCseg.mgz",
                            "talairach.label_intensities.txt") if (mri / n).is_file()]  # fmt: skip
        print(f"{head}: {len(have)} of 6 files")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("heads")
    r = sub.add_parser("runs")
    r.add_argument("--heads", required=True)
    r.add_argument("--seeds", default="")
    r.add_argument("--threads", type=int, default=4)
    r.add_argument("--t8", default="")
    r.add_argument("--affine-seeds", default="")
    r.add_argument("--budget", type=int, default=8)
    r.add_argument("--log", default="")
    j = sub.add_parser("job")
    j.add_argument("--head", required=True)
    j.add_argument("--variant", required=True)
    j.add_argument("--kind", choices=("register", "label"), required=True)
    j.add_argument("--threads", type=int, default=1)
    j.add_argument("--again", action="store_true")
    j.add_argument("--labeller", default="", help=LABELLER_HELP)
    b = sub.add_parser("band")
    b.add_argument("--write", action="store_true")
    c = sub.add_parser("candidate")
    c.add_argument("--head", required=True)
    c.add_argument("--candidate", required=True)
    c.add_argument("--threads", type=int, default=1)
    c.add_argument("--tag", default="1")
    c.add_argument("--realisation", default="recorded", choices=REALISATIONS)
    c.add_argument("--json", default="")
    c.add_argument("--labeller", default="", help=LABELLER_HELP)
    tr = sub.add_parser("trial")
    tr.add_argument("--heads", default="")
    tr.add_argument("--tag", default="1")
    tr.add_argument("--candidate", default="")
    tr.add_argument("--threads", type=int, default=1)
    tr.add_argument("--freesurfer", action="store_true")
    tr.add_argument("--observe", action="store_true")
    tr.add_argument("--json", default="")
    s = sub.add_parser("speed")
    s.add_argument("--heads", required=True)
    s.add_argument("--candidate", required=True)
    s.add_argument("--threads", default="1,4,8")
    s.add_argument("--repeats", type=int, default=3)
    k = sub.add_parser("cli")
    k.add_argument("--head", default="ds000005-sub-01")
    k.add_argument("--candidate", default="")
    k.add_argument("--only", default="")
    k.add_argument("--show", type=int, default=0)
    f = sub.add_parser("forms")
    f.add_argument("--head", default="ds000005-sub-01")
    f.add_argument("--variants", default="")
    f.add_argument("--against", default="recorded")
    f.add_argument("--show", type=int, default=3)
    st = sub.add_parser("steps")
    st.add_argument("--head", default="ds000005-sub-01")
    st.add_argument("--variants", default="")
    st.add_argument("--log", default="")
    x = sub.add_parser("experiment")
    x.add_argument("--head", required=True)
    x.add_argument("--tag", required=True)
    x.add_argument("--extra", required=True)
    x.add_argument("--threads", type=int, default=8)
    x.add_argument("--without", default="")
    x.add_argument("--no-label", action="store_true")
    x.add_argument("--candidate", default="")
    x.add_argument("--cand-tag", default="1")
    fi = sub.add_parser("first-steps")
    fi.add_argument("--heads", default="")
    fi.add_argument("--fs", action="store_true")
    fi.add_argument("--fs-threads", default="1")
    fi.add_argument("--affine-seeds", default="")
    fi.add_argument("--ks", default="1,2")
    fi.add_argument("--candidate", default="")
    fi.add_argument("--tag", default="1")
    fi.add_argument("--threads", type=int, default=1)
    fi.add_argument("--judge", action="store_true")
    a = ap.parse_args()
    return {"heads": heads, "runs": runs, "job": job, "band": band, "candidate": candidate,
            "speed": speed, "cli": cli, "forms": forms, "steps": steps,
            "experiment": experiment, "trial": trial, "first-steps": first_steps}[a.cmd](a)  # fmt: skip


if __name__ == "__main__":
    raise SystemExit(main())
