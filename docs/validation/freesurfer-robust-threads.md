# Validation: the thread counts of FreeSurfer's robust registration programs and `mri_coreg` (replicas)

Status `experimental`. Generated 2026-12-15 on Linux x86_64 from commit `535fbadd` with `validation/probes/fs-robust-threads/threads.py` (track C relays 54 to 56: the user's rule of 2026-11-30, the replica on larmorx's thread count where FreeSurfer runs OpenMP's threads, one answer for any count, the same thread count on both sides for every speed figure).

Every run fresh and alone on the machine (no oracle-output cache); FreeSurfer 8.2.0's official program with `OMP_NUM_THREADS` 1, 4 (twice) and 8 (twice), the robust programs with the project's decided `acos`, `cabs`, `csqrt` and `clog` preloaded (as their records' official runs); the port with `--n-threads` 1, 4 and 8 and `--upstream-defects reproduce`. Each run's files and standard output (the times, the run's folder and `mri_coreg`'s printed thread count masked) against the official one-thread run's.

## register

`mri_robust_register`: fMRIPrep's call (`--mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale`) on ds000228-sub-pixar008:

- FreeSurfer, 1 thread: 21.6 s, peak 1101 MiB; the reference run.
- FreeSurfer, 4 threads: 20.0, 21.1 s, peak 1093 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 19.3, 19.5 s, peak 1093 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 18.7 s, peak 1106 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 18.0 s, peak 1105 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 18.4 s, peak 1104 MiB; every file and standard output identical to the official one-thread run's.

## register-ls

`mri_robust_register`: the same call with the Powell registration's least squares (`--cost LS --powelltol 0.1`; its costs' sums are OpenMP reductions):

- FreeSurfer, 1 thread: 23.9 s, peak 466 MiB; the reference run.
- FreeSurfer, 4 threads: 13.7, 12.8 s, peak 458 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- FreeSurfer, 8 threads: 10.9, 10.6 s, peak 457 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- the port, 1 thread: 20.3 s, peak 463 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 10.2 s, peak 463 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 8.0 s, peak 464 MiB; every file and standard output identical to the official one-thread run's.

## template

`mri_robust_template`: sMRIPrep's `--longitudinal` call on ds004173-sub-603309's three T1w images (two initial registrations, then the global iterations):

- FreeSurfer, 1 thread: 307.1 s, peak 1995 MiB; the reference run.
- FreeSurfer, 4 threads: 236.7, 230.2 s, peak 3416 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- FreeSurfer, 8 threads: 224.7, 223.7 s, peak 3452 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- the port, 1 thread: 271.7 s, peak 1541 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 191.2 s, peak 2499 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 195.2 s, peak 2570 MiB; every file and standard output identical to the official one-thread run's.

## template2

`mri_robust_template`: fMRIPrep's call (`--satit --fixtp --noit --iscale --subsample 200`) on ds005454-sub-16's two T1w images:

- FreeSurfer, 1 thread: 55.9 s, peak 1396 MiB; the reference run.
- FreeSurfer, 4 threads: 59.3, 55.9 s, peak 1396 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 55.4, 51.8 s, peak 1396 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 51.3 s, peak 1378 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 47.5 s, peak 1377 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 43.9 s, peak 1377 MiB; every file and standard output identical to the official one-thread run's.

## coreg

`mri_coreg`: fMRIPrep's call (`--dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`) of ds000228-sub-pixar008's BOLD reference to its subject:

- FreeSurfer, 1 thread: 39.6 s, peak 413 MiB; the reference run.
- FreeSurfer, 4 threads: 22.2, 23.7 s, peak 413 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 18.9, 17.8 s, peak 413 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 34.4 s, peak 345 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 14.0 s, peak 346 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 9.4 s, peak 345 MiB; every file and standard output identical to the official one-thread run's.

## Findings

`docs/findings/freesurfer-robust-register.md`, `freesurfer-robust-template.md`, `freesurfer-coreg.md` ("Threads").
