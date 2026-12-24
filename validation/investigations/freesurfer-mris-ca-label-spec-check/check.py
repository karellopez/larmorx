# SPDX-License-Identifier: Apache-2.0
"""recon-all's recorded ``mris_ca_label`` calls by ``model.cpp`` beside FreeSurfer's annotations and lines. CLOSED to the clean room (README.md)."""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import nibabel.freesurfer as nf
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-sphere-compare"))

import sphere as sp  # noqa: E402  (its folder)
from compare import HEADS, fs_home  # noqa: E402

ATLASES = {"aparc": "DKaparc", "aparc.a2009s": "CDaparc", "aparc.DKTatlas": "DKTaparc"}
SAYS = re.compile(
    r"average std|singular and|labels changed|changed, |total segments|filter iterations|vertices marked"
)


def said(log: Path, annot: str) -> list[str]:
    """The lines with numbers of the recorded call that writes ``annot``."""
    out: list[str] = []
    here = False
    for line in log.read_text(errors="replace").splitlines():
        if line.startswith(" mris_ca_label "):
            here = line.rstrip().endswith(annot)
        elif line.startswith("classification took"):
            here = False
        elif here and SAYS.search(line):
            out.append(" ".join(line.replace(" using min", "using min").replace("...", "").split()))
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--model", required=True)
    ap.add_argument("--work", required=True, type=Path)
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--atlases", default=",".join(ATLASES))
    ap.add_argument("--show", action="store_true")
    a = ap.parse_args()
    good = lines = right = total = 0
    for head in a.heads.split(","):
        sub = sp.recorded(head)
        raw = a.work / f"{head}.aseg"
        np.asarray(nib.load(sub / "mri" / "aseg.presurf.mgz").dataobj).astype("<i4").ravel(order="F").tofile(raw)  # fmt: skip
        for h in sp.HEMIS:
            for name in a.atlases.split(","):
                gcs = fs_home() / "average" / f"{h}.{ATLASES[name]}.atlas.acfb40.noaparc.i12.2016-08-02.gcs"  # fmt: skip
                out = a.work / f"{head}.{h}.{name}"
                run = subprocess.run([a.model, sub / "surf" / f"{h}.smoothwm", sub / "surf" / f"{h}.sphere.reg", gcs, fs_home() / "lib" / "bem", raw, sub / "label" / f"{h}.cortex.label", out, sub / "surf" / h], capture_output=True, text=True)  # fmt: skip
                if run.returncode:
                    print(f"{head} {h} {name}: status {run.returncode} {run.stderr[-300:]}")
                    continue
                ours = np.fromfile(out, "<i4")
                theirs = nf.read_annot(sub / "label" / f"{h}.{name}.annot", orig_ids=True)[0]
                off = int((ours != theirs).sum())
                want = said(sub / "scripts" / "recon-all.log", f"{h}.{name}.annot")
                got = [" ".join(x.replace(" using min", "using min").replace("...", "").split()) for x in run.stdout.splitlines() if SAYS.search(x)]  # fmt: skip
                n = sum(x == y for x, y in zip(want, got, strict=False)) if len(want) == len(got) else 0  # fmt: skip
                lines += len(want)
                right += n
                total += 1
                good += not off
                print(f"{head} {h} {name}: {off} of {len(ours)} vertices differ; {n} of {len(want)} lines equal", flush=True)  # fmt: skip
                if a.show and (off or n != len(want)):
                    for x, y in zip(want, got, strict=False):
                        print(f"   {'  ' if x == y else '! '}{x}   |   {y}")
        raw.unlink()
    print(f"{good} of {total} annotations equal; {right} of {lines} lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
