# What is complete, program by program

A program is complete when it does everything its original does (CLAUDE.md, "What complete
means"). These scripts make the tables in `docs/completeness/` that say so, one per family of
programs: a row for every option, value, operation, dimension, image kind and file format of the
originals, what larmorx does with it, and how that is known. The pages are never edited by hand.

| File | What it is |
|---|---|
| `completeness_table.py` | the rows, their states, the counts and the page; the same for every family |
| `completeness_probe.py` | runs of an original and of larmorx on the same small input, compared by the bytes they write |
| `ants.py` | ANTs' 13 programs: `docs/completeness/ants.md` |
| `dcm2niix.py` | dcm2niix: every option and value, file-name code, transfer syntax, form of voxels, PAR/REC and ECAT 7 kind, format written: `docs/completeness/dcm2niix.md` (each row proved by runs of both programs) |
| `image_math_operands.py` | a working command line for each ImageMath operation larmorx does not have yet |
| `rarer_forms.py` | files in forms ITK's formats have and its own writers never use: colours, tiles, codecs, a cut file |
| `place_surface.py` | FreeSurfer's `mris_place_surface`: `docs/completeness/freesurfer-mris-place-surface.md` (closed to FreeSurfer clean-room implementers: it reads FreeSurfer's source for the options' names) |

```bash
source scripts/orchestration/env.sh
cargo build --release -p larmorx-cli
export PYTHONPATH=$PWD/python:$PWD/validation/src     # the parity suites' cases are read
scripts/orchestration/boxed.sh 12 python -P validation/investigations/completeness/ants.py \
    --larmorx target/release/larmorx
```

About three minutes with 3 jobs. `--no-runs` gives the rows that need no run.

## Where ANTs' rows come from

- **Options and values** (the six programs with ANTs' `CommandLineParser`): the `SetLongName`,
  `SetShortName` and `SetUsageOption` calls of the program's source; a row per value a usage line
  names (`2/3/4` is three), and one per parameter in a bracket that no parity case gives. **Words
  the source compares** (`== "gdf"`, `strcmp(..., "msq")`): the aliases the help does not name.
  **Arguments by position** (the other programs): every `argv[n]` the source reads and every `case`
  of a `switch` on one.
- **Operations**: ImageMath's dispatch tables, in each dimension they serve. For an operation
  larmorx does not have, the detail says what ANTs itself does with a working command line: some
  crash or do nothing.
- **Dimensions and image kinds, formats read and written**: runs of both programs on small images
  (1 to 5 dimensions; scalar, vector and tensor images; every extension an image reader or writer of
  the oracle's ITK build registers, in 2D, 3D and 4D).
- **Formats** are written from floats, from 8-bit integers and by ThresholdImage in its own type, and
  read back from ANTs' files, or from another program's where ANTs cannot read its own or writes
  memory into them (`FOREIGN`). Formats no file is at hand for (Bruker, GE Signa) are rows too.
- **Where ANTs itself fails** the row is not complete by that alone: `dead` needs the line of ANTs' or
  ITK's source that refuses whatever is given (`DEAD`; the script stops when a line has gone), else it
  is `unproved`. **`memory`**: the files differ, and so do two runs of ANTs with its memory filled
  differently.
- **"cases"** counts the parity suites' cases that compare a result (those that expect a failure do
  not count). An option in "no case" may well work: nothing proves it.
- The last part of the page lists the places where larmorx's own code answers "not supported".

## Where `mris_place_surface`'s rows come from

A row for every option the program's parser compares. **"cases"** counts the comparisons that use it: the recorded calls of
recon-all, and the probe's lists (`validation/probes/fs-place-surface/`; the validation record must hold no failure, or the script
stops). An option none of them uses is tried on a small placement by both programs, the exit status, the messages and the files
compared. The release example `fs_place_surface_golden` (`cargo build --release -p larmorx-freesurfer-cortex --examples`) names
the cases.

    scripts/orchestration/boxed.sh 12 python -P validation/investigations/completeness/place_surface.py \
        --larmorx crates-freesurfer/target/release/larmorx-freesurfer

One minute. The first page (2026-12-24) found 18 options no case used: 17 behave as FreeSurfer's (three of them refused alike by
both), `--debug-vertex` is never given to the official program.

## Another family

Write `<family>.py` beside `ants.py`: make `Row`s from the originals' own source and help and from
runs (`completeness_probe.run` and `state`), and give them to `render`.
