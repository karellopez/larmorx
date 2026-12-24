# SPDX-License-Identifier: Apache-2.0
"""``python -P new_heads.py choose|fetch [head ...]``: people who were never used to choose a price.

``choose`` picks them by rule, before anything is downloaded, and writes ``new_heads.json``: of each
group below, the first people by number in OpenNeuro's own processing of its datasets (fMRIPrep with
FreeSurfer, bucket ``openneuro-derivatives``, licence of the source dataset) who fit the group. ``fetch``
downloads only what the bench reads (a head's surfaces, maps and parcels, about 60 MB; for the film's
heads also the BOLD series on the person's own T1w, its confounds and the middle surfaces, 40 MB),
notes each file's SHA-256 in ``new_heads.json`` the first time and compares with it afterwards.
The files go to ``oracles/inputs/surface-registration/downloads/<head>/``; ``prepare.py`` turns them into
the bench's inputs and removes them (they can be fetched again).

MSM runs on six of them, also chosen by number: the first head of six of the groups; and, for the film,
on five more adults by number."""

from __future__ import annotations

import datetime
import hashlib
import json
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from common import HERE, WORK, save_json

LIST = HERE / "new_heads.json"
DERIVED = "https://openneuro-derivatives.s3.amazonaws.com"
SOURCE = "https://s3.amazonaws.com/openneuro.org"
#: group -> (dataset, how many, youngest, oldest, how the names begin). Ages in years; a dataset
#: without ages in its table is given by its own words in the README.
GROUPS = {
    "child, 3 T": (
        ("ds000228", 2, 3, 12, "sub-pixar"),
        ("ds004697", 1, 3, 12, "sub-"),
        ("ds000120", 1, 3, 12, "sub-"),
    ),
    "teenager, 3 T": (("ds004219", 1, 13, 17, "sub-"),),
    "adult, 3 T": (
        ("ds000228", 2, 18, 40, "sub-pixar"),
        ("ds000102", 1, 18, 40, "sub-"),
        ("ds001734", 1, 18, 40, "sub-"),
        ("ds000243", 1, 18, 40, "sub-"),
        ("ds004496", 1, 18, 40, "sub-"),
    ),
    "over 60, 3 T": (
        ("ds002366", 1, 60, 99, "sub-"),
        ("ds002872", 1, 60, 99, "sub-"),
        ("ds004725", 1, 60, 99, "sub-"),
        ("ds005374", 1, 60, 99, "sub-"),
        ("ds000245", 1, 60, 99, "sub-"),
    ),
    "adult, 1.5 T": (
        ("ds000108", 1, 18, 99, "sub-"),
        ("ds000203", 1, 18, 99, "sub-"),
        ("ds003500", 1, 18, 99, "sub-"),
        ("ds002422", 1, 18, 99, "sub-"),
    ),
    "brain tumour, 3 T": (
        ("ds001226", 3, 18, 99, "sub-PAT"),
        ("ds005597", 1, None, None, "sub-"),
    ),
    "adult, 7 T": (("ds004056", 1, 18, 99, "sub-"), ("ds002776", 1, 18, 99, "sub-")),
}
#: The film: everybody in ds000228 saw the same one (Richardson and others 2018). Adults and children
#: by number, the four of the groups above among them.
FILM = (("ds000228", 12, 18, 40, "sub-pixar"), ("ds000228", 6, 3, 12, "sub-pixar"))
MSM_GROUPS = (
    "child, 3 T",
    "adult, 3 T",
    "over 60, 3 T",
    "adult, 1.5 T",
    "brain tumour, 3 T",
    "adult, 7 T",
)
MSM_FILM = 5

SURF = ("sphere", "sphere.reg", "sulc", "curv", "thickness", "white", "pial", "w-g.pct.mgh")
LABEL = ("aparc.annot", "aparc.a2009s.annot", "cortex.label")


def get(url: str) -> bytes:
    ask = urllib.request.Request(url, headers={"User-Agent": "python-urllib"})
    with urllib.request.urlopen(ask, timeout=120) as r:
        return r.read()


def listing(prefix: str) -> dict[str, int]:
    """The files under a prefix of the derivatives' bucket, with their sizes."""
    out, more = {}, ""
    while True:
        text = get(
            f"{DERIVED}/?list-type=2&prefix={urllib.parse.quote(prefix)}"
            + (f"&continuation-token={urllib.parse.quote(more, safe='')}" if more else "")
        ).decode()
        for key, size in re.findall(r"<Key>([^<]+)</Key>.*?<Size>(\d+)</Size>", text):
            out[key] = int(size)
        token = re.search(r"<NextContinuationToken>([^<]+)<", text)
        if not token:
            return out
        more = token[1]


def ages(dataset: str) -> dict[str, float | None]:
    """The people of a dataset's own table, in its derivatives' order of names."""
    try:
        text = get(f"{SOURCE}/{dataset}/participants.tsv").decode("utf-8", "replace")
    except urllib.error.HTTPError:
        text = ""
    rows = text.splitlines()
    names = [c.strip().lower() for c in rows[0].split("\t")] if rows and rows[0].strip() else []
    out: dict[str, float | None] = {}
    for row in rows[1:]:
        cells = row.split("\t")
        name = cells[0].strip()
        name = name if name.startswith("sub-") else f"sub-{name}"
        try:
            out[name] = float(cells[names.index("age")])
        except (ValueError, IndexError):
            out[name] = None
        if "birthdate_shifted" in names:  # (ds003500 gives two shifted dates)
            born, seen = (cells[names.index(c)] for c in ("birthdate_shifted", "a_date"))
            if re.match(r"\d{4}-", born) and re.match(r"\d{4}-", seen):
                days = datetime.date.fromisoformat(seen) - datetime.date.fromisoformat(born)
                out[name] = round(days.days / 365.25, 1)
    return out


