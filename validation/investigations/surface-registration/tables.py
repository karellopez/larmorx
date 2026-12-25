# SPDX-License-Identifier: Apache-2.0
"""``python -P tables.py [--check]``: the tables of this folder's README and of the validation record
(``docs/validation/surface-register.md``), made from the measurements (``measure.py``, ``function.py``,
``timing.py``), never typed. It copies the measurements into ``results/`` here (small JSON files, no
image data) and writes each page's block between its two marks; ``--check`` rebuilds the blocks
from the copies and fails when one differs."""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path

import numpy as np
from common import (
    DRAWN,
    FILM,
    HEADS,
    HERE,
    MSM_DRAWN,
    MSM_FILM,
    MSM_TABLE,
    NEW,
    TABLE,
    WORK,
    save_json,
)
from prepare import DKT

#: The methods of the main table, and their names in it.
METHODS = {
    "rotation": "only turned (the start)",
    "freesurfer": "FreeSurfer 8.2.0",
    "msm": "MSM (fMRIPrep's)",
    "gentle": "larmorx, gentle",
    "ours": "larmorx",
}
SPREAD = ("msm-bit", "msm-turn", "ours-bit", "ours-turn")
DISTANCES = (
    ("msm", "msm-bit"),
    ("msm", "msm-turn"),
    ("ours", "ours-bit"),
    ("ours", "ours-turn"),
    ("freesurfer", "msm"),
    ("freesurfer", "ours"),
    ("msm", "gentle"),
    ("msm", "ours"),
)
#: The rows: key, what it says, the format, which way is better.
ROWS = (
    ("fit", "folds: agreement with the standard's", "{:.3f}", "higher"),
    ("sulc", "folds: agreement between two heads (sulcal depth)", "{:.3f}", "higher"),
    ("curv", "folds: the same for the curvature", "{:.3f}", "higher"),
    ("thickness", "not seen: thickness, between two heads", "{:.3f}", "higher"),
    ("contrast", "not seen: grey-white contrast, between two heads", "{:.3f}", "higher"),
    ("apart", "not seen: distance of the same point in two heads (mm)", "{:.2f}", "lower"),
    ("place", "not seen: the same, from the standard's average head (mm)", "{:.2f}", "lower"),
    ("amount", "not seen: amount of cortex at each point, from the average's", "{:.3f}", "lower"),
    ("aparc", "parcels of `aparc` that agree (drawn with FreeSurfer's)", "{:.3f}", "higher"),
    ("a2009s", "parcels of `aparc.a2009s` (the same)", "{:.3f}", "higher"),
    ("area_mean", "area changed, mean (1 = doubled or halved)", "{:.3f}", "lower"),
    ("area_p95", "area changed, 95 % below", "{:.3f}", "lower"),
    ("area_p99", "area changed, 99 % below", "{:.3f}", "lower"),
    ("shape_mean", "shape changed, mean", "{:.3f}", "lower"),
    ("shape_p95", "shape changed, 95 % below", "{:.3f}", "lower"),
    ("shape_p99", "shape changed, 99 % below", "{:.3f}", "lower"),
    ("folded", "triangles newly turned over, in all", "{:d}", "lower"),
    ("folded_all", "triangles turned over in the result, in all", "{:d}", "lower"),
)
#: The rows of the people whose parcels were drawn by hand.
DRAWN_ROWS = (
    ("drawn", "**parcels drawn by hand: cortex with the same one in both**", "{:.3f}", "higher"),
    ("drawn_dice", "**the same, every parcel counted alike (Dice)**", "{:.3f}", "higher"),
    *(r for r in ROWS if r[0] not in ("contrast", "a2009s")),
)
#: Function: the key, the measurement it is in, what it says.
JUDGES = (
    ("film", "film", "the film: two people's series at the places it drives"),
    ("film_all", "film", "the film: over the whole cortex"),
    ("follow", "follow", "one map a head (how closely each place follows the whole cortex)"),
)
#: New heads where something before the registration, or FreeSurfer's, went wrong (seen in the results).
FAILED = {
    "ds001226-PAT02": "FreeSurfer's registration lays the wrong folds on each other",
    "ds001226-PAT03": "the right surface has 146 handles: it is no sphere",
}
RECORD = HERE.parents[2] / "docs/validation/surface-register.md"
#: The same method at other prices of distortion (shape and area alike; ``ours`` is 0.5).
LADDER = ("price-0.1", "price-0.2", "price-0.3", "price-0.5", "price-0.8", "price-1.5", "price-3")
ODD = "ds005454"
START, END = "<!-- tables: made by tables.py -->", "<!-- end of the tables -->"


def load(name: str) -> dict:
    return json.loads((HERE / "results" / f"{name}.json").read_text(encoding="utf-8"))


def values(result: dict, key: str, without: str = "") -> list[float]:
    part = "pairs" if key not in next(iter(result["hemispheres"].values())) else "hemispheres"
    return [v[key] for k, v in result[part].items() if not without or without not in k.split()]


#: The new people's FreeSurfer results are their datasets' own.
OWN_FREESURFER = "FreeSurfer (the dataset's own)"


def mean(result: dict, key: str, without: str = "") -> float:
    v = values(result, key, without)
    return sum(v) if key.startswith("folded") else statistics.mean(v)


def table(head: list[str], rows: list[list[str]]) -> str:
    return "\n".join(["| " + " | ".join(r) + " |" for r in [head, ["---"] * len(head), *rows]])


