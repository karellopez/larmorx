# A call near its memory limit, and the pages of the library

**Question (2026-12-27, batch 180).** `mri_convert bytes.mgz --fwhm 2 out.mgh` (the clean room) passed its memory test in
every batch until 179 and failed it in batch 180, by 0.3 MiB. Did the program get heavier?

**Answer: no.** `peaks.py` runs the memory test's call with several builds and divides the peak into the program's own
memory and the pages of files that lie in memory (larmorx's library, the volume's file).

| Build | more than the entry point | own memory | pages of files |
|---|---|---|---|
| 2026-12-25 (two builds) | 23.3 to 24.0 MiB | | |
| 2026-12-27, nine agents' builds | 23.5 to 24.6 | 18.7 | 5.4 to 5.9 |
| batch 180 | 25.1 to 25.3 | 18.7 | 6.7 |
| allowed (1.1 times FreeSurfer's 22.5 to 22.8) | 24.8 to 25.0 | | |

The volume itself takes 16 MiB of the program's own memory. What grew is the number of pages of the library that the call
touches: they depend on where the linker puts the functions, and the library grows with every program (140 MB). A call
whose peak lies this close to its limit passes or fails by that chance.

**What follows.** The limit stays. A call within about 1.5 MiB of it gets a smaller peak of its own, not another limit.

**Afterwards (2026-12-28).** The smoothing kept 256 planes of eight rows as floats beside the volume (2 MiB a thread); it keeps the 25 that its weights
reach now: the program's own memory is 16.9 MiB, the call 23.1 more than the entry point (the median of seven pairs), the same voxels, no slower. The other calls close to
their limit hold next to nothing of their own (`getfullpath` 0.04 MiB, `lta_convert` 0.5): what they need are pages of the library alone, 64 KiB for every
place in it that is touched, and only another order of its functions would make them fewer.

Run it: `python -P peaks.py now=<checkout> before=<older checkout>`, inside `scripts/orchestration/boxed.sh`.
