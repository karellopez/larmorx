# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_label`'s options on real heads with FreeSurfer's own atlas, the official program beside a candidate
(README.md): what reads the whole atlas or the whole image shows there, not on the small atlas of small.py.

    python -P heads.py fs [--only <names>] [--jobs 3]          FreeSurfer's runs, through the oracle-output cache
    python -P heads.py compare --candidate '<command line>' [--only <names>] [--keep <folder>] [--jobs 3]

Each case is one of the recorded heads, its image changed by the case's own seed: a ramp of 6 % from side to side
and noise of 1.5 (:func:`changed`), so that nothing can be fitted to it beforehand. Every file written, both
streams (times and memory masked) and the exit status must be equal.
"""

from __future__ import annotations

import argparse
import fcntl
import gzip
import os
import shlex
import shutil
import struct
import subprocess
import sys
import time
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import small  # noqa: E402
from larmorx_validation.parity import freesurfer_words  # noqa: E402
from small import calabel, oracle_cache  # noqa: E402

N = 256
CALL = "-relabel_unlikely 9 .3 -prior 0.5 -align"
END = "norm.mgz t.m3z {atlas} o.mgz"
#: Each case: the head, and the arguments ({atlas}: FreeSurfer's atlas; {stem}: :func:`stem_bytes`; {pd}: :func:`tissue_bytes`).
CASES = {
    "plain": ("ds000005", END),
    "edges": ("ds000228", f"-e 1 -w 1 step {END}"),
    "edges-align": ("ds005454", f"-e 1 -w 1 step -write_likelihood lk.mgz {CALL} {END}"),
    "expand": ("ds004173", f"-expand -w 1 step {END}"),
    "expand-example": ("ds000005", f"-expand -example ex.mgz exseg.mgz {END}"),
    "passes-0": ("ds000005", f"-n 0 -fwm wm.mgz {END}"),
    "passes-1": ("ds002422", f"-n 1 -write_likelihood lk.mgz -write_probs pb -wmsa_probs wp {END}"),
    "passes-2": ("ds005003", f"-n 2 -vent-fix 3 2000 2 {END}"),
    "wm-topology": ("ds005003", "-wm wm.mgz -w 1 step -vent_topo_dist 1 -vent_topo_volume_thresh1 10 "
                    f"-vent_topo_volume_thresh2 1000 -insert-from-seg seg.mgz 17 53 {END}"),
    "big-ventricles": ("ds005003", f"-bigventricles -vent-fix 3 2000 2 -w 1 step {END}"),
    "big-ventricles-align": ("ds005003", f"-bigventricles -align -vent-fix 3 2000 2 {END}"),
    "dysplasias-mask": ("ds002422", f"-fcd -m bm.mgz -write_likelihood lk.mgz -a 1 {END}"),
    "statistics": ("ds005454", f"-novar -lscale 2 1.1 -lscale 3 .95 -a 1 -n 3 -write_likelihood lk.mgz {END}"),
    "regularize": ("ds004173", "-regularize .3 -regularize_mean .2 -nocerebellum -nowmsa -insert-wm-bet-putctx 2 "
                   f"-write_likelihood lk.mgz {END}"),
    "previous": ("ds000005", f"-r seg.mgz -e 1 -expand -bigventricles -m bm.mgz -cblum-from-seg exseg.mgz {END}"),
    "right-histogram": ("ds002422", f"-rh -h -relabel_unlikely 5 .1 -w 1 step -write_likelihood lk.mgz {END}"),
    "gaussian": ("ds005454", f"-gsmooth 3 -w 1 step -write_likelihood lk.mgz -relabel_unlikely 5 .1 {END}"),
    "subjects": ("ds002422", f"-histo-norm -w 1 step -write_likelihood lk.mgz {END}"),
    "iterate": ("ds000228", "-renormalize_iter 9 1 -w 1 step -save_gca q.gca -write_likelihood lk.mgz norm.mgz t.m3z {stem} o.mgz"),
    "cross-sequence": ("ds004173", "-cross-sequence -save_gca q.gca -write_likelihood lk.mgz norm.mgz t.m3z {stem} o.mgz"),
    "tissues": ("ds005454", f"-cross-sequence-new -w 1 step -save_gca q.gca -write_likelihood lk.mgz {END}"),
    "aqueduct": ("ds004173", "-sa-aqueduct seg.mgz norm.mgz o.mgz"),
    "aqueduct-other": ("ds000228", "-sa-aqueduct seg.mgz bm.mgz o.mgz"),
    "affine": ("ds004173", "-prior 0.5 -relabel_unlikely 9 .3 -w 1 step norm.mgz t.lta {atlas} o.mgz"),
    "affine-align": ("ds000005", "-relabel_unlikely 9 .3 -prior 0.5 -align -w 1 step norm.mgz t.lta {atlas} o.mgz"),
    "flash-parms": ("ds000228", f"-flash_parms fp.txt -save_gca q.gca -w 1 step {CALL} {END}"),
    "flash": ("ds002422", "-flash -tr 20 -te 3 -alpha 30 -w 1 step -write_likelihood lk.mgz norm.mgz t.m3z {pd} o.mgz"),
} | {
    f"mri{''.join('-' + w.strip('-') for w in o.split()[:1])}": ("ds004173", f"{o} -mri ml.mgz {END}".strip())
    for o in ("", "-lh", "-rh", "-nocerebellum", "-nowmsa", "-a 2", "-novar", "-lscale 2 1.1", "-h",
              "-example ex.mgz exseg.mgz", "-renormalize re.txt", "-conform")
}  # fmt: skip


def recorded(head: str) -> Path:
    runs = calabel.ws() / "oracles" / "freesurfer-8.2.0" / "runs"
    subjects = next(iter(sorted(runs.glob(f"{head}*-classic-1thread")))) / "subjects"
    return next(p for p in subjects.glob("sub-*") if (p / "mri/norm.mgz").is_file()) / "mri"


def changed(name: str, head: str) -> bytes:
    """The head's image of bytes with the case's ramp and noise."""
    data = gzip.decompress((recorded(head) / "norm.mgz").read_bytes())
    assert struct.unpack(">5i", data[4:24]) == (N, N, N, 1, 0), f"{head}: not an image of bytes"
    a = np.frombuffer(data, np.uint8, N**3, 284).reshape(N, N, N).astype(np.float64)
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    ramp = 1 + 0.06 * (np.arange(N) - 127.5) / 127.5
    b = np.where(a > 0, a * ramp + rng.normal(0, 1.5, a.shape), 0)
    b = np.clip(np.rint(b), 0, 255).astype(np.uint8)
    return gzip.compress(data[:284] + b.tobytes() + data[284 + N**3 :], 1, mtime=0)


COPIED = {
    "wm.mgz": "wm.mgz",
    "seg.mgz": "aseg.auto_noCCseg.mgz",
    "bm.mgz": "brainmask.mgz",
    "t.m3z": "transforms/talairach.m3z",
    "t.lta": "transforms/talairach.lta",
}
WRITTEN = {
    "re.txt": "2 104\n41 103\n10 91\n49 90\n4 24\n43 25\n17 72\n53 71\n",
    "fp.txt": "2 790 1050\n41 790 1050\n3 1250 980\n42 1250 980\n4 2900 1100\n43 2900 1100\n",
}


def inputs(d: Path, name: str) -> list[Path]:
    """The files the case's arguments name, made in its folder."""
    head, args = CASES[name]
    d.mkdir(parents=True, exist_ok=True)
    out = []
    for word in dict.fromkeys(args.split()):
        f = d / word
        if word == "norm.mgz":
            f.write_bytes(changed(name, head))
        elif word in COPIED:
            shutil.copyfile(recorded(head) / COPIED[word], f)
        elif word in ("ex.mgz", "exseg.mgz"):
            other = {"ex.mgz": "norm.mgz", "exseg.mgz": "aseg.auto_noCCseg.mgz"}[word]
            shutil.copyfile(recorded("ds000005" if head != "ds000005" else "ds005454") / other, f)
        elif word in WRITTEN:
            f.write_text(WRITTEN[word])
        else:
            continue
        out.append(f)
    return out


