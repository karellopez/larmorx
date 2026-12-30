# SPDX-License-Identifier: Apache-2.0
"""The table of docs/larmorprepx/whole-runs.md, its rows in words, and the numbers that are kept.

    python -P whole_run_page.py table TABLE.md > PAGE_TABLE.md
    python -P whole_run_page.py keep whole_runs.json --whole FILE ... --on-theirs FILE ... --spread FILE ...

TABLE.md: ``whole_run.py table``'s of the three participants. ``keep``: its rows (``measure``: whole runs, and runs on fMRIPrep's own anatomy; ``spread``) as one JSON file.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

NAMES = {
    "desc-preproc_T1w.nii.gz": "T1w without its bias field, 1 - r",
    "desc-brain_mask.nii.gz": "brain mask, 1 - Dice",
    "dseg.nii.gz": "tissues, 1 - Dice of the worst",
    "label-GM_probseg.nii.gz": "grey matter's map, 1 - r",
    "label-WM_probseg.nii.gz": "white matter's map, 1 - r",
    "label-CSF_probseg.nii.gz": "fluid's map, 1 - r",
    "desc-aseg_dseg.nii.gz": "structures on the T1w's grid, 1 - Dice (mean)",
    "desc-aparcaseg_dseg.nii.gz": "structures and parcels, the same",
    "desc-ribbon_mask.nii.gz": "the cortex' ribbon, 1 - Dice",
    "from-T1w_to-fsnative_mode-image_xfm.txt": "between the T1w and FreeSurfer's head, mm",
    "from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5": "T1w to MNI152NLin2009cAsym, mm",
    "from-MNI152NLin2009cAsym_to-T1w_mode-image_xfm.h5": "and back, mm",
    "from-T1w_to-MNI152NLin6Asym_mode-image_xfm.h5": "T1w to MNI152NLin6Asym, mm (recorded once)",
    "from-MNI152NLin6Asym_to-T1w_mode-image_xfm.h5": "and back, mm (recorded once)",
    "space-MNI152NLin2009cAsym_res-2_desc-preproc_T1w.nii.gz": "in the template's space: T1w, 1 - r",
    "space-MNI152NLin2009cAsym_res-2_desc-brain_mask.nii.gz": "the same: mask, 1 - Dice",
    "space-MNI152NLin2009cAsym_res-2_dseg.nii.gz": "the same: tissues, 1 - Dice of the worst",
    "space-MNI152NLin2009cAsym_res-2_label-GM_probseg.nii.gz": "the same: grey matter's map, 1 - r",
    "space-MNI152NLin2009cAsym_res-2_label-WM_probseg.nii.gz": "the same: white matter's map, 1 - r",
    "space-MNI152NLin2009cAsym_res-2_label-CSF_probseg.nii.gz": "the same: fluid's map, 1 - r",
    "hemi-L_space-fsLR_den-32k_midthickness.surf.gii": "middle surface on fsLR, left, mm",
    "hemi-R_space-fsLR_den-32k_midthickness.surf.gii": "middle surface on fsLR, right, mm",
    "space-fsLR_den-91k_curv.dscalar.nii": "curvature on fsLR, 1 - r",
    "space-fsLR_den-91k_sulc.dscalar.nii": "depth on fsLR, 1 - r",
    "space-fsLR_den-91k_thickness.dscalar.nii": "thickness on fsLR, 1 - r",
    "functional: from-orig_to-boldref_mode-image_desc-hmc_xfm.txt": "head motion, mm",
    "functional: desc-coreg_boldref.nii.gz": "reference without its bias field, 1 - r",
    "functional: desc-brain_mask.nii.gz": "mask, 1 - Dice",
    "functional: from-boldref_to-T1w_mode-image_desc-coreg_xfm.txt": "to the T1w, mm",
    "functional: from-boldref_to-auto00000_mode-image_desc-fmap_xfm.txt": "to the field map, mm",
    "functional: from-boldref_to-auto00001_mode-image_desc-fmap_xfm.txt": "to the field map, mm",
    "functional: desc-preproc_bold.nii.gz": "the run's own space, 1 - r",
    "functional: space-T1w_desc-preproc_bold.nii.gz": "the T1w's space, 1 - r",
    "functional: space-MNI152NLin2009cAsym_res-2_desc-preproc_bold.nii.gz": "the template's space, 1 - r",
    "functional: space-fsLR_den-91k_bold.dtseries.nii": "the CIFTI file, 1 - r",
    "functional: desc-confounds_timeseries.tsv": "confounds, 1 - r of the worst main column",
    "functional: fmapid-auto00000_desc-preproc_fieldmap.nii.gz": "field map, 1 - r",
    "functional: fmapid-auto00001_desc-preproc_fieldmap.nii.gz": "field map, 1 - r",
    "functional: fmapid-auto00000_desc-brain_mask.nii.gz": "its mask, 1 - Dice",
    "functional: fmapid-auto00001_desc-brain_mask.nii.gz": "its mask, 1 - Dice",
}

RECONSTRUCTION = {
    "white, mm": "white surface, mm",
    "pial, mm": "outer surface, mm",
    "thickness, mean difference, mm": "thickness, mm on average",
    "thickness, 1 - r on fsaverage": "thickness on fsaverage, 1 - r",
    "sulc, 1 - r on fsaverage": "depth on fsaverage, 1 - r",
    "curv, 1 - r on fsaverage": "curvature on fsaverage, 1 - r",
    "aseg, 1 - Dice (mean)": "structures, 1 - Dice (mean)",
    "aparc, vertices with another parcel": "vertices with another Desikan parcel",
    "aparc.a2009s, vertices with another parcel": "with another Destrieux parcel",
    "aseg.stats, volumes, median": "the structures' volumes, relative (median)",
    "aparc.stats, thickness, median": "the parcels' thickness, relative (median)",
    "aparc.stats, area, median": "the parcels' area, relative (median)",
}

HEADS = "| Result | ds000228-sub-pixar008 (3.5 years) | ds002422-sub-02 (large ventricles) | ds000005-sub-01 |"  # fmt: skip


def table(path: Path) -> str:
    rows = {}
    for line in path.read_text("utf-8").splitlines()[2:]:
        name, *cells = (c.strip() for c in line.strip("|").split("|"))
        rows[name] = [re.sub(r"task-mixedgamblestask_|task-", "", c) for c in cells]
    out = [HEADS, "|---|" + "---|" * 3]

    def add(title: str, names: dict[str, str]) -> None:
        out.append(f"| **{title}** | | | |")
        done: dict[str, list[str]] = {}
        for key, name in names.items():
            cells = rows.get(key, ["", "", ""])
            before = done.get(name, ["", "", ""])
            done[name] = ["<br>".join(x for x in pair if x) for pair in zip(before, cells, strict=True)]  # fmt: skip
        out.extend(f"| {name} | " + " | ".join(cells) + " |" for name, cells in done.items())

    runs = {k: v for k, v in NAMES.items() if k.startswith("functional")}
    add("The anatomy", {k: v for k, v in NAMES.items() if k not in runs and "fsLR" not in k})
    add("The reconstruction (FreeSurfer's folder)", {f"freesurfer: {k}": v for k, v in RECONSTRUCTION.items()})  # fmt: skip
    add("On fsLR (MSM's place: another method)", {k: v for k, v in NAMES.items() if k not in runs and "fsLR" in k})  # fmt: skip
    add("The functional runs", runs)
    return "\n".join(out)


def keep(to: Path, whole: list[Path], on_theirs: list[Path], spreads: list[Path]) -> None:
    def read(files: list[Path]) -> list[dict]:
        return [json.loads(line) for f in files for line in f.read_text("utf-8").splitlines()]

    spread, kept = {(r["participant"], r["result"]): r for r in read(spreads)}, []
    wanted = ("participant", "result", "distance", "text", "spread", "missing", "more", "theirs")
    for output, files in (("whole", whole), ("on fMRIPrep's anatomy", on_theirs)):
        for r in read(files):
            if r["result"].endswith(".json") and r.get("distance") == 0:
                continue
            row = {k: r[k] for k in wanted if k in r} | {"output": output}
            if "text" in row:
                row["text"] = row["text"][:200]
            if output == "whole" and (s := spread.get((r["participant"], r["result"]))):
                row["pairs"] = s["pairs"]
                if s.get("ours") is not None:
                    row["same_method"] = s["ours"]
            kept.append(row)
    to.write_text("[\n" + ",\n".join(map(json.dumps, kept)) + "\n]\n", "utf-8")


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("what", choices=("table", "keep"))
    p.add_argument("file", type=Path)
    for name in ("--whole", "--on-theirs", "--spread"):
        p.add_argument(name, type=Path, nargs="*", default=[])
    a = p.parse_args()
    if a.what == "table":
        print(table(a.file))
    else:
        keep(a.file, a.whole, a.on_theirs, a.spread)
    return 0


if __name__ == "__main__":
    sys.exit(main())
