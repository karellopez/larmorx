# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's data files that a stream of recon-all reads, downloaded from where FreeSurfer serves them (docs/freesurfer/data-files.toml) and
laid out as FreeSurfer's own folder; every file's SHA-256 checked.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads data-files.toml).

    python -P validation/investigations/freesurfer-data-download/download.py <folder> [--stream classic] [--against <FREESURFER_HOME>]

One request after the other, --spacing seconds apart (the server refuses clients that ask quickly: annex_check.py); a file that is there and
right is not fetched again, so a stopped run goes on. Exit status 0 when nothing but files that only the package holds is missing."""

from __future__ import annotations

import argparse
import hashlib
import re
import subprocess
import sys
import tarfile
import time
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parents[3]


def sha256(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def fetch(url: str, out: Path) -> str:
    """The last HTTP status; the file stands under its name only when it is whole."""
    out.parent.mkdir(parents=True, exist_ok=True)
    part = out.with_name(out.name + ".part")
    status = "000"
    for k in range(1, 7):
        words = ["curl", "-sSL", "-A", "larmorx-test", "--max-time", "1500", "-w", "%{http_code}"]
        r = subprocess.run([*words, "-o", str(part), url], capture_output=True, text=True)
        status = r.stdout[-3:]
        if status == "200":
            part.replace(out)
            return status
        if status == "404":
            break
        time.sleep(20 * k)
    part.unlink(missing_ok=True)
    return status


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--stream", default="classic", choices=["classic", "v8", "fmriprep"])
    ap.add_argument("--against", type=Path, help="an installed FreeSurfer: compared byte for byte")
    ap.add_argument("--spacing", type=float, default=3.0)
    ap.add_argument("--toml", type=Path, default=HERE / "docs/freesurfer/data-files.toml")
    args = ap.parse_args(argv)
    table = tomllib.loads(args.toml.read_text(encoding="utf-8"))["file"]
    files = [e for e in table if args.stream in e["streams"] or not e["programs"]]

    def right(e: dict) -> bool:
        p = args.folder / e["path"]
        return p.is_file() and sha256(p) == e["sha256"]

    start = time.monotonic()
    archives = {e["url"]: e for e in files if "tarball" in e["served"] and not right(e)}
    for url, e in archives.items():
        name = args.folder / "archives" / Path(e["tag_path"]).name
        want = re.search(r"SHA256E?-s\d+--([0-9a-f]{64})", e["served"])[1]
        status = "here" if name.is_file() and sha256(name) == want else fetch(url, name)
        good = name.is_file() and sha256(name) == want
        print(f"{name.name}: HTTP {status}, checksum {good}", flush=True)
        if good:
            # (subjects/fsaverage/... from fsaverage.tar.gz: the archive's own first folder is the last one of the path)
            with tarfile.open(name) as z:
                first = z.getnames()[0].split("/")[0]
                to = args.folder / e["path"].split(f"{first}/")[0]
                z.extractall(to, filter="data")
        time.sleep(args.spacing)
    for e in files:
        if right(e) or "tarball" in e["served"]:
            continue
        if not e["url"]:
            print(f"{e['path']}: {e['served']} ({e['bytes']} bytes)", flush=True)
            continue
        status = fetch(e["url"], args.folder / e["path"])
        print(f"{e['path']}: HTTP {status}, checksum {right(e)}", flush=True)
        time.sleep(args.spacing)
    lacking = [e for e in files if not right(e)]
    print(
        f"{len(files) - len(lacking)} of {len(files)} files here and right, {time.monotonic() - start:.0f} s; lacking: {[e['path'] for e in lacking]}"
    )
    if args.against:
        other = [
            e["path"] for e in files if right(e) and sha256(args.against / e["path"]) != e["sha256"]
        ]
        print(f"other than the installed FreeSurfer's: {other}")
    return int(any(e["url"] for e in lacking))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
