# Validation: FreeSurfer's `mris_smooth` (replica)

Status `experimental`. Generated 2026-12-16 on Linux x86_64 from commit `a139526a8874` with `validation/probes/fs-smooth/record.py` (queue item 3.4-15: the whole program, every option and path).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_smooth/) on the surface functions of larmorx-freesurfer-surf (the read and write, the metric properties, the second fundamental form, the averaging of positions and curvatures) and larmorx-freesurfer-deform (the marked spring term, the momentum time step), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_smooth ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_smooth) and recon-all's recorded calls on the six FreeSurfer reference heads.

## recon-all's recorded steps

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's four `mris_smooth` calls per run (`-nw -seed 1234 <hemi>.orig.nofix <hemi>.smoothwm.nofix` and `-n 3 -nw -seed 1234 <hemi>.white.preaparc <hemi>.smoothwm`, both hemispheres; both streams), replayed with the port at one thread; the output surface (its command lines aside) and the exit status compared:

- `reproduce`: 48 of 48 steps reproduced on 12 runs.
- `fix`: 48 of 48 steps reproduced on 12 runs.

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mris-smooth-probe/compare.py --heads` (its README): the command line's cases, every option and path on fsaverage5's `lh.white` (10,242 vertices), and recon-all's four calls on ds000005's and ds000228's classic heads; the official program at one thread through the oracle-output cache; exit status, both streams and every file the run leaves (a surface's command lines aside), case by case: 44 cases; `reproduce` 43 identical, 0 different, 1 on the port only (`-g 20 3`: FreeSurfer never ends, FS-1137); `fix` 35 identical, 8 different with a notice, 0 without (COMPARE-PASS).

`validation/probes/fs-smooth/check.py` (the same cases without the heads, `reproduce`): 35 identical, 0 different, 1 on the port only (CHECK-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_smooth_golden.rs`: 14 cases on a 218-vertex closed surface made with integer arithmetic (recon-all's two calls, the defaults, `-a -normalize -r -c -b -n`, `-nbrs 3` on a right hemisphere, `-gt -d -p`, `-g` with 2 and with 4 steps, `-nbrs 4`, a missing value, an unknown option, no arguments, `--version`, a missing input), on every platform: `reproduce` `efc5bbb6d807a1ff3b97b20f4b3e0518740b3a8e468711285c7b0f31f1cf25da` (the official program's value on the same inputs, `check.py --golden`), `fix` `a7ecefaaeaff1d11c6f0d7f37028f37e67276c12d3c2a9ad963b48b4a1f42054`.

## Memory

`tests/parity/test_memory_peak.py` (`MRIS_SMOOTH_CASES`: recon-all's two calls on ds000005's left surfaces, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB); the replays, the probes, the memory and the speed with the replica built from 573dbbde (the program's code as at this commit):

- `nofix` (reproduce): larmorx 207.9 MiB, FreeSurfer 184.0 MiB.
- `nofix` (fix): larmorx 207.8 MiB, FreeSurfer 184.0 MiB.
- `preaparc` (reproduce): larmorx 208.0 MiB, FreeSurfer 184.1 MiB.
- `preaparc` (fix): larmorx 208.0 MiB, FreeSurfer 184.1 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's four calls per head, both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), the sum of the four calls' medians in seconds (other agents ran beside them); the replays, the probes, the memory and the speed with the replica built from 573dbbde (the program's code as at this commit):

- ds000005-sub-01-classic: 1 thread: FreeSurfer 8.4 s, larmorx 6.66 s (3 runs each); 4 threads: FreeSurfer 6.87 s, larmorx 5.48 s (3 runs each); 8 threads: FreeSurfer 9.04 s, larmorx 7.65 s (3 runs each).
- ds000228-sub-pixar008-classic: 1 thread: FreeSurfer 7.9 s, larmorx 6.25 s (3 runs each); 4 threads: FreeSurfer 8.07 s, larmorx 6.12 s (3 runs each); 8 threads: FreeSurfer 7.19 s, larmorx 5.43 s (3 runs each).

## Defects

FS-1136 to FS-1139 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-smooth.md`), with FS-01, FS-03, FS-20 and FS-134 from the library modules.
