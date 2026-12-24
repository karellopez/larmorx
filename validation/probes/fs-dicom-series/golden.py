# SPDX-License-Identifier: Apache-2.0
"""The official programs' SHA-256 for crates-freesurfer/larmorx-freesurfer-volumes/tests/
fs_dicom_series_official.rs: small seeded DICOM series, each read by one call.

    python -P validation/probes/fs-dicom-series/golden.py [--n 240] [--scratch FOLDER]

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS. The example ``fs_dicom_series_probe`` makes the cases'
folders; the official program runs in each; the example then compares and prints the constants."""

from __future__ import annotations

import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check import REPO, variables  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

EXAMPLE = REPO / "crates-freesurfer/target/release/examples/fs_dicom_series_probe"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--n", type=int, default=240)
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    args = ap.parse_args()
    home = workspace() / FS_HOME / "bin"
    with tempfile.TemporaryDirectory(dir=args.scratch) as scratch:
        made = subprocess.run(
            [EXAMPLE, "make", scratch, str(args.n)], check=True, capture_output=True, text=True
        )
        for row in made.stdout.splitlines():
            k, *call = row.split("\t")
            more, call = variables(call)
            env = {
                "PATH": f"{home}:/usr/bin:/bin",
                "LC_ALL": "C",
                "LANG": "C",
                "OMP_NUM_THREADS": "1",
                "FS_DISABLE_LANG": "1",
                "USER": "probe",
                **freesurfer_env(),
                **more,
            }
            done = oracle_cache.run(
                call,
                env=env,
                cwd=Path(scratch) / k,
                outputs=[Path(scratch) / k],
                policy=oracle_cache.Policy(
                    threads=1, family="freesurfer", never="its folder is made anew for each run"
                ),
                timeout=120,
                runner="fs-dicom-series-golden",
                inputs=[],
            )
            status = done.returncode if done.returncode >= 0 else 128 - done.returncode
            (Path(scratch) / f"{k}.status").write_text(str(status), encoding="utf-8")
            for name, text in (("out", done.stdout), ("err", done.stderr)):
                data = text.encode("utf-8", "surrogateescape") if isinstance(text, str) else text
                data = data.replace(f"{home}/".encode(), b"")
                (Path(scratch) / f"{k}.{name}").write_bytes(data)
        return subprocess.run([EXAMPLE, "compare", scratch, str(args.n)], check=False).returncode


if __name__ == "__main__":
    sys.exit(main())
