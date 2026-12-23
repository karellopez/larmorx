#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""The filters' time on a head's volumes, beside FreeSurfer's functions (the open probe `fs_filter_probe`).

    speed.py inputs <mri folder> <work>                 the volumes as the timing commands read them
    speed.py freesurfer <work> <probe> [names...]       FreeSurfer's functions, one thread: a call's time less the time of a call
                                                        on the same volumes that does nothing
    speed.py larmorx <work> <candidate> <threads> [names...]   the clean room's functions, on each number of threads

The probe reads its volumes as text and prints the result as text, which takes longer than many of the functions: each
time is the difference of two runs, the best of three. The clean room's program times the function itself, the best of
five. Run it in a memory box; a time taken beside other jobs is a first estimate."""

import argparse
import os
import resource
import struct
import subprocess
import sys
import time
from pathlib import Path

ONE, ZERO = "3f800000", "00000000"


def f32(x: float) -> str:
    return struct.pack(">f", x).hex()


def f64(x: float) -> str:
    return struct.pack(">d", x).hex()


def header(n: tuple[int, int, int], kind: int) -> str:
    """The volume probe's working volume of 1 mm voxels, its voxels given before it."""
    geo = [ONE, ONE, ONE, "1", ONE, ZERO, ZERO, ZERO, ONE, ZERO, ZERO, ZERO, ONE] + [ZERO] * 6
    head = ["1", str(n[2])] + [ZERO] * 11 + ["0000000000000000", "0", ZERO, ZERO, "0"]
    return " ".join([*map(str, n), str(kind), "1 0 0", *geo, *head, "1 null null"])


#: a call that does nothing but read its volumes and print one: a convolution along no axis returns its destination
FLOAT_OUT = "cv1 {0} new 1 " + ONE + " 3 0 0"
BYTES_OUT = "cv1 {0} self 1 " + ONE + " 3 0 0"
SECOND_OUT = "cv1 {0} {1} 1 " + ONE + " 3 0 0"
#: ... or a soap bubble of no pass: the source's copy and the control volume
BOTH_OUT = "sbb {0} {1} new 0 " + f32(-1)

#: name: (the volumes it takes, the command, the call that does nothing)
CALLS = {
    "gaussian_uchar": (["brain"], "cvg {0} new g " + f32(0.25) + " 100", BYTES_OUT),
    "gaussian_float": (["norm_f"], "cvg {0} new g " + f32(1.0) + " 100", FLOAT_OUT),
    "smooth_float": (["norm_f"], "gsm {0} new " + f64(2.0) + " 1", FLOAT_OUT),
    "mean5": (["norm_f"], "mea {0} new 5", FLOAT_OUT),
    "sobel": (["norm_f", "norm_f"], "sob {0} null {1}", BOTH_OUT),
    "border": (["labels"], "mbv {0} new", BYTES_OUT),
    "reclassify": (
        ["brain", "labels"],
        f"rcl {{0}} {{1}} other {f32(79)} {f32(100)} 5",
        SECOND_OUT,
    ),
    "planes": (["brain", "labels"], f"pcs {{0}} {{1}} 5 {f32(3)} {f32(100)} {f32(80)}", SECOND_OUT),
    "strands": (["brain", "wm"], f"thk {{0}} {{1}} 4 20 {f32(125)}", SECOND_OUT),
    "segments": (["wm"], f"sgm {{0}} {f32(5)} {f32(255)} rms 100000000", BYTES_OUT),
    "distance": (["wm"], "dtr {0} new 110 " + f32(10) + " 1 null", FLOAT_OUT),
    "voronoi": (["norm_f", "marks"], "vor {0} {1} new", BOTH_OUT),
    "bubble": (["norm_f", "marks"], "sbb {0} {1} new 30 " + f32(-1), BOTH_OUT),
    "gentle_points": (
        ["brain"],
        f"gcp {{0}} none {f32(110)} {f32(25)} {f32(10)} null null",
        BYTES_OUT,
    ),
    "control_points": (
        ["brain"],
        f"fcp {{0}} none {f32(110)} {f32(25)} {f32(10)} null 2 0 null",
        BYTES_OUT,
    ),
    "normalize_3d": (
        ["brain"],
        f"n3d {{0}} orig none {f32(110)} self {f32(25)} {f32(10)} 0 1 {f32(8)} 0 null",
        BYTES_OUT,
    ),
    "largest_component": (["wm"], "lc6 {0}", BYTES_OUT),
    "islands": (["wm"], "isl {0} " + f64(5) + " 1 new", BYTES_OUT),
}


