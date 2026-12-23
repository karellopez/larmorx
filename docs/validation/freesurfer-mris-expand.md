# Validation: FreeSurfer's `mris_expand` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `6e1586d01645` with `validation/probes/fs-blackbox-golden/record.py` (queue item 3.5-24 (mris_expand, the whole program)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mris_expand/`) on larmorx-freesurfer-deform's `thickness`, `spherefaces`, `growth` and `asynch`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_expand ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_expand).

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mris-expand-probe/compare.py` (its README): every option, message and failure on made surfaces of 2,562 vertices (a cap without thickness, a groove whose walls meet, two sheets less than a millimetre apart), calls drawn at random, and sMRIPrep's call on a recorded head (`-w`, a diagnostic option, is written from the source and not compared; three calls the official program does not end are left out: no averages with a share of the thickness, a time step of 0, several surfaces smoothed without a share); `random_map.py`: the random shares, whose seed is the clock's; the exit status, both streams and every file: `reproduce` 262 the same, 0 different; `fix` 220 the same, 42 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_expand_golden.rs`: twenty-one calls on a subdivided octahedron of 146 vertices, made with exact numbers and square roots, on every platform: `reproduce` `b6e7141295e2e8d1c1061da093678a0de72908031654df0441021e4c4288c853` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `62c7b43ceecce353bed21705d61f64cfe4643d0d3abb28993557239d653dd5e2`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `mris_expand` (reproduce): larmorx 323.9 MiB, FreeSurfer 963.2 MiB.
- `mris_expand` (fix): larmorx 325.5 MiB, FreeSurfer 963.2 MiB.
- `mris_expand-distance` (reproduce): larmorx 242.5 MiB, FreeSurfer 290.5 MiB.
- `mris_expand-distance` (fix): larmorx 242.5 MiB, FreeSurfer 290.5 MiB.

## Speed

Both programs alternating in one memory box at the same thread count, medians in seconds (FreeSurfer / larmorx, `reproduce`); a first estimate, one round, load average 24 to 37 from other work on the machine, with the build of e7cea95d0f12; the build of this record beside it on the same head, load 24 to 31: about the same time at 1 and at 8 threads. FreeSurfer's program has no threads of its own (the library's metric properties run on `OMP_NUM_THREADS`).

| call | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| sMRIPrep's call | 773.93 / 92.79 | 593.91 / 36.53 | 568.56 / 22.36 |

larmorx's time as a part of FreeSurfer's, all calls together: 1 thread 0.12; 4 threads 0.06; 8 threads 0.04.

## The surfaces of real heads

sMRIPrep's call on the recorded heads (`validation/probes/fs-expand/heads.py`): the surface byte for byte but its provenance, and the standard output but the time and the memory; else the vertices that differ and by how much, mean / largest, in mm.

| head | vertices | `reproduce` | the default | FreeSurfer on several threads |
|---|---|---|---|---|
| ds000005-sub-01 lh | 123004 | the same | the same | the same |
| ds000005-sub-01 rh | 121436 | the same | the same | - |
| ds000228-sub-pixar008 lh | 119164 | the same | the same | - |
| ds002422-sub-02 rh | 143286 | the same | the same | - |
| ds004173-sub-603309 lh | 118254 | the same | the same | - |
| ds005003-sub-RS001 rh | 166573 | the same | the same | - |
| ds005454-sub-16 lh | 95160 | the same | the same | - |

FreeSurfer's own spread, a vertex in a thousand of the white and of the pial surface moved by 0.001 mm (`spread.py`, through the replica):

- ds000005-sub-01 lh, 2 draws: at most 506 vertices moved, mean 2.1e-06 mm, largest 0.062 mm.
- ds000228-sub-pixar008 lh, 2 draws: at most 426 vertices moved, mean 1.1e-06 mm, largest 0.012 mm.
- ds004173-sub-603309 lh, 2 draws: at most 644 vertices moved, mean 5.8e-06 mm, largest 0.13 mm.
- ds005454-sub-16 lh, 2 draws: at most 438 vertices moved, mean 1e-06 mm, largest 0.00051 mm.

## Defects

FS-2057 to FS-2068 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-expand.md`).
