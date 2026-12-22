# Validation: FreeSurfer's `mri_ca_register` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `759a19749f46` with `validation/probes/fs-careg/record.py` (the whole program: recon-all's call and the options ported, with a voxel-to-voxel transform or a previous morph).

- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_ca_register/) on the morph and atlas functions of larmorx-freesurfer-gca (the morph, its energies, gradient terms, step search, registration levels, fold removal, renormalization by structure alignment), the volume and filter functions of larmorx-freesurfer-volume and -filter, the larmorx-freesurfer program (`larmorx-freesurfer [--n-threads N] [--upstream-defects reproduce|fix] freesurfer mri_ca_register ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_ca_register), its library functions one at a time (the fs-careg probe), and recon-all's recorded calls on the FreeSurfer reference heads.

## recon-all's recorded step

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's `mri_ca_register` call (`-nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz RB_all_2020-01-02.gca transforms/talairach.m3z`, the classic stream), replayed with the port; `talairach.m3z`, `talairach.label_intensities.txt` and the exit status compared:

- `reproduce`: 6 of 6 steps reproduced.
- `fix`: 6 of 6 steps reproduced.

## The whole program against the official one

`validation/probes/fs-careg/program.py --cases small`: command lines on the probe's small synthetic case (an atlas of 10 x 8 x 8 prior points and a 24 x 20 x 18 image), the renormalization case (32^3), its two-input form and the small case's image as unsigned 16-bit voxels: every option ported, its messages and failures; the official program at one thread through the oracle-output cache, the port at the thread count given; exit status, both streams (times, peak memory and the thread count masked) and every file written:

- the port at 1 thread: 150 cases; `reproduce` 141 identical, 9 where the official program's outcome depends on memory contents (it reads past a volume or its frames, FS-53 and FS-1419, or writes through a closed log and then ends, aborts, crashes or hangs, FS-1420; counted apart), 0 not ported; `fix` 80 identical, 61 different with a notice; FS-1419's correction against the official program on equivalent inputs: 3 of 3 morphs identical; FS-1423's correction against the official program given the same morph under a morph's name: 3 of 3 calls identical.
- the port at 4 threads: 150 cases; `reproduce` 141 identical, 9 where the official program's outcome depends on memory contents (it reads past a volume or its frames, FS-53 and FS-1419, or writes through a closed log and then ends, aborts, crashes or hangs, FS-1420; counted apart), 0 not ported; `fix` 80 identical, 61 different with a notice; FS-1419's correction against the official program on equivalent inputs: 3 of 3 morphs identical; FS-1423's correction against the official program given the same morph under a morph's name: 3 of 3 calls identical.

## The functions one at a time

`validation/probes/fs-careg/check.py`: the morph's initialisation, energies, gradient terms, step search, levels, registration and fold removal on the recorded heads' inputs (or the small case), the structures' most likely volumes of the renormalization by alignment (`mlvs`), and `validation/probes/fs-farid/check.py`'s Farid alignment (`farid`, generated volume pairs), FreeSurfer's functions against the port's, bit for bit:

- `init` at 4 threads: 2 runs, `reproduce` 2 identical, `fix` 2 identical.
- `terms` at 4 threads: 2 runs, `reproduce` 2 identical, `fix` 2 identical.
- `label` at 4 threads: 2 runs, `reproduce` 2 identical, `fix` 2 identical.
- `grad` at 4 threads: 2 runs, `reproduce` 2 identical, `fix` 2 identical.
- `fots` at 4 threads: 2 runs, `reproduce` 2 identical, `fix` 2 identical.
- `level` at 4 threads: 2 runs, `reproduce` 2 identical, `fix` 2 identical.
- `mlvs` at 4 threads: 2 runs, `reproduce` 2 identical, `fix` 2 identical.
- `small` at 4 threads: 1 run, `reproduce` 1 identical, `fix` 1 identical.
- `descent` at 4 threads: 1 run, `reproduce` 1 identical, `fix` 1 identical.
- `farid` at 1 thread: 6 runs, `reproduce` 6 identical, `fix` 6 identical.

## Memory

`tests/parity/test_memory_peak.py` (`MRI_CA_REGISTER_CASES`; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB); runs, replays and memory at 759a1974 (relay 79); speed on ds000005 (classic): recon-all's call in reproduce at 8 and 4 threads with relay 70's build, at 1 thread relay 71's (130968e8), the default (fix) relay 72's build 316d5ce3 of 731061ff; with -bigventricles relay 76's build, with -align relay 77's (e6c6faac), one round each; every timed pair gave the same outputs; each figure FreeSurfer and the port alternating in one boxed loop, the same thread count on both sides:

- `recon-all-short` (reproduce): larmorx 1211.4 MiB, FreeSurfer 1277.3 MiB.
- `recon-all-short` (fix): larmorx 1210.9 MiB, FreeSurfer 1277.3 MiB.
- `align-short` (reproduce): larmorx 1270.8 MiB, FreeSurfer 1290.7 MiB.
- `align-short` (fix): larmorx 1273.0 MiB, FreeSurfer 1290.7 MiB.

## Speed

`validation/probes/fs-speed/time_ca_register.sh`: recon-all's whole call on a recorded head (and the same call with `-bigventricles` or `-align` and a short schedule), both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), medians in seconds, with the port's slowest run and FreeSurfer's fastest (other agents ran beside them); runs, replays and memory at 759a1974 (relay 79); speed on ds000005 (classic): recon-all's call in reproduce at 8 and 4 threads with relay 70's build, at 1 thread relay 71's (130968e8), the default (fix) relay 72's build 316d5ce3 of 731061ff; with -bigventricles relay 76's build, with -align relay 77's (e6c6faac), one round each; every timed pair gave the same outputs; each figure FreeSurfer and the port alternating in one boxed loop, the same thread count on both sides:

- ds000005-sub-01, recon-all's call: 1 thread, reproduce: FreeSurfer 4751.8 s, larmorx 3035.0 s (2 runs; the port's slowest 3256.2 s, FreeSurfer's fastest 4194.6 s); 1 thread, the default (fix): FreeSurfer 4594.3 s, larmorx 3313.3 s (3 runs; the port's slowest 3490.8 s, FreeSurfer's fastest 4422.9 s); 4 threads, reproduce: FreeSurfer 1978.9 s, larmorx 1313.7 s (3 runs; the port's slowest 1366.3 s, FreeSurfer's fastest 1923.7 s); 4 threads, the default (fix): FreeSurfer 2672.2 s, larmorx 1539.6 s (3 runs; the port's slowest 1567.6 s, FreeSurfer's fastest 2472.0 s); 8 threads, reproduce: FreeSurfer 1790.2 s, larmorx 1006.6 s (3 runs; the port's slowest 1351.7 s, FreeSurfer's fastest 1674.9 s); 8 threads, the default (fix): FreeSurfer 2239.9 s, larmorx 1309.4 s (3 runs; the port's slowest 1430.3 s, FreeSurfer's fastest 2018.5 s).
- ds000005-sub-01, the call with -bigventricles in place of -nobigventricles and -levels 1 -n 1: 1 thread, reproduce: FreeSurfer 3544.3 s, larmorx 2420.2 s (1 run; the port's slowest 2420.2 s, FreeSurfer's fastest 3544.3 s); 4 threads, reproduce: FreeSurfer 1789.9 s, larmorx 1140.5 s (1 run; the port's slowest 1140.5 s, FreeSurfer's fastest 1789.9 s); 8 threads, reproduce: FreeSurfer 1813.4 s, larmorx 1210.3 s (1 run; the port's slowest 1210.3 s, FreeSurfer's fastest 1813.4 s).
- ds000005-sub-01, the call with -align in place of -align-after and -levels 1 -n 1: 1 thread, reproduce: FreeSurfer 483.4 s, larmorx 191.7 s (1 run; the port's slowest 191.7 s, FreeSurfer's fastest 483.4 s); 4 threads, reproduce: FreeSurfer 445.4 s, larmorx 166.1 s (1 run; the port's slowest 166.1 s, FreeSurfer's fastest 445.4 s); 8 threads, reproduce: FreeSurfer 484.7 s, larmorx 169.0 s (1 run; the port's slowest 169.0 s, FreeSurfer's fastest 484.7 s).

## Defects

FS-271 to FS-280, FS-1346 to FS-1363, FS-1401 to FS-1416, FS-1418 to FS-1421, FS-1481 to FS-1486 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-ca-register.md`), with FS-01, FS-53, FS-555, FS-615, FS-874, FS-1378, FS-1471, FS-1477 and GLIBC-07 from the library modules.
