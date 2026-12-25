# Validation: FreeSurfer's `mri_robust_register` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `e80f3d7b7291` with `validation/probes/fs-robust-register/record.py` (queue item 3.2-13).

- **Replica:** crates-freesurfer/larmorx-freesurfer-volumes (src/mri_robust_register/) on larmorx-freesurfer-robust (fs.robust), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_robust_register ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_robust_register) on the recorded heads (oracles/freesurfer-8.2.0/runs/) and on synthetic cases.
- **Recorded steps:** none: recon-all runs the program only as `mri_robust_register -all-info` (its version line in recon-all.log); fMRIPrep's call is compared on the recorded heads instead.

## fMRIPrep's call on the recorded heads

`validation/probes/fs-robust-register/real.py`: `--satit --iscale`, each head's `T1.mgz` onto its `rawavg.mgz` (sMRIPrep's `RobustRegister`); with `--outputs` also `--mapmov`, `--weights` and every half-way output. Exit status, both streams (the time taken masked; larmorx's notices aside) and every file, byte for byte; times and peaks at one thread (a first estimate; beside them: eight other agents' runs on the machine, load 28 to 50 on 32 threads); at 1, 4 and 8 threads: `docs/validation/freesurfer-robust-threads.md`:

- ds000005-sub-01: `reproduce` every file identical, standard output identical; the same with `fix`; 79.3 s against FreeSurfer's 93.8 s; peak 1346.1 MiB against 1799.2.
- ds000228-sub-pixar008: `reproduce` every file identical, standard output identical; the same with `fix`; 26.6 s against FreeSurfer's 32.1 s; peak 1109.6 MiB against 1100.9.
- ds002422-sub-02: `reproduce` every file identical, standard output identical; the same with `fix`; 24.3 s against FreeSurfer's 34.8 s; peak 1119.4 MiB against 1237.3.
- ds004173-sub-603309: `reproduce` every file identical, standard output differs; `fix`: stdout differ; 22.6 s against FreeSurfer's 21.9 s; peak 1096.3 MiB against 1193.2.
- ds005003-sub-RS001: `reproduce` every file identical, standard output identical; the same with `fix`; 27.1 s against FreeSurfer's 31.5 s; peak 1129.6 MiB against 1347.4.
- ds005454-sub-16: `reproduce` every file identical, standard output identical; the same with `fix`; 26.5 s against FreeSurfer's 33.6 s; peak 1197.4 MiB against 1538.3.
- ds000005-sub-01 (every output): `reproduce` every file identical, standard output identical; the same with `fix`; 98.9 s against FreeSurfer's 118.6 s; peak 1346.0 MiB against 1799.1.
- ds004173-sub-603309 (every output): `reproduce` every file identical, standard output differs; `fix`: stdout differ; 66.2 s against FreeSurfer's 63.7 s; peak 1096.6 MiB against 1193.6.

ds004173-sub-603309's standard output (and its half-way maps on standard error) differ in the last two printed digits of the final voxel transform's translations (2e-13 of 210); the transform files are identical. The cause is the project's decided `hypot` (the user's D4: correctly rounded in both modes, also inside the complex `cabs` and `csqrt` of the matrix square roots), where the official program takes glibc's: the official build's own product on the port's matrices gives the port's numbers (`v2v_official.py`), and the official program with the decided `cabs` and `csqrt` preloaded (`decided_complex.sh`, `real.py --preload`) gives the port's output:

- ds000005-sub-01 (the decided `cabs` and `csqrt` preloaded): identical in every byte with `reproduce` and `fix`.
- ds000228-sub-pixar008 (the decided `cabs` and `csqrt` preloaded): identical in every byte with `reproduce` and `fix`.
- ds002422-sub-02 (the decided `cabs` and `csqrt` preloaded): identical in every byte with `reproduce` and `fix`.
- ds004173-sub-603309 (the decided `cabs` and `csqrt` preloaded): identical in every byte with `reproduce` and `fix`.
- ds005003-sub-RS001 (the decided `cabs` and `csqrt` preloaded): identical in every byte with `reproduce` and `fix`.
- ds005454-sub-16 (the decided `cabs` and `csqrt` preloaded): identical in every byte with `reproduce` and `fix`.

