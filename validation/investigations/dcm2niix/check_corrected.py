# SPDX-License-Identifier: Apache-2.0
"""Whether the corrected answers are right: larmorx's images against voxels that are known.

    python -P check_corrected.py --made <folder of made_voxels.py>     each file's truth.txt
    python -P check_corrected.py --qa <oracles/inputs/dcm2niix/qa>     two public sets

The public sets: ``dcm_qa_rgb``, colours in every form made from one picture (its ``gen_rgb.py``;
"exact", or within the rounding its own ``verify.py`` allows), and ``dcm_qa_enh_compressed``, multi-frame
files as they were and compressed: every form must give the same image. Forms larmorx does not read
yet (JPEG 2000, JPEG-LS) are counted. Exit status 1 when an image is wrong.
"""

from __future__ import annotations

import argparse
import importlib.util
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np

WORKTREE = Path(__file__).resolve().parents[3]
PORT = WORKTREE / "target/release/examples/header_fields"
# Largest and mean difference from the picture (verify.py's own numbers).
COLOURS = {
    "rgb_interleaved": (0, 0),
    "rgb_planar": (0, 0),
    "rgb_implicit": (0, 0),
    "ybr_full": (1, 0.4),
    "native_ybr422": (4, 1.0),
    "ybr422_as444": (1, 0.4),
    "rgb_multiframe": (0, 0),
    "jpeg_lossless_sv1": (0, 0),
    "jpeg_baseline_ybr422": (90, 6.0),
    "private_sq": (90, 6.0),
    "rle": (0, 0),
    "ybr_rle": (1, 0.4),
}


def lines_of(paths: list[Path], port: Path, keep: Path | None = None) -> dict[str, list[str]]:
    """What the port prints of each file's image."""
    command = [str(port), "--image", "1"] + (["--keep", str(keep)] if keep else [])
    names = "".join(f"{p}\n" for p in paths)
    done = subprocess.run(command, input=names, capture_output=True, text=True, errors="replace")
    done.check_returncode()
    out = {}
    for part in done.stdout.split("=== ")[1:]:
        name, _, rest = part.partition("\n")
        out[name] = [x for x in rest.splitlines() if x.startswith(("@ image", "sliceOrder[0] "))]
    return out


def made(folder: Path, port: Path) -> int:
    truth = [line.split() for line in (folder / "truth.txt").read_text("utf-8").splitlines()]
    paths = [folder / name for name, *_ in truth]
    found = lines_of(paths, port)
    wrong = unordered = 0
    for path, (_, *known) in zip(paths, truth, strict=True):
        got = [x.split()[-1] for x in found[str(path)] if x.startswith("@ image[")]
        if got == known:
            continue
        if sorted(got) == sorted(known) and "sliceOrder[0] -1" in found[str(path)]:
            unordered += 1  # the reader tells no order: the original keeps the disk's
            continue
        wrong += 1
        if wrong <= 20:
            print(path.name, "slices", len(got), "of", len(known))
    right = len(paths) - wrong - unordered
    print(
        f"made files {len(paths)}: as their voxels {right}, in the disk's order {unordered}, wrong {wrong}"
    )
    return wrong


def loaded(path: Path) -> np.ndarray:
    return np.asanyarray(nib.load(path).dataobj)


def public(qa: Path, port: Path) -> int:
    wrong = 0
    with tempfile.TemporaryDirectory() as tmp:
        keep = Path(tmp)
        spec = importlib.util.spec_from_file_location("gen_rgb", qa / "dcm_qa_rgb/gen_rgb.py")
        expected = None
        try:
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            expected = module.expected
        except ModuleNotFoundError:  # it imports pydicom, which only its writer needs
            source = (qa / "dcm_qa_rgb/gen_rgb.py").read_text("utf-8")
            begin, end = source.index("ROWS, COLS"), source.index("def rgb_to_ybr_full")
            names = {"np": np, "HERE": "", "os": os}
            exec(source[begin:end], names)
            expected = names["expected"]
        for case, (most, mean) in COLOURS.items():
            path = qa / f"dcm_qa_rgb/In/{case}/{case}.dcm"
            lines_of([path], port, keep)
            image = keep / f"{path.name}.nii"
            if not image.exists():
                print("wrong: no image of", case)
                wrong += 1
                continue
            got = loaded(image)
            got = np.stack([got[c] for c in "RGB"], -1).astype(int)  # x, y, z, colours
            frames = [expected(f).astype(int) for f in range(got.shape[2])]
            want = np.stack(frames, -1).transpose(1, 0, 3, 2)
            d = np.abs(got - want)
            good = d.max() <= most and d.mean() <= mean
            wrong += not good
            print(
                f"{case}: largest difference {d.max()}, mean {d.mean():.2f}",
                "" if good else "WRONG",
            )
        folder = qa / "dcm_qa_enh_compressed/In"
        for raw in sorted((folder / "raw").iterdir()):
            answers = {}
            for form in ("raw", "jpeg", "rle"):
                got = lines_of([folder / form / raw.name], port)
                # The voxels' place in the DICOM file is not the image's.
                answers[form] = [
                    x if "[" in x else x[:224] + x[232:] for x in next(iter(got.values()))
                ]
            same = all(a == answers["raw"] and len(a) > 1 for a in answers.values())
            wrong += not same
            print(
                raw.name,
                "slices",
                len(answers["raw"]) - 1,
                "the same in every form" if same else "WRONG",
            )
    return wrong


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--made", nargs="*", type=Path, default=[])
    ap.add_argument("--qa", type=Path)
    ap.add_argument("--port", type=Path, default=PORT)
    args = ap.parse_args()
    wrong = sum(made(folder, args.port) for folder in args.made)
    if args.qa:
        wrong += public(args.qa, args.port)
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
