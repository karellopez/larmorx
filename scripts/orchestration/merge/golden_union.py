# SPDX-License-Identifier: Apache-2.0

"""golden_union.py: tests/golden/golden.json in a merge: the cases of both sides, joined as data. Stops when both sides changed one case differently."""

import json
import subprocess
import sys
from pathlib import Path

P = "tests/golden/golden.json"


def show(stage):
    return subprocess.run(
        ["git", "show", f":{stage}:{P}"], capture_output=True, text=True, check=True
    ).stdout


base, ours, theirs = (json.loads(show(s)) for s in (1, 2, 3))


def join(b, o, t, path=""):
    out = {}
    for k in list(o) + [k for k in t if k not in o]:
        x, y, z = b.get(k), o.get(k), t.get(k)
        if y == z:
            out[k] = y
        elif y == x:
            v = z
            out.update({k: v} if v is not None else {})
        elif z == x:
            v = y
            out.update({k: v} if v is not None else {})
        elif isinstance(y, dict) and isinstance(z, dict) and path.count("/") < 1:
            out[k] = join(x or {}, y, z, f"{path}/{k}")
        elif not isinstance(y, dict) and not path:
            out[k] = y
            print("top-level value kept from ours:", k, str(y)[:60], "| theirs", str(z)[:60])
        else:
            sys.exit(f"both sides changed {path}/{k}")
    return out


new = join(base, ours, theirs)
lines = show(2)
sys.path.insert(0, "tests/golden")
print({k: (len(v) if isinstance(v, dict) else v) for k, v in new.items()}.__repr__()[:400])
Path(sys.argv[1]).write_text(json.dumps(new))
