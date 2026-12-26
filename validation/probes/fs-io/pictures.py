# SPDX-License-Identifier: Apache-2.0
"""Pictures given to ``mri_convert`` (JPEG, SVS, MATLAB matrices), FreeSurfer 8.2.0's program against larmorx's (track A, relay 87).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names the replica's files).

The input is a picture for FreeSurfer when its name's ending or ``-it`` says so; its reader then goes by the ending alone. Every
file is converted by its name and with each ``-it`` of a picture, plainly and with ``-odt float`` (a colour picture cannot be written as MGH otherwise):
the exit status, both streams and the file written, ``reproduce`` as FreeSurfer's, the default the same or with a notice. A colour picture's numbers by default
(FS-1199) are compared with Pillow's own reading of the file: red + 256 green + 65536 blue.

    scripts/orchestration/boxed.sh 4 python -P validation/probes/fs-io/pictures.py --port <larmorx-freesurfer> --scratch <folder>
"""

from __future__ import annotations

import argparse
import collections
import re
import shutil
import struct
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

KINDS = ["", "mat", "svs", "jpg", "jpeg", "tif"]


def matlab(name: str, a: np.ndarray, kind: int, dtype: str) -> bytes:
    """A matrix in a MATLAB 4 file (``kind``: the header's number for the values' type)."""
    head = struct.pack("<5i", kind, a.shape[0], a.shape[1], 0, len(name) + 1)
    return head + name.encode() + b"\0" + a.astype(dtype).tobytes("F")


def make(d: Path) -> None:
    grey = np.random.default_rng(3).integers(0, 256, (12, 17)).astype(np.uint8)
    y, x = np.mgrid[:40, :56]
    g = (127 + 60 * np.sin(x / 7.0) + 50 * np.cos(y / 5.0)).astype(np.uint8)
    colour = Image.fromarray(np.stack([g, g[::-1], 255 - g], -1))
    Image.fromarray(grey).save(d / "grey.jpg", quality=90)
    colour.save(d / "colour.jpg", quality=95)
    colour.save(d / "halved.jpeg", quality=75, subsampling=2)
    colour.save(d / "progressive.jpg", quality=85, progressive=True)
    Image.fromarray(grey).save(d / "grey.svs", format="TIFF")
    colour.save(d / "colour.svs", format="TIFF")
    pages = [Image.fromarray(g), Image.fromarray(g[::-1].copy())]
    pages[0].save(d / "pages.svs", format="TIFF", save_all=True, append_images=pages[1:])
    m = np.random.default_rng(4).normal(size=(6, 5))
    for name, data in {
        "double": matlab("x", m, 0, "<f8"),
        "float": matlab("x", m, 10, "<f4"),
        "int": matlab("x", grey, 20, "<i4"),
        "short": matlab("x", grey, 30, "<i2"),
        "byte": matlab("x", grey, 50, "u1"),
        "two": matlab("x", m, 0, "<f8") + matlab("y", m + 1, 0, "<f8"),
    }.items():
        (d / f"{name}.mat").write_bytes(data)


def mask(text: str) -> str:
    return re.sub(r"^(#VMPC# \S+ VmPeak|valid   :) .*", r"\1 <M>", text, flags=re.M)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", required=True)
    ap.add_argument("--scratch", type=Path, required=True)
    a = ap.parse_args()
    ws, bad, counts = workspace(), 0, collections.Counter()
    probe = blackbox.Probe(program="mri_convert", cases=lambda *_: [], inputs={}, mask=mask, cut=True)  # fmt: skip
    a.scratch.mkdir(parents=True, exist_ok=True)
    top = Path(tempfile.mkdtemp(prefix="pictures-", dir=a.scratch))
    src = top / "in"
    src.mkdir()
    make(src)
    for f in sorted(p.name for p in src.iterdir()):
        for kind in KINDS:
            for more in ([], ["-odt", "float"]):
                words = [*(["-it", kind] if kind else []), *more, f, "o.mgz"]
                case, root = blackbox.Case(" ".join(words), words), top / "run"
                root.mkdir()
                port = lambda mode: [a.port, "--n-threads", "1", "--upstream-defects", mode, "freesurfer", "mri_convert"]  # noqa: E731  # fmt: skip
                fs, own, fix = (
                    blackbox.run_side(probe, case, c, src, root, ws, 120)
                    for c in (None, port("reproduce"), port("fix"))
                )
                for mode, got in (("reproduce", own), ("fix", fix)):
                    found = blackbox.differences(case, mode, fs, got, probe)
                    noted = mode == "fix" and bool(got[3])
                    counts[f"{mode}: " + ("the same" if not found else "noted" if noted else "DIFFERS")] += 1  # fmt: skip
                    if found and not noted:
                        bad += 1
                        print("DIFFERS", mode, words, str(found[0])[:200])
                if "FS-1199" in fix[3]:
                    rgb = np.asarray(Image.open(src / f)).astype(np.int64)
                    rgb = rgb if rgb.ndim == 3 else np.repeat(rgb[..., None], 3, -1)
                    want = (rgb @ [1, 256, 65536]).T
                    exact = np.array_equal(np.asarray(nib.load(fix[4]["o.mgz"]).dataobj)[..., 0], want)  # fmt: skip
                    counts["a colour picture's numbers: " + ("Pillow's" if exact else "NOT Pillow's")] += 1  # fmt: skip
                    bad += not exact
                shutil.rmtree(root)
    shutil.rmtree(top)
    print(dict(sorted(counts.items())))
    return bad > 0


if __name__ == "__main__":
    sys.exit(main())
