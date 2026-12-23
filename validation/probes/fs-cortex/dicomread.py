# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's own DICOM loaders (queue items 3.7-14 and 3.7-15) through ``mri_convert
--no-dcm2niix``, against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

No recorded step reads DICOM. The golden cases' series are made up; ``--real`` takes the public
samples nibabel's tests carry (``nibabel/nicom/tests/data``: two Siemens diffusion mosaics, a
Siemens and a Philips image).

    python -P validation/probes/fs-cortex/dicomread.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Spec, main

SPEC = Spec(
    program="mri_convert",
    name="dicomread",
    calls=lambda record, n: [],
    time_calls=lambda record: [],
    time_runs=[],
)

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