def files(dataset: str, subject: str, film: bool) -> dict[str, int]:
    """What the bench reads of one head: key in the bucket -> size. Empty when a file lacks."""
    base = f"fmriprep/{dataset}-fmriprep"
    recon = f"{base}/sourcedata/freesurfer/{subject}"
    have = listing(f"{recon}/surf/") | listing(f"{recon}/label/") | listing(f"{recon}/scripts/")
    # (FreeSurfer 7's ?h.pial is a link to ?h.pial.T1; the bucket keeps no links)
    for h in ("lh", "rh"):
        if not have.get(f"{recon}/surf/{h}.pial"):
            have[f"{recon}/surf/{h}.pial"] = 0
    pial = {h: "pial" if have[f"{recon}/surf/{h}.pial"] else "pial.T1" for h in ("lh", "rh")}
    want = [f"{recon}/surf/{h}.{w}" for h in ("lh", "rh") for w in SURF if w != "pial"]
    want += [f"{recon}/surf/{h}.{pial[h]}" for h in ("lh", "rh")]
    want += [f"{recon}/label/{h}.{w}" for h in ("lh", "rh") for w in LABEL]
    want += [f"{recon}/scripts/build-stamp.txt"]
    if film:
        have |= listing(f"{base}/{subject}/")
        want += [f"{base}/{subject}/anat/{subject}_hemi-{x}_midthickness.surf.gii" for x in "LR"]
        name = f"{base}/{subject}/func/{subject}_task-pixar_"
        want += [f"{name}space-T1w_desc-preproc_bold.nii.gz"]
        want += [f"{name}desc-confounds_timeseries.tsv"]
    return {k: have[k] for k in want} if all(have.get(k) for k in want) else {}


def pick(dataset: str, count: int, low, high, begins: str, film: bool) -> list[dict]:
    base = f"fmriprep/{dataset}-fmriprep/sourcedata/freesurfer/"
    text = get(f"{DERIVED}/?list-type=2&delimiter=/&max-keys=1000&prefix={base}").decode()
    subjects = sorted(re.findall(rf"<Prefix>{base}({begins}[^/<]*)/</Prefix>", text))
    known = ages(dataset)
    out = []
    for s in subjects:
        age = known.get(s)
        if low is not None and (age is None or not low <= age < high + 1):
            continue
        if keys := files(dataset, s, film):
            out.append({"dataset": dataset, "subject": s, "age": age, "files": keys})
        if len(out) == count:
            break
    assert len(out) == count, (dataset, len(out))
    return out


def choose() -> None:
    if LIST.is_file():
        raise SystemExit(f"{LIST} is there: the choice was made")
    heads: dict[str, dict] = {}

    def keep(row: dict, group: str, film: bool) -> str:
        name = f"{row['dataset']}-{row['subject'].removeprefix('sub-')}"
        one = heads.setdefault(name, {"group": group, "film": film, "msm": "", **row})
        if film:
            one["film"], one["files"] = True, row["files"]
        return name

    first = {}
    for group, rules in GROUPS.items():
        for rule in rules:
            for row in pick(*rule, film=False):
                name = keep(row, group, False)
                first.setdefault(group, name)
    in_table = list(heads)
    for rule in FILM:
        for row in pick(*rule, film=True):
            keep(row, "the film: " + ("adult" if rule[2] == 18 else "child"), True)
    for name in heads:
        heads[name]["table"] = name in in_table
    for group in MSM_GROUPS:
        heads[first[group]]["msm"] = "table"
    adults = [h for h, v in heads.items() if v["film"] and v["age"] >= 18 and not v["msm"]]
    for name in sorted(adults)[:MSM_FILM]:
        heads[name]["msm"] = "film"
    licences = {}
    for d in sorted({v["dataset"] for v in heads.values()}):
        text = json.loads(get(f"{SOURCE}/{d}/dataset_description.json"))
        licences[d] = {"name": text.get("Name", ""), "licence": text.get("License", "")[:120]}
    save_json(LIST, {"heads": heads, "datasets": licences})
    size = sum(sum(v["files"].values()) for v in heads.values())
    print(len(heads), "heads,", round(size / 1e9, 2), "GB")
    for name, v in heads.items():
        print(name, v["age"], v["group"], "film" if v["film"] else "", v["msm"])


def fetch_into(chosen: Path, names: list[str]) -> None:
    """Fetches the files of the list ``chosen`` and notes or compares their SHA-256 in it."""
    whole = json.loads(chosen.read_text(encoding="utf-8"))
    for name in names or whole["heads"]:
        head = whole["heads"][name]
        out = WORK / "downloads" / name
        out.mkdir(parents=True, exist_ok=True)
        sums = head.setdefault("sha256", {})

        def one(key: str, out=out, head=head) -> tuple[str, str]:
            path = out / key.split("/")[-1]
            if not path.is_file() or path.stat().st_size != head["files"][key]:
                path.write_bytes(get(f"{DERIVED}/{urllib.parse.quote(key)}"))
            return key.split("/")[-1], hashlib.sha256(path.read_bytes()).hexdigest()

        with ThreadPoolExecutor(6) as pool:
            for key, value in pool.map(one, head["files"]):
                assert sums.setdefault(key, value) == value, f"{name}: {key} changed"
        head["freesurfer"] = (out / "build-stamp.txt").read_text().strip()
        save_json(chosen, whole)
        print("fetched", name, head["freesurfer"], flush=True)


if __name__ == "__main__":
    choose() if sys.argv[1] == "choose" else fetch_into(LIST, sys.argv[2:])
