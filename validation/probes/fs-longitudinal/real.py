# SPDX-License-Identifier: Apache-2.0
"""The longitudinal stream's last programs on a recorded head's own volumes: FreeSurfer 8.2.0's
program and the port in turn, their files, output, time and memory.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replicas).

The volumes (256 cubed) are copied from a recorded run (read only); the second time point is the
head moved a little: its labels, white-matter labels and intensities through a small rotation with
FreeSurfer's own ``mri_vol2vol``. Calls: ``mri_diff`` as recon-all makes it (``--pix-only --ssd``), with
its difference volume, on labels, and on two morphs; ``mri_fuse_segmentations`` of two time points, one
through its transform; ``mri_compile_edits`` on a subject with edits; ``mri_concatenate_lta``.

    python -P validation/probes/fs-longitudinal/real.py <larmorx-freesurfer> [--rounds 3] [--json out]

``SAME``: the exit status, the streams (the folder, the time and the memory masked) and every file.
One thread on both sides (none of these programs has threads). Run it boxed; the times are first
estimates on a busy machine (the load is printed).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import resource
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer.files import compare  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

RUN = "ds000005-sub-01-classic"
ROWS = "0.9994 -0.0349 0 1.5\n0.0349 0.9994 0 -2.25\n0 0 1 0.75\n0 0 0 1\n"
NOTICE = re.compile(r"^larmorx: .*\n", re.M)

CALLS = {
    "diff-ssd": ["mri_diff", "--pix-only", "--ssd", "norm.mgz", "nu.mgz"],
    "diff-volume": ["mri_diff", "norm.mgz", "nu.mgz", "--diff", "o.mgz", "--log", "o.log",
                    "--avg-diff", "o.avg", "--rms"],
    "diff-same": ["mri_diff", "norm.mgz", "norm2.mgz"],
    "diff-labels": ["mri_diff", "aseg.mgz", "aseg.auto.mgz", "--segdiff", "17", "o.mgz",
                    "--no-exit-on-diff"],
    "diff-morphs": ["mri_diff", "t.m3z", "t2.m3z"],
    "fuse": ["mri_fuse_segmentations", "-a", "aseg.mgz", "aseg2.mgz", "-c", "nocc.mgz", "nocc2.mgz",
             "-n", "norm.mgz", "moved.mgz", "-t", "identity.nofile", "back.lta", "norm.mgz", "o.mgz"],
    "edits": ["mri_compile_edits", "-sdir", ".", "edited", "o.mgz"],
    "concatenate": ["mri_concatenate_lta", "-invert1", "back.lta", "back.lta", "o.lta"],
}  # fmt: skip


def fs_env(ws: Path) -> dict[str, str]:
    env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    return env


def make_inputs(ws: Path, d: Path, env: dict[str, str]) -> None:
    mri = ws / "oracles/freesurfer-8.2.0/runs" / RUN / "subjects/sub-01/mri"
    d.mkdir(parents=True)
    for to, name in (
        ("norm.mgz", "norm.mgz"), ("norm2.mgz", "norm.mgz"), ("nu.mgz", "nu.mgz"), ("aseg.mgz", "aseg.mgz"),
        ("aseg.auto.mgz", "aseg.auto.mgz"), ("nocc.mgz", "aseg.auto_noCCseg.mgz"),
        ("t.m3z", "transforms/talairach.m3z"),
    ):  # fmt: skip
        shutil.copyfile(mri / name, d / to)
    # the same morph from another head: every node elsewhere
    other = next(
        (ws / "oracles/freesurfer-8.2.0/runs/ds002422-sub-02-classic/subjects").glob("sub*")
    )
    shutil.copyfile(other / "mri/transforms/talairach.m3z", d / "t2.m3z")
    sub = d / "edited/mri"
    sub.mkdir(parents=True)
    for name in (
        "brain",
        "wm",
        "brainmask",
        "brainmask.auto",
        "brain.finalsurfs",
        "aseg",
        "aseg.auto",
    ):
        shutil.copyfile(mri / f"{name}.mgz", sub / f"{name}.mgz")
    run = {"env": {**env, "SUBJECTS_DIR": str(d)}, "cwd": d, "check": True, "capture_output": True}
    # an edit by hand: the brain's mask and the labels of another state
    subprocess.run(["mri_binarize", "--i", "aseg.mgz", "--match", "17", "53", "--inv", "--mask",
                    "aseg.mgz", "--o", "edited/mri/aseg.mgz", "--binval", "3"], **run)  # fmt: skip
    text = [
        "type      = 1",
        "nxforms   = 1",
        "mean      = 0.0000 0.0000 0.0000",
        "sigma     = 1.0000",
        "1 4 4",
    ]
    geometry = [
        "valid = 1", "filename = norm.mgz", "volume = 256 256 256", "voxelsize = 1 1 1", "xras   = -1 0 0",
        "yras   = 0 0 -1", "zras   = 0 1 0",
    ]  # fmt: skip
    info = subprocess.run(["mri_info", "--cras", "norm.mgz"], **run).stdout.decode().split()
    geometry.append("cras   = " + " ".join(info[-3:]))
    lta = (
        "\n".join(
            [*text, ROWS.rstrip(), "src volume info", *geometry, "dst volume info", *geometry]
        )
        + "\n"
    )
    (d / "to.lta").write_text(lta, encoding="utf-8")
    subprocess.run(
        ["mri_concatenate_lta", "-invert1", "to.lta", "identity.nofile", "back.lta"], **run
    )
    for name, to, how in (
        ("aseg", "aseg2", "nearest"),
        ("nocc", "nocc2", "nearest"),
        ("norm", "moved", "trilin"),
    ):
        subprocess.run(["mri_vol2vol", "--mov", f"{name}.mgz", "--targ", "norm.mgz", "--lta", "to.lta",
                        "--o", f"{to}.mgz", "--interp", how, "--keep-precision"], **run)  # fmt: skip


def run(cmd: list[str], env: dict[str, str], d: Path) -> tuple[int, str, str, float, float]:
    t = time.monotonic()
    with open(d / "stdout", "wb") as o, open(d / "stderr", "wb") as e:
        p = subprocess.Popen(cmd, env=env, cwd=d, stdout=o, stderr=e)
        _, st, use = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(st)
    seconds = time.monotonic() - t
    out = [(d / n).read_text(errors="replace") for n in ("stdout", "stderr")]
    for n in ("stdout", "stderr"):
        (d / n).unlink()
    return p.returncode, *out, seconds, use.ru_maxrss / 1024


def mask(text: str, d: Path) -> str:
    text = NOTICE.sub("", text.replace(str(d), "@DIR@"))
    text = re.sub(r"(VmPeak +)\d+", r"\1N", text)
    text = re.sub(r"took \d+ minutes and \d+ seconds", "took T", text)
    return re.sub(r"(?m)^(timestamp|FREESURFER_HOME) .*$", r"\1", text)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("port")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--only", default="")
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    port = str(Path(a.port).resolve())
    env = fs_env(ws)
    root = ws / "oracles/inputs/fs-longitudinal/real"
    if root.exists():
        shutil.rmtree(root)
    make_inputs(ws, root / "in", env)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    only = set(filter(None, a.only.split(",")))
    results, bad = {}, 0
    for name, words in CALLS.items():
        if only and name not in only:
            continue
        times: dict[str, list[float]] = {"fs": [], "port": []}
        memory: dict[str, float] = {}
        first: dict[str, tuple] = {}
        for k in range(a.rounds):
            for side in ("fs", "port", "fix"):
                if side == "fix" and k > 0:
                    continue
                d = root / "run"
                shutil.copytree(root / "in", d, copy_function=os.link)
                mode = "fix" if side == "fix" else "reproduce"
                cmd = (
                    words
                    if side == "fs"
                    else [
                        port,
                        "--n-threads",
                        "1",
                        "--upstream-defects",
                        mode,
                        "freesurfer",
                        *words,
                    ]
                )
                rc, out, err, seconds, peak = run(cmd, env, d)
                if side != "fix":
                    times[side].append(seconds)
                    memory[side] = max(peak, memory.get(side, 0))
                if k == 0:
                    keep = root / f"{name}-{side}"
                    keep.mkdir()
                    made = []
                    for p in sorted(d.rglob("*")):
                        n = str(p.relative_to(d))
                        if p.is_file() and not (root / "in" / n).exists():
                            shutil.copyfile(p, keep / n.replace("/", "_"))
                            made.append(n.replace("/", "_"))
                    first[side] = (rc, mask(out, d), mask(err, d), made)
                shutil.rmtree(d)
        verdicts = {}
        for side in ("port", "fix"):
            diffs = [
                w
                for w, x, y in zip(
                    ("status", "stdout", "stderr", "files"), first["fs"], first[side], strict=True
                )
                if x != y
            ]
            for f in first["fs"][3]:
                x, y = root / f"{name}-fs" / f, root / f"{name}-{side}" / f
                if not y.exists():
                    continue
                if x.suffix in (".log", ".avg"):
                    same = mask(x.read_text(), root / "run") == mask(y.read_text(), root / "run")
                else:
                    same = x.read_bytes() == y.read_bytes() or compare(x, y).same
                if not same:
                    diffs.append(f)
            verdicts[side] = "SAME" if not diffs else f"DIFFERS ({', '.join(diffs)})"
            if diffs and side == "port":
                bad += 1
                (root / f"{name}.txt").write_text(
                    "\n=====\n".join(map(str, [*first["fs"], *first[side]]))
                )
        med = {s: statistics.median(t) for s, t in times.items()}
        results[name] = {
            "call": " ".join(words), "status": first["fs"][0], "reproduce": verdicts["port"], "fix": verdicts["fix"],
            "seconds": {s: round(v, 2) for s, v in med.items()}, "memory_mib": {s: round(v, 1) for s, v in memory.items()},
            "load": round(os.getloadavg()[0], 1),
        }  # fmt: skip
        print(f"{name}: reproduce {verdicts['port']}, fix {verdicts['fix']}; status {first['fs'][0]}; "
              f"{med['fs']:.2f} s against {med['port']:.2f} s; {memory['fs']:.0f} against {memory['port']:.0f} MiB; "
              f"load {results[name]['load']}", flush=True)  # fmt: skip
        for side in ("fs", "port", "fix"):
            shutil.rmtree(root / f"{name}-{side}")
    shutil.rmtree(root / "in")
    if a.json:
        a.json.write_text(
            json.dumps({"run": RUN, "rounds": a.rounds, "calls": results}, indent=1) + "\n"
        )
    print("REAL-PASS" if bad == 0 else f"REAL-FAIL {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
