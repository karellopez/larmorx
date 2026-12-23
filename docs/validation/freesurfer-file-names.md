# Parity: FreeSurfer fs_temp_file and getfullpath: the clean rooms

**All cases agree.** 140 cases on the `standard` tier: 140 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer fs_temp_file, larmorx freesurfer getfullpath (the clean rooms, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's programs, each run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-file-names --tier standard`
- **Original programs:** 6777 runs: 0 from the oracle cache, 6777 run (6777 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 278 chosen names, seeded ones made of the same pieces (blanks, patterns, braces, backslashes, dashes), and every option, variable and message of `fs_temp_file`.

**Time** of one call by the clock, the program's start included (medians of 60 calls in turns, other jobs on the machine): `getfullpath` 8.6 ms (FreeSurfer) and 2.2 ms (larmorx); `fs_temp_file` 4.1 ms (FreeSurfer) and 2.6 ms (larmorx).

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files and their modes | identical with `reproduce` |
| the default | identical, or the spec's answer with the defect named (FS-1171, FS-1173 to FS-1176) |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| fs_temp_file | 127 | 127 | 0 | 0 | 0 |
| getfullpath | 13 | 13 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (5c316f9a42e9) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/fs_temp_file.md`, `specs/getfullpath.md` and runs of FreeSurfer's programs. `getfullpath`'s default is checked against Python's `realpath`. Names that FreeSurfer's script reads in a way larmorx does not reproduce (`specs/getfullpath.md` §5: a range in a pattern, for one) are counted under the defects met.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `getfullpath-plain` | pass | 3/3 | names without a shell's marks: both modes give FreeSurfer's answer, unnoted |
| `getfullpath-blanks` | pass | 2/2 | blanks: words, assignments, lists (FS-1173) |
| `getfullpath-subscripts` | pass | 2/2 | subscripted assignments (FS-1173) |
| `getfullpath-patterns` | pass | 2/2 | patterns, matched against the files (FS-1173) |
| `getfullpath-braces` | pass | 2/2 | braces, a home folder, the folder stack (FS-1173) |
| `getfullpath-dashes` | pass | 2/2 | names that start with a dash: dirname's options (FS-1175) |
| `getfullpath-tests` | pass | 2/2 | what the script's test reads as an operator (FS-1173) |
| `getfullpath-backslashes` | pass | 2/2 | backslashes, read by the script's echo (FS-1174) |
| `getfullpath-recon-all` | pass | 3/3 | seg2cc's calls in the recorded runs |
| `getfullpath-random-smoke-0` | pass | 2/2 | 300 names made of pieces, in the folder '.' |
| `getfullpath-random-standard-0` | pass | 2/2 | 2000 names made of pieces, in the folder 'd1' |
| `getfullpath-random-standard-1` | pass | 2/2 | 2000 names made of pieces, in the folder 'sp ace' |
| `getfullpath-random-standard-2` | pass | 2/2 | 2000 names made of pieces, in the folder '.' |
| `fs_temp_file-recon-all` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMP` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMP-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TEMP` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TEMP-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TEMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TEMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-before-TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-unusable-then-TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMPDIR-before-TMP` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMPDIR-unusable-then-TMP` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMP-before-TEMP` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TMP-unusable-then-TEMP` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TEMP-before-TEMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TEMP-unusable-then-TEMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-all-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-TEMPDIR-empty` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-0` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-0` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-0-others` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-0-TEMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-1` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-1` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-1-others` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-1-TEMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-2` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-2` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-2-others` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-2-TEMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-3` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-3` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-3-others` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-3-TEMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-4` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-4` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-4-others` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-4-TEMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-5` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-5` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-5-others` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-5-TEMPDIR-unusable` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-6` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-6` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-6-others` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-6-TEMPDIR-unusable` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-7` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-7` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-7-others` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-7-TEMPDIR-unusable` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-8` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-8` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-8-others` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-8-TEMPDIR-unusable` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-FS_TMPDIR-place-9` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-9` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-9-others` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-base-place-9-TEMPDIR-unusable` | pass | 3/3 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-0` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-1` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-2` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-3` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-4` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-5` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-6` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-7` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-8` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-9` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-10` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-suffix-11` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-0` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-0-set` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-0-empty` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-0-TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-1` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-1-set` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-1-empty` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-1-TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-2` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-2-set` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-2-empty` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-2-TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-3` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-3-set` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-3-empty` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-scratch-3-TMPDIR` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-0` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-1` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-2` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-3` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-4` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-5` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-6` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-7` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-8` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-9` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-10` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-11` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-12` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-13` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-14` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-15` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-16` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-17` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-18` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-19` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-20` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-21` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-22` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-23` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-24` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-25` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-26` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-27` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-28` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-29` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-30` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-31` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-32` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-33` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-34` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-35` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-36` | pass | 2/2 | specs/fs_temp_file.md §6 |
| `fs_temp_file-line-empty-word` | pass | 2/2 | specs/fs_temp_file.md §6 |