def main_table(results: dict, without: str = "") -> str:
    rows = []
    for key, text, form, better in ROWS:
        v = {m: mean(r, key, without) for m, r in results.items()}
        compared = {m: x for m, x in v.items() if m != "rotation"}
        # parcels drawn with one of the methods, and a tie, name no best one
        best = (max if better == "higher" else min)(compared.values())
        cells = []
        for m, x in v.items():
            t = form.format(x)
            mark = m in compared and t == form.format(best) and key not in ("aparc", "a2009s")
            cells.append(f"**{t}**" if mark else t)
        rows.append([f"{text} ({better} is better)", *cells])
    return table(["", *(METHODS[m] for m in results)], rows)


def differences(results: dict, one: str, other: str) -> str:
    """``other`` less ``one``, hemisphere by hemisphere or pair by pair. (The pairs share heads: their
    standard error is smaller than the truth; the page says so.)"""
    rows = []
    for key, text, _, better in ROWS:
        if key == "folded":
            continue
        d = np.subtract(values(results[other], key), values(results[one], key))
        good = int((d > 0).sum() if better == "higher" else (d < 0).sum())
        error = d.std(ddof=1) / np.sqrt(len(d))
        rows.append([text, f"{d.mean():+.4f}", f"{error:.4f}", f"{good} of {len(d)}"])
    return table(["", "mean difference", "standard error", "better in"], rows)


def people(key: str) -> set[str]:
    """The heads of a hemisphere (``<head> <L|R>``) or a pair (``<head> <head> <L|R>``)."""
    return set(key.split()[:-1])


def without_one(d: dict[str, float]) -> tuple[float, float]:
    """The mean of ``d`` and its standard error over people: how much the mean changes as each
    person is left out with everything of theirs (the jackknife). The pairs share people and a person
    has two hemispheres, so a plain standard error would be too small."""
    heads = sorted(set().union(*(people(k) for k in d)))
    whole = statistics.mean(d.values())
    n = len(heads)
    left = [statistics.mean(v for k, v in d.items() if h not in people(k)) for h in heads]
    middle = statistics.mean(left)
    return whole, ((n - 1) / n * sum((v - middle) ** 2 for v in left)) ** 0.5


def by_person(d: dict[str, float]) -> dict[str, float]:
    heads = sorted(set().union(*(people(k) for k in d)))
    return {h: statistics.mean(v for k, v in d.items() if h in people(k)) for h in heads}


def each(result: dict, key: str, keep=None) -> dict[str, float]:
    """A measurement's values by hemisphere or by pair, of the people in ``keep`` only."""
    part = "pairs"
    if "hemispheres" in result and key in next(iter(result["hemispheres"].values())):
        part = "hemispheres"
    return {k: v[key] for k, v in result[part].items() if keep is None or people(k) <= set(keep)}


def compared(rows, one: dict, other: dict, keep=None) -> str:
    """``other`` less ``one``: the mean difference with its standard error over people, and for how
    many people it is better."""
    out = []
    for key, text, _, better in rows:
        if key.startswith("folded"):
            continue
        a, b = each(one, key, keep), each(other, key, keep)
        mean_, error = without_one({k: b[k] - a[k] for k in a})
        person = by_person({k: b[k] - a[k] for k in a}).values()
        good = sum(v > 0 if better == "higher" else v < 0 for v in person)
        sure = (
            ""
            if abs(mean_) < 2 * error
            else ("better" if (mean_ > 0) == (better == "higher") else "worse")
        )
        out.append([text, f"{mean_:+.4f}", f"{error:.4f}", f"{good} of {len(person)}", sure])
    head = ["", "mean difference", "standard error", "better for", "beyond two standard errors"]
    return table(head, out)


def groups(results: dict) -> str:
    """The new heads by group: the folds' agreement, the place in the head, the area changed."""
    names = [m for m in results if m != "rotation"]
    rows = []
    for g in dict.fromkeys(NEW[h]["group"] for h in TABLE):
        heads = [h for h in TABLE if NEW[h]["group"] == g]
        row = [g, str(len(heads))]
        for key, form in (("fit", "{:.3f}"), ("place", "{:.2f}"), ("area_mean", "{:.2f}")):
            v = [statistics.mean(each(results[m], key, heads).values()) for m in names]
            row.append(" / ".join(form.format(x) for x in v))
        rows.append(row)
    order = " / ".join(METHODS[m] for m in names)
    head = ["group", "heads", "folds' agreement", "place in the head (mm)", "area changed"]
    return f"Each cell: {order}.\n\n" + table(head, rows)


def who() -> str:
    """The new heads, one line each."""
    rows = []
    for v in NEW.values():
        use = ["the table"] if v["table"] else []
        use += ["the film"] if v["film"] else []
        use += ["MSM"] if v["msm"] else []
        age = "not given" if v["age"] is None else f"{v['age']:.0f}"
        version = v["freesurfer"].split("-v")[-1] if "-v" in v["freesurfer"] else v["freesurfer"]
        version = version.split("x86_64-")[-1].split("-")[0]
        group = v["group"].replace("the film: ", "") + (", 3 T" if "film" in v["group"] else "")
        rows.append([v["dataset"], v["subject"], age, group, version, ", ".join(use)])
    return table(["dataset", "person", "age", "group", "FreeSurfer", "used for"], rows)


