# Validation: FreeSurfer's `mris_inflate` (replica)

Status `experimental`. Generated 2026-12-25 on Linux x86_64 from commit `f1e7542e6` with `validation/probes/fs-inflate/record.py` (queue item 3.4-16: the whole program, every path an option reaches: the inflation by momentum steps or by line minimization (`-lm`) with the curvature term (`-curv`), the inflation to a sphere (`-sphere` without `-explode`) and the exploding form (`-explode`, which stops at its first step as FreeSurfer 8.2.0 does, FS-1307).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_inflate/) on larmorx-freesurfer-deform (the inflation by momentum steps or line minimization, the inflation to a sphere, the gradient terms, the tear, the SSE, the integration parameters and their log, the snapshots) and the surface functions of larmorx-freesurfer-surf (the read and write, the neighbourhood and its distances, the metric properties, the gradients' averaging, the RMS height above the tangent planes), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_inflate ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_inflate) and recon-all's recorded calls on 7 FreeSurfer reference heads.

## recon-all's recorded steps

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's four `mris_inflate` calls per run (`-no-save-sulc <hemi>.smoothwm.nofix <hemi>.inflated.nofix` and `<hemi>.smoothwm <hemi>.inflated`, both hemispheres; both streams), replayed with the port at 4 threads; the output surface (its command lines aside), the sulcal depth and the exit status compared:

- `reproduce`: 52 of 52 steps reproduced on 13 runs.
- `fix`: 52 of 52 steps reproduced on 13 runs.

## The whole program against the official one

`validation/probes/fs-inflate/check.py` (`reproduce`): the command line's cases and every option on fsaverage5's `lh.white` (10,242 vertices, whose steps reach the 1 mm limit), the official program at one thread through the oracle-output cache; exit status, both streams (the resource usage's values and the minutes masked) and every file the run leaves (a surface's command lines aside), case by case: 71 identical, 0 different, 7 on the port only (the diagnostic options, which the official program cannot be given, and a name no file system takes) (CHECK-PASS).

`validation/probes/fs-inflate/realhead.py`: `-curv 0.5`, `-sphere 0.5 -n 3` and `-lm -spring 0.3 -n 2` on ds000005-sub-01-classic's `lh.smoothwm` (about 123,000 vertices), the port at 8 threads: the same files (relay 71 of track D).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_inflate_golden.rs`: 16 cases on a 218-vertex closed surface made with integer arithmetic (recon-all's two calls, the weights and steps on a right hemisphere, the SSE weights with 3 hops and `-mm -scale 0`, a missing value, an unknown option, no arguments, `--version`, a missing input, an early stop, `-curv`, `-sphere`, `-lm`, `-explode` (its failed assertion), `-explode -n 0`, a `-name` of 1,024 bytes (FS-1310's abort)), on every platform: `reproduce` `478b83390708abf8b11cb5276b543ef59e306fd2a2ba9faa3d15a18c2a48e3bf` (the official program's value on the same inputs, `check.py --golden`), `fix` `8d5a99c699f4ebfd1ecabf5890dea79e7cc7d307f1cb717b449ea9a74fbeda0b`.

## Memory

`tests/parity/test_memory_peak.py` (`MRIS_INFLATE_CASES`: recon-all's two calls on ds000005's left surfaces, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB); the times with the build of 547ea127f:

- `nofix` (reproduce): larmorx 178.2 MiB, FreeSurfer 184.2 MiB.
- `nofix` (fix): larmorx 178.0 MiB, FreeSurfer 184.2 MiB.
- `final` (reproduce): larmorx 180.4 MiB, FreeSurfer 185.3 MiB.
- `final` (fix): larmorx 179.2 MiB, FreeSurfer 185.3 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's calls, both programs alternating in one memory box, the same thread count on every side (FreeSurfer's `OMP_NUM_THREADS`), the medians in seconds a call (other work ran beside them: a first estimate); the times with the build of 547ea127f:

- the first call, left, ds000005-sub-01: 1 thread: FreeSurfer 40.62 s, larmorx 30.77 s, the clean room 3.34 s (2 runs each); 4 threads: FreeSurfer 15.66 s, larmorx 15.23 s, the clean room 1.63 s (2 runs each).
- the full call, left, ds000005-sub-01: 1 thread: FreeSurfer 39.05 s, larmorx 20.73 s, the clean room 1.51 s (2 runs each); 4 threads: FreeSurfer 37.52 s, larmorx 14.95 s, the clean room 1.97 s (2 runs each).
- the first call, left, ds000228-sub-pixar008: 1 thread: FreeSurfer 24.3 s, larmorx 18.18 s, the clean room 1.54 s (2 runs each); 4 threads: FreeSurfer 24.08 s, larmorx 14.59 s, the clean room 0.88 s (2 runs each).
- the full call, left, ds000228-sub-pixar008: 1 thread: FreeSurfer 34.76 s, larmorx 19.98 s, the clean room 1.35 s (2 runs each); 4 threads: FreeSurfer 35.22 s, larmorx 30.66 s, the clean room 4.93 s (2 runs each).

## Defects

FS-1303 and FS-1305 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-inflate.md`), with FS-01 and FS-134 from the library modules.
