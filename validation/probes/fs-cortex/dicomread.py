# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's own DICOM loaders (queue items 3.7-14 and 3.7-15) through ``mri_convert
--no-dcm2niix``, against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

No recorded step reads DICOM. The golden cases' series are made up; ``--extra`` also takes the public
samples of nibabel's tests (``nibabel/nicom/tests/data``, MIT, in the workspace's clone: two Siemens
diffusion mosaics, two Siemens images, two multi-frame files, a rescaled one and a compressed one). The compressed one is not read by the port (FS-2134): it is left out of the comparison.

    python -P validation/probes/fs-cortex/dicomread.py --golden --compare <larmorx-freesurfer>
    python -P validation/probes/fs-cortex/dicomread.py --extra <larmorx-freesurfer>
"""

from __future__ import annotations

import gzip
import hashlib
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Spec, main
from larmorx_validation.oracle_cache.store import workspace

#: folder: its files, each from nibabel's
SAMPLES = {
    "dwi": {"a0.dcm": "siemens_dwi_0.dcm.gz", "a1.dcm": "siemens_dwi_1000.dcm.gz"},
    "one": {"0.dcm": "0.dcm", "1.dcm": "1.dcm"},
    "philips": {"p.dcm": "philips_mprage.dcm.gz"},
    "frames": {"f.dcm": "4d_multiframe_test.dcm"},
    "rescale": {"r.dcm": "decimal_rescale.dcm"},
    # (one folder of several makers' files: what one lacks is the last one's read)
    "mixed": {
        "a.dcm": "decimal_rescale.dcm",
        "b.dcm": "philips_mprage.dcm.gz",
        "c.dcm": "4d_multiframe_test.dcm",
    },
}


CALLS = {
    **{
        f"{folder}-{Path(name).stem}": ["--no-dcm2niix", f"{folder}/{name}", "o.mgh"]
        for folder, files in SAMPLES.items()
        for name in files
    },
    "dwi-siemens": ["-it", "siemens", "dwi/a0.dcm", "o.mgh"],
    "dwi-dicom": ["--no-dcm2niix", "-it", "dicom", "dwi/a0.dcm", "o.mgh"],
    "one-oldest": ["--no-dcm2niix", "-dicomread0", "one/0.dcm", "o.mgh"],
}


def lay_out(name: str, folder: Path) -> None:
    """The folder of samples a call reads."""
    kind = name.split("-")[0]
    source = Path(workspace() or ".") / "nibabel" / "nibabel" / "nicom" / "tests" / "data"
    for to, origin in SAMPLES.get(kind, {}).items() if name in CALLS else ():
        b = (source / origin).read_bytes()
        (folder / kind).mkdir(exist_ok=True)
        (folder / kind / to).write_bytes(gzip.decompress(b) if origin.endswith(".gz") else b)


def digest(p: Path) -> str:
    """A volume's SHA-256 without the time of its command line."""
    b = re.sub(rb"TimeStamp: \S+", b"TimeStamp:", p.read_bytes())
    return hashlib.sha256(b).hexdigest()


SPEC = Spec(
    program="mri_convert",
    name="dicomread",
    calls=lambda record, n: [],
    time_calls=lambda record: [],
    time_runs=[],
    extra=[
        # (its message holds the file's whole path in a golden test's folder)
        ("not-dicom", ["--no-dcm2niix", "-it", "dicom", "slices/notes.txt", "o.mgh"]),
        *CALLS.items(),
    ],
    extra_inputs=lay_out,
    digest=digest,
)

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
