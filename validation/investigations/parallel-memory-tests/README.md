# Memory tests beside each other

Do the peak-memory tests (`tests/parity/test_memory_peak.py`) give the same figures when four of them run at a time?
Until batch 167 they ran one by one, which had grown to 1 h 42 min; since batch 168 (2026-12-22)
`scripts/orchestration/parity_smoke.py` runs them on four pytest-xdist workers (44 min).

A test measures the resident memory of the one process it starts (`/usr/bin/time -v`), so its neighbours should not
matter. `compare.py` checks that: the chosen cases one by one (twice a round) and on four workers (once a round), two
rounds, each printed peak compared.

**Result** (2026-12-22, the main machine, 47 of the 228 cases: BET, FLIRT, 3dvolreg, `talairach_avi`, DenoiseImage and
seven FreeSurfer programs, both modes; other agents' work beside it, load 40 to 50):

- the same 47 cases pass in all six runs;
- of 246 figures, 245 lie within the serial runs' range, widened by 1 MiB or 1 %. The exception: `bet2`'s clean room, whose
  threads overlap a little more on a busy machine, 75.7 and 76.0 MiB against 74.5 to 74.8 (1.2 MiB more);
- beside others a figure is at most 0.9 MiB **lower** than the lowest serial one, less than the serial runs differ among
  themselves (up to 1.5 MiB): running side by side cannot hide a real excess. A case near its limit is measured
  again by the test itself (`RECHECK_MIB`), as before.

The figures: [peaks-2026-12-22.md](peaks-2026-12-22.md).

    scripts/orchestration/boxed.sh 16 python -P validation/investigations/parallel-memory-tests/compare.py <out folder> \
        "bet_original or flirt_original or volreg_original or mri_binarize or mri_mask or mri_tessellate or mris_smooth or talairach_avi or ants_denoise or mris_curvature or defects_pointset or mri_pretess"