def function_table(files: dict[str, str], methods: dict[str, str], keep=None) -> str:
    """Function's agreement after each registration, and larmorx's less the others'. ``files``: the
    measurement of each judge."""
    rows = []
    for key, what, text in JUDGES:
        if what not in files:
            continue
        r = load(files[what])["pairs"]
        v = {m: statistics.mean(each({"pairs": r[m]}, key, keep).values()) for m in methods}
        best = f"{max(x for m, x in v.items() if m != 'rotation'):.4f}"
        cells = [f"**{best}**" if f"{x:.4f}" == best else f"{x:.4f}" for x in v.values()]
        rows.append([text, *cells])
    return table(["pairs' mean (higher is better)", *methods.values()], rows)


def function_differences(files: dict[str, str], pairs, keep=None) -> str:
    rows = []
    for one, other in pairs:
        for key, what, text in JUDGES:
            if what not in files:
                continue
            r = load(files[what])["pairs"]
            a, b = (each({"pairs": r[m]}, key, keep) for m in (one, other))
            d = {k: b[k] - a[k] for k in a}
            mean_, error = without_one(d)
            person = by_person(d).values()
            good = sum(v > 0 for v in person)
            rows.append(
                [
                    f"{METHODS[other]} less {METHODS[one]}",
                    text,
                    f"{mean_:+.4f}",
                    f"{error:.4f}",
                    f"{good} of {len(person)}",
                ]
            )
    return table(["", "", "mean difference", "standard error", "better for"], rows)


def condensed(result: dict) -> dict:
    """A measurement of many people as sums: for each number (and each parcel's Dice) the sum and the
    count over all hemispheres or pairs, and over those of each person. That is all a mean, its
    difference to another method's and its error over people need."""
    out: dict = {}

    def add(key: str, name: str, value: float) -> None:
        sums = out.setdefault(key, {})
        for who_ in ("", *sorted(people(name))):
            s = sums.setdefault(who_, [0.0, 0])
            s[0], s[1] = s[0] + value, s[1] + 1

    for part in ("hemispheres", "pairs"):
        for name, row in result[part].items():
            for key, value in row.items():
                if key == "dice":
                    for parcel, v in zip(DKT, value, strict=True):
                        add(f"dice {parcel}", name, v)
                else:
                    add(key, name, value)
    return {k: {h: [round(v[0], 6), v[1]] for h, v in s.items()} for k, s in out.items()}


def mean_of(sums: dict) -> float:
    return sums[""][0] / sums[""][1]


def less(one: dict, other: dict, better: str) -> tuple[float, float, int]:
    """``other``'s mean less ``one``'s, the error over people (the jackknife, as :func:`without_one`),
    and for how many people it is better."""
    d = {h: other[h][0] - one[h][0] for h in one}
    whole, count = d.pop(""), one[""][1]
    n = len(d)
    left = [(whole - v) / (count - one[h][1]) for h, v in d.items()]
    middle = statistics.mean(left)
    error = ((n - 1) / n * sum((v - middle) ** 2 for v in left)) ** 0.5
    good = sum(v > 0 if better == "higher" else v < 0 for v in d.values())
    return whole / count, error, good


def drawn_table(results: dict) -> str:
    rows = []
    for key, text, form, better in DRAWN_ROWS:
        whole = key.startswith("folded")
        v = {m: r[key][""][0] if whole else mean_of(r[key]) for m, r in results.items()}
        v = {m: int(x) if whole else x for m, x in v.items()}
        rows.append([f"{text} ({better} is better)", *(form.format(x) for x in v.values())])
    return table(["", *(METHODS[m] for m in results)], rows)


def drawn_compared(one: dict, other: dict) -> str:
    out = []
    for key, text, _, better in DRAWN_ROWS:
        if key.startswith("folded"):
            continue
        mean_, error, good = less(one[key], other[key], better)
        sure = "" if abs(mean_) < 2 * error else "worse"
        sure = "better" if sure and (mean_ > 0) == (better == "higher") else sure
        out.append([text, f"{mean_:+.4f}", f"{error:.4f}", f"{good} of {len(one[key]) - 1}", sure])
    head = ["", "mean difference", "standard error", "better for", "beyond two standard errors"]
    return table(head, out)


def by_parcel(results: dict, one: str, other: str) -> str:
    """Each hand-drawn parcel's Dice between two people, the largest loss first."""
    rows = []
    for parcel in DKT:
        key = f"dice {parcel}"
        mean_, error, good = less(results[one][key], results[other][key], "higher")
        cells = [f"{mean_of(r[key]):.3f}" for r in results.values()]
        rows.append((mean_, [parcel, *cells, f"{mean_:+.3f}", f"{error:.3f}", str(good)]))
    last = f"{METHODS[other]} less {METHODS[one]}"
    head = ["parcel", *(METHODS[m] for m in results), last, "standard error", "better for"]
    return table(head, [r for _, r in sorted(rows, key=lambda r: r[0])])


def turned_table() -> str:
    """Spheres that arrive in any position (``arriving.py turned``)."""
    rows = []
    for name, r in load("arriving-turned").items():
        rows.append(
            [
                name,
                f"{r['agreement']:.4f}",
                f"{r['lowest']:.4f} to {r['highest']:.4f}",
                f"{r['near']} of {r['turns']}",
                f"{r['away_median']:.2f}",
                f"{r['away_most']:.2f}",
            ]
        )
    head = ["hemisphere", "folds' agreement as it arrives", "after a random turn"]
    head += ["within 0.002 of it", "distance of the results (mm), middle", "largest"]
    return table(head, rows)


