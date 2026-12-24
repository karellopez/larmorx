# fs-robust-threads: the thread counts of `mri_robust_register`, `mri_robust_template` and `mri_coreg`

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (the script runs the replica). Track C, relay 54
(2026-12-06): the user's rule of 2026-11-30, the replica on larmorx's thread count where FreeSurfer
runs OpenMP's threads, one answer for any count, and every speed figure at the same thread count on
both sides.

- `threads.py [--programs register,register-ls,template,template2,coreg] [--counts 1,4,8]
  [--sides official,port] [--repeats 2] [--json out.json] [--bin <larmorx-freesurfer>]`: recorded calls (fMRIPrep's
  `mri_robust_register` on ds000228-sub-pixar008's classic recording, the same with `--cost LS
  --powelltol 0.1`, sMRIPrep's `--longitudinal` `mri_robust_template` on ds004173-sub-603309's three
  T1w images, fMRIPrep's on ds005454-sub-16's two, fMRIPrep's `mri_coreg` on ds000228-sub-pixar008)
  through FreeSurfer 8.2.0's official program with `OMP_NUM_THREADS` 1, 4 and 8 (the counts above 1
  twice; the robust programs with the decided maths of `fs-robust-template/decided.sh` preloaded) and
  through the port with `--n-threads` 1, 4, 8 and `--upstream-defects reproduce`. Every run fresh
  (no oracle-output cache: the times are the point), one at a time, its folder under
  `<workspace>/oracles/inputs/fs-robust-threads/<program>/<side>-<count>-<repeat>/`; recorded: the
  exit status, the wall time and peak (`/usr/bin/time`), the SHA-256 of every file (the run's folder
  masked inside them) and of standard output (the times, the folder and `mri_coreg`'s printed thread
  count masked), and each run against the official one-thread run.
- `threads.py --record a.json [b.json ...] --commit <c>`: writes
  `docs/validation/freesurfer-robust-threads.{json,md}` from such summaries (the port's runs of the
  clean commit `<c>`).

Run it in a memory box on a quiet machine, with the oracle cache's environment:

    export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
    scripts/orchestration/boxed.sh 24 python -P validation/probes/fs-robust-threads/threads.py \
        --programs register,coreg --json <scratch>/threads.json

Measured 2026-12-06 (the record): FreeSurfer's files the same at 1, 4 and 8 threads for every call but
the Powell least squares (one of two runs at 8 threads wrote another transform: FS-1336), its standard
output different from run to run at 4 and 8 threads with the Powell cost and with three template inputs
(FS-1081); the port's files and standard output FreeSurfer's one-thread ones at every count.

Relay 55 (2026-12-07): `threads.py --record <relay 54's official runs> <relay 55's port runs> --official-from
"..."` writes the record with FreeSurfer's earlier runs (said in the record). The port's runs from the clean
commit 235668de (the Powell costs' loops and `computeTemplate`'s preparations and mappings on the run's threads,
the robust registration step's speed at one thread): every file and standard output FreeSurfer's one-thread ones
at every count; `mri_robust_register` 17.6 / 16.4 / 16.2 s against 18.1 / 16.0 / 15.7 s (1 / 4 / 8 threads), with
`--cost LS` 23.6 / 12.1 / 9.3 s against 24.1 / 9.6 / 7.6 s; `mri_robust_template` (three inputs) 254.3 / 196.8 /
196.1 s against 245.6 / 191.0 / 190.3 s, (two inputs) 51.1 / 48.6 / 48.3 s against 48.2 / 47.7 / 47.4 s;
`mri_coreg` 26.6 / 10.5 / 7.8 s against 29.9 / 17.0 / 14.1 s.

Relay 56 (2026-12-08): both sides run again, alternately per count (`threads.py --sides official,port`,
FreeSurfer's runs fresh), the port from the clean commit 8f4d737f (the Powell costs' terms added while the
threads compute, the byte and frame samplers' inside path, `MRIchangeType`'s buffer order, larmorx-core's QR
kernels): every port run's files and standard output FreeSurfer's one-thread ones at every count;
`mri_robust_register` 15.8 / 14.7 / 14.6 s against 18.0 / 15.6-15.8 / 15.4 s (1 / 4 / 8 threads), with `--cost
LS` 17.8 / 8.8 / 6.8 s against 20.1 / 9.5 / 7.9 s; `mri_robust_template` (three inputs) 223.3 / 169.5 / 168.7 s
against 242.2 / 189.8-192.0 / 189.0-190.6 s, (two inputs) 46.9 / 44.3 / 44.0 s against 51.4 / 47.7-48.2 /
47.0-47.8 s; `mri_coreg` 26.4 / 10.6 / 7.8 s against 29.7 / 16.7-16.8 / 13.9-14.0 s. FreeSurfer's `--cost LS`
took 20.1 s at one thread here against 24.1 s in relay 54's runs: speed figures are each record's own day.

Relay 63 of track C (2026-12-15): the record again from the clean commit 535fbadd (`threads.py --bin <its build>
--json`, then `--record`), after the B-spline window's speed-up (relay 62) and CORE-MATH's newer cosine. Both sides
fresh and alternating per count, but NOT alone on the machine: two other agents' relays ran beside it (load about 17 on
32 threads), so the absolute times are higher than relay 56's; the comparisons stay at equal counts. Every port run's
files and standard output are FreeSurfer's one-thread ones at every count; the port is faster at every count:
`mri_robust_register` 18.7 / 18.0 / 18.4 s against 21.6 / 20.0-21.1 / 19.3-19.5 s (1 / 4 / 8 threads), with `--cost LS`
20.3 / 10.2 / 8.0 s against 23.9 / 12.8-13.7 / 10.6-10.9 s; `mri_robust_template` (three inputs) 271.7 / 191.2 / 195.2 s
against 307.1 / 230.2-236.7 / 223.7-224.7 s, (two inputs) 51.3 / 47.5 / 43.9 s against 55.9 / 55.9-59.3 / 51.8-55.4 s;
`mri_coreg` 34.4 / 14.0 / 9.4 s against 39.6 / 22.2-23.7 / 17.8-18.9 s. (The record's sentence "alone on the machine"
is the generator's fixed text; this run was not.)

Relay 85 of track C (2026-12-24): the record again (`threads.py --bin <a copy of 701393ec8's build>`, a program at a time, then `--record ...
--beside "<what ran meanwhile>"`), on a busy machine (load 32 to 72 on 32 threads: first estimates). Every port run's files and standard output are
FreeSurfer's one-thread ones at every count, and the port is faster at every count, `--cost LS` and the templates included: `mri_robust_register`
40.7 / 42.4 / 46.7 s against 48.1 / 45.9-53.3 / 55.0-61.9 s (1 / 4 / 8 threads), with `--cost LS` 47.7 / 28.6 / 24.4 s against 68.7 / 37.4-38.7 /
29.4-30.9 s; `mri_robust_template` (three inputs) 450 / 301 / 272 s against 471 / 359-429 / 302-326 s, (two inputs) 126.8 / 100.4 / 88.3 s against
143.1 / 116.1-119.7 / 99.6-107.7 s; `mri_coreg` 23.1 / 13.1 / 9.2 s against 53.2 / 27.9-28.6 / 21.9-25.6 s.