# ------------------------------------------------------------------------------------ atlases made from FreeSurfer's


def atlas_made(name: str, change) -> Path:
    """An atlas made of FreeSurfer's, class by class (kept beside the cases)."""
    out = calabel.ws() / "oracles" / "inputs" / "fs-ca-label-heads" / "atlases" / f"{name}.gca"
    out.parent.mkdir(parents=True, exist_ok=True)
    with (out.parent / f"LOCK-{name}").open("w") as lock:  # (cases at once may ask for it)
        fcntl.flock(lock, fcntl.LOCK_EX)
        if out.is_file():
            return out
        source = Path(calabel.careg.fill(["{atlas}"])[0]).read_bytes()
        part = out.with_suffix(f".part{os.getpid()}")
        part.write_bytes(change(source))
        part.replace(out)
    return out


def tissue_bytes(b: bytes) -> bytes:
    """Each class's T1 and proton density in place of its intensity (as small.py's)."""
    head = struct.unpack(">fff3i3i2i", b[:44])
    out = [struct.pack(">fff3i3i2i", *head[:9], 2, 0)]
    o = 44
    for _ in range(head[6] * head[7] * head[8]):
        n = struct.unpack_from(">i", b, o)[0]
        out.append(b[o : o + 8])
        o += 8
        for _ in range(n):
            k, m, v = struct.unpack_from(">i2f", b, o)
            out.append(struct.pack(">i5f", k, 3600 - 26 * m, 1400 - 3 * m, 90 * v, 5 * v, 40 * v))
            o += 12
            start = o
            for _ in range(6):
                o += 4 + 8 * struct.unpack_from(">i", b, o)[0]
            out.append(b[start:o])
    # (the priors and the geometry as they are; the kind of atlas: T1 and proton density)
    tail = bytearray(b[o:])
    at = tail.rfind(struct.pack(">3i", 0xAB2C, 2, 1))
    tail[at + 12 : at + 16] = struct.pack(">i", 2)
    return b"".join([*out, bytes(tail)])