The entropy images (`--cost ROBENT --entmov em.mgz --entdst ed.mgz`, the default radius 5, after fMRIPrep's arguments; `real.py --extra`):

- ds000228-sub-pixar008: `reproduce` identical in every byte, the same with `fix`; 114.8 s against FreeSurfer's 127.3 s; peak 1117.6 MiB against 1084.9.
- ds004173-sub-603309: `reproduce` identical in every byte, the same with `fix`; 205.1 s against FreeSurfer's 230.6 s; peak 1190.2 MiB against 1398.5.

## The whole program against the official one

`validation/probes/fs-robust-register/check.py`: the command line (no argument, the help, the version, unknown options and costs, an option's missing argument (FS-1070), each check), unreadable and multi-frame inputs, images below 16 voxels, masks, initial transforms (LTA, MINC, unreadable, missing), the intensity scale's files (numbers, words, empty, too large, a folder, missing), every model (rigid, affine, isotropic scale, translation, intensity only), the saturation (`--satit`, `--sat`), every iteration and resolution option, double precision, float images, no symmetry, `--uchar`, white backgrounds, Sobel images, every output (LTA, MINC and register.dat transforms, `--vox2vox`, the mapped and header-moved images, the weights, the half-way outputs, the intensity scale's file, outputs that cannot be written), the entropy images (`--cost ROBENT`: byte, short and float images, masks, 2-D images, every entropy option, a radius below 0, FS-1074); then seeded pairs of head-like images of every type, extent and orientation with random options; and the Powell registration's family (`--family powell`: 40 cases of the `LS`, `NCC`, `TB`, `LNCC` and `SAD` costs with random models, intensity scales, symmetry or not, full images, tolerances, subsampling, 2-D pairs and outputs) and its joint-histogram and SB family (`--family histo`: 32 cases of `MI`, `NMI`, `ECC`, `SCR` and `SB` with the same random options). Every Powell evaluation with symmetry takes the matrix square roots, so the official program runs with the decided `cabs` and `csqrt` preloaded (`--preload`, `decided_complex.sh`: the user's D4; without it 4 of the 40 differ in their last printed digits, glibc's `hypot`). Exit status, both streams and every file written, case by case; counted apart: the cases whose result in FreeSurfer is undefined (`check.py`'s `SKIP`) and the paths not ported yet (none). Cases with `--debug` are not run: with a debug option the official program would print the licence file (the rule of 2026-12-24, `larmorx_validation.licence_words`), so larmorx's side of it is held by its own tests:

- seed 1 (the decided `cabs` and `csqrt` preloaded): 300 cases; `reproduce` 291 identical, 0 different, 8 undefined, 0 not ported, 1 not run; `fix` 46 different with a notice, 0 without.
- seed 7 (the decided `cabs` and `csqrt` preloaded): 300 cases; `reproduce` 290 identical, 0 different, 9 undefined, 0 not ported, 1 not run; `fix` 42 different with a notice, 0 without.
- seed 13 (the decided `cabs` and `csqrt` preloaded): 300 cases; `reproduce` 291 identical, 0 different, 8 undefined, 0 not ported, 1 not run; `fix` 41 different with a notice, 0 without.
- the Powell family (the decided `cabs` and `csqrt` preloaded): 40 cases; `reproduce` 36 identical, 0 different, 4 undefined, 0 not ported, 0 not run; `fix` 10 different with a notice, 0 without.
- the joint-histogram and SB family (the decided `cabs` and `csqrt` preloaded): 32 cases; `reproduce` 29 identical, 0 different, 3 undefined, 0 not ported, 0 not run; `fix` 14 different with a notice, 0 without.
- the Powell half-way family (FS-1075's defined parts compared) (the decided `cabs` and `csqrt` preloaded): 24 cases; `reproduce` 3 identical, 0 different, 21 undefined (of them FS-1075's defined parts: 19 identical, 0 different), 0 not ported, 0 not run; `fix` 1 different with a notice, 0 without.
- the test-mode family (`--test`) (the decided `cabs` and `csqrt` preloaded): 31 cases; `reproduce` 28 identical, 0 different, 3 undefined, 0 not ported, 0 not run; `fix` 7 different with a notice, 0 without.

The half-way family (`--family halfway`, relay 48): 24 cases of every Powell cost with random half-way outputs; the official program never served from the cache (FS-1075: its half-way geometry is memory it has freed). The test-mode family (`--family test`): every test number, unknown ones, byte, short and float images, a 2-D image, a file that does not read.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/mri_robust_register_golden.rs`: 13 cases on 32^3 images made with integer arithmetic (fMRIPrep's call with every output, an affine registration with its half-way outputs, a short source onto a float target of anisotropic voxels, the entropy images of a short source and a byte target, the Powell registration with `--cost NCC`; on 16^3 byte images `--cost MI` and `--cost SB`; four of the test mode; two of the debug output, a robust registration with `--satit` and a half-way image, `--cost MI`), on every platform: `reproduce` `7d92cb63b3f2c861b35eb3716a97968c00df9baa3453c0643d1f45c215e7ea3e` (the official program's value on the same inputs, recorded on 2026-11-25, before the two of the debug output stopped being run), `fix` `fb1a7c0ecfc70a70837198a58343391dcd0ea7490d501cedc167063fd28a3f77`; the Powell half-way outputs' two cases (FS-1075: the port's value in both modes) `1633129d30d8fc51a906e516333ea48631d4dbc1c07c659d35f873e829fbee3c`.

## Memory

`tests/parity/test_memory_peak.py::test_mri_robust_register_replica_needs_no_more_memory_than_freesurfer` (fMRIPrep's call on ds000228 pixar008, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB; the transform identical byte for byte):

- fmriprep (reproduce): 1109.2 MiB, FreeSurfer 1100.4 MiB.
- fmriprep (fix): 1109.2 MiB, FreeSurfer 1100.4 MiB.
- powell (reproduce): 466.0 MiB, FreeSurfer 466.3 MiB.
- powell (fix): 466.6 MiB, FreeSurfer 466.3 MiB.

## The Powell costs' speed

`real.py --heads ds000228-sub-pixar008 --extra '--cost <c> --powelltol 0.1' --preload <decided_complex.sh's library>` (after fMRIPrep's `--satit --iscale`, which the Powell registration ignores and takes): one thread, the official run fresh (relay 49: the costs' samples straight from the byte images, bit for bit; before, the port took 86 s with `LS` and 146 s with `NCC`):

- `--cost LS`: `reproduce` identical in every byte; 33.4 s against FreeSurfer's 40.4 s; peak 465.9 MiB against 466.6.
- `--cost NCC`: `reproduce` identical in every byte; 63.4 s against FreeSurfer's 64.5 s; peak 466.8 MiB against 466.8.
- `--cost MI`: `reproduce` identical in every byte; 49.2 s against FreeSurfer's 47.2 s; peak 465.7 MiB against 466.3.