KINDS = {
    "right": "laid rightly",
    "elsewhere 1": "from the best place elsewhere",
    "elsewhere 2": "from the second one",
    "the other half": "the other half of the brain",
    "the sign turned": "the map's sign turned",
    "smooth noise": "smooth noise for a map",
}


def wrong_table() -> str:
    """What a wrong end looks like (``arriving.py wrong``)."""
    r = load("arriving-wrong")
    rows = []
    for name in ("larmorx", "larmorx, gentle"):
        for kind, text in KINDS.items():
            v = [h[name][kind] for h in r.values() if kind in h[name]]
            cells = []
            for what, form in (("agreement", "{:.2f}"), ("ambiguity", "{:.2f}")):
                x = [i[what] for i in v]
                cells.append(" / ".join(form.format(q) for q in (min(x), np.median(x), max(x))))
            if kind.startswith("elsewhere"):
                cells[1], said = "", ""
            else:
                said = f"{sum(i['said'] for i in v)} of {len(v)}"
            rows.append([name, text, *cells, said])
    head = ["", "", "folds' agreement: lowest / middle / highest", "ambiguity: the same"]
    return table([*head, "warned of"], rows)


#: Lesions: each measurement and its name in the tables.
HURT = {
    "freesurfer": "FreeSurfer 8.2.0",
    "msm": "MSM (fMRIPrep's)",
    "msm-weighted": "MSM with the lesion's weight",
    "gentle": "larmorx, gentle",
    "gentle-w": "larmorx, gentle, with the lesion's weight",
    "ours": "larmorx",
    "ours-w": "larmorx with the lesion's weight",
    "ours-stiff": "the same, the hole as stiff as elsewhere",
    "cortex-w": "an experiment: the price from the cortex's own measure, with the weight",
}
ENDS = ("-w", "-stiff", "-wide", "-narrow")
#: What ``lesions.py measure`` gives: up to 10 mm from the lesion's rim, and so on.
FAR = {
    "0-10": "0 to 10 mm from it",
    "10-20": "10 to 20 mm",
    "20-40": "20 to 40 mm",
    "40-inf": "farther",
    "p95": "95 % of the first 20 mm below",
}


def lesion_table(shared: bool) -> str:
    """Lesions of our own making (``lesions.py``): how far the cortex around them lands from where it lies
    without one. ``shared``: of the hemispheres every program ran on."""
    runs = {m: load(f"lesion-{m}")["rows"] for m in HURT if have(f"lesion-{m}")}
    keep = set.intersection(*(set(r) for r in runs.values()))
    rows = []
    for m, r in runs.items():
        v = [x for k, x in r.items() if not shared or k in keep]
        rows.append([HURT[m], str(len(v))])
        rows[-1] += [f"{statistics.mean(x[k] for x in v):.2f}" for k in FAR]
    return table(["mm on the sphere", "lesions", *FAR.values()], rows)


def lesion_tables() -> list[str]:
    """Those every program ran on, and all of them where some ran on more."""
    size = {len(load(f"lesion-{m}")["rows"]) for m in HURT if have(f"lesion-{m}")}
    more = ["All of them, whichever program ran on them:", lesion_table(False)]
    return [lesion_table(True), *(more if len(size) > 1 else [])]


def lesion_each() -> str:
    """The same lesion by lesion, the first 10 mm."""
    runs = {m: load(f"lesion-{m}")["rows"] for m in HURT if have(f"lesion-{m}")}
    rows = []
    for k, v in runs["ours"].items():
        cells = [f"{r[k]['0-10']:.2f}" if k in r else "" for r in runs.values()]
        rows.append([k, f"{v['kind']}, {v['reach']} mm", *cells])
    return table(["head", "lesion", *(HURT[m] for m in runs)], rows)


def mixed_table() -> str:
    """Which does the harm around a lesion, the map or the sphere (``lesions.py mixed``)."""
    rows = []
    for how, text in (
        ("lesionmap", "the healthy head's sphere, the lesioned one's folds"),
        ("lesionsphere", "the lesioned head's sphere, the healthy one's folds"),
        ("lesion", "both of the lesioned head"),
    ):
        for m in ("ours", "ours-w"):
            v = load(f"{how}-{m}")["rows"].values()
            cells = [f"{statistics.mean(x[k] for x in v):.2f}" for k in FAR]
            rows.append([text, HURT[m], str(len(v)), *cells])
    return table(["mm on the sphere", "", "lesions", *FAR.values()], rows)


def patch_table() -> str:
    """A patch of the map changed, by what it holds and how far it reaches."""
    rows = []
    texts = {"flat": "folds gone", "deep": "one deep sulcus", "wrong": "wrong folds"}
    names = dict(HURT) | {"ours-wide": "larmorx, the mask 5 mm too wide"}
    names |= {"ours-narrow": "larmorx, the mask 5 mm too narrow"}
    for m in ("gentle", "gentle-w", "ours", *(f"ours{e}" for e in ENDS)):
        r = load(f"patch-{m}")["rows"].values()
        sizes = (
            {} if m[5:] in ("stiff", "wide", "narrow") else {20: "20 mm", 30: "30 mm", 40: "40 mm"}
        )
        for key, values_ in (("kind", texts), ("reach", sizes)):
            for value, text in values_.items():
                v = [x for x in r if x[key] == value]
                cells = [f"{statistics.mean(x[k] for x in v):.2f}" for k in FAR]
                rows.append([names[m], text, str(len(v)), *cells])
    return table(["mm on the sphere", "the patch", "hemispheres", *FAR.values()], rows)


