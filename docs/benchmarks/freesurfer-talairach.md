# Benchmarks: talairach_avi (`lx.freesurfer.talairach_avi`, `larmorx freesurfer talairach_avi`)

The Talairach clean room (`crates/larmorx-fs-classic`) against FreeSurfer 8.2.0's `talairach_avi` on
recon-all's own call: one head of 256³ voxels of 1 mm (`orig_nu.mgz` of ds000005-sub-01), the whole
command, reading and writing included.

- **Measured** 2026-12-22 on the main machine (AMD Ryzen 9 7945HX, 16 cores / 32 threads, Linux
  x86_64), in a memory box, with
  [`candidate.py time`](../../validation/investigations/freesurfer-cleanroom-talairach/candidate.py):
  five rounds, in each FreeSurfer's program and then the clean room at 1, 4 and 8 threads; medians.
- **The machine was shared** both times: other agents' builds and tests gave it a load of 25 to 30 of its
  32 threads in the first series and of 47 to 56 in the second. The times by the clock are longer than on a
  quiet machine, for both programs; the ratios of processor time are the figures to read.
- **FreeSurfer's program runs on one thread at any setting**, so every comparison is with its one thread.
- **It also waits:** its script sleeps one second before each of its six registration stages. The waiting
  is part of its time by the clock and not of its processor time. It is left out of every ratio below: it is
  not computing that larmorx saves.
- **The result is the same** at every thread count, byte for byte, and 0.004 to 0.009 mm from FreeSurfer's
  on average over the brain ([the record](../validation/freesurfer-talairach.md)).

| Series (load) | | FreeSurfer | clean room, 1 thread | 4 threads | 8 threads |
|---|---|---|---|---|---|
| the crate's program (25 to 30) | processor time | 11.70 s | 1.04 s (11 times less) | | |
| | by the clock | 17.76 s, six of them waiting | 1.07 s | 0.51 s | 0.29 s |
| `larmorx freesurfer talairach_avi` (47 to 56) | processor time | 19.99 s | 1.88 s (11 times less) | 1.72 s | 1.81 s |
| | by the clock | 28.55 s, six of them waiting | 1.96 s | 1.11 s | 0.98 s |

Results: [`candidate-time.json`](../../validation/investigations/freesurfer-cleanroom-talairach/results/candidate-time.json)
and [`command-time.json`](../../validation/investigations/freesurfer-cleanroom-talairach/results/command-time.json).

**Memory:** the peak of the whole call through the Python command is 147 MiB, FreeSurfer's largest
program's 249 MiB (`tests/parity/test_memory_peak.py`).

## Where the time goes, and why it is less

FreeSurfer's step is a chain of programs. The volume is written three times (Analyze, 4dfp, the
blurred 4dfp: 150 MB), and each of the six registration stages is a program of its own that reads the
atlas, the mask and the volume again. The clean room reads the volume once and keeps of the atlas only
the points the search compares. What is left at one thread is:

- reading the atlas and its mask and checking their SHA-256 (128 MB, 0.05 to 0.09 s);
- the blur: a short kernel over the box that holds the head, one axis after the other;
- the search: the similarity of the two images at 1,300 to 24,400 points, by the stage, for many
  transforms, all the transforms of a step in one pass over the points.

The blur and the search run on the call's threads, over parts of a fixed size whose sums are added in a
fixed order, so the thread count changes no bit.
