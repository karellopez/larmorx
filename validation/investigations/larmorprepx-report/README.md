# larmorprepx's report: where its limits come from, and whether the page is right

The report (`docs/larmorprepx/report.md`) says *Good* or *Look here* for three numbers. Their limits are measured here, on fMRIPrep's recorded runs and on the same results made wrong by known amounts. The other scripts look at a finished page.

| File | What it does |
|---|---|
| `measure_runs.py <workspace> <out.jsonl> [--set fmriprep-25.2.6-yardstick] [--run ...] [--wrong]` | the report's own numbers (`report/measure.py`) for each recorded head and run; with `--wrong` also after the run, the T1w on the template or the brain mask was made wrong. About half an hour for all of `fmriprep-25.2.6` on 2 threads |
| `make_limits.py <measured.jsonl> <report_limits.json> --surfaces ... --again ... --table` | the file of limits in the package. The limits are written in it by hand; `--table` prints what they were read from: the good results' range, the wrong ones', and how many lie on the wrong side |
| `sheet.py <workspace> <folder>` | every recorded run on its T1w and every head on the template, on four sheets: were the good results good? (Looked at on 2026-12-29: all of them. ds005454-sub-16's T1w is the average of two heads, PIPE-95, and lies well on the template all the same.) |
| `look.mjs <report.html> <folder> --shots <shots.json> [--sizes 1440x900,390x844] [--themes light,dark]` | opens a report in headless Chrome with the network shut, does what it is told, photographs it; prints every error and every request the page tries to make (exit status 1 when there is one) |
| `data_check.py <report.html>` | unpacks every part of the page's data in Python and by the page's own scripts in the browser, and compares their SHA-256 |
| `face_check.py <report.html> <T1w> <out.png>` | the head in 3D from the data a report holds, beside the whole T1w's: is there a face? The picture shows one of the whole T1w: keep it private |

```
export TEMPLATEFLOW_HOME=<templates>
scripts/orchestration/boxed.sh 6 python -P validation/investigations/larmorprepx-report/measure_runs.py <workspace> measured.jsonl --wrong --threads 2
... measure_runs.py <workspace> measured.jsonl --wrong --set fmriprep-25.2.6-yardstick --run ds000005-sub-01-surfaces ds000228-sub-pixar008-surfaces ds002422-sub-02-surfaces
... measure_runs.py <workspace> again.jsonl --set fmriprep-25.2.6-yardstick --run <the twelve -anat-omp runs>
python -P .../make_limits.py measured.jsonl python/larmorx/pipelines/larmorprepx/data/report_limits.json --surfaces surfaces.jsonl --again again.jsonl --table
```

`surfaces.jsonl` has one line a recording with FreeSurfer: `{"recording": "ds000005-sub-01", "thickness": 2.29, "holes": 17}` (the mean of `?h.thickness` in `?h.cortex.label`, `SurfaceHoles` of `aseg.stats`).

What was found (2026-12-29): 95 good results within the limits, 1,680 made wrong beyond them. In fMRIPrep's own results the correction of the distortion does not always help where it moves the tissue most: of 15 recorded runs with enough of it, the border of grey and white matter is seen more clearly afterwards in 10 and less clearly in 5, most
in ds002603-sub-01 with its phase-difference map (-0.16 in both runs; with the maps from images of opposite phase encoding -0.05 and +0.08). The number stands in the report without a verdict: nobody has said yet which of these corrections are wrong.
