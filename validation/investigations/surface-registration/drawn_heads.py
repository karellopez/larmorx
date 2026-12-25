# SPDX-License-Identifier: Apache-2.0
"""``python -P drawn_heads.py choose|fetch [head ...] [--jobs N]``: fifty people whose parcels were drawn by hand.

Mindboggle-101 (Klein and Tourville, Frontiers in Neuroscience 6:171, 2012, doi 10.3389/fnins.2012.00171;
https://osf.io/nhtur, CC BY 4.0): FreeSurfer 5.0 and 5.1 surfaces of 101 healthy people with 31 parcels a
half of the brain. An automatic labelling (FreeSurfer's, after its own registration) was the start; a rater
then moved every border by hand to the sulci and landmarks of the protocol, on the person's own surface. The
data are used here for measuring only and are not in this repository.

``choose`` writes ``drawn_heads.json`` before anything of them is downloaded: the first ten by number of
each of the five large groups (one person of NKI-TRT-20 who is in NKI-RS-22 too is passed over), and for
MSM the first of each group and the second of the first one. ``fetch`` reads each person's archive (about
250 MB) as a stream and keeps what the bench reads (some 35 MB) in
``oracles/inputs/surface-registration/downloads/<head>/``, with each file's SHA-256 in the list the first time and
compared afterwards; ``prepare.py`` turns them into the bench's inputs and removes them."""

from __future__ import annotations

import hashlib
import json
import sys
import tarfile
import urllib.request
from concurrent.futures import ThreadPoolExecutor

from common import HERE, WORK, save_json

LIST = HERE / "drawn_heads.json"
FILES = "https://api.osf.io/v2/nodes/wzqmg/files/osfstorage/?page[size]=100"
GROUPS = ("HLN-12", "MMRR-21", "NKI-RS-22", "NKI-TRT-20", "OASIS-TRT-20")
#: The person of NKI-RS-22-3 (both are 1427581 of the Nathan Kline Institute).
TWICE = ("NKI-TRT-20-5",)
COUNT = 10
SURF = ("sphere", "sphere.reg", "sulc", "curv", "thickness", "white", "pial")
LABEL = ("aparc.annot", "aparc.a2009s.annot", "cortex.label", "labels.DKT31.manual.annot")


def ask(url: str):
    request = urllib.request.Request(url, headers={"User-Agent": "python-urllib"})
    return urllib.request.urlopen(request, timeout=300)


def choose() -> None:
    if LIST.is_file():
        raise SystemExit(f"{LIST} is there: the choice was made")
    files, url = {}, FILES
    while url:
        with ask(url) as f:
            page = json.load(f)
        files |= {d["attributes"]["name"]: d for d in page["data"]}
        url = page["links"].get("next")
    heads = {}
    for k, group in enumerate(GROUPS):
        numbers = [n for n in range(1, 40) if f"{group}-{n}" not in TWICE]
        numbers = [n for n in numbers if f"{group}-{n}.tar.gz" in files][:COUNT]
        assert len(numbers) == COUNT, group
        for i, n in enumerate(numbers):
            d = files[f"{group}-{n}.tar.gz"]
            heads[f"{group}-{n}"] = {
                "group": group,
                "url": d["links"]["download"],
                "size": d["attributes"]["size"],
                "archive_sha256": d["attributes"]["extra"]["hashes"]["sha256"],
                "msm": i == 0 or (k == 0 and i == 1),
            }
    save_json(LIST, {"heads": heads, "licence": "CC BY 4.0", "source": "https://osf.io/nhtur"})
    print(len(heads), "heads,", round(sum(h["size"] for h in heads.values()) / 1e9, 1), "GB")


def fetch(name: str, head: dict) -> dict[str, str]:
    """The files of one person, from the stream; their check sums."""
    out = WORK / "downloads" / name
    out.mkdir(parents=True, exist_ok=True)
    want = {f"surf/{h}.{w}" for h in ("lh", "rh") for w in SURF}
    want |= {f"label/{h}.{w}" for h in ("lh", "rh") for w in LABEL} | {"scripts/build-stamp.txt"}
    sums = {}
    with ask(head["url"]) as f, tarfile.open(fileobj=f, mode="r|gz") as archive:
        for member in archive:
            key = "/".join(member.name.split("/")[-2:])
            # (the last file of a name counts, as when the archive is unpacked)
            if member.isfile() and key in want and f"/{name}/" in f"/{member.name}":
                data = archive.extractfile(member).read()
                (out / key.split("/")[1]).write_bytes(data)
                sums[key.split("/")[1]] = hashlib.sha256(data).hexdigest()
    # (HLN-12-3 has no left aparc.a2009s; not every archive has the stamp)
    may = {"scripts/build-stamp.txt", "label/lh.aparc.a2009s.annot", "label/rh.aparc.a2009s.annot"}
    missing = want - may - {k for k in want if k.split("/")[1] in sums}
    assert not missing, (name, sorted(missing))
    old = head.get("sha256", sums)
    assert old == sums, f"{name}: a file changed"
    print("fetched", name, len(sums), flush=True)
    return sums


def main() -> None:
    if sys.argv[1] == "choose":
        choose()
        return
    argv = sys.argv[2:]
    jobs = int(argv[argv.index("--jobs") + 1]) if "--jobs" in argv else 4
    names = [a for a in argv if not a.startswith("--") and not a.isdigit()]
    whole = json.loads(LIST.read_text(encoding="utf-8"))
    names = names or [n for n, h in whole["heads"].items() if "sha256" not in h]
    with ThreadPoolExecutor(jobs) as pool:
        for name, sums in zip(
            names, pool.map(lambda n: fetch(n, whole["heads"][n]), names), strict=True
        ):
            whole["heads"][name]["sha256"] = sums
            save_json(LIST, whole)
    print("FETCHED", len(names))


if __name__ == "__main__":
    main()
