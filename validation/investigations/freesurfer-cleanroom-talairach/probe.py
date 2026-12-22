#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Black-box probes of FreeSurfer 8.2.0's Talairach step for the clean room's behaviour spec.

``talairach_avi`` (recon-all's classic stream, step "Talairach") and the programs a run shows it
starting are RUN here, never opened: their help, their outputs and messages on the recorded heads'
volumes and on synthetic volumes, their exit statuses, their time and whether two runs give the
same bits. Every run goes through the oracle-output cache (``oracle_cache.run``, family
``freesurfer``) inside the caller's memory box. Results are written under ``results/`` with the
workspace, the home folder, the user and the machine replaced by placeholders.

Subcommands (``python -P probe.py <cmd> --help``):

``help``      every program's usage text (no arguments, ``--help``, ``-h``) and exit status
``trace``     one run under ``strace -f -e trace=execve,openat``: the programs it starts and the
              data files it opens
``heads``     ``talairach_avi`` on the six recorded heads' ``orig_nu.mgz`` (and perturbed copies)
``recorded``  the recorded transforms of the classic, classic 1-thread and v8 runs side by side
``cases``     failure and synthetic cases (missing or unreadable input, odd sizes, orientations,
              data types, frames)
``spread``    FreeSurfer's own spread from the runs above: the measures of the proposed rule
"""

from __future__ import annotations

import argparse
import getpass
import gzip
import hashlib
import json
import re
import resource
import shutil
import socket
import struct
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

#: The recorded heads (dataset and subject) and their subject names.
HEADS = {
    "ds000005-sub-01": "sub-01",
    "ds000228-sub-pixar008": "sub-pixar008",
    "ds002422-sub-02": "sub-02",
    "ds004173-sub-603309": "sub-603309",
    "ds005003-sub-RS001": "sub-RS001",
    "ds005454-sub-16": "sub-16",
}
#: The recordings of each head: recon-all's classic stream at 4 and at 1 thread, and the v8 stream.
RECORDINGS = ("classic-1thread", "classic", "v8")
#: The programs a run of ``talairach_avi`` starts (the trace's list) and recon-all's next steps.
PROGRAMS = (
    "talairach_avi",
    "mpr2mni305",
    "analyzeto4dfp",
    "ifh2hdr",
    "gauss_4dfp",
    "imgreg_4dfp",
    "compute_vox2vox",
    "avi2talxfm",
    "talairach_afd",
    "tal_QC_AZS",
)
#: The atlas files a run reads (the trace's list), keyed by content as inputs.
ATLAS_FILES = (
    "711-2C_as_mni_average_305.4dfp.img",
    "711-2C_as_mni_average_305.4dfp.ifh",
    "711-2C_as_mni_average_305.4dfp.hdr",
    "711-2B_as_mni_average_305_mask.4dfp.img",
    "711-2B_as_mni_average_305_mask.4dfp.ifh",
    "711-2B_as_mni_average_305_mask.4dfp.hdr",
    "mni305.cor.mgz",
)
#: What the programs print that changes from run to run (the clock, the machine, process numbers).
VOLATILE = (
    r"\w{3} \w{3} [ \d]\d \d\d:\d\d:\d\d \d{4}",
    r"\w+ \d+ \w+ \d{4} \d\d:\d\d:\d\d \w+",
    r"(Started|Ended) +at .*",
    r"Linux \S+ .*GNU/Linux",
    r"tmp\.\S+\.\d+",
)
RESULTS = HERE / "results"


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


def work() -> Path:
    return ws() / "oracles" / "inputs" / "fs-talairach-cleanroom"


def subject_mri(head: str, recording: str = "classic-1thread") -> Path:
    return (ws() / "oracles" / "freesurfer-8.2.0" / "runs" / f"{head}-{recording}" / "subjects"
            / HEADS[head] / "mri")  # fmt: skip


def official_env(threads: int, home: Path) -> dict[str, str]:
    env = {"PATH": f"{fs_home() / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": str(threads), "FS_OMP_NUM_THREADS": str(threads),
           "HOME": str(home), "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.upper().startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting would print the licence file")
    return env


def scrub(text: str) -> str:
    """``text`` with the package, the workspace, the home folder, the user and the machine replaced
    by placeholders (the public repository holds no account or machine names)."""
    for value, mark in (
        (str(fs_home()), "$FREESURFER_HOME"),
        (str(work()), "<work>"),
        (str(ws()), "<workspace>"),
        (str(Path.home()), "<home>"),
        (socket.gethostname(), "<host>"),
        (getpass.getuser(), "<user>"),
    ):
        text = text.replace(value, mark)
    return text


def atlas_inputs() -> list[Path]:
    return [fs_home() / "average" / name for name in ATLAS_FILES]


def run(
    argv: list[str],
    cwd: Path,
    runner: str,
    *,
    threads: int = 1,
    inputs: list[Path] | None = None,
    outputs: list[Path] | None = None,
    never: str = "",
    timeout: float = 1800,
    env_extra: dict[str, str] | None = None,
) -> oracle_cache.Completed:
    env = official_env(threads, cwd)
    env.update(env_extra or {})
    policy = oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=VOLATILE, never=never
    )
    return oracle_cache.run(
        argv,
        env=env,
        cwd=cwd,
        outputs=outputs if outputs is not None else [cwd],
        policy=policy,
        timeout=timeout,
        runner=runner,
        inputs=inputs if inputs is not None else atlas_inputs(),
    )


def save(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(scrub(text))


def report(done: oracle_cache.Completed) -> str:
    return (f"exit {done.returncode}\n--- standard output\n{done.text('stdout')}"
            f"--- standard error\n{done.text('stderr')}")  # fmt: skip


# ---------------------------------------------------------------- files


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def unzip(path: Path) -> bytes:
    with gzip.open(path) as fh:
        return fh.read()


def read_mgz(path: Path) -> tuple[np.ndarray, np.ndarray, bytes]:
    """An MGH/MGZ volume: its voxels as ``[x, y, z]`` (first frame), its vox2ras matrix and the
    whole file's bytes (uncompressed). The layout: FreeSurfer's public MGH format page."""
    raw = unzip(path) if path.suffix == ".mgz" else path.read_bytes()
    _v, w, h, d, _f, kind, _dof = struct.unpack(">7i", raw[0:28])
    (good,) = struct.unpack(">h", raw[28:30])
    sizes = np.array(struct.unpack(">3f", raw[30:42]), dtype=np.float64)
    mdc = np.array(struct.unpack(">9f", raw[42:78]), dtype=np.float64).reshape(3, 3).T
    c = np.array(struct.unpack(">3f", raw[78:90]), dtype=np.float64)
    dtype = {0: ">u1", 1: ">i4", 3: ">f4", 4: ">i2", 10: ">u2"}[kind]
    n = w * h * d
    data = np.frombuffer(raw, dtype=dtype, count=n, offset=284).reshape(d, h, w).transpose(2, 1, 0)
    m = mdc * sizes
    centre = np.array([w, h, d], dtype=np.float64) / 2.0
    vox2ras = np.eye(4)
    vox2ras[:3, :3] = m
    vox2ras[:3, 3] = c - m @ centre
    if not good:
        vox2ras = np.diag([-1.0, 1.0, 1.0, 1.0]) @ vox2ras  # never met here
    return data, vox2ras, raw


def write_mgz(dst: Path, raw: bytes) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(gzip.compress(bytes(raw), compresslevel=6, mtime=0))


def perturb_mgz(src: Path, dst: Path, seed: int) -> int:
    """``src`` (one frame of bytes) with every nonzero voxel moved by +1 with probability 1/8 and by
    -1 with probability 1/8 (kept within 1 to 255), everything else unchanged; written to ``dst``
    (the same design as the mri_ca_register trial's band). The count of voxels changed."""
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
    write_mgz(dst, bytes(raw))
    return int((new != v).sum())


def read_xfm(path: Path) -> np.ndarray:
    """The 3 x 4 linear transform of an MNI ``.xfm`` file (MINC's text format), as 4 x 4."""
    text = path.read_text()
    tail = text.split("Linear_Transform", 1)[1].split("=", 1)[1]
    vals = [float(x) for x in tail.replace(";", " ").split()[:12]]
    m = np.eye(4)
    m[:3, :] = np.array(vals).reshape(3, 4)
    return m


def read_vox2vox(path: Path) -> np.ndarray:
    rows = [r for r in path.read_text().splitlines() if r.strip() and not r.startswith("#")]
    return np.array([[float(x) for x in r.split()] for r in rows[:4]])


# ---------------------------------------------------------------- help


def cmd_help(args: argparse.Namespace) -> int:
    """Every program's usage text with no arguments, ``--help`` and ``-h``."""
    n = 0
    for prog in args.programs or PROGRAMS:
        for tag, extra in (("noargs", []), ("help", ["--help"]), ("h", ["-h"])):
            folder = work() / "help" / prog / tag
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir(parents=True)
            done = run([prog, *extra], folder, "fs-talairach-cleanroom-help", timeout=120)
            save(RESULTS / "help" / f"{prog}.{tag}.txt", report(done))
            n += 1
            print(f"{prog} {tag}: exit {done.returncode}, cached {done.cached}")
    print(f"{n} runs")
    return 0


# ---------------------------------------------------------------- one head


def random_move(seed: int) -> np.ndarray:
    """A seeded rigid move of the scanner's space: rotations about the three axes uniform in
    +-3 degrees, a translation uniform in +-3 mm per axis (4 x 4)."""
    rng = np.random.default_rng(1000 + seed)
    ax, ay, az = np.deg2rad(rng.uniform(-3.0, 3.0, size=3))
    rx = np.array([[1, 0, 0], [0, np.cos(ax), -np.sin(ax)], [0, np.sin(ax), np.cos(ax)]])
    ry = np.array([[np.cos(ay), 0, np.sin(ay)], [0, 1, 0], [-np.sin(ay), 0, np.cos(ay)]])
    rz = np.array([[np.cos(az), -np.sin(az), 0], [np.sin(az), np.cos(az), 0], [0, 0, 1]])
    m = np.eye(4)
    m[:3, :3] = rz @ ry @ rx
    m[:3, 3] = rng.uniform(-3.0, 3.0, size=3)
    return m


def move_mgz(src: Path, dst: Path, move: np.ndarray) -> np.ndarray:
    """``src`` with its voxel-to-scanner matrix moved by ``move`` (the head moved in the scanner's
    space; voxels and tags unchanged), written to ``dst``. The header holds single-precision
    numbers: the move actually written is returned (new vox2ras times the old one's inverse)."""
    raw = bytearray(unzip(src))
    _d, old, _r = read_mgz(src)
    mdc = np.array(struct.unpack(">9f", raw[42:78]), dtype=np.float64).reshape(3, 3).T
    c = np.array(struct.unpack(">3f", raw[78:90]), dtype=np.float64)
    new_mdc = move[:3, :3] @ mdc
    new_c = move[:3, :3] @ c + move[:3, 3]
    raw[42:78] = struct.pack(">9f", *new_mdc.T.flatten())
    raw[78:90] = struct.pack(">3f", *new_c)
    write_mgz(dst, bytes(raw))
    _d, new, _r = read_mgz(dst)
    return new @ np.linalg.inv(old)


def random_shift(seed: int) -> np.ndarray:
    """A seeded whole-voxel shift of the head inside the field of view: -8 to 8 voxels per axis."""
    return np.random.default_rng(2000 + seed).integers(-8, 9, size=3)


def shift_mgz(src: Path, dst: Path, d: np.ndarray) -> int:
    """``src`` with its voxels moved by ``d`` whole voxels inside the same grid (zero filled) and
    its header's centre moved back (``c_ras - M d``), so every voxel keeps its scanner position:
    the same head in the same place, seen through a field of view shifted by ``-d``. The count
    of nonzero voxels lost at the edges."""
    raw = bytearray(unzip(src))
    data, vox2ras, _r = read_mgz(src)
    w, h, dd = data.shape
    new = np.zeros_like(data)
    sl_src, sl_dst = [], []
    for n, k in zip(data.shape, d, strict=True):
        k = int(k)
        sl_src.append(slice(max(0, -k), n - max(0, k)))
        sl_dst.append(slice(max(0, k), n - max(0, -k)))
    new[tuple(sl_dst)] = data[tuple(sl_src)]
    lost = int((data != 0).sum() - (new != 0).sum())
    n = w * h * dd
    raw[284 : 284 + n * data.dtype.itemsize] = (
        np.ascontiguousarray(new.transpose(2, 1, 0)).astype(data.dtype.newbyteorder(">")).tobytes()
    )
    c = np.array(struct.unpack(">3f", raw[78:90]), dtype=np.float64)
    raw[78:90] = struct.pack(">3f", *(c - vox2ras[:3, :3] @ d.astype(np.float64)))
    write_mgz(dst, bytes(raw))
    return lost


def prepare(
    head: str,
    variant: str,
    recording: str,
    seed: int | None,
    move: int | None = None,
    shift: int | None = None,
) -> Path:
    """The variant's ``mri/`` folder holding the head's ``orig_nu.mgz`` (perturbed with ``seed``,
    or moved in the scanner's space with the move of seed ``move``: ``MOVED.json``)."""
    mri = work() / "heads" / head / variant / "mri"
    if mri.exists():
        shutil.rmtree(mri)
    (mri / "transforms").mkdir(parents=True)
    src = subject_mri(head, recording) / "orig_nu.mgz"
    if shift is not None:
        d = random_shift(shift)
        lost = shift_mgz(src, mri / "orig_nu.mgz", d)
        (mri.parent / "SHIFTED.json").write_text(
            json.dumps({"seed": shift, "voxels": d.tolist(), "lost": lost})
        )
    elif move is not None:
        m = move_mgz(src, mri / "orig_nu.mgz", random_move(move))
        (mri.parent / "MOVED.json").write_text(json.dumps({"seed": move, "move": m.tolist()}))
    elif seed is None:
        shutil.copyfile(src, mri / "orig_nu.mgz")
    else:
        changed = perturb_mgz(src, mri / "orig_nu.mgz", seed)
        (mri.parent / "PERTURBED.txt").write_text(
            f"orig_nu.mgz ({recording}): seed {seed}, {changed} voxels moved by one unit\n"
        )
    return mri


def talairach(
    head: str,
    variant: str,
    recording: str,
    seed: int | None,
    never: str = "",
    repeat: int = 1,
    move: int | None = None,
    shift: int | None = None,
) -> dict:
    """``talairach_avi`` as recon-all runs it, on the variant's input; ``repeat`` fresh runs in the
    same folder (the first through the cache, the others never cached), each one's files hashed."""
    mri = prepare(head, variant, recording, seed, move, shift)
    out: dict = {"head": head, "variant": variant, "recording": recording, "seed": seed,
                 "runs": []}  # fmt: skip
    for i in range(repeat):
        for p in mri.iterdir():
            if p.name not in ("orig_nu.mgz", "transforms"):
                shutil.rmtree(p) if p.is_dir() else p.unlink()
        for p in (mri / "transforms").iterdir():
            p.unlink()
        t0 = time.monotonic()
        r0 = resource.getrusage(resource.RUSAGE_CHILDREN)
        done = run(
            ["talairach_avi", "--i", "orig_nu.mgz", "--xfm", "transforms/talairach.auto.xfm"],
            mri,
            "fs-talairach-cleanroom-heads",
            never=never if i == 0 else "determinism: the probe compares the repeated runs' files",
        )
        seconds = round(time.monotonic() - t0, 2)
        r1 = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = round((r1.ru_utime - r0.ru_utime) + (r1.ru_stime - r0.ru_stime), 2)
        files = {str(p.relative_to(mri)): sha256(p) for p in sorted(mri.rglob("*")) if p.is_file()}
        xfm = mri / "transforms" / "talairach.auto.xfm"
        rec = {"status": done.returncode, "cached": done.cached, "seconds": seconds,
               "cpu_seconds": cpu, "files": files}  # fmt: skip
        if xfm.exists():
            rec["xfm"] = read_xfm(xfm)[:3].round(6).tolist()
        out["runs"].append(rec)
        save(mri.parent / f"run{i}.log", report(done))
    return out


def cmd_heads(args: argparse.Namespace) -> int:
    heads = args.heads or list(HEADS)
    variants = [("recorded", None, None, None)] + [(f"p{s}", s, None, None) for s in args.seeds]
    variants += [(f"m{m}", None, m, None) for m in args.moves]
    variants += [(f"s{k}", None, None, k) for k in args.shifts]
    allres = {}
    path = RESULTS / f"heads-{args.tag}.json"
    if path.exists():
        allres = json.loads(path.read_text())
    for head in heads:
        for variant, seed, move, shift in variants:
            name = variant if args.recording == "classic-1thread" else f"{args.recording}-{variant}"
            r = talairach(
                head, name, args.recording, seed, repeat=args.repeat, move=move, shift=shift
            )
            allres[f"{head}/{name}"] = r
            st = [x["status"] for x in r["runs"]]
            same = {
                f: len({x["files"].get(f) for x in r["runs"]}) == 1
                for f in ("transforms/talairach.auto.xfm", "transforms/talairach.auto.xfm.lta",
                          "transforms/talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt")
            }  # fmt: skip
            secs = [(x["seconds"], x["cpu_seconds"], x["cached"]) for x in r["runs"]]
            print(f"{head} {name}: exit {st}, identical across runs {all(same.values())}, "
                  f"(elapsed, cpu, served) {secs}")  # fmt: skip
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(scrub(json.dumps(allres, indent=1)) + "\n")
    return 0


# ---------------------------------------------------------------- steps

T4 = "talsrcimg_to_711-2C_as_mni_average_305_t4"
VOX2VOX = f"{T4}_vox2vox.txt"


def chain() -> list[tuple[str, list[str]]]:
    """The programs a run of ``talairach_avi`` starts that compute something (the trace's list, in
    order; ``sh``, ``awk``, ``cat``, ``date`` and the clean-up left out), with recon-all's
    arguments, each named by a short label."""
    avg = fs_home() / "average"
    target, mask = (
        str(avg / "711-2C_as_mni_average_305"),
        str(avg / "711-2B_as_mni_average_305_mask"),
    )
    reg = ["imgreg_4dfp", target, mask, "talsrcimg_g11", "none", T4]
    return [
        ("convert", ["mri_convert", "orig_nu.mgz", "talsrcimg.img"]),
        ("to4dfp", ["analyzeto4dfp", "talsrcimg", "-O0", "-y"]),
        ("ifh2hdr", ["ifh2hdr", "talsrcimg", "-r0to200"]),
        ("gauss", ["gauss_4dfp", "talsrcimg", "1.1"]),
        ("ifh2hdr_g", ["ifh2hdr", "talsrcimg_g11"]),
        ("reg1_4355_nomask", ["imgreg_4dfp", target, "none", "talsrcimg_g11", "none", T4, "4355"]),
        ("reg2_4355", [*reg, "4355"]),
        ("reg3_1283", [*reg, "1283"]),
        ("reg4_3335", [*reg, "3335"]),
        ("reg5_2311", [*reg, "2311"]),
        ("reg6_2311", [*reg, "2311"]),
        ("vox2vox", ["compute_vox2vox", "talsrcimg", T4, target]),
        (
            "avi2talxfm",
            [
                "avi2talxfm",
                "orig_nu.mgz",
                str(avg / "mni305.cor.mgz"),
                VOX2VOX,
                "talairach.auto.xfm",
            ],
        ),
    ]


def cmd_steps(args: argparse.Namespace) -> int:
    """The chain run program by program on a head's ``orig_nu.mgz`` (or a perturbed copy), every
    file kept after every step (``snap/<n>-<label>/``), each step's messages saved; the final
    transform compared with ``talairach_avi``'s on the same input."""
    variant = "recorded" if args.seed is None else f"p{args.seed}"
    folder = work() / "steps" / args.head / variant
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    src = subject_mri(args.head) / "orig_nu.mgz"
    if args.seed is None:
        shutil.copyfile(src, folder / "orig_nu.mgz")
    else:
        perturb_mgz(src, folder / "orig_nu.mgz", args.seed)
    never = "a step-by-step probe: 4dfp images found by their roots, a t4 file updated in place"
    rows = []
    for n, (label, argv) in enumerate(chain(), 1):
        if args.only and n > args.only:
            break
        t0 = time.monotonic()
        done = run(argv, folder, "fs-talairach-cleanroom-steps", never=never)
        sec = round(time.monotonic() - t0, 2)
        snap = folder / "snap" / f"{n:02d}-{label}"
        snap.mkdir(parents=True)
        for p in folder.iterdir():
            if p.is_file():
                shutil.copyfile(p, snap / p.name)
        save(folder / "logs" / f"{n:02d}-{label}.txt", " ".join(argv) + "\n" + report(done))
        rows.append(f"{n:2d} {label:18s} exit {done.returncode} {sec:7.2f} s")
        print(rows[-1])
        if done.returncode != 0:
            break
    ref = work() / "heads" / args.head / variant / "mri" / "transforms" / "talairach.auto.xfm"
    mine = folder / "talairach.auto.xfm"
    if ref.exists() and mine.exists():
        same = mine.read_bytes() == ref.read_bytes()
        rows.append(f"final transform identical to talairach_avi's: {same}")
        print(rows[-1])
    save(RESULTS / "steps" / f"{args.head}-{variant}.txt", "\n".join(rows) + "\n")
    return 0


# ---------------------------------------------------------------- trace

#: openat calls of the system's own files, left out of the summary.
SYSTEM = ("/proc/", "/sys/", "/dev/", "/etc/", "/lib", "/usr/lib", "/usr/share", "/usr/local/cuda")


def cmd_trace(args: argparse.Namespace) -> int:
    """One run of ``talairach_avi`` on a recorded head under ``strace``: the programs started
    (in order, their arguments) and the files opened (read or written), the system's left out."""
    mri = prepare(args.head, "trace", "classic-1thread", None)
    trace = mri.parent / "strace.txt"
    done = run(
        [
            "strace",
            "-f",
            "-qq",
            "-s",
            "1000",
            "-e",
            "trace=execve,openat,open,creat",
            "-o",
            str(trace),
            "talairach_avi",
            "--i",
            "orig_nu.mgz",
            "--xfm",
            "transforms/talairach.auto.xfm",
        ],
        mri,
        "fs-talairach-cleanroom-trace",
        never="a trace: strace's own record of process numbers",
    )
    execs, opened = [], {}
    pat_exec = re.compile(r'^(\d+) +execve\("([^"]+)", \[(.*)\], .*= (-?\d+)')
    pat_open = re.compile(
        r'^(\d+) +(?:openat\([^,]+,|open\(|creat\() ?"([^"]+)", ([A-Z_|]+).*= (-?\d+)'
    )
    for line in trace.read_text().splitlines():
        if (m := pat_exec.match(line)) and m.group(4) == "0":
            argv = re.findall(r'"((?:[^"\\]|\\.)*)"', m.group(3))
            execs.append(" ".join([Path(m.group(2)).name, *argv[1:]]))
        elif (m := pat_open.match(line)) and not m.group(2).startswith(SYSTEM):
            if int(m.group(4)) < 0:
                continue
            mode = "write" if ("WRONLY" in m.group(3) or "RDWR" in m.group(3)) else "read"
            opened.setdefault(m.group(2), set()).add(mode)
    lines = [f"exit {done.returncode}", "", "## programs started, in order", *execs, "",
             "## files opened (system files left out)"]  # fmt: skip
    lines += [f"{'+'.join(sorted(v)):10s} {k}" for k, v in sorted(opened.items())]
    save(RESULTS / "trace.txt", "\n".join(lines) + "\n")
    print(f"exit {done.returncode}: {len(execs)} programs started, {len(opened)} files opened")
    return 0


# ---------------------------------------------------------------- recorded


def cmd_recorded(args: argparse.Namespace) -> int:
    """The recorded ``talairach.xfm`` of every head and recording (no runs)."""
    out = {}
    for head in HEADS:
        for rec in RECORDINGS:
            t = subject_mri(head, rec) / "transforms"
            row = {}
            for name in ("talairach.auto.xfm", "talairach.xfm"):
                if (t / name).exists():
                    row[name] = read_xfm(t / name)[:3].tolist()
                    row[name + ".sha256"] = sha256(t / name)
            src = subject_mri(head, rec) / "orig_nu.mgz"
            if src.exists():
                row["orig_nu.mgz.data_sha256"] = hashlib.sha256(
                    unzip(src)[284:]
                ).hexdigest()  # data and tags
            out[f"{head}/{rec}"] = row
    (RESULTS / "recorded.json").parent.mkdir(parents=True, exist_ok=True)
    (RESULTS / "recorded.json").write_text(json.dumps(out, indent=1) + "\n")
    for k, v in out.items():
        print(k, sorted(x for x in v if not x.endswith("sha256")),
              v.get("talairach.xfm.sha256", "")[:12], v.get("orig_nu.mgz.data_sha256", "")[:12])  # fmt: skip
    return 0


# ---------------------------------------------------------------- cases


#: The cases whose head was moved in the world (scanner) space: the move, 4 x 4. A transform to
#: MNI305 that follows the head is then the recorded one times the move's inverse.
WORLD_MOVES: dict[str, np.ndarray] = {}


def _case_inputs(folder: Path, name: str) -> list[str]:
    """Write case ``name``'s input into ``folder`` (from ds000005-sub-01's ``orig_nu.mgz``, with
    nibabel) and return ``talairach_avi``'s arguments."""
    import nibabel as nib

    src = subject_mri("ds000005-sub-01") / "orig_nu.mgz"
    img = nib.load(src)
    data = np.asarray(img.dataobj)
    std = ["--i", "in.mgz", "--xfm", "transforms/talairach.auto.xfm"]

    def put(arr: np.ndarray, affine: np.ndarray, fname: str = "in.mgz") -> None:
        nib.save(nib.MGHImage(arr, affine), folder / fname)

    if name == "missing_input":
        return ["--i", "absent.mgz", "--xfm", "transforms/talairach.auto.xfm"]
    if name == "no_xfm":
        shutil.copyfile(src, folder / "in.mgz")
        return ["--i", "in.mgz"]
    if name == "no_input":
        return ["--xfm", "transforms/talairach.auto.xfm"]
    if name == "unknown_option":
        shutil.copyfile(src, folder / "in.mgz")
        return [*std, "--frobnicate"]
    if name == "version":
        return ["--version"]
    if name.endswith("_no_value"):
        shutil.copyfile(src, folder / "in.mgz")
        flag = f"--{name.split('_')[0]}"
        return [flag] if flag == "--i" else ["--i", "in.mgz", flag]
    if name == "unknown_before_input":
        return ["--frobnicate", *std]
    if name == "atlas_missing":
        shutil.copyfile(src, folder / "in.mgz")
        return [*std, "--atlas", "nosuch"]
    if name == "not_an_image":
        (folder / "in.mgz").write_text("not an image\n")
        return std
    if name == "log_option":
        shutil.copyfile(src, folder / "in.mgz")
        return [*std, "--log", "my.log"]
    if name == "atlas_711_2B":
        shutil.copyfile(src, folder / "in.mgz")
        return [*std, "--atlas", "711-2B_as_mni_average_305"]
    if name == "xfm_elsewhere":
        shutil.copyfile(src, folder / "in.mgz")
        return ["--i", "in.mgz", "--xfm", "deep/er/out.xfm"]
    if name == "zeros":
        put(np.zeros_like(data), img.affine)
    elif name == "float32":
        put(data.astype(np.float32), img.affine)
    elif name == "float32_scaled":
        put(data.astype(np.float32) * 10.0 + 0.5, img.affine)
    elif name == "short":
        put(data.astype(np.int16), img.affine)
    elif name == "two_frames":
        put(np.stack([data, data], axis=-1), img.affine)
    elif name == "ras_order":
        can = nib.as_closest_canonical(nib.Nifti1Image(data, img.affine))
        put(np.asarray(can.dataobj), can.affine)
    elif name == "voxels_2mm":
        aff = img.affine.copy()
        aff[:3, :3] *= 2.0  # new voxel (i, j, k) is old voxel (2i, 2j, 2k): the same world
        put(np.ascontiguousarray(data[::2, ::2, ::2]), aff)
    elif name == "cropped_256x256x200":
        aff = img.affine.copy()
        aff[:3, 3] = img.affine[:3, :3] @ np.array([0, 0, 28]) + img.affine[:3, 3]
        put(np.ascontiguousarray(data[:, :, 28:228]), aff)
    elif name == "shifted_30mm":
        move = np.eye(4)
        move[:3, 3] = [30.0, -20.0, 25.0]
        WORLD_MOVES[name] = move
        put(data, move @ img.affine)
    elif name == "rotated_15deg":
        c, s = np.cos(np.pi / 12), np.sin(np.pi / 12)
        rot = np.array([[1, 0, 0, 0], [0, c, -s, 0], [0, s, c, 0], [0, 0, 0, 1.0]])
        WORLD_MOVES[name] = rot
        put(data, rot @ img.affine)
    elif name == "small_32":
        rng = np.random.default_rng(7)
        aff = np.diag([4.0, 4.0, 4.0, 1.0])
        aff[:3, 3] = -64.0
        put(rng.integers(0, 200, size=(32, 32, 32)).astype(np.uint8), aff)
    else:
        raise SystemExit(f"no case {name}")
    return std


CASES = (
    "missing_input", "no_xfm", "no_input", "unknown_option", "version", "not_an_image",
    "log_option", "atlas_711_2B", "xfm_elsewhere", "zeros", "float32", "float32_scaled", "short",
    "two_frames", "ras_order", "voxels_2mm", "cropped_256x256x200", "shifted_30mm",
    "rotated_15deg", "small_32", "i_no_value", "xfm_no_value", "atlas_no_value", "log_no_value",
    "unknown_before_input", "atlas_missing",
)  # fmt: skip


def cmd_cases(args: argparse.Namespace) -> int:
    """``talairach_avi`` on the failure and synthetic cases: exit status, messages (the last
    lines), the files left, the transform against the head's run on its recorded input."""
    ref = read_xfm(xfm_of("ds000005-sub-01", "recorded"))
    pts = brain_points("ds000005-sub-01")
    out = {}
    for name in args.names or CASES:
        folder = work() / "cases" / name
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        argv = ["talairach_avi", *_case_inputs(folder, name)]
        t0 = time.monotonic()
        done = run(argv, folder, "fs-talairach-cleanroom-cases", timeout=900)
        sec = round(time.monotonic() - t0, 1)
        left = sorted(str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file())
        rec = {"argv": argv[1:], "status": done.returncode, "seconds": sec, "files": left}
        xfm = next((folder / f for f in left if f.endswith(".xfm")), None)
        if xfm is not None and done.returncode == 0:
            m = read_xfm(xfm)
            rec["xfm"] = m[:3].tolist()
            if name not in ("zeros", "small_32", "atlas_711_2B"):
                # the same head in the same world: the transform should be the same
                expect = ref @ np.linalg.inv(WORLD_MOVES.get(name, np.eye(4)))
                moved = WORLD_MOVES.get(name, np.eye(4)) @ pts
                rec["vs_recorded"] = measures(expect, m, moved)
        save(RESULTS / "cases" / f"{name}.txt", " ".join(argv) + "\n" + report(done))
        for f in left:
            if f.endswith(".log") and (folder / f).stat().st_size < 400_000:
                save(RESULTS / "cases" / f"{name}.{Path(f).name}", (folder / f).read_text())
        out[name] = rec
        vs = rec.get("vs_recorded", {})
        print(f"{name:22s} exit {done.returncode} {sec:6.1f} s  files {len(left)}  "
              f"vs recorded mean {vs.get('disp_mean_mm', float('nan')):.3f} mm")  # fmt: skip
    path = RESULTS / "cases.json"
    old = json.loads(path.read_text()) if path.exists() else {}
    old.update(out)
    path.write_text(scrub(json.dumps(old, indent=1)) + "\n")
    return 0


# ---------------------------------------------------------------- spread

#: The proposed rule's numbers (the spec's section "The judging rule (PROPOSED)"): the limit is
#: FreeSurfer's average over its six perturbed runs plus t(0.95, 5) x sqrt(1/6 + 1/7) x sd, as the
#: mri_ca_register trial's rule B; PLAN.md section 11.3's registration row where that is wider.
LIMIT_FACTOR = 2.0150 * (1 / 6 + 1 / 7) ** 0.5
FLOOR = {"disp_mean_mm": 0.2, "disp_p95_mm": 0.5}
#: recon-all's eTIV: 1948106 / det of the linear part (observed on the six heads' aseg.stats).
ETIV_K = 1948106.0


def brain_points(head: str) -> np.ndarray:
    """The RAS coordinates (mm, 4 x n) of the recorded ``brainmask.mgz``'s nonzero voxels."""
    data, vox2ras, _ = read_mgz(subject_mri(head) / "brainmask.mgz")
    ijk = np.argwhere(data > 0).T.astype(np.float64)
    return vox2ras @ np.vstack([ijk, np.ones(ijk.shape[1])])


def measures(ref: np.ndarray, other: np.ndarray, pts: np.ndarray) -> dict:
    """How the transform ``other`` differs from ``ref`` (both 4 x 4, head RAS to MNI305 RAS) on
    the head's brain points: displacement in MNI305 mm (mean, 95th percentile, largest), the
    relative change of the determinant (eTIV moves by its inverse) and of the translation."""
    d = np.linalg.norm((other @ pts - ref @ pts)[:3], axis=0)
    det_ref, det = np.linalg.det(ref[:3, :3]), np.linalg.det(other[:3, :3])
    return {
        "disp_mean_mm": float(d.mean()),
        "disp_p95_mm": float(np.percentile(d, 95)),
        "disp_max_mm": float(d.max()),
        "etiv_rel": float(det_ref / det - 1.0),
        "shift_mm": float(np.linalg.norm(other[:3, 3] - ref[:3, 3])),
    }


def xfm_of(head: str, variant: str) -> Path:
    return work() / "heads" / head / variant / "mri" / "transforms" / "talairach.auto.xfm"


AFD = re.compile(r"\((?:p=)?([0-9.]+), pval=([0-9.]+) (>=|<) threshold=([0-9.]+)\)")


def afd(xfm: Path) -> dict:
    """recon-all's next check, ``talairach_afd -T 0.005 -xfm <xfm>``: its verdict and numbers."""
    folder = work() / "afd" / hashlib.sha256(xfm.read_bytes()).hexdigest()[:16]
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(xfm, folder / "talairach.xfm")
    done = run(["talairach_afd", "-T", "0.005", "-xfm", "talairach.xfm"], folder,
               "fs-talairach-cleanroom-afd", inputs=[])  # fmt: skip
    text = done.text("stdout") + done.text("stderr")
    m = AFD.search(text)
    return {
        "status": done.returncode,
        "ok": " OK " in text,
        "p": float(m.group(1)) if m else None,
        "pval": float(m.group(2)) if m else None,
    }


def band(runs: dict) -> dict:
    """A band's numbers per measure: average, sample sd, largest, and the PROPOSED limit."""
    lim = {}
    for k in ("disp_mean_mm", "disp_p95_mm", "disp_max_mm", "etiv_rel"):
        v = np.array([abs(r[k]) for r in runs.values()])
        if len(v) > 1:
            avg, sd = float(v.mean()), float(v.std(ddof=1))
            lim[k] = {"average": avg, "sd": sd, "largest": float(v.max()),
                      "limit": max(avg + LIMIT_FACTOR * sd, FLOOR.get(k, 0.0))}  # fmt: skip
    return lim


def cmd_spread(args: argparse.Namespace) -> int:
    """FreeSurfer's own spread per head, three bands, each run against the run on the recorded
    input: ``p<k>`` (voxels moved by one unit), ``m<k>`` (the head moved in the scanner's space by
    its header: the transform should follow it exactly), ``s<k>`` (the same voxels shifted inside
    the field of view, the header compensating: the same head in the same place); the v8 stream's
    transform for scale; recon-all's ``talairach_afd`` on every transform."""
    out = {}
    print(f"{'head / band':28s} {'mean':>7s} {'p95':>7s} {'max':>7s} {'eTIV%':>7s}  (averages; "
          "largest mean/p95; limits mean/p95)")  # fmt: skip
    for head in HEADS:
        pts = brain_points(head)
        ref = read_xfm(xfm_of(head, "recorded"))
        rec = read_xfm(subject_mri(head) / "transforms" / "talairach.auto.xfm")
        bands: dict[str, dict] = {"input": {}, "header": {}, "fov": {}}
        for s in args.seeds:
            if xfm_of(head, f"p{s}").exists():
                bands["input"][f"p{s}"] = measures(ref, read_xfm(xfm_of(head, f"p{s}")), pts)
        for m in args.moves:
            f = xfm_of(head, f"m{m}")
            if f.exists():
                mv = np.array(json.loads((f.parents[2] / "MOVED.json").read_text())["move"])
                bands["header"][f"m{m}"] = measures(ref @ np.linalg.inv(mv), read_xfm(f), mv @ pts)
        for k in args.shifts:
            f = xfm_of(head, f"s{k}")
            if f.exists():
                bands["fov"][f"s{k}"] = measures(ref, read_xfm(f), pts)
        v8 = measures(rec, read_xfm(subject_mri(head, "v8") / "transforms" / "talairach.xfm"), pts)
        afds = {"recorded": afd(xfm_of(head, "recorded"))}
        for runs in bands.values():
            for name in runs:
                afds[name] = afd(xfm_of(head, name))
        afds["v8"] = afd(subject_mri(head, "v8") / "transforms" / "talairach.xfm")
        out[head] = {"bands": bands, "limits": {b: band(r) for b, r in bands.items()},
                     "afd": afds, "v8_vs_classic": v8, "points": int(pts.shape[1]),
                     "recorded_input_run_equals_recording": bool(np.array_equal(ref, rec))}  # fmt: skip
        print(f"{head}: recorded-input run = recording {np.array_equal(ref, rec)}; v8 vs classic "
              f"{v8['disp_mean_mm']:.3f}/{v8['disp_p95_mm']:.3f} mm, eTIV "
              f"{100 * v8['etiv_rel']:+.2f} %")  # fmt: skip
        for name, lim in out[head]["limits"].items():
            if not lim:
                continue
            a = {k: v["average"] for k, v in lim.items()}
            print(f"  {name:26s} {a['disp_mean_mm']:7.4f} {a['disp_p95_mm']:7.4f} "
                  f"{a['disp_max_mm']:7.4f} {100 * a['etiv_rel']:7.4f}  "
                  f"{lim['disp_mean_mm']['largest']:.4f}/{lim['disp_p95_mm']['largest']:.4f}; "
                  f"{lim['disp_mean_mm']['limit']:.4f}/{lim['disp_p95_mm']['limit']:.4f}")  # fmt: skip
        ps = [a["p"] for n, a in afds.items() if a["p"] is not None and n != "v8"]
        print(f"  talairach_afd: all OK {all(a['ok'] for a in afds.values())}, p "
              f"{min(ps):.4f}..{max(ps):.4f}, recorded {afds['recorded']['p']}, "
              f"v8 {afds['v8']['p']}")  # fmt: skip
    (RESULTS / "spread.json").write_text(json.dumps(out, indent=1) + "\n")
    return 0


# ---------------------------------------------------------------- qa


def cmd_qa(args: argparse.Namespace) -> int:
    """recon-all's QA of the log (``extract_talairach_avi_QA.awk`` and ``tal_QC_AZS``, run as black
    boxes) on a run's log and on cut-down logs: which lines they read, what they print."""
    log = work() / "heads" / args.head / "recorded" / "mri" / "transforms" / "talairach_avi.log"
    lines = log.read_text().splitlines(keepends=True)
    marks = [i for i, s in enumerate(lines) if s.startswith("100000*second partial")]
    last = marks[-1]
    variants = {
        "full": lines,
        "last_block_only": lines[last : last + 3],
        "first_block_only": lines[marks[0] : marks[0] + 3],
        "two_blocks": lines[marks[0] : marks[0] + 3] + lines[last : last + 3],
        "values_doubled": lines[last : last + 1]
        + [
            " ".join(f"{2 * float(x):.0f}." for x in s.split()) + "\n"
            for s in lines[last + 1 : last + 3]
        ],
        "no_block": [s for s in lines if not s.startswith("100000*second partial")],
        "empty": [],
    }
    awk = str(fs_home() / "bin" / "extract_talairach_avi_QA.awk")
    out = {}
    for name, body in variants.items():
        folder = work() / "qa" / name
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        (folder / "talairach_avi.log").write_text("".join(body))
        a = run(["awk", "-f", awk, "talairach_avi.log"], folder, "fs-talairach-cleanroom-qa",
                inputs=[Path(awk)])  # fmt: skip
        q = run(["tal_QC_AZS", "talairach_avi.log"], folder, "fs-talairach-cleanroom-qa", inputs=[])
        out[name] = {"awk_status": a.returncode, "awk": a.text("stdout") + a.text("stderr"),
                     "tal_QC_AZS_status": q.returncode,
                     "tal_QC_AZS": q.text("stdout") + q.text("stderr")}  # fmt: skip
        print(f"== {name}: awk {a.returncode}: {a.text('stdout').strip()[:120]!r}")
        print(
            f"   tal_QC_AZS {q.returncode}: {(q.text('stdout') + q.text('stderr')).strip()[:160]!r}"
        )
    (RESULTS / "qa.json").write_text(scrub(json.dumps(out, indent=1)) + "\n")
    return 0


# ---------------------------------------------------------------- analyse

#: The frame the t4 matrices act in, observed (``analyse``): a voxel ``v`` (0-based, the mgz's
#: and the 4dfp file's index order, first index fastest) of the source and of the target sits at
#: ``x = A v + b`` mm.
FRAME_A = np.diag([-1.0, -1.0, 1.0])
FRAME_B = np.array([128.0, 128.0, -127.0])


def read_t4(path: Path) -> np.ndarray:
    lines = path.read_text().splitlines()
    at = next(i for i, s in enumerate(lines) if s.strip() == "t4") + 1
    return np.array([[float(x) for x in lines[at + r].split()] for r in range(4)])


def write_t4(path: Path, m: np.ndarray, scale: float | None = None) -> None:
    rows = "".join(
        f"{m[r, 0]:10.6f}{m[r, 1]:10.6f}{m[r, 2]:10.6f}{m[r, 3]:10.4f}\n" for r in range(4)
    )
    text = f"t4\n{rows}" + (f"scale:    {scale:10.6f}\n" if scale is not None else "")
    path.write_text(text)


def read_4dfp(root: Path) -> np.ndarray:
    """A 256^3-style 4dfp image as ``[i, j, k]`` (the file's first index fastest), float32 little
    endian as the ``.ifh`` of every file here says."""
    ifh = root.with_name(root.name + ".4dfp.ifh").read_text()
    dims = [int(re.search(rf"matrix size \[{d}\]\s*:=\s*(\d+)", ifh).group(1)) for d in (1, 2, 3)]
    assert "littleendian" in ifh and "float" in ifh
    data = np.fromfile(root.with_name(root.name + ".4dfp.img"), dtype="<f4")
    return data[: dims[0] * dims[1] * dims[2]].reshape(dims[::-1]).transpose(2, 1, 0)


def vox2vox_from_t4(t4: np.ndarray) -> np.ndarray:
    """The observed relation: target voxel -> source voxel, ``V = A^-1 (T (A u + b) - b)``."""
    a = np.eye(4)
    a[:3, :3], a[:3, 3] = FRAME_A, FRAME_B
    return np.linalg.inv(a) @ t4 @ a


def gauss_model(img: np.ndarray, f_half_per_cm: float, pad: int, where: str) -> np.ndarray:
    """The documented filter: a Gaussian whose transfer function is 1/2 at ``f_half``
    (FWHM x f_half = 2 ln2 / pi), applied by FFT on a zero-padded cube of side ``pad``."""
    n = img.shape[0]
    cube = np.zeros((pad, pad, pad), dtype=np.float64)
    o = (pad - n) // 2 if where == "centre" else 0
    cube[o : o + n, o : o + n, o : o + n] = img
    f = np.fft.fftfreq(pad, d=0.1)  # cycles per cm, 1 mm voxels
    h1 = np.exp(-np.log(2.0) * (f / f_half_per_cm) ** 2)
    spec = np.fft.fftn(cube) * h1[:, None, None] * h1[None, :, None] * h1[None, None, :]
    return np.real(np.fft.ifftn(spec))[o : o + n, o : o + n, o : o + n]


def cmd_analyse(args: argparse.Namespace) -> int:
    """The steps' files read as data (``steps`` first): voxel orders, the frame, the blur, the cost
    at each stage's t4; and ``compute_vox2vox`` on synthetic t4 files (black box)."""
    from scipy import ndimage

    folder = work() / "steps" / args.head / "recorded"
    snap = folder / "snap"
    res: dict = {}
    mg, _v2r, _ = read_mgz(folder / "orig_nu.mgz")
    src = read_4dfp(folder / "talsrcimg")
    res["4dfp_source_equals_mgz_voxels"] = bool(np.array_equal(src, mg.astype(np.float32)))
    # the frame: every stage's vox2vox from its t4 against compute_vox2vox's (final stage)
    t4 = read_t4(folder / T4)
    v = read_vox2vox(folder / VOX2VOX)
    res["vox2vox_vs_frame_model_max_abs"] = float(np.abs(vox2vox_from_t4(t4) - v).max())
    # the xfm from the vox2vox and the two geometries (avi2talxfm's chain, the trace's)
    _a, st, _r = read_mgz(fs_home() / "average" / "mni305.cor.mgz")
    xfm = read_xfm(folder / "talairach.auto.xfm")
    model = st @ np.linalg.inv(v) @ np.linalg.inv(_v2r)
    res["xfm_vs_St_invV_invSi_max_abs"] = float(np.abs(model - xfm).max())
    # the atlas's voxel order against mni305.cor.mgz's (correlation of the flips)
    atlas = read_4dfp(fs_home() / "average" / "711-2C_as_mni_average_305")
    mask = read_4dfp(fs_home() / "average" / "711-2B_as_mni_average_305_mask")
    mni, _s, _r = read_mgz(fs_home() / "average" / "mni305.cor.mgz")
    corr = {}
    for fl in ((1, 1, 1), (-1, 1, 1), (1, -1, 1), (1, 1, -1)):
        a = atlas[:: fl[0], :: fl[1], :: fl[2]].ravel().astype(np.float64)
        corr[str(fl)] = float(np.corrcoef(a, mni.ravel().astype(np.float64))[0, 1])
    res["atlas_vs_mni305_correlation_by_flip"] = corr
    res["atlas_range"] = [float(atlas.min()), float(atlas.max())]
    res["mask_values"] = sorted({float(x) for x in np.unique(mask)})[:5]
    res["mask_nonzero"] = int((mask != 0).sum())
    # the blur
    g = read_4dfp(folder / "talsrcimg_g11").astype(np.float64)
    for where in ("start", "centre"):
        m = gauss_model(src.astype(np.float64), 1.1, 288, where)
        res[f"gauss_model_{where}_max_abs"] = float(np.abs(m - g).max())
        res[f"gauss_model_{where}_rms"] = float(np.sqrt(((m - g) ** 2).mean()))
    # the cost at each stage's t4: the blurred source sampled (trilinear) at T x for the target
    # voxels in the mask
    u = np.argwhere(mask != 0).T.astype(np.float64)
    t = atlas[mask != 0].astype(np.float64)
    costs = {}
    shift = np.eye(4)
    shift[:3, 3] = [0.0, -7.5, -7.5]
    extra = {"grid_identity": np.eye(4), "grid_0_-7.5_-7.5": shift}
    for d in [*sorted(snap.iterdir()), *extra]:
        if isinstance(d, str):
            m = vox2vox_from_t4(extra[d])
            d = Path(d)
        elif not (d / T4).exists() or "reg" not in d.name:
            continue
        else:
            m = vox2vox_from_t4(read_t4(d / T4))
        vs = m[:3, :3] @ u + m[:3, 3:4]
        s = ndimage.map_coordinates(g, vs, order=1, mode="constant", cval=0.0)
        inside = np.all((vs >= 0) & (vs <= 255), axis=0)
        q = float((t * s).sum() / (s * s).sum())
        cos = float((t * s).sum() / np.sqrt((t * t).sum() * (s * s).sum()))
        r = float(np.corrcoef(t, s)[0, 1])
        costs[d.name] = {"cosine": cos, "cosine2": cos * cos, "pearson": r, "q_ls": q,
                         "q_ls_inv": 1.0 / q, "inside": int(inside.sum()),
                         "sum_ts": float((t * s).sum()), "sum_ss": float((s * s).sum()),
                         "sum_tt": float((t * t).sum()), "sum_t": float(t.sum()),
                         "sum_s": float(s.sum()), "n": int(t.size),
                         "t4_scale": read_t4_scale(d / T4) if (d / T4).exists() else None}  # fmt: skip
    res["costs"] = costs
    # compute_vox2vox on synthetic t4 files (black box): a translation, a rotation, a scale
    probe_dir = work() / "vox2vox-probe"
    if probe_dir.exists():
        shutil.rmtree(probe_dir)
    probe_dir.mkdir(parents=True)
    for ext in (".4dfp.ifh", ".4dfp.img"):
        shutil.copyfile(folder / f"talsrcimg{ext}", probe_dir / f"talsrcimg{ext}")
    c, s_ = np.cos(0.3), np.sin(0.3)
    tests = {
        "translation": np.array([[1, 0, 0, 1.0], [0, 1, 0, 2.0], [0, 0, 1, 3.0], [0, 0, 0, 1]]),
        "rotation_z": np.array([[c, -s_, 0, 0], [s_, c, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1.0]]),
        "rotation_x": np.array([[1, 0, 0, 0], [0, c, -s_, 0], [0, s_, c, 0], [0, 0, 0, 1.0]]),
        "scale": np.diag([1.1, 0.9, 1.2, 1.0]),
    }
    target = str(fs_home() / "average" / "711-2C_as_mni_average_305")
    probes = {}
    for name, m in tests.items():
        write_t4(probe_dir / f"{name}_t4", m, 1.0)
        done = run(["compute_vox2vox", "talsrcimg", f"{name}_t4", target], probe_dir,
                   "fs-talairach-cleanroom-vox2vox", inputs=[probe_dir / "talsrcimg.4dfp.ifh", Path(target + ".4dfp.ifh")])  # fmt: skip
        got = read_vox2vox(probe_dir / f"{name}_t4_vox2vox.txt")
        want = vox2vox_from_t4(np.array([[float(f"{x:.6f}") for x in row] for row in m]))
        probes[name] = {"status": done.returncode, "max_abs_vs_model": float(np.abs(got - want).max()),
                        "vox2vox": got.tolist()}  # fmt: skip
    # the frame of other grids: a source header of other dimensions or voxel sizes, the identity
    # t4; then V = F_s^-1 F_t gives the source's frame (A_s, b_s) from the atlas's (black box)
    write_t4(probe_dir / "identity_t4", np.eye(4), 1.0)
    ifh = (folder / "talsrcimg.4dfp.ifh").read_text()
    a_t = np.eye(4)
    a_t[:3, :3], a_t[:3, 3] = FRAME_A, FRAME_B
    for name, dims, mm in (("g128_2mm", (128, 128, 128), 2.0), ("g256x256x200", (256, 256, 200), 1.0),
                           ("g176x240x256_1.2mm", (176, 240, 256), 1.2)):  # fmt: skip
        sub = probe_dir / name
        sub.mkdir()
        text = ifh
        for d, n in enumerate(dims, 1):
            text = re.sub(rf"(matrix size \[{d}\]\s*:=\s*)\d+", rf"\g<1>{n}", text)
            text = re.sub(
                rf"(scaling factor \(mm/pixel\) \[{d}\]\s*:=\s*)[0-9.]+", rf"\g<1>{mm:.6f}", text
            )
        (sub / "talsrcimg.4dfp.ifh").write_text(text)
        shutil.copyfile(probe_dir / "identity_t4", sub / "identity_t4")
        done = run(["compute_vox2vox", "talsrcimg", "identity_t4", target], sub,
                   "fs-talairach-cleanroom-vox2vox", inputs=[sub / "talsrcimg.4dfp.ifh", Path(target + ".4dfp.ifh")])  # fmt: skip
        if done.returncode != 0:
            probes[name] = {"status": done.returncode}
            continue
        v = read_vox2vox(sub / "identity_t4_vox2vox.txt")
        f_s = a_t @ np.linalg.inv(v)
        probes[name] = {"status": 0, "A_s": np.diag(f_s[:3, :3]).round(6).tolist(),
                        "offdiag": float(np.abs(f_s[:3, :3] - np.diag(np.diag(f_s[:3, :3]))).max()),
                        "b_s": f_s[:3, 3].round(4).tolist(), "max_abs_vs_model": 0.0}  # fmt: skip
    res["compute_vox2vox_probes"] = probes
    out = RESULTS / "analyse.json"
    out.write_text(json.dumps(res, indent=1) + "\n")
    for k, val in res.items():
        if k not in ("costs", "compute_vox2vox_probes"):
            print(k, val)
    for k, val in costs.items():
        print(k, {a: round(b, 5) if isinstance(b, float) else b for a, b in val.items()})
    for k, val in probes.items():
        print("compute_vox2vox", k, {a: b for a, b in val.items() if a != "vox2vox"})
    return 0


def read_t4_scale(path: Path) -> float | None:
    m = re.search(r"scale:\s*([-0-9.eE+]+)", path.read_text())
    return float(m.group(1)) if m else None


# ---------------------------------------------------------------- main


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("help")
    p.add_argument("programs", nargs="*")
    p.set_defaults(fn=cmd_help)
    p = sub.add_parser("heads")
    p.add_argument("--heads", nargs="*")
    p.add_argument("--seeds", nargs="*", type=int, default=[])
    p.add_argument("--moves", nargs="*", type=int, default=[])
    p.add_argument("--shifts", nargs="*", type=int, default=[])
    p.add_argument("--repeat", type=int, default=1)
    p.add_argument("--recording", default="classic-1thread", choices=RECORDINGS[:2])
    p.add_argument("--tag", default="main")
    p.set_defaults(fn=cmd_heads)
    p = sub.add_parser("recorded")
    p.set_defaults(fn=cmd_recorded)
    p = sub.add_parser("qa")
    p.add_argument("--head", default="ds000005-sub-01")
    p.set_defaults(fn=cmd_qa)
    p = sub.add_parser("analyse")
    p.add_argument("--head", default="ds000005-sub-01")
    p.set_defaults(fn=cmd_analyse)
    p = sub.add_parser("cases")
    p.add_argument("names", nargs="*")
    p.set_defaults(fn=cmd_cases)
    p = sub.add_parser("spread")
    p.add_argument("--seeds", nargs="*", type=int, default=[1, 2, 3, 4, 5, 6])
    p.add_argument("--moves", nargs="*", type=int, default=[1, 2, 3, 4, 5, 6])
    p.add_argument("--shifts", nargs="*", type=int, default=[1, 2, 3, 4, 5, 6])
    p.set_defaults(fn=cmd_spread)
    p = sub.add_parser("steps")
    p.add_argument("--head", default="ds000005-sub-01")
    p.add_argument("--seed", type=int)
    p.add_argument("--only", type=int, default=0, help="stop after this many steps")
    p.set_defaults(fn=cmd_steps)
    p = sub.add_parser("trace")
    p.add_argument("--head", default="ds000005-sub-01")
    p.set_defaults(fn=cmd_trace)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
