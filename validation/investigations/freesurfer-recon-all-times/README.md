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
- **Since 2026-12-30 `mri_ca_register` goes a quicker way by default**: 59.2, 23.8 and 19.4 s on 1, 4 and 8 threads (the child's head below:
  55.1, 20.4 and 18.1 s), measured on 2027-01-01 on the same quiet machine with the program of commit 6781be03e. With it the 192 steps
  add up to 212, 87 and 69 s. The tables here and the two `.csv` files keep the times of 2026-12-28.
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

## The whole command on this computer (2027-01-01)

`larmorx freesurfer recon-all -s sub-01 -i <ds000005's T1w image> -all -no-v8 -openmp N` with the program of commit 6781be03e, on its own files from the
image to the last table, its steps side by side, nothing else running: **197 s on one thread, 81 s on four (a second run 83 s), 66 s on eight (66 s)**;
all its processes together hold 0.8 to 1.4 GiB. FreeSurfer's whole command was not timed here: its 192 steps add up to 9,304, 5,307 and 4,710 s (above).
`whole-command.json` holds these figures, and the server's below, for the evidence page of recon-all.

## The whole command, from the T1w image to the last table, on two other computers (2026-12-29)

`recon-all -all` in one call on its own files, ds000005 sub-01, larmorx's commit 2de88b96b (the clean room of `recon-all`, its steps side by side) and
the replica of batch 181. **FreeSurfer 4 h 43 min on one thread, the clean room 7 min 53 s.**

| A server (AMD EPYC 7702P, 64 cores, Linux, nothing else on it) | 1 thread | 4 threads | 8 threads | 16 threads | 64 threads |
|---|---|---|---|---|---|
| FreeSurfer 8.2.0 (`-openmp N -itkthreads N`) | 16,999 s | 10,074 s | 9,275 s (`-parallel`: 8,942 s) | 8,680 s | 8,669 s |
| larmorx's replica | | 2,972 s | 2,337 s | | |
| larmorx's clean room | 473 s | 185 s | 126 s | 103 s | 129 s |
| FreeSurfer takes, against the clean room | 36 times as long | 54 times | 74 times | 84 times | 67 times |

| A small Windows 11 laptop (Intel i5-1335U, 2 fast and 8 slow cores, 16 GB) | 1 thread | 4 threads | 8 threads | 12 threads |
|---|---|---|---|---|
| larmorx's clean room | 976 s | 706 s | 416 s | 426 s |
| its processes together, at the most | 872 MiB | 966 MiB | 1,419 MiB | 1,277 MiB |
| larmorx's replica | | | 3,567 s (6,699 MiB) | |

- **The same brain everywhere.** Twelve result files (the segmentations, `norm.mgz`, the ribbon, both white surfaces, the thickness, a registered sphere,
  labels and tables) hold the same numbers on the server at 1, 4, 8, 16 and 64 threads and on Windows. The outer surfaces were not among them.
- FreeSurfer's runs on 1 to 16 threads went side by side, each on cores of its own, as did the replica's two; its run on 64 threads and all of the clean room's were alone. One run each.
- FreeSurfer has no native Windows version. The replica took `-i C:\...` for a relative name there; it was given a relative one.

**What these figures are not.**
- In every table but those of the two other computers each step starts from FreeSurfer's recorded files.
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
