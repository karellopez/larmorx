# freesurfer-mri-convert-probe: `mri_convert` as a black box (open)

An **open probe** for `mri_convert`'s clean room (`specs/mri_convert.md`): it runs FreeSurfer 8.2.0's official program (through
the oracle-output cache, one thread) and a candidate on the same command lines and compares the exit status, both outputs and
every file written. It holds no FreeSurfer code. The runner's rules are `../freesurfer-mri-fill-probe/`'s (its functions are used):
each side works in a folder of its own with a copy of the inputs; **no case gives the official program a diagnostic setting**
(`--diag`, `--diag-debug`: its licence check would print the licence file; these two options are checked on the clean room alone).

```sh
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64;   # the cache's key
scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mri-convert-probe/compare.py --seed 1 --random 150 \
    --candidate '<program> --upstream-defects {mode} freesurfer mri_convert' [--only 12,1003] [--jobs 2] [--json <file>]
```

- **Inputs** (`<workspace>/oracles/inputs/fs-convert-prog/<seed>/s/`, seeded, a few voxels each): MGH volumes of every number type,
  oblique and coronal, with several frames, one slice, NaNs and infinities, labels; NIfTI files with and without an orientation;
  linear transforms (`.lta` of both kinds, without geometries, without an inverse; `.xfm`; FSL's), tables of statistics in every
  form, colour and swap tables, three outlines, files that are not volumes.
- **Cases 0 to 999**: no arguments, the help and version options, each rule for numbers and names with a missing, empty and bad
  value; every option of the list `GROUPS` on two inputs; sizes, counts and directions; ten inputs with three outputs and the
  reports; and about 170 calls with a meaning of their own (formats forced and unknown, `@` and `#`, `--split`, text output, templates,
  transforms both ways, colour tables, label swaps, frames, crops, tables of statistics, outlines).
- **From 1000**: `--random <n>` seeded calls of two to four options that may stand together.
- What it does not hold: DICOM, the older formats (GE, Siemens, SDT, AFNI, MINC and others: `specs/freesurfer-io.md`'s own
  probes), volumes of real size (recon-all's calls: the recorded runs).

`reproduce` must give FreeSurfer's on every case; `fix` may differ only with a notice. Counted apart: *a clear error where
FreeSurfer crashes*, and cases that print or use memory FreeSurfer does not own or never set (FS-52, FS-53, FS-1053).

## Results

(Relay 49 of the foundations' spec writer, 2026-12-24, seed 1, `--random 150`: 572 cases.) The replica (`larmorx-freesurfer`) as the candidate: in `reproduce` **549 the same, 6 a clear error where FreeSurfer
crashes, 17 with memory FreeSurfer does not own or never set** (`--like` with a volume larger than the input: FS-53; the `valid` line after `--conform` and `--upsample`: FS-1053), 0 others;
by default 488 the same, every other one with its notice.