def lead_table() -> str:
    """Where two people's hand-drawn parcels differ, after each registration (``lead.py``)."""
    names = {"rotation": "only turned", "freesurfer": "FreeSurfer (5.0 and 5.1)"}
    names |= {"gentle": "larmorx, gentle", "ours": "larmorx", "fine": FINE["fine"]}
    r = load("lead")
    keys = ("all", "changed", "kept", "sulcus", "open")
    rows = [[text, *(f"{r[m][k]:.2f}" for k in keys)] for m, text in names.items() if m in r]
    head = ["per cent of the cortex", "different parcels in two people"]
    head += ["where the rater had changed the automatic parcel", "where it was kept"]
    return table([*head, "at a border in a sulcus", "at one across open cortex"], rows)


#: The standard of our own.
OWN = {
    "freesurfer": "FreeSurfer (the dataset's own)",
    "ours": "larmorx (HCP's sulcal depth)",
    "std": "with the folds' weight, the amount of cortex and the curvature",
    "own": "with the folds' weight, the curvature and the cortex's own measure",
}


def shift_table() -> str:
    rows = []
    for m in ("std", "own", "gentle"):
        if not have(f"shift-ours-{m}"):
            continue
        r = load(f"shift-ours-{m}").values()
        cells = [
            f"{statistics.mean(v[k] for v in r):.2f}"
            for k in ("each", "each_p95", "shared", "shared_p95")
        ]
        text = {"gentle": "for comparison: larmorx, gentle, on HCP's"} | OWN
        rows.append([text[m], *cells, f"{max(v['shared_max'] for v in r):.2f}"])
    head = ["mm on the sphere", "one person's map: mean", "95 % below"]
    head += ["what all people's maps share: mean", "95 % below", "largest"]
    return table(head, rows)


#: The finest mesh and the curvature there.
FINE = {
    "freesurfer": "FreeSurfer (the dataset's own)",
    "ours": "larmorx",
    "f7": "larmorx to 163,842 points",
    "fine": "with the curvature on the finest of 40,962",
}


def tumour_table() -> str:
    """Real tumours (``tumours.py``): the cortex up to 40 mm around them, laid on healthy partners'."""
    judged = {
        "curv": ("curvature, agreement with a partner's (higher is better)", "{:.4f}"),
        "thickness": ("thickness, the same (higher is better)", "{:.4f}"),
        "apart": ("distance of the same point in the two heads (mm; lower is better)", "{:.3f}"),
        "beyond": ("the same, farther than 40 mm from the tumour", "{:.3f}"),
        "area_mean": ("area changed, mean", "{:.3f}"),
        "shape_mean": ("shape changed, mean", "{:.3f}"),
    }
    runs = {m: load(f"tumour-{m}")["rows"] for m in HURT if have(f"tumour-{m}")}
    runs.pop("ours-stiff", None)
    rows = []
    for k, (text, form) in judged.items():
        cells = [form.format(statistics.mean(x[k] for x in r.values())) for r in runs.values()]
        for one, other in (("gentle", "gentle-w"), ("ours", "ours-w")):
            d = {h: runs[other][h][k] - v[k] for h, v in runs[one].items()}
            mean_, error = without_one(d)
            good = sum(v > 0 if k in ("curv", "thickness") else v < 0 for v in d.values())
            cells.append(f"{mean_:+.4f} ± {error:.4f}, better in {good} of {len(d)}")
        rows.append([text, *cells])
    names = HURT | {"freesurfer": OWN_FREESURFER}
    head = ["", *(names[m] for m in runs), "the weight's gain, gentle", "the weight's gain"]
    return table(head, rows)


#: The measurements of which the repository keeps a condensed form.
SMALL = ("-drawn", "-drawn6", "arriving-turned", "arriving-wrong")


def save_lines(path: Path, value: dict) -> None:
    """A JSON file with one line for each of ``value``'s keys."""
    lines = (f"{json.dumps(k)}: {json.dumps(v, separators=(',', ':'))}" for k, v in value.items())
    path.write_text("{\n" + ",\n".join(lines) + "\n}\n", encoding="utf-8")


def small(name: str, result: dict) -> dict:
    """What the repository keeps of a measurement."""
    if name.endswith(("-drawn", "-drawn6")):
        return condensed(result)
    if name == "arriving-turned":
        out = {}
        for k, r in result.items():
            v = [t["agreement"] for t in r["turned"]]
            far = [t["away"] for t in r["turned"]]
            at = r["as it is"]["agreement"]
            out[k] = {
                "agreement": at,
                "lowest": min(v),
                "highest": max(v),
                "near": sum(abs(x - at) <= 0.002 for x in v),
                "turns": len(v),
                "away_median": round(statistics.median(far), 4),
                "away_most": round(max(far), 4),
                "search_s": round(statistics.mean(t["search_s"] for t in r["turned"]), 3),
            }
        return out
    if name == "arriving-wrong":
        keep = ("agreement", "ambiguity", "said")
        return {
            k: {n: {i: {w: x[w] for w in keep} for i, x in v.items()} for n, v in r.items()}
            for k, r in result.items()
        }
    return result


