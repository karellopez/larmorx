# Validation: FreeSurfer's `mris_register` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `75921b450fdb` with `validation/probes/fs-register/record.py` (queue items 3.5-13 and 3.5-14).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_register/: the program) on larmorx-freesurfer-deform (register, rigid, corr, fields, integrate, trial, averages, overlap) and larmorx-freesurfer-surf (mrisp, mrisp_make, mrisp_fields); every option (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_register ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_register), its library, and its recon-all runs' recorded calls (oracles/freesurfer-8.2.0/runs/).

## recon-all's calls

`mris_register -curv -threads N ?h.sphere ?h.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif ?h.sphere.reg` on each recorded hemisphere (`replay.py`), the registered sphere compared byte for byte (the line of the user and the date and the command lines aside), 12 runs, both streams: with `reproduce` **24 of 24 reproduced**, the messages the same in 24; by default (`fix`: no defect is corrected on this call) **24 of 24 reproduced**, the messages the same in 24. The 6 recordings made at one thread have the same inputs and results as the ones at four.

FreeSurfer's library called function by function (`pieces.py`: the map of a surface, its blurs, the way back, the correlation's error and gradient, the best rotation): `PIECES 22 of 22 SAME`.

## Options and messages

On a subject of 162 vertices made with plain arithmetic, the official program against the port (status, messages, files; `prog.py --compare`):

- the golden cases, which every platform runs: 8 of 8 the same; `reproduce` `62a3dc8e8e698a098ea12157e02d1dd30f828c05b2cd0332a973f4cbcdf94d82`, the official program `62a3dc8e8e698a098ea12157e02d1dd30f828c05b2cd0332a973f4cbcdf94d82` (the same); the default `3bbe0d6f69076544b22c53560ab948b6256b53e3ce227f90e3e46f7961faf9fd`;
- every option, the several fields' registrations, FreeSurfer's variables and the failures (`--extra`): 111 of 115; the others are FreeSurfer's own crashes from memory it does not own (long-range distances, FS-1760; `-vsmooth`'s end, FS-1761, after the same surface);
- a label held in place by a classifier (`-L`, `--held`): 15 of 15;
- `-w`, every file left compared (`--writes`): 5 of 5 (214 files).

## With the exactly rounded functions (`--rounding exact`)