def stem_bytes(b: bytes) -> bytes:
    """The brain stem under a number above 100 (the pons, 174), which FreeSurfer's loop over the labels needs to end
    (FS-1352); the last label, so that no scale is left to memory (FS-1353: FreeSurfer's one atlas with such labels
    leaves two to it)."""
    out, o = bytearray(b), 44
    head = struct.unpack(">fff3i3i2i", b[:44])

    def rename(at: int) -> None:
        if struct.unpack_from(">i", out, at)[0] == 16:
            struct.pack_into(">i", out, at, 174)

    for _ in range(head[6] * head[7] * head[8]):
        o += 8
        for _ in range(struct.unpack_from(">i", b, o - 8)[0]):
            rename(o)
            o += 12
            for _ in range(6):
                n = struct.unpack_from(">i", b, o)[0]
                for k in range(n):
                    rename(o + 4 + 8 * k)
                o += 4 + 8 * n
    for _ in range(head[3] * head[4] * head[5]):
        o += 8
        for _ in range(struct.unpack_from(">i", b, o - 8)[0]):
            rename(o)
            o += 8
    return bytes(out)


def fill(args: str) -> list[str]:
    made = {
        "{pd}": lambda: atlas_made("pd", tissue_bytes),
        "{stem}": lambda: atlas_made("stem", stem_bytes),
    }
    out = [str(made[w]()) if w in made else w for w in args.split()]
    return calabel.careg.fill(out)


# ------------------------------------------------------------------------------------ the runs


def official(d: Path, name: str) -> subprocess.CompletedProcess | object:
    """FreeSurfer's run in the case's folder, made afresh."""
    clear(d)
    files = inputs(d, name)
    argv = fill(CASES[name][1])
    files += [Path(w) for w in argv if w.endswith(".gca") and w.startswith("/")]
    freesurfer_words.refuse(argv)
    return oracle_cache.run(["mri_ca_label", *argv], env=calabel.official_env(1, d), cwd=d, outputs=[d],
                            policy=calabel.policy(1), timeout=8 * 3600, runner="fs-ca-label-heads", inputs=files)  # fmt: skip


