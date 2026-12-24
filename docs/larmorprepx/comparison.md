# larmorprepx's anatomy against fMRIPrep 25.2.6

What a T1w image goes through in larmorprepx, compared with what fMRIPrep recorded for the same participant
([the runs](../validation/oracle-runs.md); [how the pipeline is made](design.md)).

- **Each step on fMRIPrep's input**: larmorprepx's function is given the file fMRIPrep gave its own step, with the replicas and `--upstream-defects reproduce`. What differs here is that step's alone.
- **The chain**: the whole anatomy from the raw images, each stage on larmorprepx's own results; once as fMRIPrep does it (replicas, `reproduce`), once with larmorprepx's defaults (clean rooms, defects corrected).
- **fMRIPrep against itself**: some participants were recorded twice, with the same images and anatomical options and another number of threads (6 or 8, then 4). That difference is the yardstick: ANTs' results depend on its threads, and its `DenoiseImage` differs from one run to the next.

"exact" is the same value in every voxel. `r` is the correlation of all voxels, Dice the overlap of a mask or of each label (1 grey matter, 2 white matter, 3 fluid; Atropos' `labels`: 2 grey, 3 white), and mm how far a
transform moves points of the brain from where the other transform puts them (mean, 95th percentile). larmorx gives ANTs' one-thread result whatever its own thread count, so it cannot be equal to a run of ANTs on
several threads.

```
python -m larmorx_validation prep --run ds005003-sub-RS001                    # the quick steps, a table on the screen
python -m larmorx_validation prep --run ds005003-sub-RS001 --steps chain --implementation clean-room --upstream-defects fix --beside
python -m larmorx_validation prep --list                                      # the steps
```

<!-- tables -->