By default mris_register computes with the C library's own functions, as FreeSurfer's build does (the user's decision of 2026-12-23). `--rounding exact` takes the exactly rounded ones, which differ from them in the last bit of some values. The registration is an optimization with many turns: one last bit anywhere moves its end. Each row: that result's distance (the default's until 2026-12-23) from FreeSurfer's `?h.sphere.reg`, vertex by vertex, beside FreeSurfer's own when ONE vertex of the input, or 1 % of them, moves by one last bit (three draws each), and the share of vertices whose `aparc` label (the official `mris_ca_label` on each sphere) changes (`default_distance.py`):

| Head | | Exactly rounded: mean (largest), mm | labels, % | One vertex: mean, mm | labels, % | 1 % of the vertices: mean, mm | labels, % |
|---|---|---|---|---|---|---|---|
| ds000005 | lh | 0.198 (1.2) | 1.01 | 0.0341, 0.134, 0.217 | 0.27, 0.88, 1.07 | 0.0484, 0.0814, 0.11 | 0.40, 0.59, 0.75 |
| ds000005 | rh | 0.276 (1) | 0.99 | 0.0479, 0.117, 0.367 | 0.36, 0.76, 1.19 | 0.0535, 0.215, 0.247 | 0.32, 0.93, 1.01 |
| ds000228 | lh | 0.0221 (0.74) | 0.20 | 0, 0.193, 0.213 | 0.00, 0.96, 0.99 | 0.038, 0.152, 0.157 | 0.42, 0.82, 0.85 |
| ds000228 | rh | 0.651 (4.2) | 1.91 | 0.078, 0.477, 0.518 | 0.45, 1.60, 1.67 | 0.067, 0.105, 0.269 | 0.37, 0.63, 1.16 |
| ds002422 | lh | 0.156 (2) | 0.69 | 0.132, 0.152, 0.626 | 0.65, 0.82, 1.77 | 0.0625, 0.184, 0.234 | 0.37, 0.93, 1.05 |
| ds002422 | rh | 0.786 (5.3) | 1.78 | 0, 0.676, 0.733 | 0.00, 1.66, 1.81 | 0.721, 0.787, 0.824 | 1.74, 1.85, 1.98 |
| ds004173 | lh | 0.206 (3.2) | 0.92 | 0.148, 0.174, 0.394 | 0.83, 0.93, 1.44 | 0.15, 0.168, 0.373 | 0.88, 0.94, 1.36 |
| ds004173 | rh | 0.167 (1.2) | 0.79 | 0, 0, 0.141 | 0.00, 0.00, 0.75 | 0.172, 0.208, 0.279 | 0.90, 0.97, 1.14 |
| ds005003 | lh | 0.0949 (0.8) | 0.61 | 0.384, 0.488, 0.549 | 1.37, 1.59, 1.64 | 0.103, 0.438, 0.55 | 0.64, 1.55, 1.71 |
| ds005003 | rh | 0.189 (1.1) | 0.92 | 0.073, 0.177, 0.247 | 0.48, 0.83, 1.03 | 0.183, 0.249, 0.264 | 0.95, 1.16, 1.18 |
| ds005454 | lh | 0.674 (2.7) | 2.18 | 0, 0.333, 0.852 | 0.00, 1.43, 2.43 | 0.79, 0.864, 0.929 | 2.34, 2.44, 2.57 |
| ds005454 | rh | 0.357 (1.5) | 1.69 | 0.654, 1.24, 1.66 | 2.41, 3.43, 4.11 | 0.231, 0.279, 0.612 | 0.96, 1.18, 1.93 |

- the exactly rounded functions: 12 results, mean distance median 0.202, largest 0.786 mm; labels median 0.96, largest 2.18 %
- one vertex moved by a last bit: 36 results, mean distance median 0.203, largest 1.66 mm; labels median 0.98, largest 4.11 %
- 1 % of the vertices moved by a last bit: 36 results, mean distance median 0.223, largest 0.929 mm; labels median 0.97, largest 2.57 %

FreeSurfer's result with ONE C library function correctly rounded: the mean distance, mm (0: no vertex moved):

| Head | | atan2f | cosf | exp | sin | sinf |
|---|---|---|---|---|---|---|
| ds000005 | lh | 0.198 | 0 | 0 | 0 | 0 |
| ds000005 | rh | 0.276 | 0 | 0 | 0 | 0 |
| ds000228 | lh | 0.0221 | 0 | 0 | 0 | 0 |
| ds000228 | rh | 0.651 | 0 | 0 | 0 | 0 |
| ds005003 | lh | 0.0949 | 0 | 0 | 0 | 0 |
| ds005003 | rh | 0.189 | 0 | 0 | 0 | 0 |

## Memory and speed

`tests/parity/test_memory_peak.py::test_mris_register_replica_needs_no_more_memory_than_freesurfer` (one step a round, one thread): reproduce: larmorx 249 MiB, FreeSurfer 233 MiB.

recon-all's call on ds000228's left hemisphere, FreeSurfer and the port alternating in one box, the same thread count on both sides (relay 79's build, one round, other work on the machine, loads 30 to 41 of 32 threads: a first estimate, to be taken again on a quiet machine):

| Threads | Rounds | FreeSurfer, s | port, s | FreeSurfer, processor s | port, processor s |
|---|---|---|---|---|---|
| 1 | 1 | 455.1 | 101.8 | 426.2 | 100.0 |
| 4 | 1 | 280.3 | 47.4 | 686.9 | 124.6 |
| 8 | 1 | 294.7 | 65.8 | 1146.1 | 165.5 |