def by_head(results: dict, keys=("fit", "place", "area_mean", "shape_mean")) -> str:
    rows = []
    names = [m for m in results if m != "rotation"]
    for h, (_, _, who) in HEADS.items():
        for x in ("L", "R"):
            row = [f"{h} {x}", who]
            for k in keys:
                row.append(
                    " / ".join(f"{results[m]['hemispheres'][f'{h} {x}'][k]:.2f}" for m in names)
                )
            rows.append(row)
    order = " / ".join(METHODS[m] for m in names)
    short = {"fit": "folds' agreement", "place": "place in the head (mm)"}
    short |= {"area_mean": "area changed", "shape_mean": "shape changed"}
    return f"Each cell: {order}.\n\n" + table(["head", "who", *(short[k] for k in keys)], rows)


def ladder(results: dict) -> str:
    keys = ("fit", "sulc", "thickness", "contrast", "place", "amount", "area_mean", "shape_mean")
    names = ["agreement with the standard's folds", "folds, two heads", "thickness, two heads"]
    names += ["contrast, two heads", "place in the head (mm)", "amount of cortex"]
    names += ["area changed", "shape changed"]
    form = {k: f for k, _, f, _ in ROWS}
    rows = []
    for m in [n for n in LADDER if (HERE / "results" / f"{n}.json").is_file()]:
        rows.append(
            [m.removeprefix("price-"), *(form[k].format(mean(load(m), k, ODD)) for k in keys)]
        )
    for m in ("freesurfer", "msm", "gentle"):
        if m in results:
            cells = [form[k].format(mean(results[m], k, ODD)) for k in keys]
            rows.append([METHODS[m], *cells])
    return table(["price", *names], rows)


def again(results: dict) -> str:
    r = load("again")
    rows = []
    shared = set.intersection(*(set(v) for v in r.values()))
    for m in results:
        if m not in r:
            continue
        cells = []
        for keep in (
            lambda k, m=m: k in r[m] and len(r[m]) == 12,
            lambda k, m=m: k in r[m] and len(r[m]) == 12 and ODD not in k,
            lambda k: k in shared,
        ):
            v = [x for k, x in r[m].items() if keep(k)]
            for q in ("mean", "p95"):
                cells.append(f"{statistics.mean(x[q] for x in v):.2f}" if v else "")
        rows.append([METHODS[m], *cells])
    names = ["12 hemispheres: mean (mm)", "95 % below", f"without {ODD}: mean", "95 % below"]
    if len(shared) < 12:
        names += [f"the {len(shared)} that MSM ran: mean", "95 % below"]
    else:
        rows = [row[:5] for row in rows]
    return table(["", *names], rows)


def spread() -> str:
    rows = []
    for one, other in DISTANCES:
        try:
            r = load(f"distance-{one}-{other}")
        except FileNotFoundError:
            continue
        m = {k: statistics.mean(v[k] for v in r.values()) for k in ("mean", "p95", "max")}
        rows.append(
            [f"{one} and {other}", str(len(r)), *(f"{m[k]:.2f}" for k in ("mean", "p95", "max"))]
        )
    return table(["", "hemispheres", "mean (mm)", "95 % below", "largest"], rows)


def timing() -> str:
    t = load("timing")
    rows = []
    fs: dict = {}
    for by_threads in t["freesurfer"].values():
        for n, v in by_threads.items():
            fs.setdefault(n, []).extend(v)
    cells = [f"{statistics.mean(fs[n]):.0f}" if n in fs else "" for n in ("1", "4", "8")]
    rows.append(["FreeSurfer's `mris_register` (its recordings)", *cells])
    if t["msm"]:
        rows.append(
            ["MSM (it has one thread)", f"{statistics.mean(t['msm'].values()):.0f}", "", ""]
        )
    cells = [f"{statistics.mean(t['larmorx'][n].values()):.2f}" for n in ("1", "4", "8")]
    rows.append(["larmorx, the whole program with its files", *cells])
    cells = [f"{statistics.mean(t['larmorx_alone'][n].values()):.2f}" for n in ("1", "4", "8")]
    rows.append(["larmorx, the registration alone", *cells])
    load_ = f"{t['load_before'][0]:.0f}"
    note = (
        f"\n\nSeconds a hemisphere, means. First estimates: the machine ({t['cpus']} logical "
        f"processors) had a load of {load_} from other jobs."
    )
    return table(["", "1 thread", "4 threads", "8 threads"], rows) + note


def have(name: str) -> bool:
    return (HERE / "results" / f"{name}.json").is_file()


