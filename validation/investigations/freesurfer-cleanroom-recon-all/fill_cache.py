# SPDX-License-Identifier: Apache-2.0
"""larmorx's data cache for FreeSurfer's programs filled by copies from an installed FreeSurfer, each checked against larmorx's table; no server
is asked.

    FREESURFER_HOME=<folder> python -P fill_cache.py <data cache>"""

import hashlib
import os
import re
import shutil
import sys
from pathlib import Path

TABLE = Path(__file__).resolve().parents[3] / "crates/larmorx-core/src/assets/freesurfer.rs"
ROW = re.compile(r'file\(\s*"([^"]+)",\s*([\d_]+),\s*"([0-9a-f]{64})"')


def main() -> int:
    home, to = Path(os.environ["FREESURFER_HOME"]), Path(sys.argv[1]) / "freesurfer-8.2.0"
    rows = ROW.findall(TABLE.read_text())
    wrong = []
    for name, size, digest in rows:
        data = (home / name).read_bytes()
        if (
            len(data) != int(size.replace("_", ""))
            or hashlib.sha256(data).hexdigest() != digest
        ):
            wrong.append(name)
            continue
        (to / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(home / name, to / name)
    print(f"{len(rows) - len(wrong)} of {len(rows)} files copied to {to}", *wrong)
    return int(bool(wrong))


if __name__ == "__main__":
    raise SystemExit(main())
