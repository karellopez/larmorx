# The time of a whole classic recon-all, step after step

**Question (2026-12-27, batch 180).** How long do larmorx's clean rooms take for FreeSurfer 8.2.0's classic recon-all,
and how long does FreeSurfer itself take for the same steps on the same machine?

**Answer.** On one thread the clean rooms need **4.5 minutes** for the 184 steps they have, FreeSurfer **2 hours 35
minutes**: 34 times as long.

| ds000005, sub-01, 184 of 192 steps | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| FreeSurfer, run again on 2026-12-27 | 9,273 s | not measured again | not measured |
| FreeSurfer, as recorded in November (other work beside it) | 15,317 s | 10,134 s | not recorded |
| larmorx's clean rooms, default mode | 269 s | 104 s | 82 s |

- **Use the run of 2026-12-27.** The recording ran beside other work and is 1.7 times slower. The recorded time for 4
  threads has the same fault: no ratio is given for it.
- **The heaviest step**, `mri_ca_register`: 3,863 s against 111 s. Without it: 5,410 s against 159 s, 34 times too.
- **No step of ours is slower** than FreeSurfer's. The smallest gain among the steps of 20 s or more (as recorded) is
  `AntsDenoiseImageFs`: 18.3 s against 3.2 s.
- **The largest gain was checked by hand**: `mri_segstats` for `wmparc.stats`, 77 s against 0.1 s. On a copy of the
  subject with the table removed it writes all 70 rows as FreeSurfer has them; with a changed image all 70 change.
- **Eight steps have no clean room yet** and are left out on both sides (31 s of FreeSurfer): `mri_watershed`,
  `defect2seg`, `mris_remove_intersection` (2), `vertexvol` (2), `pctsurfcon` (2).

**What the steps write.** Every one of the 184 wrote every file of the recording. 166 have FreeSurfer's data; 18 have
other values, where the default is a better or a corrected method (the records of each program say how far they lie from
FreeSurfer and from its own spread). FreeSurfer's own 192 steps, run again, gave the recorded data; `defect2seg`'s only
where that program is deterministic.

**What these figures are not.**
- Each step starts from FreeSurfer's recorded files. A chain that runs on its own files is not measured yet.
- They are sums of the programs' times, one step at a time, without what recon-all's script does between them.
- One head, one run of each step, each time rounded to 0.1 s. The machine (AMD, 16 cores) was quiet but for one other program on one thread.

**Files.** `ds000005-sub-01.csv` holds every step. `times.py` makes the measurement:

```
python -P times.py ds000005-sub-01-classic-1thread ours1.jsonl --threads 1 --program <larmorx>
python -P times.py ds000005-sub-01-classic-1thread freesurfer1.jsonl --threads 1 --freesurfer
```

The runs of 4 and 8 threads start from the recording `ds000005-sub-01-classic`. Run it inside
`scripts/orchestration/boxed.sh`.
