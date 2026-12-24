# SPDX-License-Identifier: Apache-2.0
"""recon-all's recorded mris_register calls replayed with the port, compared with the recordings.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

mris_register runs inside rca-surfreg (one call per hemisphere, 24 in the 12 runs of
``oracles/freesurfer-8.2.0/runs``: `-curv -threads N <surf>/<h>.sphere <atlas> <surf>/<h>.sphere.reg`).
Each call is run on the recorded subject's own files, its output into a scratch folder:

- the surface: every byte from the counts on, up to the command lines' tag, against the recorded
  ``<h>.sphere.reg`` (the line ``created by <user> on <date>`` and the command line differ by design);
- the messages: the port's standard output against the call's part of ``recon-all.log``, line by line
  (the folder, the times and the memory masked; the log also holds the standard error).

``--mode fix`` is the default: the same file, as no defect is corrected on this call and
mris_register takes the C library's own functions by default (the user, 2026-12-23). With
``--rounding exact`` the exactly rounded functions: how far the surface then lies from the recording.

    boxed.sh 12 python -P validation/probes/fs-register/replay.py <larmorx-freesurfer> --jobs 3 --threads 1
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel.freesurfer as nfs
import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

ATLAS = "average/{h}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
MASKS = (
    (r"^cwd .*", "cwd X"),
    (r"^cmdline .*", "cmdline X"),
    (r"(took ) *[0-9.]+", r"\1X"),
    (r"(done ) *[0-9.]+ min", r"\1X min"),
    (r"(starting=)[0-9.]+", r"\1X"),
    (r"(VmPeak ) *[0-9]+", r"\1X"),
    (r"^FSRUNTIME@ mris_register .*", "FSRUNTIME@ X"),
    (r"host= *[^,]*", "host=X"),
)


def body(p: Path) -> bytes:
    """The file from its counts on, up to the command lines' tag."""
    b = p.read_bytes()
    b = b[b.index(b"\n\n") :]
    k = b.find(b"ProgramName:")
    return b[: k - 12] if k >= 0 else b


def masked(text: str) -> list[str]:
    out = []
    for line in text.replace("\r", "\n").splitlines():
        for a, b in MASKS:
            line = re.sub(a, b, line)
        out.append(line)
    return out


def recorded_messages(log: Path, hemi: str) -> list[str]:
    """The log's lines of the hemisphere's call: from its command line to its run time."""
    lines = log.read_text(errors="replace").splitlines()
    at = [
        k
        for k, x in enumerate(lines)
        if x.startswith("cmdline mris_register") and f"/{hemi}.sphere " in x
    ]
    end = next(
        k for k in range(at[-1], len(lines)) if lines[k].startswith("FSRUNTIME@ mris_register")
    )
    return masked("\n".join(lines[at[-1] : end + 1]))


def one(
    run: Path,
    hemi: str,
    port: Path,
    options: list[str],
    threads: int,
    home: Path,
    keep: Path | None,
) -> tuple[bool, str]:
    surf = next(s for s in run.glob("subjects/*/surf") if "fsaverage" not in str(s))
    env = {"PATH": "/usr/bin:/bin", "HOME": os.environ["HOME"], **freesurfer_env()}
    with tempfile.TemporaryDirectory(dir=keep) as t:
        out = Path(t) / f"{hemi}.sphere.reg"
        args = ["mris_register", "-curv", "-threads", str(threads), str(surf / f"{hemi}.sphere"),
                str(home / ATLAS.format(h=hemi)), str(out)]  # fmt: skip
        start = time.monotonic()
        r = subprocess.run([str(port), *options, "freesurfer", *args], env=env,
                           capture_output=True, text=True, errors="replace", check=False)  # fmt: skip
        took = time.monotonic() - start
        name = f"{run.name} {hemi}"
        if r.returncode or not out.exists():
            return False, f"{name}: status {r.returncode} {r.stderr[-300:]}"
        rec = surf / f"{hemi}.sphere.reg"
        same = body(rec) == body(out)
        a, b = nfs.read_geometry(str(rec))[0], nfs.read_geometry(str(out))[0]
        far = np.linalg.norm(a - b, axis=1)
        log = recorded_messages(surf.parent / "scripts" / "recon-all.log", hemi)
        mine = masked(r.stdout)
        mine = mine[next(k for k, x in enumerate(mine) if x.startswith("cmdline")) :]
        # the log holds both streams: every line of the port's output in the log's order
        k = 0
        for line in mine:
            while k < len(log) and log[k] != line:
                k += 1
            k += 1
        said = k <= len(log)
        text = f"{name}: {'REPRODUCED' if same else 'DIFFERS'}, messages {'SAME' if said else 'DIFFER'}, {took:.0f} s"
        if not same:
            text += f"; {int((far > 0).sum())} of {len(far)} vertices moved, mean {far.mean():.4g}, 99 % within {np.percentile(far, 99):.4g}, at most {far.max():.4g} mm"
        return same and said, text


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("port", type=Path)
    ap.add_argument("--jobs", type=int, default=1)
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--mode", choices=("reproduce", "fix"), default="reproduce")
    ap.add_argument("--rounding", choices=("auto", "exact", "original"), default="auto")
    ap.add_argument("--only", default="", help="runs whose name contains this")
    ap.add_argument("--work", type=Path, help="the scratch folder's parent")
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    runs = [r for r in sorted((ws / "oracles/freesurfer-8.2.0/runs").iterdir())
            if re.search(r"-(classic|v8)$", r.name) and a.only in r.name]  # fmt: skip
    calls = [(r, h) for r in runs for h in ("lh", "rh")]
    # the recordings made at one thread: the same inputs and results (the files differ in the names
    # of folders they hold), so a call reproduced is theirs too
    for r in runs:
        other = r.with_name(r.name + "-1thread")
        if not other.is_dir():
            continue
        pair = [
            next(s for s in x.glob("subjects/*/surf") if "fsaverage" not in str(s))
            for x in (r, other)
        ]
        same = True
        for h in ("lh", "rh"):
            for n in ("sphere", "smoothwm", "sphere.reg"):
                p, q = (nfs.read_geometry(str(d / f"{h}.{n}")) for d in pair)
                same &= np.array_equal(p[0], q[0]) and np.array_equal(p[1], q[1])
            same &= (pair[0] / f"{h}.sulc").read_bytes() == (pair[1] / f"{h}.sulc").read_bytes()
        text = "the SAME as" if same else "OTHER than"
        print(f"{other.name}: inputs and results {text} the four-thread recording's", flush=True)
    options = ["--upstream-defects", a.mode, "--rounding", a.rounding]
    good = 0
    with ThreadPoolExecutor(a.jobs) as pool:
        futures = [
            pool.submit(one, r, h, a.port.resolve(), options, a.threads, ws / FS_HOME, a.work)
            for r, h in calls
        ]
        for f in futures:
            ok, text = f.result()
            good += ok
            print(text, flush=True)
    print(
        f"REPLAY-{'PASS' if good == len(calls) else 'FAIL'} {good} of {len(calls)} ({a.mode}, {a.threads} threads{'' if a.rounding == 'auto' else ', rounding ' + a.rounding})"
    )
    return 0 if good == len(calls) else 1


if __name__ == "__main__":
    raise SystemExit(main())