def record() -> str:
    """The validation record's block: the people never used to choose a price."""
    METHODS["freesurfer"] = OWN_FREESURFER
    new = {m: load(f"{m}-new") for m in METHODS if have(f"{m}-new")}
    good = [h for h in TABLE if h not in FAILED]
    failed = "; ".join(f"`{h}` ({why})" for h, why in FAILED.items())
    part = {m: narrowed(r, good) for m, r in new.items()}
    n, k = len(TABLE), len(good)
    parts = [
        f"### FreeSurfer's registration and larmorx's on {n} new people ({2 * n} hemispheres)",
        main_table(new),
        "### larmorx less FreeSurfer, by people",
        compared(ROWS, new["freesurfer"], new["ours"]),
        f"### The same without two people ({k} people)",
        f"Left out: {failed}.",
        main_table(part),
        compared(ROWS, part["freesurfer"], part["ours"]),
        "### By group",
        groups(new),
    ]
    if have("msm-six"):
        six = {m: load(f"{m}-six") for m in METHODS}
        parts += [
            f"### With MSM on six of them ({', '.join(f'`{h}`' for h in MSM_TABLE)})",
            main_table(six),
            "### larmorx, gentle, less MSM, by people",
            compared(ROWS, six["msm"], six["gentle"]),
            "### larmorx less MSM, by people",
            compared(ROWS, six["msm"], six["ours"]),
        ]
    if have("ours-drawn"):
        hand = {m: load(f"{m}-drawn") for m in METHODS if have(f"{m}-drawn")}
        parts += [
            f"### Parcels drawn by hand: {len(DRAWN)} people ({2 * len(DRAWN)} hemispheres)",
            drawn_table(hand),
            "### larmorx, gentle, less FreeSurfer, the same people",
            drawn_compared(hand["freesurfer"], hand["gentle"]),
            "### larmorx less FreeSurfer, the same people",
            drawn_compared(hand["freesurfer"], hand["ours"]),
            "### larmorx, gentle, less larmorx, the same people",
            drawn_compared(hand["ours"], hand["gentle"]),
            "### Parcel by parcel (Dice between two people)",
            by_parcel(hand, "freesurfer", "gentle"),
        ]
    if have("msm-drawn6"):
        hand = {m: load(f"{m}-drawn6") for m in METHODS}
        parts += [
            f"### Parcels drawn by hand, with MSM on six of them ({', '.join(f'`{h}`' for h in MSM_DRAWN)})",
            drawn_table(hand),
            "### larmorx, gentle, less MSM, the same six",
            drawn_compared(hand["msm"], hand["gentle"]),
            "### larmorx less MSM, the same six",
            drawn_compared(hand["msm"], hand["ours"]),
        ]
    parts += [
        f"### Function: {len(FILM)} people who saw the same film",
        function_table(
            {"film": "function-film-all", "follow": "function-follow-film18"},
            {m: METHODS[m] for m in METHODS if m != "msm"},
        ),
        function_differences(
            {"film": "function-film-all", "follow": "function-follow-film18"},
            (("freesurfer", "ours"), ("freesurfer", "gentle"), ("rotation", "ours")),
        ),
        "The same among the twelve adults alone:",
        function_differences(
            {"film": "function-film-all", "follow": "function-follow-film18"},
            (("freesurfer", "ours"), ("freesurfer", "gentle"), ("gentle", "ours")),
            [h for h in FILM if NEW[h]["age"] >= 18],
        ),
    ]
    if have("function-film-msm"):
        files = {"film": "function-film-msm", "follow": "function-follow-msm"}
        parts += [
            f"### Function, with MSM: {len(MSM_FILM)} of them",
            function_table(files, METHODS),
            function_differences(
                files, (("msm", "gentle"), ("msm", "ours"), ("msm", "freesurfer"))
            ),
        ]
    if have("function-follow-six"):
        parts += [
            "### Function in five of the six recorded heads (each with whatever it did in the scanner; their FreeSurfer is 8.2.0)",
            function_table({"follow": "function-follow-six"}, METHODS),
            function_differences(
                {"follow": "function-follow-six"}, (("msm", "gentle"), ("freesurfer", "ours"))
            ),
        ]
    if have("arriving-turned"):
        parts += ["### Spheres that arrive in any position", turned_table()]
    if have("arriving-wrong"):
        parts += ["### What a wrong end looks like: forty new people, both halves", wrong_table()]
    if have("patch-ours"):
        parts += [
            "### A lesion: the map alone changed, on a hundred hemispheres",
            "How far the cortex around the patch lands from where the same program lays it without the patch.",
            patch_table(),
        ]
    if have("lesion-ours"):
        parts += [
            "### A lesion: the surface changed, and FreeSurfer 8.2.0's own programs run on it",
            *lesion_tables(),
            "Lesion by lesion, the first 10 mm around it:",
            lesion_each(),
            "Which of the two does the harm:",
            mixed_table(),
        ]
    if have("tumour-ours"):
        parts += ["### Real tumours: 15 patients, 17 hemispheres, on 11 partners", tumour_table()]
    parts += ["### The people", who()]
    METHODS["freesurfer"] = "FreeSurfer 8.2.0"
    return "\n\n".join(parts)


def narrowed(result: dict, keep) -> dict:
    return {
        part: {k: v for k, v in result[part].items() if people(k) <= set(keep)}
        for part in ("hemispheres", "pairs")
    }


