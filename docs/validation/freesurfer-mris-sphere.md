# Validation: FreeSurfer's `mris_sphere` (replica)

Status `experimental`. Generated 2026-12-20 on Linux x86_64 from commit `a6f540264c39` with `validation/probes/fs-sphere/record.py` (queue item 3.4-17: the program with the quick spherical unfolding (`-q`), the unfolding, the removal of negative faces by smoothing and every option, `-T` and `-expand` among them: complete since relay 73 of track D).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_sphere/) on larmorx-freesurfer-deform (the inflation to a sphere with the convexity term, the integration and its epochs, the quick spherical unfolding, the unfolding, the removal of negative area and of negative faces by smoothing, the area, nonlinear area and angle terms, the line minimization, the SSE) and the surface functions of larmorx-freesurfer-surf (the read and write, the original surface, the neighbourhoods and the sampled distances, the metric properties, the gradients' averaging, the projection onto a sphere), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_sphere ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_sphere) and recon-all's recorded calls on the six FreeSurfer reference heads.

## recon-all's recorded steps

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's four `mris_sphere` calls per run (`-q -p 6 -a 128 -seed 1234 <hemi>.inflated.nofix <hemi>.qsphere.nofix` and `-threads 4 -seed 1234 <hemi>.inflated <hemi>.sphere`, both hemispheres; both streams), replayed with the port (the step's thread option set to the replay's count); the output surface (its command lines aside) and the exit status compared:

- `reproduce`: 56 of 56 steps reproduced on 12 runs.
- `fix`: 28 of 28 steps reproduced on 12 runs.

## The whole program against the official one

`validation/probes/fs-sphere/check.py` (`reproduce`): the command line's cases and every option on fsaverage4's and fsaverage5's inflated surfaces with their `smoothwm` and `white` beside them, the official program at one thread through the oracle-output cache; exit status, both streams (the hours and the peak memory masked) and every file the run leaves (a surface's command lines aside), case by case: 76 identical, 0 different, 6 on the port only (the diagnostic options, which the official program cannot be given, a run without a seed, and `-expand` with inflation averages, whose next round FreeSurfer runs for 2^31 steps: FS-1536) (CHECK-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_sphere_golden.rs`: 11 cases on a 218-vertex closed surface made with integer arithmetic (recon-all's quick call, the unfolding with few averages and steps, the quick path with the angle and convexity weights and `-RA`, the unfolding with the nonlinear area weight, a missing value, an unknown option, no arguments, `--version`, a missing input, the quick path with `-expand` (FreeSurfer's crash in `reproduce`) and after `-T` (a 32^3 volume and a voxel-to-voxel transform)), on every platform: `reproduce` `b92a8610e2a1a9ae481e71eef929da7299b619a4c90b86069566da2a0d0a5d83` (the official program's value on the same inputs, `check.py --golden`), `fix` `d062a3bf685475ab0d7d78f4c962ba15eca30e50c69f91ffae1e858e109e0c87`.

## Memory

`tests/parity/test_memory_peak.py` (`MRIS_SPHERE_CASES`: recon-all's quick call on ds000005's left surface, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB); the quick call's 4- and 8-thread figures at 5d4e1dad (the same code but the sphere distance's plain arithmetic, which only removes work), every other figure at 86cdb8d7 (this record's code); nothing else of track D ran beside the timings, other agents' runs may have (load 2 to 8):

- `qsphere` (reproduce): larmorx 192.4 MiB, FreeSurfer 188.2 MiB.
- `qsphere` (fix): larmorx 192.2 MiB, FreeSurfer 188.2 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's calls, both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), the medians of the rounds in seconds per call (other agents ran beside them); the quick call's 4- and 8-thread figures at 5d4e1dad (the same code but the sphere distance's plain arithmetic, which only removes work), every other figure at 86cdb8d7 (this record's code); nothing else of track D ran beside the timings, other agents' runs may have (load 2 to 8):

- ds000005-sub-01-classic 0035-mris_sphere: 1 thread: FreeSurfer 67.69 s, larmorx 59.89 s (3 runs each); 4 threads: FreeSurfer 44.0 s, larmorx 34.28 s (3 runs each); 8 threads: FreeSurfer 42.6 s, larmorx 28.14 s (3 runs each).
- ds000005-sub-01-classic 0060-mris_sphere: 1 thread: FreeSurfer 429.52 s, larmorx 393.73 s (2 runs each); 4 threads: FreeSurfer 180.25 s, larmorx 160.32 s (2 runs each); 8 threads: FreeSurfer 140.79 s, larmorx 120.05 s (2 runs each).

## Defects

FS-1531 to FS-1537 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-sphere.md`), with FS-01 and FS-04 from the library modules.
