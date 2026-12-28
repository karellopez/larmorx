# Validation: FreeSurfer's `mris_place_surface` (replica)

Status `experimental`. Generated 2026-12-27 on Linux x86_64 from commit `754498a462bc` with `validation/probes/fs-place-surface/record.py` (queue items 3.5-07 to 3.5-11: the whole program, every option; the lines of a diagnostic vertex are not compared: the official program cannot be given one here).

**802 of 802 compared cases are FreeSurfer's**, to the last bit of every coordinate and value (the messages are compared where a section says so).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_place_surface/: the program, its options, the preprocessing, what must not move, the targets on a second contrast) on larmorx-freesurfer-deform (the target intensities, the forces, the time step, the positioning) and larmorx-freesurfer-surf, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_place_surface ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_place_surface).

## recon-all's calls on the recorded heads

`heads.py`: every recorded call (`white.preaparc`, `white`, `pial.T1`; the curvature, area and thickness maps) on six heads in both streams, on the two sessions, the template and the longitudinal run of ds000114's sub-01, and on ds000256's sub-CTS203, whose classic recon-all was given its T2w image too (`-T2 ... -T2pial`: `pial.T2` besides, the pial surface placed on the T2). Each in a copy of its subject as it was before the step; the files it wrote against the recording's, and a placement's standard output (times and memory aside) against recon-all's own:

- `reproduce`, 1 thread: 104 of 104 placements and 170 of 170 maps identical.
- the default, 4 threads: 104 of 104 placements and 170 of 170 maps identical.
- the pial surface on the T2 (step 79 of ds000256-sub-CTS203-classic-t2pial), 1 thread: 3538.8 s in recon-all's own run (4 threads, beside other work), 166.5 s here.
- the pial surface on the T2 (step 80 of ds000256-sub-CTS203-classic-t2pial), 1 thread: 4462.7 s in recon-all's own run (4 threads, beside other work), 163.1 s here.
- the pial surface on the T2 (step 79 of ds000256-sub-CTS203-classic-t2pial), 4 threads: 3538.8 s in recon-all's own run (4 threads, beside other work), 69.4 s here.
- the pial surface on the T2 (step 80 of ds000256-sub-CTS203-classic-t2pial), 4 threads: 4462.7 s in recon-all's own run (4 threads, beside other work), 55.9 s here.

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
| `--hinge 5` | identical | 439 | 42 |
| `--spring_nzr 1` | identical | 330 | 43 |
| `--tps 1 real.json 3 1 1 60 1 1` | identical | 288 | 40 |
| `--hinge 2 --spring_nzr .5` | identical | 435 | 34 |
| `--i lh.pialT1in --mmvol T2syn.mgz T2` | identical | 2224 | 62 |
| `--i lh.pialT1in --mmvol FLsyn.mgz FLAIR` | identical | 2113 | 48 |
| `--i lh.pialT1in --mm-refine 2 t2 T2syn.mgz t1 brain.finalsurfs.mgz --seg aparc+aseg.mgz` | identical | 236 | 31 |
| `--i lh.pialT1in --mm-refine 1 flair FLsyn.mgz --mm-min-p-grey 6` | identical | 216 | 29 |

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_place_surface_golden.rs`, on every platform: `reproduce` gives the official program's values (`22ceba9a60781fdf...`, `8be4de925cff4e5a...`, `1dbb4fb85abc8f60...`, the time step's `49d56b724ea6f405...`), the default larmorx's own (`a4685f2a2f1b8b55...`, `67d3a00ab5e5c1e9...`).

## Memory

`tests/parity/test_memory_peak.py` (recon-all's pial call, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `ds000005-lh-pial` (reproduce): larmorx 662.1 MiB, FreeSurfer 821.4 MiB.
- `ds000005-lh-pial` (fix): larmorx 668.9 MiB, FreeSurfer 821.4 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's first white and its pial placement of a left hemisphere, FreeSurfer, the replica and the clean room in turns in one memory box, the same thread count for all. First estimates (loads of 28 to 47): the replica (commit 754498a46) and the clean room (commit ddca90a5c) in turns, three rounds each, beside other work; FreeSurfer's seconds are those of its own recorded runs of recon-all, on one thread and on four.

- the first white surface, left, ds000005-sub-01: 1 thread: FreeSurfer 224.65 s, larmorx 26.45 s, the clean room 9.57 s (3 runs of each port, FreeSurfer's own recorded one); 4 threads: FreeSurfer 184.88 s, larmorx 19.74 s, the clean room 8.78 s (3 runs of each port, FreeSurfer's own recorded one).
- the pial surface, left, ds000005-sub-01: 1 thread: FreeSurfer 209.23 s, larmorx 35.74 s, the clean room 12.17 s (3 runs of each port, FreeSurfer's own recorded one); 4 threads: FreeSurfer 178.21 s, larmorx 29.36 s, the clean room 10.71 s (3 runs of each port, FreeSurfer's own recorded one).

## Defects

FS-1140, FS-1235, FS-1464, FS-1478 to FS-1480, FS-1549 to FS-1560 and FS-1860 to FS-1881 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-place-surface.md`). The default, which corrects them where the rules say so and computes with exactly rounded functions, gives FreeSurfer's files on 274 of 274 recorded calls.
