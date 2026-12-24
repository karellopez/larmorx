# FreeSurfer's completeness table: `freesurfer.py`

Closed to FreeSurfer clean-room implementers (it reads FreeSurfer's source for the names of options, values and formats). Makes
`docs/completeness/freesurfer.md`: a first form, for `mri_convert` (2026-12-24, relay 8 of track G). `completeness_table.py` is
track I's (ANTs' table: `README.md` of this folder), byte for byte.

    scripts/orchestration/boxed.sh 12 python -P validation/investigations/completeness/freesurfer.py \
        --larmorx crates-freesurfer/target/release/larmorx-freesurfer --jobs 2 --out docs/completeness/freesurfer.md

Two minutes; every call of the official program goes through the oracle-output cache. For another program: its parser's branches
(`blocks`: the same `strcmp(argv[i], ...)` shape in most of FreeSurfer's older programs; `strcasecmp(option, ...)` in the newer
ones needs a second pattern) and the values worth trying (`VALUES`).