def make_inputs(folder: Path, work: Path) -> None:
    import nibabel as nib
    import numpy as np

    work.mkdir(parents=True, exist_ok=True)

    def read(name: str) -> np.ndarray:
        return np.asarray(nib.load(folder / name).dataobj)

    brain, wm, norm = read("brain.mgz"), read("wm.seg.mgz"), read("norm.mgz")
    labels = np.where((brain < 80) | (brain > 125), 1, np.where(brain <= 100, 128, 255))
    marks = (np.asarray(wm) == 110).astype(np.uint8)
    volumes = {
        "brain": brain.astype(np.uint8),
        "wm": wm.astype(np.uint8),
        "labels": labels.astype(np.uint8),
        "marks": marks,
        "norm_f": norm.astype("<f4") + np.float32(0.1),
    }
    for name, v in volumes.items():
        kind = 3 if v.dtype == np.dtype("<f4") else 0
        (work / name).write_bytes(v.tobytes(order="F"))
        (work / f"{name}.w").write_text(header(v.shape, kind))


def argument(work: Path, name: str) -> str:
    return f"b x{(work / name).read_bytes().hex()} {(work / f'{name}.w').read_text()}"


def freesurfer(work: Path, probe: str, names: list[str]) -> None:
    env = dict(os.environ, OMP_NUM_THREADS="1", LC_ALL="C")
    for name in names:
        volumes, command, nothing = CALLS[name]
        given = [argument(work, v) for v in volumes]
        lines = {
            "call": "@900 " + command.format(*given),
            "nothing": "@900 " + nothing.format(*given),
        }
        times = {}
        for what, line in lines.items():
            batch = work / "batch"
            batch.write_text(line + "\n")
            best = None
            for _ in range(3 if what == "nothing" else 2):
                r0, t0 = resource.getrusage(resource.RUSAGE_CHILDREN), time.monotonic()
                out = subprocess.run(
                    [probe, "batch", str(batch)],
                    env=env,
                    cwd=work,
                    capture_output=True,
                    check=False,
                )
                r1, t1 = resource.getrusage(resource.RUSAGE_CHILDREN), time.monotonic()
                if b"TIMEOUT" in out.stdout[:20] or b"CRASH" in out.stdout[:20]:
                    print(name, what, out.stdout[:40])
                cpu = r1.ru_utime + r1.ru_stime - r0.ru_utime - r0.ru_stime
                best = min(best, (cpu, t1 - t0)) if best else (cpu, t1 - t0)
            times[what] = best
        cpu = times["call"][0] - times["nothing"][0]
        print(
            f"{name:20} {1000 * cpu:9.0f} ms of processor time (wall {1000 * (times['call'][1] - times['nothing'][1]):.0f})",
            flush=True,
        )


def larmorx(work: Path, candidate: str, threads: str, names: list[str]) -> None:
    for name in names:
        subprocess.run([candidate, "time", name, str(work), "5", *threads.split(",")], check=False)


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("what", choices=["inputs", "freesurfer", "larmorx"])
    ap.add_argument("rest", nargs="+")
    a = ap.parse_args()
    if a.what == "inputs":
        make_inputs(Path(a.rest[0]), Path(a.rest[1]))
    elif a.what == "freesurfer":
        freesurfer(Path(a.rest[0]).resolve(), a.rest[1], a.rest[2:] or list(CALLS))
    else:
        larmorx(Path(a.rest[0]).resolve(), a.rest[1], a.rest[2], a.rest[3:] or list(CALLS))
    return 0


if __name__ == "__main__":
    sys.exit(main())