def block() -> str:
    kept = dict(METHODS)
    results = {m: load(m) for m in METHODS if (HERE / "results" / f"{m}.json").is_file()}
    parts = [
        "### The registrations on the six heads (12 hemispheres, 30 pairs)",
        main_table(results),
        f"### The same without {ODD}, whose surfaces lack much of the cortex",
        main_table(results, ODD),
        "### Hemisphere by hemisphere",
        by_head(results),
        "### larmorx less FreeSurfer, one by one",
        differences(results, "freesurfer", "ours"),
    ]
    if "msm" in results:
        parts += [
            "### larmorx, gentle, less MSM, one by one",
            differences(results, "msm", "gentle"),
            "### larmorx less MSM, one by one",
            differences(results, "msm", "ours"),
        ]
    parts += [
        "### The same person twice (surfaces of recon-all's classic and v8 streams)",
        again(results),
    ]
    second = {m: load(f"{m}-v8") for m in METHODS if (HERE / "results" / f"{m}-v8.json").is_file()}
    second = {m: r for m, r in second.items() if len(r["hemispheres"]) == 12}
    parts += [
        "### The first table again, on the v8 stream's surfaces of the six heads",
        main_table(second),
    ]
    parts += [
        f"### What more or less distortion buys (larmorx at other prices; without {ODD})",
        ladder(results),
    ]
    if have("two-new"):
        names = {"ours": METHODS["ours"], "two-f": "with the curvature as a second map"}
        files = {"film": "function-film-two", "follow": "function-follow-two"}
        parts += [
            "### The curvature as a second map (`own_reference.py`), less the sulcal depth alone",
            f"On the {len(TABLE)} new people of the record's table; the variant was chosen on the six heads.",
            compared(ROWS, load("ours-new"), load("two-new")),
            f"By function, {len(FILM)} people who saw the same film:",
            function_table(files, names),
        ]
    if have("fine-drawn"):
        METHODS.update(FINE)
        hand = {m: load(f"{m}-drawn") for m in FINE}
        parts += [
            "### A finer mesh, and the curvature on the finest one (an experiment)",
            f"On the {len(DRAWN)} people with hand-drawn parcels. The curvature's average comes from the sixty people of "
            "`standard_heads.py`; it counts half as much as the sulcal depth, and only on the mesh of 40,962 points.",
            drawn_table(hand),
            "With the curvature less without, by people:",
            drawn_compared(hand["ours"], hand["fine"]),
            f"The same on the {len(TABLE)} new people of the record's table:",
            compared(ROWS, load("ours-new"), load("fine-new")),
        ]
        if have("function-follow-fine"):
            names = {m: METHODS[m] for m in ("freesurfer", "ours", "fine")}
            files = {"film": "function-film-fine", "follow": "function-follow-fine"}
            parts += [f"By function, {len(FILM)} people:", function_table(files, names)]
    if have("lead"):
        parts += [
            "### Where FreeSurfer's lead in the hand-drawn parcels lies (`lead.py`)",
            lead_table(),
        ]
    if have("own-drawn"):
        METHODS.update(OWN)
        hand = {m: load(f"{m}-drawn") for m in OWN}
        parts += [
            "### A standard of larmorx's own for fsLR (`own_standard.py`; an experiment)",
            f"On the {len(DRAWN)} people with hand-drawn parcels.",
            drawn_table(hand),
            "With all of it less without, by people:",
            drawn_compared(hand["ours"], hand["own"]),
            f"The same on the {len(TABLE)} new people of the record's table:",
            compared(ROWS, load("ours-new"), load("own-new")),
        ]
        if have("function-follow-own"):
            names = {m: METHODS[m] for m in ("freesurfer", "ours", "own")}
            files = {"film": "function-film-own", "follow": "function-follow-own"}
            parts += [f"By function, {len(FILM)} people:", function_table(files, names)]
        parts += [
            "How far a map on fsLR moves when the sphere it came by was laid on this standard and not on HCP's, on the "
            f"{len(DRAWN)} people:",
            shift_table(),
        ]
    parts += ["### How far apart two registrations put the same point", spread()]
    parts += ["### Speed", timing()]
    # (the experiments' names are this page's alone)
    METHODS.clear()
    METHODS.update(kept)
    return "\n\n".join(parts)


def main() -> None:
    check = "--check" in sys.argv[1:]
    if not check:
        new = ("new", "six", "v8")
        known = {
            *METHODS,
            *(f"{m}-{n}" for m in METHODS for n in new),
            "again",
            *SPREAD,
            *LADDER,
            "timing",
            "memory",
            *(f"distance-{a}-{b}" for a, b in DISTANCES),
            *(f"function-film-{n}" for n in ("all", "msm", "two")),
            *(f"function-follow-{n}" for n in ("film18", "six", "msm", "two")),
            "two-new",
            *(f"{m}-{n}" for m in METHODS for n in ("drawn", "drawn6")),
            "two-drawn",
            *(f"{m}-{n}" for m in ("fine", "std", "own") for n in ("drawn", "new")),
            "f7-drawn",
            "lead",
            *(f"shift-ours-{m}" for m in ("std", "own", "gentle")),
            *(f"function-{f}-{n}" for f in ("film", "follow") for n in ("fine", "own")),
            *(f"lesion-{m}" for m in HURT),
            *(f"patch-{m}" for m in ("gentle", "gentle-w", "ours", *(f"ours{e}" for e in ENDS))),
            *(f"{how}-ours{e}" for how in ("lesionmap", "lesionsphere") for e in ("", "-w")),
            *(f"tumour-{m}" for m in HURT),
            "arriving-turned",
            "arriving-wrong",
        }
        for f in sorted((WORK / "results").glob("*.json")):
            if f.stem in known:
                result = json.loads(f.read_text(encoding="utf-8"))
                (save_lines if f.stem.endswith(SMALL) else save_json)(
                    HERE / "results" / f.name, small(f.stem, result)
                )
    wrong = []
    for page, make in ((HERE / "README.md", block), (RECORD, record)):
        text = page.read_text(encoding="utf-8")
        a, b = text.index(START) + len(START), text.index(END)
        new = f"{text[:a]}\n\n{make()}\n\n{text[b:]}"
        if new != text:
            wrong.append(page.name)
            if not check:
                page.write_text(new, encoding="utf-8")
    if check and wrong:
        raise SystemExit(f"the tables of {', '.join(wrong)} are not those of results/")
    print("the tables are written" if wrong else "the tables are those of results/")


if __name__ == "__main__":
    main()
