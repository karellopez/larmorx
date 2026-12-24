# SPDX-License-Identifier: Apache-2.0
"""ANTs and larmorx side by side on image files of any format, without the parity harness: a quick
look while a reader or a writer is being written. See README.md.

    python compare.py --larmorx <program> read <file> ...      # each file, in 2D, 3D and 4D
    python compare.py --larmorx <program> write <.ending> ...  # each ending, from made images
"""

from __future__ import annotations

import argparse
import os
import subprocess
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.parity.ants_format_files import difference
from larmorx_validation.parity.ants_programs import ants_bin


def run(program: list[str], words: list[str], folder: Path, mode: str) -> tuple[int, str]:
    env = {
        **os.environ,
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1",
        "LARMORX_UPSTREAM_DEFECTS": mode,
    }
    p = subprocess.run([*program, *words], cwd=folder, env=env, capture_output=True, check=False)
    lines = (p.stderr or p.stdout).decode("utf-8", "replace").strip().splitlines()
    return p.returncode, lines[-1][:160] if lines else ""


def images(folder: Path) -> dict[int, Path]:
    rng = np.random.default_rng(1)
    out = {}
    for dim, shape in ((2, (7, 6)), (3, (7, 6, 5)), (4, (7, 6, 5, 4))):
        out[dim] = folder / f"in{dim}.nii"
        values = rng.uniform(-40, 400, shape).astype(np.float32)
        nib.save(nib.Nifti1Image(values, np.diag([-2.0, 2.5, 3.0, 1.0])), out[dim])
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--larmorx", required=True)
    parser.add_argument("--mode", default="reproduce", choices=("reproduce", "fix"))
    parser.add_argument("what", choices=("read", "write"))
    parser.add_argument("names", nargs="+")
    a = parser.parse_args()
    ours = [str(Path(a.larmorx).resolve()), "ants", "ImageMath"]
    programs = {"ANTs": [str(ants_bin() / "ImageMath")], "larmorx": ours}
    same = other = 0
    with tempfile.TemporaryDirectory(prefix="lx-formats-") as tmp:
        made = images(Path(tmp))
        jobs = []
        for name in a.names:
            if a.what == "read":
                source = str(Path(name).resolve())
                jobs += [(f"{name}, {d}D", "o.nii", d, ["m", source, "2"]) for d in (2, 3, 4)]
                jobs.append((f"{name}, in place", "o.nrrd", 3, ["Normalize", source]))
            else:
                for d, image in made.items():
                    jobs.append((f"{name}, {d}D", f"o{name}", d, ["m", str(image), "2"]))
                    jobs.append((f"{name}, {d}D 8-bit", f"o{name}", d, ["Byte", str(image)]))
        for k, (label, output, dim, words) in enumerate(jobs):
            ended = {}
            for who, program in programs.items():
                folder = Path(tmp) / f"{k}-{who}"
                folder.mkdir()
                argv = [str(dim), output, *words]
                ended[who] = (*run(program, argv, folder, a.mode), folder / output)
            wrote = [code == 0 and path.exists() for code, _, path in ended.values()]
            if all(wrote):
                ok, detail = difference(*(path for *_, path in ended.values()))
            else:
                ok = not any(wrote)
                detail = "; ".join(
                    f"{who}: {code} {text}" for who, (code, text, _) in ended.items()
                )
            same, other = same + ok, other + (not ok)
            print("same " if ok else "OTHER", label, "-", detail)
    print(f"{same} the same, {other} other")


if __name__ == "__main__":
    main()
