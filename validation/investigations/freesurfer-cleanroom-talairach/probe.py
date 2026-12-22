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
import os
import re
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


def prepare(head: str, variant: str, recording: str, seed: int | None) -> Path:
    """The variant's ``mri/`` folder holding the head's ``orig_nu.mgz`` (perturbed with ``seed``)."""
    mri = work() / "heads" / head / variant / "mri"
    if mri.exists():
        shutil.rmtree(mri)
    (mri / "transforms").mkdir(parents=True)
    src = subject_mri(head, recording) / "orig_nu.mgz"
    if seed is None:
        shutil.copyfile(src, mri / "orig_nu.mgz")
    else:
        changed = perturb_mgz(src, mri / "orig_nu.mgz", seed)
        (mri.parent / "PERTURBED.txt").write_text(
            f"orig_nu.mgz ({recording}): seed {seed}, {changed} voxels moved by one unit\n"
        )
    return mri


def talairach(
    head: str, variant: str, recording: str, seed: int | None, never: str = "", repeat: int = 1
) -> dict:
    """``talairach_avi`` as recon-all runs it, on the variant's input; ``repeat`` fresh runs in the
    same folder (the first through the cache, the others never cached), each one's files hashed."""
    mri = prepare(head, variant, recording, seed)
    out: dict = {"head": head, "variant": variant, "recording": recording, "seed": seed,
                 "runs": []}  # fmt: skip
    for i in range(repeat):
        for p in mri.iterdir():
            if p.name not in ("orig_nu.mgz", "transforms"):
                shutil.rmtree(p) if p.is_dir() else p.unlink()
        for p in (mri / "transforms").iterdir():
            p.unlink()
        t0 = time.monotonic()
        done = run(
            ["talairach_avi", "--i", "orig_nu.mgz", "--xfm", "transforms/talairach.auto.xfm"],
            mri,
            "fs-talairach-cleanroom-heads",
            never=never if i == 0 else "determinism: the probe compares the repeated runs' files",
        )
        seconds = round(time.monotonic() - t0, 2)
        files = {str(p.relative_to(mri)): sha256(p) for p in sorted(mri.rglob("*")) if p.is_file()}
        xfm = mri / "transforms" / "talairach.auto.xfm"
        rec = {"status": done.returncode, "cached": done.cached, "seconds": seconds, "files": files}
        if xfm.exists():
            rec["xfm"] = read_xfm(xfm)[:3].round(6).tolist()
        out["runs"].append(rec)
        save(mri.parent / f"run{i}.log", report(done))
    return out


def cmd_heads(args: argparse.Namespace) -> int:
    heads = args.heads or list(HEADS)
    variants = [("recorded", None)] + [(f"p{s}", s) for s in args.seeds]
    allres = {}
    path = RESULTS / f"heads-{args.tag}.json"
    if path.exists():
        allres = json.loads(path.read_text())
    for head in heads:
        for variant, seed in variants:
            name = variant if args.recording == "classic-1thread" else f"{args.recording}-{variant}"
            r = talairach(head, name, args.recording, seed, repeat=args.repeat)
            allres[f"{head}/{name}"] = r
            st = [x["status"] for x in r["runs"]]
            same = len({x["files"].get("transforms/talairach.auto.xfm") for x in r["runs"]}) == 1
            secs = [x["seconds"] for x in r["runs"]]
            print(f"{head} {name}: exit {st}, xfm identical across runs {same}, seconds {secs}")
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(scrub(json.dumps(allres, indent=1)) + "\n")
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
        ["strace", "-f", "-qq", "-s", "1000", "-e", "trace=execve,openat,open,creat", "-o", str(trace), "talairach_avi",
         "--i", "orig_nu.mgz", "--xfm", "transforms/talairach.auto.xfm"],  # fmt: skip
        mri,
        "fs-talairach-cleanroom-trace",
        never="a trace: strace's own record of process numbers",
    )
    execs, opened = [], {}
    pat_exec = re.compile(r'^(\d+) +execve\("([^"]+)", \[(.*)\], .*= (-?\d+)')
    pat_open = re.compile(r'^(\d+) +(?:openat\([^,]+,|open\(|creat\() ?"([^"]+)", ([A-Z_|]+).*= (-?\d+)')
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
    p.add_argument("--repeat", type=int, default=1)
    p.add_argument("--recording", default="classic-1thread", choices=RECORDINGS[:2])
    p.add_argument("--tag", default="main")
    p.set_defaults(fn=cmd_heads)
    p = sub.add_parser("recorded")
    p.set_defaults(fn=cmd_recorded)
    p = sub.add_parser("trace")
    p.add_argument("--head", default="ds000005-sub-01")
    p.set_defaults(fn=cmd_trace)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
