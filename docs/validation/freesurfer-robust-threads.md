# Validation: the thread counts of FreeSurfer's robust registration programs and `mri_coreg` (replicas)

Status `experimental`. Generated 2026-12-07 on Linux x86_64 from commit `235668de` with `validation/probes/fs-robust-threads/threads.py` (track C relays 54 and 55: the user's rule of 2026-11-30, the replica on larmorx's thread count where FreeSurfer runs OpenMP's threads, one answer for any count, the same thread count on both sides for every speed figure).

Every run fresh and alone on the machine (no oracle-output cache); FreeSurfer 8.2.0's official program with `OMP_NUM_THREADS` 1, 4 (twice) and 8 (twice), the robust programs with the project's decided `acos`, `cabs`, `csqrt` and `clog` preloaded (as their records' official runs); the port with `--n-threads` 1, 4 and 8 and `--upstream-defects reproduce`. Each run's files and standard output (the times, the run's folder and `mri_coreg`'s printed thread count masked) against the official one-thread run's.

FreeSurfer's runs: relay 54's runs of 2026-12-06 on the same machine (FreeSurfer 8.2.0 and its preload unchanged since); the port's: from the commit above.

## register

`mri_robust_register`: fMRIPrep's call (`--mov T1.mgz --dst rawavg.mgz --lta reg.lta --satit --iscale`) on ds000228-sub-pixar008:

- FreeSurfer, 1 thread: 18.1 s, peak 1101 MiB; the reference run.
- FreeSurfer, 4 threads: 16.0, 16.0 s, peak 1095 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 15.7, 15.7 s, peak 1094 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 17.6 s, peak 1108 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 16.4 s, peak 1106 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 16.2 s, peak 1105 MiB; every file and standard output identical to the official one-thread run's.

## register-ls

`mri_robust_register`: the same call with the Powell registration's least squares (`--cost LS --powelltol 0.1`; its costs' sums are OpenMP reductions):

- FreeSurfer, 1 thread: 24.1 s, peak 466 MiB; the reference run.
- FreeSurfer, 4 threads: 9.6, 9.5 s, peak 458 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- FreeSurfer, 8 threads: 7.7, 7.6 s, peak 458 MiB; a file different in 1 of 2 runs, standard output different in 2 of 2 runs (against the official one-thread run's).
- the port, 1 thread: 23.6 s, peak 465 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 12.1 s, peak 463 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 9.3 s, peak 464 MiB; every file and standard output identical to the official one-thread run's.

## template

`mri_robust_template`: sMRIPrep's `--longitudinal` call on ds004173-sub-603309's three T1w images (two initial registrations, then the global iterations):

- FreeSurfer, 1 thread: 245.6 s, peak 1997 MiB; the reference run.
- FreeSurfer, 4 threads: 191.1, 190.9 s, peak 3453 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- FreeSurfer, 8 threads: 189.7, 190.8 s, peak 3419 MiB; every file identical, standard output different in 2 of 2 runs (against the official one-thread run's).
- the port, 1 thread: 254.3 s, peak 1777 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 196.8 s, peak 2930 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 196.1 s, peak 2920 MiB; every file and standard output identical to the official one-thread run's.

## template2

`mri_robust_template`: fMRIPrep's call (`--satit --fixtp --noit --iscale --subsample 200`) on ds005454-sub-16's two T1w images:

- FreeSurfer, 1 thread: 48.2 s, peak 1398 MiB; the reference run.
- FreeSurfer, 4 threads: 47.7, 47.7 s, peak 1398 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 48.1, 47.4 s, peak 1398 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 51.1 s, peak 1389 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 48.6 s, peak 1377 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 48.3 s, peak 1377 MiB; every file and standard output identical to the official one-thread run's.

## coreg

`mri_coreg`: fMRIPrep's call (`--dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`) of ds000228-sub-pixar008's BOLD reference to its subject:

- FreeSurfer, 1 thread: 29.9 s, peak 414 MiB; the reference run.
- FreeSurfer, 4 threads: 17.0, 16.7 s, peak 413 MiB; every file and standard output identical to the official one-thread run's.
- FreeSurfer, 8 threads: 14.1, 14.1 s, peak 414 MiB; every file and standard output identical to the official one-thread run's.
- the port, 1 thread: 26.6 s, peak 345 MiB; every file and standard output identical to the official one-thread run's.
- the port, 4 threads: 10.5 s, peak 346 MiB; every file and standard output identical to the official one-thread run's.
- the port, 8 threads: 7.8 s, peak 346 MiB; every file and standard output identical to the official one-thread run's.

## Findings

`docs/findings/freesurfer-robust-register.md`, `freesurfer-robust-template.md`, `freesurfer-coreg.md` ("Threads").
