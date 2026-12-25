# Validation: FreeSurfer's `mri_coreg` (replica)

Status `experimental`. Generated 2026-12-25 on Linux x86_64 from commit `2320f68fb503` with `validation/probes/fs-coreg/record.py` (queue item 3.2-17: the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-volumes (src/mri_coreg/) on the volume and filter functions of larmorx-freesurfer-volume and -filter, Powell's minimiser of larmorx-freesurfer-core and the RANLUX389 draws of larmorx-core's `ranlux` (the clean room of `specs/ranlux.md`), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_coreg ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_coreg) at one thread.
- **Recorded steps:** neither recording stream runs `mri_coreg` (recon-all does not; the fMRIPrep oracle runs skipped recon-all): fMRIPrep's and `bbregister`'s calls are made below on the FreeSurfer reference runs' subjects with the fMRIPrep runs' BOLD references.

## fMRIPrep's and bbregister's calls on recorded heads

`validation/probes/fs-coreg/real.py`: the subject of each FreeSurfer reference run (its `brainmask.mgz` the reference, its `aparc+aseg.mgz` the reference's mask) and the BOLD reference fMRIPrep registered (`desc-coreg_boldref`); exit status, both streams (the times masked; larmorx's notices aside) and every file, byte for byte; times and peaks at one thread, FreeSurfer's and larmorx's one after the other (a first estimate; beside them: the other agents' work, a load of 40 to 170 on 32 processors, on 2026-12-24 at 6f9e4987c8a0; the search is the same since):

- ds000005-sub-01, fMRIPrep's `MRICoreg` (`--s --sd --mov --lta --dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`): `reproduce` identical in every byte; `fix` identical in every byte; 44.9 s against FreeSurfer's 76.0 s; peak 347.5 MiB against 413.5.
- ds000005-sub-01, `bbregister --init-coreg`'s (`--s --mov --regdat --reg --nthreads 1 --dof 6 --sep 4 --ftol .0001 --linmintol .01`): `reproduce` identical in every byte; `fix` identical in every byte; 36.9 s against FreeSurfer's 101.6 s; peak 347.6 MiB against 413.3.
- ds000228-sub-pixar008, fMRIPrep's `MRICoreg` (`--s --sd --mov --lta --dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`): `reproduce` identical in every byte; `fix` identical in every byte; 40.1 s against FreeSurfer's 69.4 s; peak 347.4 MiB against 413.3.
- ds000228-sub-pixar008, `bbregister --init-coreg`'s (`--s --mov --regdat --reg --nthreads 1 --dof 6 --sep 4 --ftol .0001 --linmintol .01`): `reproduce` identical in every byte; `fix` identical in every byte; 36.8 s against FreeSurfer's 79.3 s; peak 347.6 MiB against 413.3.
- ds005454-sub-16, fMRIPrep's `MRICoreg` (`--s --sd --mov --lta --dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`): `reproduce` identical in every byte; `fix` identical in every byte; 48.6 s against FreeSurfer's 100.2 s; peak 367.1 MiB against 433.8.
- ds005454-sub-16, `bbregister --init-coreg`'s (`--s --mov --regdat --reg --nthreads 1 --dof 6 --sep 4 --ftol .0001 --linmintol .01`): `reproduce` identical in every byte; `fix` identical in every byte; 45.1 s against FreeSurfer's 87.3 s; peak 366.6 MiB against 433.4.
- ds002422-sub-02, fMRIPrep's `MRICoreg` (`--s --sd --mov --lta --dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`): `reproduce` identical in every byte; `fix` identical in every byte; 33.3 s against FreeSurfer's 89.0 s; peak 346.2 MiB against 413.2.
- ds002422-sub-02, `bbregister --init-coreg`'s (`--s --mov --regdat --reg --nthreads 1 --dof 6 --sep 4 --ftol .0001 --linmintol .01`): `reproduce` identical in every byte; `fix` identical in every byte; 35.1 s against FreeSurfer's 82.0 s; peak 346.8 MiB against 413.5.

## The whole program against the official one

`validation/probes/fs-coreg/check.py`: the command line (no argument, the help with the settings so far, the version, unknown options, missing arguments, the checks, case-blind names), the stand-alone options (`--mat2par`, `--mat2par-vox`, `--mat2rot`, `--par2mat` with a number that does not read, `--lrrev`, `--rms` with every failure, `--landmarks` and `--landmarks-2d` with pair files and JSON point sets, `--init-reg`, `--init-reg-save-only`), every registration option on a small BOLD-like volume and a brain reference (the schemas, the dithers, the smoothing, separations, tolerances, the masks, the intensity dither volume, every output file, `--conf-ref`, the initial transforms, the brute force's limits, `--sep 0`'s division by 0, the saturation at 100), a subject's folder (`--s` with `SUBJECTS_DIR` or `--sd`, a missing subject, FreeSurfer's environment missing); then seeded pairs of every type and orientation with random options. Exit status, both streams and every file written, case by case; counted apart: the cases whose result in FreeSurfer is undefined (`check.py`'s `SKIP`: memory contents, crashes' output, runs that never end; most of them identical anyway):

- the prelude: 125 cases; `reproduce` 115 identical, 0 different, 8 undefined (3 of them identical anyway), 0 not ported, 2 not run; `fix` 22 different with a notice, 0 without.
- the prelude and 60 seeded pairs, seed 1: 185 cases; `reproduce` 168 identical, 0 different, 15 undefined (10 of them identical anyway), 0 not ported, 2 not run; `fix` 33 different with a notice, 0 without.
- the prelude and 60 seeded pairs, seed 7: 185 cases; `reproduce` 169 identical, 0 different, 14 undefined (9 of them identical anyway), 0 not ported, 2 not run; `fix` 34 different with a notice, 0 without.
- the prelude and 60 seeded pairs, seed 13: 185 cases; `reproduce` 168 identical, 0 different, 15 undefined (10 of them identical anyway), 0 not ported, 2 not run; `fix` 31 different with a notice, 0 without.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/mri_coreg_golden.rs`: 6 cases on small volumes made with integer arithmetic (fMRIPrep's call with a reference mask and a narrowed brute force, the 12-parameter schema with every output and an initial registration, the 2-D schema with the centroids and a RAS-to-RAS output, `--mat2par`, `--lrrev`, `--landmarks` with its point set), on every platform: `reproduce` `233a6061d1dbe00586051b1ca1b8ed03ae60a5e95de0e03acb66fd5a6292f979` (the official program's value on the same inputs, `check.py --golden`), `fix` `f7c0b4b8373ad7642bb989c963ec6a9dca513859443d7406329e1f4b01db1d7c`.

## Memory

`tests/parity/test_memory_peak.py::test_mri_coreg_replica_needs_no_more_memory_than_freesurfer` (fMRIPrep's call on ds000228, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB; the registration identical byte for byte):

- fmriprep (reproduce): 347.2 MiB, FreeSurfer 413.3 MiB.
- fmriprep (fix): 347.4 MiB, FreeSurfer 413.3 MiB.

## Defects

FS-1313 to FS-1327 and FS-1749 (`larmorx_core::defects`; `docs/findings/freesurfer-coreg.md`); the spec `specs/mri_coreg.md` §10.
