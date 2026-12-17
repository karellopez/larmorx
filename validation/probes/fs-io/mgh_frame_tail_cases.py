# SPDX-License-Identifier: Apache-2.0
"""FS-1485 (track E's relay 33, rule A; the replica's relay 71 of track A): ``mghRead`` asked for
one frame, or for the first frames, of a volume of more frames, against FreeSurfer 8.2.0's code.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions; running fsio is a
black-box run of FreeSurfer's code).

Hand-made ``.mgh``/``.mgz`` files (a float volume of 2 x 1 x 1 voxels and three frames, then TR
2000, flip angle 0.5, TE 30, TI 900, field of view 256 and a command-line tag) read by the probe's
``mgr`` (``mghRead`` with voxels and a frame; the volume's fields printed): frames 0, 1 and 2, the
first two (-2), all three (-3) and every frame (-1), plain and compressed, with and without
``FS_MGZIO_USEVOXELBUFREAD``. FreeSurfer reads the parameters and the tag from the frames it did
not read; the port's default passes over them first. Runs ``fsio`` through the oracle-output cache
and the port's example ``fs_io_probe`` in both modes and prints each case: ``SAME`` when
``reproduce`` gives FreeSurfer's line, ``MARKED`` when the port marks it ``SKIP``/``VARY`` (FreeSurfer
ends at an allocation sized by the voxels' bytes, or crashes: FS-256 with the voxel buffer and a
frame after the first); with whether ``fix`` gives FreeSurfer's line too (expected: FS-1485's
notice, and ``fix differs`` where the line is comparable, exactly where frames are left after those
read). ``PASS`` at the end when every case is as expected.

    python -P validation/probes/fs-io/mgh_frame_tail_cases.py   (inside scripts/orchestration/boxed.sh)
"""

from __future__ import annotations

import gzip
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import check  # noqa: E402
from check import oracle_cache, workspace  # noqa: E402

NF = 3


def volume() -> bytes:
    b = b"".join(struct.pack(">i", v) for v in (1, 2, 1, 1, NF, 3, 0)) + struct.pack(">h", 0)
    b += bytes(254)
    b += b"".join(struct.pack(">f", 100.0 * (f + 1) + i) for f in range(NF) for i in range(2))
    b += b"".join(struct.pack(">f", v) for v in (2000.0, 0.5, 30.0, 900.0, 256.0))
    return b + struct.pack(">i", 3) + struct.pack(">q", 5) + b"hello"


def bare() -> bytes:
    """Four frames of 2 x 1 x 1 floats and nothing after them, the last voxel 0: FreeSurfer reads
    the parameters from the frames not read and a tag of type 0 (the end) from that voxel, so
    its line is comparable."""
    b = b"".join(struct.pack(">i", v) for v in (1, 2, 1, 1, 4, 3, 0)) + struct.pack(">h", 0)
    b += bytes(254)
    vals = [100.0 * (f + 1) + i for f in range(4) for i in range(2)]
    vals[-1] = 0.0
    return b + b"".join(struct.pack(">f", v) for v in vals)


def case(frame: int, gz: bool, env: int, raw: bytes | None = None) -> str:
    raw = volume() if raw is None else raw
    name = b"w/a.mgz" if gz else b"w/a.mgh"
    body = gzip.compress(raw, mtime=0) if gz else raw
    hexname = name.hex()
    return f"mgr 0 {env} 1 {frame} x{hexname} F{hexname}:{len(body)}+0:{body.hex()}"


# (frame, frames left after those read)
FRAMES = [(0, True), (1, True), (2, False), (-2, True), (-3, False), (-1, False)]
CASES = [
    (case(fr, gz, env), f"frame {fr} {'mgz' if gz else 'mgh'}{' voxelbuf' if env else ''}", left)
    for gz in (False, True)
    for env in (0, 2)
    for fr, left in FRAMES
] + [
    (case(fr, gz, 0, bare()), f"bare frame {fr} {'mgz' if gz else 'mgh'}", left)
    for gz in (False, True)
    for fr, left in [(0, True), (-2, True), (3, False)]
]


def main() -> int:
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = check.probe_binary(ws)
    port = check.port_binary(6)
    path = ws / "oracles" / "inputs" / "fs-io" / "mgh-frame-tail-cases.txt"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(c for c, _, _ in CASES) + "\n", encoding="utf-8")
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1"}
    done = oracle_cache.run(
        [exe, path],
        env=env,
        policy=oracle_cache.Policy(threads=1, family="freesurfer"),
        timeout=600,
        runner="fs-io-probe",
    )
    official = done.stdout.splitlines()
    out = {
        mode: subprocess.run(
            [str(port), "run", str(path), mode], check=True, capture_output=True, text=True
        ).stdout.splitlines()
        for mode in ("reproduce", "fix")
    }
    bad = 0
    for i, (_case, what, left) in enumerate(CASES):
        body, _, ids = out["reproduce"][i].partition("\t")
        same = check.matches(official[i], body)
        marked = "SKIP" in ids or "VARY" in ids
        fbody, _, fids = out["fix"][i].partition("\t")
        fix_same = check.matches(official[i], fbody)
        # fix: FS-1485's notice exactly where frames are left; where FreeSurfer's line is
        # comparable, the same line without frames left and another with them
        ok = (same or marked) and ("FS-1485" in fids) == left and (marked or fix_same != left)
        bad += not ok
        fix = "fix the same" if fix_same else "fix differs"
        verdict = "SAME" if same else "MARKED" if marked else "DIFFERS"
        print(f"{verdict}  {what}  [{ids}; {fix}: {fids}]{'' if ok else '  <- NOT AS EXPECTED'}")
        if not same and not marked:
            print(f"  official  {official[i][:300]}")
            print(f"  reproduce {body[:300]}")
    print("FAIL" if bad else "PASS", bad)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