def clear(d: Path) -> None:
    for f in d.iterdir() if d.is_dir() else ():
        f.unlink()


def rounded(data: bytes) -> bytes:
    """A volume with its geometry's numbers to three decimals."""
    numbers = np.round(np.frombuffer(data[30:90], ">f4").astype(float), 3) + 0.0
    return data[:30] + numbers.astype(">f4").tobytes() + data[90:]


def written(d: Path, name: str, p: object) -> dict:
    given = set(CASES[name][1].split())
    out = small.read(d, p)
    if name.startswith("aqueduct"):
        # FreeSurfer's directions are the given volume's turned to upright axes and back in single precision:
        # they are off by the last digit (larmorx keeps the given ones)
        out["o.mgz"] = rounded(out["o.mgz"])
    return {k: v for k, v in out.items() if k in ("status", "output", "errors") or k not in given or k in ("o.mgz", "lk.mgz", "ml.mgz", "q.gca")}  # fmt: skip


def one(name: str, args: argparse.Namespace) -> tuple[bool, str]:
    d = root() / name
    t = time.monotonic()
    p = official(d, name)
    theirs = time.monotonic() - t
    if args.what == "fs":
        clear(d)
        return True, f"{name}: status {p.returncode}, {theirs:.0f} s{' (kept)' if p.cached else ''}"
    fs = written(d, name, p)
    keep(args, d, name, "fs", p)
    clear(d)
    inputs(d, name)
    env = calabel.official_env(args.threads, d) | {"PATH": "/usr/bin:/bin"}
    env |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_CALABEL_")}
    command = [*shlex.split(args.candidate), "--upstream-defects", args.mode, *fill(CASES[name][1])]
    t = time.monotonic()
    p = subprocess.run(command, cwd=d, env=env, capture_output=True, text=True)
    ours = time.monotonic() - t
    got = written(d, name, p)
    keep(args, d, name, "ours", p)
    clear(d)
    off = [k for k in {**fs, **got} if fs.get(k) != got.get(k)]
    text = f"{name}: status {fs['status']}, {len(fs) - 3} files, {len(fs['output'].splitlines())} lines, {'same' if not off else 'DIFFERENT: ' + ', '.join(off)} ({ours:.0f} s)"
    for k in off:
        text += f"\n    {k}: {small.difference(fs.get(k), got.get(k))}"
    return not off, text


def keep(args: argparse.Namespace, d: Path, name: str, who: str, p: object) -> None:
    if args.keep:
        to = Path(args.keep) / name / who
        shutil.rmtree(to, ignore_errors=True)
        shutil.copytree(d, to)
        (to / "out.txt").write_text(p.stdout + "\n--- errors\n" + p.stderr)


def root() -> Path:
    return calabel.ws() / "oracles" / "inputs" / "fs-ca-label-heads"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("what", choices=("fs", "compare"))
    ap.add_argument("--candidate", default="")
    ap.add_argument("--only")
    ap.add_argument("--keep", help="a folder for both programs' files")
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--mode", default="reproduce", choices=("fix", "reproduce"))
    ap.add_argument("--jobs", type=int, default=3, help="cases at once")
    args = ap.parse_args()
    names = [n for n in CASES if not args.only or n in args.only.split(",")]
    root().mkdir(parents=True, exist_ok=True)

    def locked(name: str) -> tuple[bool, str]:
        with (root() / f"LOCK-{name}").open("w") as lock:  # one at a time in a case's folder
            fcntl.flock(lock, fcntl.LOCK_EX)
            return one(name, args)

    differ = 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for same, text in pool.map(locked, names):
            differ += not same
            print(text, flush=True)
    print(
        f"HEADSDONE {differ} of {len(names)} cases differ"
        if args.what == "compare"
        else "HEADSDONE"
    )
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
