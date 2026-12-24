# SPDX-License-Identifier: Apache-2.0
"""Do the sidecars tell what the public sets' authors say is right?

    python -P validation/investigations/dcm2niix/check_sidecars.py [--sets dcm_qa_stc ...] [--show N]

Every validation set of dcm2niix's authors holds the sidecars they checked (``Ref/*.json``), made by the
version of its day with the options of its ``batch.sh``. This script makes the sidecars of each set with
the same options, by larmorx corrected and by the program ported, and compares the keys fMRIPrep, sdcflows
and SDC tools read (times, phase encoding, readout, acceleration) with those of the reference of the same
name; every sidecar must be JSON that names no key twice.

``--made FOLDER ...``: folders of made-up series instead (``made_series.py --told``), which have texts no
program should trip over: how many of their sidecars are JSON, by larmorx and by the program ported.
"""

from __future__ import annotations

import argparse
import collections
import concurrent.futures
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
KEYS = [
    "RepetitionTime",
    "EchoTime",
    "EchoTime1",
    "EchoTime2",
    "SliceTiming",
    "PhaseEncodingDirection",
    "PhaseEncodingAxis",
    "TotalReadoutTime",
    "EffectiveEchoSpacing",
    "EstimatedTotalReadoutTime",
    "EstimatedEffectiveEchoSpacing",
    "MultibandAccelerationFactor",
    "ParallelReductionFactorInPlane",
    "ParallelReductionFactorOutOfPlane",
    "PartialFourier",
    "WaterFatShift",
    "EchoTrainLength",
    "MagneticFieldStrength",
    "Manufacturer",
    "Units",
    "InversionTime",
    "FlipAngle",
    "RepetitionTimeExcitation",
    "RepetitionTimeInversion",
    "RepetitionTimePreparation",
    "ArterialSpinLabelingType",
    "LabelingDuration",
    "PostLabelingDelay",
    "M0Type",
    "EchoNumber",
    "DelayTime",
    "MRAcquisitionType",
]


# Factors that later versions write where nothing is accelerated: 1 says no more than nothing.
FACTORS = ("ParallelReductionFactor", "PartialFourier", "MultibandAccelerationFactor")


def told(its: dict, key: str) -> object:
    value = its.get(key)
    return None if value == 1 and key.startswith(FACTORS) else value


def once(pairs: list[tuple[str, object]]) -> dict:
    twice = [k for k, n in collections.Counter(k for k, _ in pairs).items() if n > 1]
    return {**dict(pairs), **({"(twice)": twice} if twice else {})}


def read(path: Path) -> dict | None:
    def no(word: str) -> float:
        raise ValueError(word)

    try:
        return json.loads(path.read_bytes(), object_pairs_hook=once, parse_constant=no)
    except ValueError:
        return None


def options(folder: Path) -> list[str]:
    """The arguments of the set's own script that matter here."""
    text = (folder / "batch.sh").read_text(errors="replace")
    text = "\n".join(line for line in text.splitlines() if not line.strip().startswith("#"))
    name = re.findall(r"-f\s+\"?(%[^\s\"']+)", text)
    out = ["-f", name[-1] if name else "%p_%s"]
    return out + (["-i", "y"] if re.search(r"-i y\b", text) else [])


def alike(a: object, b: object, least: float = 1e-14) -> bool:
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(alike(x, y, least) for x, y in zip(a, b, strict=True))
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return abs(a - b) <= max(2e-5 * max(abs(a), abs(b)), least)
    return a == b


