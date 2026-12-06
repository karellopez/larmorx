# fs-robust-threads: the thread counts of `mri_robust_register`, `mri_robust_template` and `mri_coreg`

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (the script runs the replica). Track C, relay 54
(2026-12-06): the user's rule of 2026-11-30, the replica on larmorx's thread count where FreeSurfer
runs OpenMP's threads, one answer for any count, and every speed figure at the same thread count on
both sides.

- `threads.py [--programs register,register-ls,template,template2,coreg] [--counts 1,4,8]
  [--sides official,port] [--repeats 2] [--json out.json]`: recorded calls (fMRIPrep's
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
