# `mris_place_surface`'s completeness table: `place_surface.py`

Closed to FreeSurfer clean-room implementers (it reads FreeSurfer's source for the options' names). Makes
`docs/completeness/freesurfer-mris-place-surface.md` (2026-12-24, relay 82 of track D): a row for every option of the program's
parser with the number of comparisons that use it, from the validation record, the recordings and the probe's lists
(`validation/probes/fs-place-surface/`); an option none of them uses is tried on a small placement by both programs.
`completeness_table.py` is track I's (ANTs' table), byte for byte.

    scripts/orchestration/boxed.sh 12 python -P validation/investigations/completeness/place_surface.py \
        --larmorx crates-freesurfer/target/release/larmorx-freesurfer

One minute; the official program's runs go through the oracle-output cache. The release example `fs_place_surface_golden`
(`cargo build --release -p larmorx-freesurfer-cortex --examples`) names the cases. The first page found 18 options that no case
used: 17 behave as FreeSurfer's (three of them refused alike by both), `--debug-vertex` is never given to the official program.