def made_up(folders: list[Path], args: argparse.Namespace) -> int:
    """How many sidecars of made-up series are JSON."""
    counts = collections.Counter()

    def one(folder: Path, who: str, more: list[str]) -> collections.Counter:
        its = collections.Counter()
        with tempfile.TemporaryDirectory(dir=args.scratch) as out:
            command = [str(args.port), *more, "-b", "o", "-ba", "n", "-f", "%s_%r", "-o", out]
            subprocess.run([*command, str(folder)], capture_output=True, check=False)
            for path in Path(out).rglob("*.json"):
                told = read(path)
                its[f"{who}: made"] += 1
                its[f"{who}: no JSON"] += told is None
                its[f"{who}: a key twice"] += "(twice)" in (told or {})
        return its

    whom = (("larmorx", []), ("program", ["--reproduce", "y"]))
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        jobs = [pool.submit(one, folder, *who) for folder in folders for who in whom]
        for job in jobs:
            counts.update(job.result())
    print(dict(counts))
    return int(bool(counts["larmorx: no JSON"] or counts["larmorx: a key twice"]))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--qa", type=Path, default=WORKSPACE / "oracles/inputs/dcm2niix/qa")
    ap.add_argument("--sets", nargs="+")
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--show", type=int, default=2, help="differences to show of a set and key")
    ap.add_argument("--made", nargs="+", type=Path, help="folders of made-up series")
    args = ap.parse_args()
    if args.made:
        return made_up(args.made, args)
    found = {who: collections.defaultdict(collections.Counter) for who in ("larmorx", "program")}
    sidecars, changed = collections.Counter(), collections.Counter()
    for folder in sorted(p for p in args.qa.iterdir() if (p / "Ref").is_dir()):
        if (args.sets and folder.name not in args.sets) or not (folder / "batch.sh").is_file():
            continue
        made = {}
        for who, more in (("larmorx", []), ("program", ["--reproduce", "y"])):
            with tempfile.TemporaryDirectory(dir=args.scratch) as out:
                command = [str(args.port), *more, "-b", "o", *options(folder), "-o", out]
                source = folder / "In" if (folder / "In").is_dir() else folder
                subprocess.run([*command, str(source)], capture_output=True, check=False)
                made[who] = {p.stem: read(p) for p in Path(out).rglob("*.json")}
        for who, its in made.items():
            sidecars[f"{who}: made"] += len(its)
            sidecars[f"{who}: no JSON"] += sum(v is None for v in its.values())
            sidecars[f"{who}: a key twice"] += sum("(twice)" in (v or {}) for v in its.values())
        for name in made["larmorx"].keys() & made["program"].keys():
            ours, theirs = (made[who][name] or {} for who in ("larmorx", "program"))
            changed.update(k for k in ours.keys() | theirs.keys() if ours.get(k) != theirs.get(k))
        lines = collections.defaultdict(list)
        for path in sorted((folder / "Ref").rglob("*.json")):
            ref = read(path)
            ours, theirs = (made[who].get(path.stem) for who in ("larmorx", "program"))
            if ref is None or ours is None:
                sidecars["reference without a sidecar of ours"] += 1
                continue
            sidecars["compared"] += 1
            for key in KEYS:
                want = told(ref, key)
                for who, its in (("larmorx", ours), ("program", theirs or {})):
                    if want is None and told(its, key) is None:
                        continue
                    # (The authors' slice times from times of day are good to 1/64 s: DCM-78.)
                    least = 0.0157 if key == "SliceTiming" else 1e-14
                    ok = alike(want, told(its, key), least)
                    found[who][key]["the same" if ok else "other"] += 1
                    if not ok and who == "larmorx":
                        short = [str(v)[:90] for v in (want, its.get(key), (theirs or {}).get(key))]
                        text = f"{path.stem[:40]}: authors {short[0]} | larmorx {short[1]}"
                        text += "" if short[1] == short[2] else f" | the program {short[2]}"
                        lines[key].append(text)
        for key, its in lines.items():
            print(f"{folder.name} {key}: {len(its)}")
            for line in its[: args.show]:
                print("    ", line)
    print("\nkey: the authors' value | another, larmorx and the program ported")
    for key in KEYS:
        a, b = (found[who][key] for who in ("larmorx", "program"))
        if a or b:
            print(f"{key}: {a['the same']} | {a['other']}, {b['the same']} | {b['other']}")
    print(dict(sidecars))
    print(
        "keys that larmorx's corrections change, in how many sidecars:", dict(changed.most_common())
    )
    return int(bool(sidecars["larmorx: no JSON"] or sidecars["larmorx: a key twice"]))


if __name__ == "__main__":
    sys.exit(main())
