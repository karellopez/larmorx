# Validation: FreeSurfer's `mri_em_register` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `f5ba6198d20c` with `validation/probes/fs-emreg/record.py` (queue items 3.3-11 to 3.3-13: the whole program, every option).

- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_em_register/, src/views.rs) on the atlas functions of larmorx-freesurfer-gca, the volume and filter functions of larmorx-freesurfer-volume and -filter and the minimizers of larmorx-freesurfer-core, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_em_register ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_em_register) and recon-all's recorded calls on the six FreeSurfer reference heads.

## recon-all's recorded steps

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's `mri_em_register` calls (classic stream: `-skull` and `-uns 3 -mask brainmask.mgz`; v8 stream: the second), replayed with the port at one thread; the transform (but its creation line), the log and the exit status compared:

- `reproduce`: 18 of 18 steps reproduced on 12 runs.
- `fix`: 18 of 18 steps reproduced on 12 runs.

## The whole program against the official one

`validation/probes/fs-emreg/check.py`: the command line, then every option on a 32^3 head with a small atlas written in the atlas format (with and without neighbour statistics, as a parameter atlas and as FLASH atlases of one and two sequences; inputs carrying their TR, flip angle and TE), then seeded combinations of options; the official program at one thread through the oracle-output cache. Exit status, both streams and every file written (`exvivo.gca` among them), case by case; counted apart: the cases whose result in FreeSurfer is undefined (`check.py`'s `SKIP`: memory contents, runs that never end; some of them identical anyway). Cases with `-diag`, `-debug_voxel`, `-v` or `-w` are not run: with a debug, diagnostic or watch option the official program would print the licence file (the rule of 2026-12-24, `larmorx_validation.licence_words`), so larmorx's side of them is held by its own tests:

- the prelude and 40 seeded combinations, seed 1: 122 cases; `reproduce` 107 identical, 0 different, 9 undefined (4 of them identical anyway), 0 not ported, 6 not run; `fix` 37 different with a notice, 0 without.
- the prelude and 40 seeded combinations, seed 2: 122 cases; `reproduce` 106 identical, 0 different, 10 undefined (4 of them identical anyway), 0 not ported, 6 not run; `fix` 35 different with a notice, 0 without.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-atlas/tests/mri_em_register_golden.rs`: 8 cases on the probe's small atlas and head (the default path, `-uns` with `-mask`, `-lh -var`, `-renorm -robust`, `-t` with an `.xfm` output, `-exvivo`'s atlas update, a two-sequence FLASH atlas mapped to other sequences, `-w`'s snapshots), on every platform and at 1 and 3 threads: `reproduce` `949fd04e3877f589d1e81cca13c9942deb6e509a36910d63f6f2ba58bab58f63` (the official program's value on the same inputs, recorded on 2026-12-10, before the case of `-w` stopped being run), `fix` `4ee23cac9de5937106ff55871391b85b964fe22664819b1320b97b678880f73c`.

## Memory

`tests/parity/test_memory_peak.py` (`MRI_EM_REGISTER_CASES`: recon-all's two calls on ds000005, 8 threads; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB); all at that commit; a first estimate, one round (eight other agents' runs on the machine, load 28 to 50 on 32 threads):

- `skull` (reproduce): larmorx 512.4 MiB, FreeSurfer 612.1 MiB.
- `skull` (fix): larmorx 511.2 MiB, FreeSurfer 612.1 MiB.
- `uns` (reproduce): larmorx 505.8 MiB, FreeSurfer 600.4 MiB.
- `uns` (fix): larmorx 506.1 MiB, FreeSurfer 600.4 MiB.

## Speed

`validation/probes/fs-speed/time_em_register.sh`: recon-all's two calls (`-skull`, and `-uns 3 -mask`), both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), medians in seconds (other agents ran beside them); all at that commit; a first estimate, one round (eight other agents' runs on the machine, load 28 to 50 on 32 threads):

- ds000005-sub-01-classic, `-skull`: 1 thread: FreeSurfer 541.8 s, larmorx 21.9 s (1 run); 4 threads: FreeSurfer 227.9 s, larmorx 11.7 s (1 run); 8 threads: FreeSurfer 306.0 s, larmorx 13.6 s (1 run).
- ds000005-sub-01-classic, `-uns 3 -mask`: 1 thread: FreeSurfer 611.9 s, larmorx 22.8 s (1 run); 4 threads: FreeSurfer 298.2 s, larmorx 13.8 s (1 run); 8 threads: FreeSurfer 168.7 s, larmorx 9.6 s (1 run).

## Defects

FS-1371 to FS-1394 and FS-1441 to FS-1450 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-em-register.md`), with FS-22, FS-37, FS-286, FS-615, FS-874, FS-01 and GLIBC-07 from the library modules.
