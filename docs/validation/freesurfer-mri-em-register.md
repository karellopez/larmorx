# Validation: FreeSurfer's `mri_em_register` (replica)

Status `experimental`. Generated 2026-12-10 on Linux x86_64 from commit `1be9d39aa7db` with `validation/probes/fs-emreg/record.py` (queue items 3.3-11 to 3.3-13: the whole program, every option).

- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_em_register/, src/views.rs) on the atlas functions of larmorx-freesurfer-gca, the volume and filter functions of larmorx-freesurfer-volume and -filter and the minimizers of larmorx-freesurfer-core, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_em_register ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_em_register) and recon-all's recorded calls on the six FreeSurfer reference heads.

## recon-all's recorded steps

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's `mri_em_register` calls (classic stream: `-skull` and `-uns 3 -mask brainmask.mgz`; v8 stream: the second), replayed with the port at one thread; the transform (but its creation line), the log and the exit status compared:

- `reproduce`: 18 of 18 steps reproduced on 12 runs.
- `fix`: 18 of 18 steps reproduced on 12 runs.

## The whole program against the official one

`validation/probes/fs-emreg/check.py`: the command line, then every option on a 32^3 head with a small atlas written in the atlas format (with and without neighbour statistics, as a parameter atlas and as FLASH atlases of one and two sequences; inputs carrying their TR, flip angle and TE), then seeded combinations of options; the official program at one thread through the oracle-output cache. Exit status, both streams and every file written (the snapshots' volumes and TIFF views, `exvivo.gca`), case by case; counted apart: the cases whose result in FreeSurfer is undefined (`check.py`'s `SKIP`: memory contents, runs that never end; some of them identical anyway):

- the prelude and 40 seeded combinations, seed 1: 122 cases; `reproduce` 112 identical, 0 different, 10 undefined (5 of them identical anyway), 0 not ported; `fix` 42 different with a notice, 0 without.
- the prelude and 40 seeded combinations, seed 2: 122 cases; `reproduce` 111 identical, 0 different, 11 undefined (5 of them identical anyway), 0 not ported; `fix` 40 different with a notice, 0 without.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-atlas/tests/mri_em_register_golden.rs`: 8 cases on the probe's small atlas and head (the default path, `-uns` with `-mask`, `-lh -var`, `-renorm -robust`, `-t` with an `.xfm` output, `-exvivo`'s atlas update, a two-sequence FLASH atlas mapped to other sequences, `-w`'s snapshots), on every platform and at 1 and 3 threads: `reproduce` `949fd04e3877f589d1e81cca13c9942deb6e509a36910d63f6f2ba58bab58f63` (the official program's value on the same inputs, `check.py --golden`), `fix` `4ee23cac9de5937106ff55871391b85b964fe22664819b1320b97b678880f73c`.

## Memory

`tests/parity/test_memory_peak.py` (`MRI_EM_REGISTER_CASES`: recon-all's two calls on ds000005, 8 threads; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB); measured by relays 57 and 58 (commits 50fe86de and cb752617); the code of recon-all's calls is unchanged since (relay 59's replays: 18 of 18 identical):

- `skull` (reproduce): larmorx 503.0 MiB, FreeSurfer 612.1 MiB.
- `skull` (fix): larmorx 503.8 MiB, FreeSurfer 612.1 MiB.
- `uns` (reproduce): larmorx 498.8 MiB, FreeSurfer 600.4 MiB.
- `uns` (fix): larmorx 498.1 MiB, FreeSurfer 600.4 MiB.

## Speed

`validation/probes/fs-speed/time_em_register.sh`: recon-all's `-uns 3 -mask` call, both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), medians in seconds (other agents ran beside them); measured by relays 57 and 58 (commits 50fe86de and cb752617); the code of recon-all's calls is unchanged since (relay 59's replays: 18 of 18 identical):

- ds000005-sub-01 classic (relay 57): 1 thread: FreeSurfer 353.4 s, larmorx 160.9 s (3 runs); 4 threads: FreeSurfer 94.3 s, larmorx 43.5 s (3 runs); 8 threads: FreeSurfer 60.8 s, larmorx 29.5 s (3 runs).
- ds000228-sub-pixar008 classic (relay 58): 1 thread: FreeSurfer 428.6 s, larmorx 196.2 s (3 runs); 4 threads: FreeSurfer 140.5 s, larmorx 54.2 s (3 runs); 8 threads: FreeSurfer 99.1 s, larmorx 35.6 s (3 runs).

## Defects

FS-1371 to FS-1394 and FS-1441 to FS-1450 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-em-register.md`), with FS-22, FS-37, FS-286, FS-615, FS-874, FS-01 and GLIBC-07 from the library modules.
