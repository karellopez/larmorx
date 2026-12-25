# SPDX-License-Identifier: Apache-2.0
"""Whole heads in DICOM: ``mri_convert``'s time and memory, and ``recon-all -i <file>`` up to ``orig.mgz``.

    python -P validation/probes/fs-dicom-series/heads.py [--scratch FOLDER] [--rounds 3] [--json out.json]

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS.

The heads are those of ``dcm_qa_mprage`` (a public validation set of dcm2niix's authors, two-clause BSD),
unpacked into the scratch folder: two T1-weighted ones and one of several echoes, which FreeSurfer
stacks as frames and ``recon-all`` then refuses. ``mri_convert`` runs on one of their files, FreeSurfer's and larmorx's in
turn (medians, one thread and four); ``recon-all -motioncor`` (the classic stream, ``FS_V8_XOPTS=0``) makes a subject of each,
whose volumes are compared but for the command lines and the subject's folder they hold."""

from __future__ import annotations

import argparse
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check import FS_HOME, PORT, freesurfer_env, volume, workspace

HEADS = {
    "a T1-weighted head": "6_T1_mprage_ns_sag_p2",
    "the HCP's T1-weighted protocol": "5_HCP_T1",
    "several echoes": "7_T1_memprage_5",
}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=Path, default=PORT)
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--json", type=Path)
    args = ap.parse_args()
    home = workspace() / FS_HOME
    sets = workspace() / "oracles" / "inputs" / "dcm2niix" / "qa" / "dcm_qa_mprage" / "In"
    env = {
        "PATH": f"{home}/bin:/usr/bin:/bin",
        "LC_ALL": "C",
        "FS_DISABLE_LANG": "1",
        "FS_V8_XOPTS": "0",
        "USER": "probe",
        "HOME": "/nonexistent",
        **freesurfer_env(),
    }
    port = [str(args.port.resolve()), "--upstream-defects"]
    out: dict = {"load": os.getloadavg()[0], "rounds": args.rounds, "heads": {}}
    wrong = 0
    for what, name in HEADS.items():
        with tempfile.TemporaryDirectory(dir=args.scratch) as scratch:
            at = Path(scratch)
            with zipfile.ZipFile(sets / f"{name}.zip") as z:
                z.extractall(at / "dicom")
            files = sorted((at / "dicom").rglob("*.dcm"))
            file = str(files[len(files) // 2])
            row: dict = {"files": len(files), "seconds": {}, "memory_mib": {}}
            for threads in (1, 4):
                sides = {
                    "FreeSurfer": [str(home / "bin" / "mri_convert")],
                    "larmorx": [port[0], "--n-threads", str(threads), "freesurfer", "mri_convert"],
                }
                took: dict[str, list] = {k: [] for k in sides}
                for _ in range(args.rounds):
                    for side, program in sides.items():
                        done = subprocess.run(
                            ["/usr/bin/time", "-f", "TOOK %e %M", *program, file, f"{side}.mgz"],
                            cwd=at,
                            env=env | {"OMP_NUM_THREADS": str(threads)},
                            capture_output=True,
                            text=True,
                            errors="replace",
                        )
                        found = re.search(r"TOOK ([\d.]+) (\d+)", done.stderr)
                        took[side].append((float(found[1]), int(found[2]) / 1024))
                for side, runs in took.items():
                    s = statistics.median(r[0] for r in runs)
                    row["seconds"].setdefault(side, {})[str(threads)] = round(s, 2)
                    m = max(r[1] for r in runs)
                    row["memory_mib"].setdefault(side, {})[str(threads)] = round(m, 1)
            subjects, status = {}, {}
            for side in ("official", "reproduce", "fix"):
                folder = at / side
                folder.mkdir()
                program = (
                    [str(home / "bin" / "recon-all")]
                    if side == "official"
                    else [*port, side, "--n-threads", "1", "freesurfer", "recon-all"]
                )
                done = subprocess.run(
                    [*program, "-s", "head", "-i", file, "-motioncor"],
                    cwd=at,
                    env=env | {"SUBJECTS_DIR": str(folder), "OMP_NUM_THREADS": "1"},
                    capture_output=True,
                )
                status[side] = done.returncode
                mri = folder / "head" / "mri"
                subjects[side] = {
                    str(p.relative_to(mri)): [
                        re.sub(rb"/\S*/(?=head/mri)", b"", x) if isinstance(x, bytes) else x
                        for x in (
                            volume(p.read_bytes())[0],
                            repr(volume(p.read_bytes())[1]).encode(),
                        )
                    ]
                    for p in sorted(mri.rglob("*.mgz"))
                }
            row["recon_all"] = {"status": status, "volumes": sorted(subjects["official"])}
            for side in ("reproduce", "fix"):
                same = subjects[side] == subjects["official"] and status[side] == status["official"]
                row["recon_all"][side] = "SAME" if same else "DIFFERENT"
                wrong += not same
            out["heads"][name] = {"what": what, **row}
            print(name, json.dumps(row), flush=True)
    out["load_after"] = os.getloadavg()[0]
    if args.json:
        args.json.write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    return int(bool(wrong))


if __name__ == "__main__":
    sys.exit(main())
