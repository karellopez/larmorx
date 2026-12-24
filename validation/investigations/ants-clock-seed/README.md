# ImageMath's random voxels, with ANTs' clock held

`RandomlySampleImageSetToCSV` and `MatchBlobs` draw voxels with a generator that ITK seeds from
`time()` and `clock()` (ANTs gives it no seed, and neither operation reads `ANTS_RANDOM_SEED`), so
two runs of ANTs never agree and the parity suite cannot compare their values. Here `clock.c`, preloaded,
makes both functions return constants; larmorx gets the seed ITK makes of those constants through
`ANTS_RANDOM_SEED`. Then every file of both programs holds the same bytes (2026-12-25: 11 of 11).

```bash
source scripts/orchestration/env.sh
scripts/orchestration/boxed.sh 4 python -P validation/investigations/ants-clock-seed/compare.py \
    ../oracles/ants-2.6.5/bin target/release/larmorx <a new folder>
```

What ITK does with the clock was first shown for antsRegistration
([ants-72-clock-seed](../ants-72-clock-seed/README.md)).
