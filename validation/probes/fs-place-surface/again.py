# SPDX-License-Identifier: Apache-2.0
"""Calls already compared on a real head, made again with another build of the port: each surface's digest beside the
one FreeSurfer's program gave, read from the logs of the first comparison.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-place-surface/again.py <larmorx-freesurfer> \
        <calls.tsv> <folder> --official <log> [<log> ...]

<calls.tsv>: name, the rebuilt head's folder, the file with its recorded call (a line `mris_place_surface ...`), further
options; tab-separated. <log>: `real_head.py`'s output (the call's name is the file's) or lines `<name>: status <n> <n>;
<digest> <digest>; ...; <seconds> s against <seconds> s`. One JSON line per call: the options, both digests, whether they are
the same, FreeSurfer's seconds (from its log) and the port's (now). A call without an official digest is an error.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shlex
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import prog  # noqa: E402
import real_head  # noqa: E402


def whole(surf: Path) -> str:
    """The digest of the counts, the coordinates and the faces."""
    b = surf.read_bytes()
    at = b.index(b"\n\n") + 2
    nv, nf = (int.from_bytes(b[at + k : at + k + 4], "big") for k in (0, 4))
    return hashlib.sha256(b[at : at + 8 + 12 * (nv + nf)]).hexdigest()[:16]


def official(logs: list[Path]) -> dict[str, tuple[str, float]]:
    out = {}
    for p in logs:
        text = p.read_text()
        for name, digest, s in re.findall(
            r"^(\w+): status 0 0; (\w{16}) \w{16};.* ([\d.]+) s against", text, re.M
        ):
            out[name] = (digest, float(s))
        if m := re.search(r"^freesurfer: status 0, (\w{16}), ([\d.]+) s", text, re.M):
            out[p.stem] = (m.group(1), float(m.group(2)))
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("port", type=Path)
    ap.add_argument("calls", type=Path)
    ap.add_argument("folder", type=Path)
    ap.add_argument("--official", type=Path, nargs="+", required=True)
    ap.add_argument("--threads", default="4")
    a = ap.parse_args(argv)
    theirs = official(a.official)
    a.folder.mkdir(parents=True, exist_ok=True)
    bad = 0
    for line in a.calls.read_text().splitlines():
        name, head, call, options = line.split("\t")
        text = Path(call).read_text()
        words = shlex.split(re.search(r"^mris_place_surface (.*)$", text, re.M).group(1))
        words[words.index("--threads") + 1] = a.threads
        mri = next(Path(head).glob("subjects/sub-*/mri"))
        env = prog.environment(prog.workspace())
        env["SUBJECTS_DIR"] = str(mri.parents[1])
        out = (a.folder / name).resolve()
        head_words = [str(a.port.resolve()), "--n-threads", a.threads, "--upstream-defects",
                      "reproduce", "freesurfer", "mris_place_surface"]  # fmt: skip
        t0 = time.time()
        done = subprocess.run([*head_words, *words, *shlex.split(options), "--o", str(out)],
                              cwd=mri, env=env, capture_output=True, check=False)  # fmt: skip
        s = time.time() - t0
        digest, seconds = theirs[name]
        mine = [whole(out), real_head.coordinates(out)] if done.returncode == 0 else []
        same = digest in mine
        bad += not same
        shown = " ".join(w.rsplit("/", 1)[-1] for w in shlex.split(options))
        print(json.dumps({"call": name, "options": shown, "same": same, "freesurfer": digest,
                          "larmorx": mine, "official_s": round(seconds, 1), "port_s": round(s, 1),
                          "load": round(os.getloadavg()[0])}), flush=True)  # fmt: skip
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
