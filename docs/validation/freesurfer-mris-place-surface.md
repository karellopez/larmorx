# Validation: FreeSurfer's `mris_place_surface` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `dd2a5af07970` with `validation/probes/fs-place-surface/record.py` (queue items 3.5-07 to 3.5-11: the whole program, every option; the lines of a diagnostic vertex are not compared: the official program cannot be given one here).

**674 of 674 compared cases are FreeSurfer's**, to the last bit of every coordinate and value (the messages are compared where a section says so).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_place_surface/: the program, its options, the preprocessing, what must not move, the targets on a second contrast) on larmorx-freesurfer-deform (the target intensities, the forces, the time step, the positioning) and larmorx-freesurfer-surf, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_place_surface ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_place_surface).

## recon-all's calls on the recorded heads

`heads.py`: every recorded call (`white.preaparc`, `white`, `pial.T1`; the curvature, area and thickness maps) on six heads in both streams and on a seventh, ds000256's sub-CTS203, whose classic recon-all was given its T2w image too (`-T2 ... -T2pial`: `pial.T2` besides, the pial surface placed on the T2). Each in a copy of its subject as it was before the step; the files it wrote against the recording's, and a placement's standard output (times and memory aside) against recon-all's own:

- `reproduce`, 1 thread: 80 of 80 placements and 130 of 130 maps identical.
- the default, 4 threads: 80 of 80 placements and 130 of 130 maps identical.
- the pial surface on the T2 (step 79 of ds000256-sub-CTS203-classic-t2pial), 1 thread: 3538.8 s in recon-all's own run (4 threads, beside other work), 141.5 s here.
- the pial surface on the T2 (step 80 of ds000256-sub-CTS203-classic-t2pial), 1 thread: 4462.7 s in recon-all's own run (4 threads, beside other work), 136.1 s here.
- the pial surface on the T2 (step 79 of ds000256-sub-CTS203-classic-t2pial), 4 threads: 3538.8 s in recon-all's own run (4 threads, beside other work), 58.7 s here.
- the pial surface on the T2 (step 80 of ds000256-sub-CTS203-classic-t2pial), 4 threads: 4462.7 s in recon-all's own run (4 threads, beside other work), 58.1 s here.

## Every option against the official program

`prog.py`, on a small synthetic head (a surface of 866 vertices, volumes of 32^3), `reproduce`:

- whole placements (every weight, target, second output and format): 79 of 79 identical, FreeSurfer run 20 times each with one answer when the case was made;
- calls that end before a placement (the parser, the checks, the maps): 76 of 76 identical;
- the surface before each positioning, 24 numbers of every vertex: 36 of 36 identical, FreeSurfer run 20 times each;
- the time step alone with random gradients, one by one and at once on 1 and 4 threads: 20 of 20 identical;
- calls that crash the official program or make it use memory never written: 35 of 35 end the same way with `reproduce`; by default each ends with a message and status 1, or goes on where it can.

## The options recon-all does not use, on a real head

`real_head.py` and `again.py`: ds000005's left hemisphere (123,004 vertices), 4 threads on both sides: the surface of FreeSurfer's program, run once per call when the option was ported, and the one of this commit's replica, compared by their digests. The times are first estimates: each program's own run beside other work, not side by side. This head has no T2w or FLAIR image: the ones here are made from its T1 (a real T2w: the seventh head above).

| Call | Surface | FreeSurfer (s) | larmorx (s) |
|---|---|---|---|
| `--hinge 5` | identical | 439 | 22 |
| `--spring_nzr 1` | identical | 330 | 20 |
| `--tps 1 real.json 3 1 1 60 1 1` | identical | 288 | 24 |
| `--hinge 2 --spring_nzr .5` | identical | 435 | 30 |
| `--i lh.pialT1in --mmvol T2syn.mgz T2` | identical | 2224 | 42 |
| `--i lh.pialT1in --mmvol FLsyn.mgz FLAIR` | identical | 2113 | 30 |
| `--i lh.pialT1in --mm-refine 2 t2 T2syn.mgz t1 brain.finalsurfs.mgz --seg aparc+aseg.mgz` | identical | 236 | 23 |
| `--i lh.pialT1in --mm-refine 1 flair FLsyn.mgz --mm-min-p-grey 6` | identical | 216 | 24 |

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_place_surface_golden.rs`, on every platform: `reproduce` gives the official program's values (`22ceba9a60781fdf...`, `8be4de925cff4e5a...`, `1dbb4fb85abc8f60...`, the time step's `49d56b724ea6f405...`), the default larmorx's own (`a4685f2a2f1b8b55...`, `7331921e75b92100...`).

## Memory

`tests/parity/test_memory_peak.py` (recon-all's pial call, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `ds000005-lh-pial` (reproduce): larmorx 668.6 MiB, FreeSurfer 821.4 MiB.
- `ds000005-lh-pial` (fix): larmorx 669.6 MiB, FreeSurfer 821.4 MiB.

## Speed

`time_place.sh`: recon-all's first white and pial placement of ds000005's left hemisphere, both programs in turn in one memory box, the same thread count on both sides; 1 round, the machine's load 31 to 49: first estimates. Every surface was the same:

| Call | Threads | FreeSurfer (s) | larmorx (s) | Times faster |
|---|---|---|---|---|
| white.preaparc | 1 | 283.6 | 34.5 | 8.2 |
| white.preaparc | 4 | 212.8 | 16.0 | 13.3 |
| white.preaparc | 8 | 202.7 | 12.0 | 16.9 |
| pial | 1 | 229.1 | 45.2 | 5.1 |
| pial | 4 | 166.1 | 20.7 | 8.0 |
| pial | 8 | 162.5 | 18.6 | 8.7 |

## Defects

FS-1140, FS-1235, FS-1464, FS-1478 to FS-1480, FS-1549 to FS-1560 and FS-1860 to FS-1881 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-place-surface.md`). The default, which corrects them where the rules say so and computes with exactly rounded functions, gives FreeSurfer's files on 210 of 210 recorded calls.
