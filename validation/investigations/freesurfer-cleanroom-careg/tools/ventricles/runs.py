# SPDX-License-Identifier: Apache-2.0
"""`-bigventricles` on whole heads, FreeSurfer's program (through the oracle-output cache) or larmorx's.

    python -P runs.py fs|ours <head> <nudge> '<options>' [--first <n>] [--mode reproduce|fix]

``head``: a recorded head (``ds002422-sub-02``), with ``+noise`` a ramp and noise added to its bytes, with ``+real`` real
numbers in their place. ``nudge``: 0, or which number of the affine has its seventh digit raised by one (1, 2, ...).
``--first``: FreeSurfer's or larmorx's program runs until ``v.mgz`` has been written so many times, each writing kept
(two a call); the run is then stopped, and not cached.

Needs ``WORK`` (a folder) and, for larmorx, ``CANDIDATE`` (the candidate's path). Kept there: ``<name>.npz`` (the nodes' places),
``<name>.m3z``, ``<name>.log``, ``<name>.v.mgz`` or ``<name>.v<n>.mgz``. ``spread.py`` compares them.
"""

from __future__ import annotations

import argparse
import gzip
import os
import re
import shlex
import shutil
import subprocess
import time
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_mri_ca_register as suite
from larmorx_validation.parity import freesurfer_words

tool = suite._compare()
WORK = Path(os.environ["WORK"])
TIMER = r"^.*interval took .*$"


def nudge(path: Path, k: int) -> None:
    """One number of the affine's rows, its seventh digit raised by one."""
    if not k:
        return
    rows = path.read_text().split("\n")
    r = next(j for j, s in enumerate(rows) if s.startswith("1 4 4")) + 1 + (k - 1) // 4 % 3
    values = rows[r].split()
    number, power = values[k % 4].split("e")
    at = 7 if k <= 2 else 6 + number.startswith("-")
    values[k % 4] = f"{number[:at]}{(int(number[at]) + 1) % 10}{number[at + 1 :]}e{power}"
    rows[r] = " ".join(values)
    path.write_text("\n".join(rows))


def make(folder: Path, head: str, k: int) -> None:
    """A folder with the head's volume (``norm.mgz``), its mask, affine and recorded morph."""
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    name, _, how = head.partition("+")
    mri = tool.subject_mri(name)
    if how:
        image = nib.load(mri / "norm.mgz")
        v = np.asarray(image.dataobj).astype(float)
        header = image.header.copy()
        if how == "noise":
            rng = np.random.default_rng(4806)
            ramp = 1 + np.linspace(-0.05, 0.07, v.shape[1])[None, :, None]
            v = np.clip(np.rint(np.where(v > 0, v * ramp + rng.normal(0, 2, v.shape), 0)), 0, 255)
            v = v.astype(np.uint8)
        else:
            rng = np.random.default_rng(49)
            v = np.where(v > 0, np.maximum(v + rng.uniform(-0.45, 0.45, v.shape), 0.1), 0)
            v = v.astype(np.float32)
        header.set_data_dtype(v.dtype)
        nib.save(nib.MGHImage(v, image.affine, header), folder / "norm.mgz")
    else:
        shutil.copyfile(mri / "norm.mgz", folder / "norm.mgz")
    for a, b in (("brainmask.mgz", "bm.mgz"), ("transforms/talairach.lta", "t.lta"), ("transforms/talairach.m3z", "t.m3z")):  # fmt: skip
        shutil.copyfile(mri / a, folder / b)
    nudge(folder / "t.lta", k)


def positions(path: Path) -> np.ndarray:
    data = gzip.decompress(path.read_bytes())
    w, h, d = np.frombuffer(data, ">i4", 3, 4)
    nodes = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
    return np.frombuffer(data, nodes, w * h * d, 24)["pos"].astype("<f4")


def until(folder: Path, call: list[str], env: dict, name: str, writings: int) -> None:
    """The program run until ``v.mgz`` has been written so many times, each writing kept."""
    with (WORK / f"{name}.log").open("w") as log:
        program = subprocess.Popen(call, cwd=folder, env=env, stdout=log, stderr=log)
        seen, last, volume = 0, None, folder / "v.mgz"
        while program.poll() is None and seen < writings:
            time.sleep(0.03)
            if not volume.is_file() or volume.stat().st_mtime_ns == last:
                continue
            try:
                stamp, data = volume.stat().st_mtime_ns, volume.read_bytes()
                gzip.decompress(data)
            except (EOFError, OSError):
                continue  # (being written)
            seen, last = seen + 1, stamp
            (WORK / f"{name}.v{seen}.mgz").write_bytes(data)
        program.terminate()
        program.wait()


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("who", choices=("fs", "ours"))
    ap.add_argument("head")
    ap.add_argument("nudge", type=int)
    ap.add_argument("options")
    ap.add_argument("--first", type=int, default=0)
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--threads", type=int, default=4)
    args = ap.parse_args()
    tag = re.sub(r"[^A-Za-z0-9.]+", "_", args.options).strip("_")
    name = f"{args.who}-{args.head}-{args.nudge}-{tag}"
    # (FreeSurfer's folder is part of what its runs are kept by)
    inputs = workspace() / "oracles" / "inputs" / "fs-ca-register-ventricles"
    folder = (inputs if args.who == "fs" else WORK / "tmp") / name
    make(folder, args.head, args.nudge)
    words = shlex.split(args.options)
    start = [] if {"-X", "-L"} & set(words) else ["-T", "t.lta"]
    argv = [*words, "-mask", "bm.mgz", *start, "norm.mgz", *tool.fill(["{atlas}"]), "out.m3z"]
    env = tool.official_env(args.threads, folder)
    freesurfer_words.refuse(argv, env)
    call = ["mri_ca_register", *argv]
    if args.who == "ours":
        env["PATH"] = "/usr/bin:/bin"
        call = [os.environ["CANDIDATE"], "--upstream-defects", args.mode, *argv]
    if args.first:
        until(folder, call, env, name, args.first)
    else:
        if args.who == "fs":
            policy = oracle_cache.Policy(threads=args.threads, family="freesurfer", formats="freesurfer", volatile=(*tool.VOLATILE, TIMER))  # fmt: skip
            done = oracle_cache.run(call, env=env, cwd=folder, outputs=[folder], policy=policy, timeout=40000,
                                    runner="fs-ca-register-ventricles", inputs=[folder / n for n in ("norm.mgz", "bm.mgz", "t.lta")])  # fmt: skip
        else:
            done = subprocess.run(call, env=env, cwd=folder, capture_output=True, text=True)
        (WORK / f"{name}.log").write_text(done.stdout + "\n--- errors\n" + done.stderr)
        np.savez(WORK / f"{name}.npz", pos=positions(folder / "out.m3z"))
        for file in ("out.m3z", "v.mgz"):
            shutil.copyfile(folder / file, WORK / f"{name}.{file.removeprefix('out.')}")
        print(name, "status", done.returncode)
    shutil.rmtree(folder)


if __name__ == "__main__":
    main()
