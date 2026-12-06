# Validation: FreeSurfer's `AntsDenoiseImageFs` (replica)

Status `experimental`. Generated 2026-12-06 on Linux x86_64 from commit `ac1f354bebbc` with `validation/probes/fs-ants/record.py` (queue item 3.2-30: the whole program).

## Random cases against the official program

`validation/probes/fs-ants/prog.py`: small volumes of every type with random options; exit status, both streams and every file, byte for byte (`fix-libm`: the default's correctly rounded C library functions, GLIBC-07):

- seed 1: 81 cases; 69 identical, 4 fix-explained, 8 fix-libm; `fix`'s notices {'FS-01': 4, 'FS-841': 4}.
- seed 7: 54 cases; 50 identical, 2 fix-explained, 2 fix-libm; `fix`'s notices {'FS-01': 2, 'FS-841': 2}.

## The recorded heads

`validation/probes/fs-ants/real.py direct` (one thread both sides; three runs side by side, FreeSurfer's times from its fresh runs of the same calls the same day, the record's own being served by the oracle-output cache; the quiet timings are under the thread counts below):

- ds000005-sub-01, denoise: `reproduce` identical in every byte; `fix` identical; 3.7 s against FreeSurfer's 18.2 s; peak 207.8 MiB against 342.2.
- ds000228-sub-pixar008, denoise: `reproduce` identical in every byte; `fix` identical; 3.5 s against FreeSurfer's 16.5 s; peak 207.2 MiB against 342.5.
- ds002422-sub-02, denoise: `reproduce` identical in every byte; `fix` identical; 4.1 s against FreeSurfer's 24.4 s; peak 207.8 MiB against 342.2.
- ds004173-sub-603309, denoise: `reproduce` identical in every byte; `fix` identical; 4.0 s against FreeSurfer's 22.5 s; peak 207.8 MiB against 342.5.
- ds005003-sub-RS001, denoise: `reproduce` identical in every byte; `fix` identical; 4.2 s against FreeSurfer's 25.2 s; peak 207.8 MiB against 342.2.
- ds005454-sub-16, denoise: `reproduce` identical in every byte; `fix` identical; 3.6 s against FreeSurfer's 16.0 s; peak 207.8 MiB against 342.8.

## The recorded steps

`validation/probes/fs-ants/real.py replay` (the replay tool; the steps run by the port):

- `reproduce`: 12 steps; 12 'reproduced'.
- `fix`: 12 steps; 12 'reproduced'.

## Thread counts and speed

`validation/probes/fs-ants/threads.py` on ds000005-sub-01 (fresh runs, one at a time; the same thread count on both sides):

- official, 1 thread: 17.9 s, peak 342.2 MiB, output `e72bf7f832178171`.
- port, 1 thread: 3.5 s, peak 207.5 MiB, output `e72bf7f832178171`.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/ants_golden.rs` (19 cases of both programs, 32^3 inputs made with integer arithmetic): `reproduce` `53a40358bf6527e90f40760bfb82f07958caceecd65658ab67c3a1a3f69d7439` (the official programs' value, `prog.py --golden`), `fix` `4b41a11b49a92c739707abefbffdb5d9621a06d060c2e36036f4d1fa3f186653`.

## Memory

`tests/parity/test_memory_peak.py` (one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- AntsDenoiseImageFs recon_all (fix): larmorx 207.2 MiB, FreeSurfer 342.5

## Defects

`docs/findings/freesurfer-ants-n4.md`, `freesurfer-ants-denoise.md`; the specs `specs/AntsDenoiseImageFs.md`.
