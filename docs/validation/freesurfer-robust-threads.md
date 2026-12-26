# Validation: the thread counts of FreeSurfer's robust registration programs and `mri_coreg` (replicas)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `701393ec8063` with `validation/probes/fs-robust-threads/threads.py` (track C relays 54 to 56: the user's rule of 2026-11-30, the replica on larmorx's thread count where FreeSurfer runs OpenMP's threads, one answer for any count, the same thread count on both sides for every speed figure).

Every run fresh (no oracle-output cache), both sides in turn at each count. A first estimate: eight other agents' runs and this one's builds ran on the machine meanwhile (load 32 to 72 on 32 threads), so the times are longer than a quiet machine's; the comparisons stay at equal counts, one after the other; FreeSurfer 8.2.0's official program with `OMP_NUM_THREADS` 1, 4 (twice) and 8 (twice), the robust programs with the project's decided `acos`, `cabs`, `csqrt` and `clog` preloaded (as their records' official runs); the port with `--n-threads` 1, 4 and 8 and `--upstream-defects reproduce`. Each run's files and standard output (the times, the run's folder and `mri_coreg`'s printed thread count masked) against the official one-thread run's.

## register

`mri_robust_register`: fMRIPrep's call (`--mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale`) on ds000228-sub-pixar008:

- FreeSurfer, 1 thread: 48.1 s, peak 1100 MiB; the reference run.
- FreeSurfer, 4 threads: 45.9, 53.3 s, peak 1093 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 61.9, 55.0 s, peak 1094 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 40.7 s, peak 1108 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 42.4 s, peak 1108 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 46.6 s, peak 1108 MiB; every file and standard output identical to the official one-thread run's.

## register-ls

`mri_robust_register`: the same call with the Powell registration's least squares (`--cost LS --powelltol 0.1`; its costs' sums are OpenMP reductions):

- FreeSurfer, 1 thread: 68.7 s, peak 466 MiB; the reference run.
- FreeSurfer, 4 threads: 37.4, 38.7 s, peak 458 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- FreeSurfer, 8 threads: 29.4, 30.9 s, peak 458 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- the port, 1 thread: 47.7 s, peak 466 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 28.6 s, peak 465 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 24.4 s, peak 466 MiB; every file and standard output identical to the official one-thread run's.

## template

`mri_robust_template`: sMRIPrep's `--longitudinal` call on ds004173-sub-603309's three T1w images (two initial registrations, then the global iterations):

- FreeSurfer, 1 thread: 471.1 s, peak 1995 MiB; the reference run.
- FreeSurfer, 4 threads: 428.8, 359.3 s, peak 3452 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- FreeSurfer, 8 threads: 326.1, 302.0 s, peak 3453 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- the port, 1 thread: 450.0 s, peak 1543 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 300.6 s, peak 2468 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 271.8 s, peak 2500 MiB; every file and standard output identical to the official one-thread run's.

## template2

`mri_robust_template`: fMRIPrep's call (`--satit --fixtp --noit --iscale --subsample 200`) on ds005454-sub-16's two T1w images:

- FreeSurfer, 1 thread: 143.1 s, peak 1396 MiB; the reference run.
- FreeSurfer, 4 threads: 119.7, 116.1 s, peak 1396 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 107.7, 99.6 s, peak 1396 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 126.8 s, peak 1378 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 100.4 s, peak 1379 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 88.3 s, peak 1378 MiB; every file and standard output identical to the official one-thread run's.

## coreg

`mri_coreg`: fMRIPrep's call (`--dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`) of ds000228-sub-pixar008's BOLD reference to its subject:

- FreeSurfer, 1 thread: 53.2 s, peak 414 MiB; the reference run.
- FreeSurfer, 4 threads: 27.9, 28.6 s, peak 413 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 25.6, 21.9 s, peak 414 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 23.1 s, peak 346 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 13.1 s, peak 347 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 9.2 s, peak 346 MiB; every file and standard output identical to the official one-thread run's.

## Findings

`docs/findings/freesurfer-robust-register.md`, `freesurfer-robust-template.md`, `freesurfer-coreg.md` ("Threads").
