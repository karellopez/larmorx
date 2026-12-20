# Validation: FreeSurfer's `mris_inflate` (replica)

Status `experimental`. Generated 2026-12-20 on Linux x86_64 from commit `1c720a6a2db9dee1cc9863a41d3effcf55991598` with `validation/probes/fs-inflate/record.py` (queue item 3.4-16: the whole program but four paths not ported yet: `-sphere` without `-explode`, `-explode`, `-lm` and `-curv`, which end with an error naming them).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_inflate/) on larmorx-freesurfer-deform (the inflation by momentum steps, its gradient terms, the SSE, the integration parameters and their log, the snapshots) and the surface functions of larmorx-freesurfer-surf (the read and write, the neighbourhood and its distances, the metric properties, the gradients' averaging, the RMS height above the tangent planes), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_inflate ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_inflate) and recon-all's recorded calls on the six FreeSurfer reference heads.

## recon-all's recorded steps

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's four `mris_inflate` calls per run (`-no-save-sulc <hemi>.smoothwm.nofix <hemi>.inflated.nofix` and `<hemi>.smoothwm <hemi>.inflated`, both hemispheres; both streams), replayed with the port at one thread; the output surface (its command lines aside), the sulcal depth and the exit status compared:

- `reproduce`: 48 of 48 steps reproduced on 12 runs.
- `fix`: 48 of 48 steps reproduced on 12 runs.

## The whole program against the official one

`validation/probes/fs-inflate/check.py` (`reproduce`): the command line's cases and every option on fsaverage5's `lh.white` (10,242 vertices, whose steps reach the 1 mm limit), the official program at one thread through the oracle-output cache; exit status, both streams (the resource usage's values and the minutes masked) and every file the run leaves (a surface's command lines aside), case by case: 51 identical, 0 different, 7 on the port only (the paths not ported yet, the diagnostic options, a name no file system takes) (CHECK-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_inflate_golden.rs`: 10 cases on a 218-vertex closed surface made with integer arithmetic (recon-all's two calls, the weights and steps on a right hemisphere, the SSE weights with 3 hops and `-mm -scale 0`, a missing value, an unknown option, no arguments, `--version`, a missing input, an early stop), on every platform: `reproduce` `0952574eceaeeabeb8defe9538da7232f19829a336483c685e1a71d4786492c7` (the official program's value on the same inputs, `check.py --golden`), `fix` `0f0d4ffd8252c6c7cea3d1171f982c8bc6dc868bb69e00966b6f59dc8a48af67`.

## Memory

`tests/parity/test_memory_peak.py` (`MRIS_INFLATE_CASES`: recon-all's two calls on ds000005's left surfaces, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `nofix` (reproduce): larmorx 185.6 MiB, FreeSurfer 184.1 MiB.
- `nofix` (fix): larmorx 186.1 MiB, FreeSurfer 184.1 MiB.
- `final` (reproduce): larmorx 186.4 MiB, FreeSurfer 183.2 MiB.
- `final` (fix): larmorx 185.8 MiB, FreeSurfer 183.2 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's calls, both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), the sum of the calls' medians in seconds (other agents ran beside them):

- ds000005-sub-01-classic: 1 thread: FreeSurfer 28.45 s, larmorx 24.25 s (5 runs each); 4 threads: FreeSurfer 16.76 s, larmorx 10.2 s (5 runs each); 8 threads: FreeSurfer 15.66 s, larmorx 9.45 s (5 runs each).

## Defects

FS-1303 and FS-1305 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-inflate.md`), with FS-01 and FS-134 from the library modules.
