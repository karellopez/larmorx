# SPDX-License-Identifier: Apache-2.0
"""``python -P standard_heads.py choose|fetch [head ...]``: the people an average of larmorx's own is made of (``own_standard.py``).

``choose`` picks them by rule before anything of them is downloaded and writes ``standard_heads.json``:

- datasets with OpenNeuro's own FreeSurfer results (as ``new_heads.py``) **of which nobody was used here before**;
- in the public domain by their own words (CC0 or PDDL; the words are in the list);
- of healthy volunteers: the dataset's table of people says their age, sex and handedness and nothing else (no
  group, no diagnosis), and names ten people or more;
- of each, by number, the first woman and the first man from 18 to 40 years with every file;
- the first thirty such datasets by number: sixty people, half of them women.

``fetch`` downloads what the bench reads of them (as ``new_heads.py``: the same files, checksums in the list). Nobody of them
is ever measured: they make the standard, others judge it."""

from __future__ import annotations

import json
import re
import sys

from common import HEADS, HERE, NEW, save_json
from new_heads import DERIVED, SOURCE, fetch_into, files, get

LIST = HERE / "standard_heads.json"
COUNT = 30
FREE = re.compile(r"(CC[0O]|CC-0|P[DP]DL|Creative Commons CC0)\b", re.I)
PLAIN = {"participant_id", "age", "sex", "gender", "handedness", "dominant_hand"}


def datasets() -> list[str]:
    out, more = [], ""
    while True:
        text = get(
            f"{DERIVED}/?list-type=2&delimiter=/&max-keys=1000&prefix=fmriprep/"
            + (f"&continuation-token={more}" if more else "")
        ).decode()
        out += re.findall(r"<Prefix>fmriprep/(ds\d+)-fmriprep/</Prefix>", text)
        token = re.search(r"<NextContinuationToken>([^<]+)<", text)
        if not token:
            return sorted(set(out))
        more = token[1].replace("+", "%2B").replace("/", "%2F").replace("=", "%3D")


def table(dataset: str) -> list[dict[str, str]]:
    """The dataset's people, when its table holds nothing but age, sex and hand."""
    rows = get(f"{SOURCE}/{dataset}/participants.tsv").decode("utf-8-sig", "replace").splitlines()
    names = [c.strip().lower() for c in rows[0].split("\t")]
    if not {"age"} < set(names) or not set(names) <= PLAIN or not {"sex", "gender"} & set(names):
        return []
    people = [dict(zip(names, (c.strip() for c in r.split("\t")), strict=False)) for r in rows[1:]]
    return [p for p in people if p.get("participant_id")]


def choose() -> None:
    if LIST.is_file():
        raise SystemExit(f"{LIST} is there: the choice was made")
    used = {v["dataset"] for v in NEW.values()} | set(HEADS)
    heads, sets = {}, {}
    for dataset in datasets():
        if dataset in used or len(sets) == COUNT:
            continue
        try:
            words = json.loads(get(f"{SOURCE}/{dataset}/dataset_description.json"))
            people = table(dataset)
        except (OSError, ValueError):
            continue
        licence = str(words.get("License", ""))
        if not FREE.match(licence.strip()) or len(people) < 10:
            continue
        found = {}
        for p in sorted(people, key=lambda p: p["participant_id"]):
            sex = (p.get("sex") or p.get("gender", "")).lower()[:1]
            try:
                age = float(p["age"])
            except ValueError:
                continue
            if sex not in "fm" or not sex or sex in found or not 18 <= age <= 40:
                continue
            subject = "sub-" + p["participant_id"].removeprefix("sub-")
            if keys := files(dataset, subject, film=False):
                row = {"dataset": dataset, "subject": subject, "age": age, "sex": sex}
                found[sex] = row | {"files": keys}
            if len(found) == 2:
                break
        if len(found) < 2:
            print(dataset, "passed over:", len(found), "of 2 people")
            continue
        sets[dataset] = {"name": words.get("Name", ""), "licence": licence[:120]}
        for row in found.values():
            heads[f"{dataset}-{row['subject'].removeprefix('sub-')}"] = row
        print(dataset, licence[:20], *(f"{r['subject']} {r['age']:.0f}" for r in found.values()))
    save_json(LIST, {"heads": heads, "datasets": sets})
    size = sum(sum(v["files"].values()) for v in heads.values())
    print(len(heads), "heads of", len(sets), "datasets,", round(size / 1e9, 2), "GB")


if __name__ == "__main__":
    choose() if sys.argv[1] == "choose" else fetch_into(LIST, sys.argv[2:])
