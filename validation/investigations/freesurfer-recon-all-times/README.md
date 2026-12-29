# The time of a whole classic recon-all, step after step

**Question (2026-12-28, batch 181).** How long do larmorx's clean rooms take for FreeSurfer 8.2.0's classic recon-all,
and how long does FreeSurfer itself take for the same steps on the same machine?

**Answer.** All 192 steps have a clean room now. On one thread they need **4.4 minutes**, FreeSurfer **2 hours 35
minutes**: 35 times as long. On eight threads it is **77 seconds** against **1 hour 18 minutes**: 61 times.

| ds000005, sub-01, all 192 steps | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| FreeSurfer, run again on a quiet machine | 9,304 s | 5,307 s | 4,710 s |
| larmorx's clean rooms, default mode | 263 s | 100 s | 77 s |
| FreeSurfer takes | 35 times as long | 53 times | 61 times |

- **The heaviest step**, `mri_ca_register`: FreeSurfer 3,863 s, 1,750 s and 1,449 s; ours 110 s, 37 s and 28 s. Without
  it: 5,441 s, 3,558 s and 3,261 s against 153 s, 63 s and 49 s (35, 56 and 66 times).
- **No step of ours is slower** than FreeSurfer's, on any thread count. The smallest gain on one thread among FreeSurfer's
  steps of 20 s or more is `mris_curvature`: 23.6 s against 2.3 s.
- **The largest gain was checked by hand** (batch 180): `mri_segstats` for `wmparc.stats`, 77 s against 0.1 s. On a copy
  of the subject with the table removed it writes all 70 rows as FreeSurfer has them; with a changed image all 70 change.
- **FreeSurfer's recorded times are not used**: the recordings of November (15,362 s on one thread, 10,181 s on four) ran
  beside other work and are 1.7 and 1.9 times slower.

**A second head: a child of 3.5 years** (ds000228, sub-pixar008; the same evening, nothing beside it). FreeSurfer ran on
four threads only, so only that column has a comparison.

| ds000228, sub-pixar008, all 192 steps | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| FreeSurfer, run again on a quiet machine | not run | 4,775 s | not run |
| larmorx's clean rooms, default mode | 284 s | 108 s | 83 s |
| FreeSurfer takes | | 44 times as long | |

`mri_ca_register`: FreeSurfer 1,452 s, ours 35 s on four threads. No step of ours is slower there; the smallest gain
among FreeSurfer's steps of 20 s or more is again `mris_curvature`, 23.0 s against 1.3 s.

**What the steps write.** On the adult's head every one of the 192 wrote every file of the recording, with the same verdict on 1, 4 and 8
threads. 173 have FreeSurfer's data, and `defect2seg` has it where that program is deterministic. 18 have other values,
where the default is a better or a corrected method (the records of each program say how far they lie from FreeSurfer and
from its own spread). On the child's head it is 172 steps, `defect2seg` as above, and 19 with other values: whether a
corrected fault of FreeSurfer changes a step's result depends on the head (`mri_edit_wm_with_aseg`, `mris_ca_label`).
FreeSurfer's own steps, run again, gave the recorded data on both heads.

**With FreeSurfer's faults kept** (`--upstream-defects reproduce`, `times.py --defects reproduce`, 8 threads, both heads):
189 steps have FreeSurfer's data, `defect2seg` where it is deterministic, and two have other values: `talairach_avi` and
`mri_ca_register`. The 192 steps take 225 s (adult) and 203 s (child) in this mode.

**What these figures are not.**
- Each step starts from FreeSurfer's recorded files. A chain that runs on its own files is not measured yet.
- They are sums of the programs' times, one step at a time, without what recon-all's script does between them.
- Two heads, FreeSurfer on the second one at one thread count only, one run of each step, each time rounded to 0.1 s: the quotients of the shortest steps say little.
- The machine (AMD, 16 cores) ran nothing else on 2026-12-28. FreeSurfer's steps on one thread are of 2026-12-27, where
  one other program ran on one thread; so are its shorter steps on four threads.

**Batch 180** (2026-12-27): 184 of the 192 steps had a clean room, 269 s, 104 s and 82 s on 1, 4 and 8 threads.

**Files.** `ds000005-sub-01.csv` and `ds000228-sub-pixar008.csv` hold every step. `times.py` makes the measurement, `table.py` the table and the sums:

```
python -P times.py ds000005-sub-01-classic-1thread ours1.jsonl --threads 1 --program <larmorx>
python -P times.py ds000005-sub-01-classic-1thread freesurfer1.jsonl --threads 1 --freesurfer
python -P table.py ds000005-sub-01.csv --freesurfer freesurfer{1,4,8}.jsonl --clean-room ours{1,4,8}.jsonl
python -P table.py ds000228-sub-pixar008.csv --freesurfer child4.jsonl --freesurfer-threads 4 --clean-room child-ours{1,4,8}.jsonl
```

The adult's runs of 4 and 8 threads start from the recording `ds000005-sub-01-classic`, all of the child's from
`ds000228-sub-pixar008-classic`. Run it inside
`scripts/orchestration/boxed.sh`.
