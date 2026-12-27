# `mris_label2annot` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-21). Written by the replica's author (track F, relay 3) as the spec writer, for the clean room, which works from this file, the library modules' specs
and black-box runs of the official program only: `specs/freesurfer-surfio.md` (the surface read, annotation files), `specs/freesurfer-io.md` (labels, colour tables, volumes),
`specs/freesurfer-core.md` (the version options, option messages, the random numbers).

"Prints" is standard output; "reports" is standard error. recon-all runs it six times a subject (three sets of labels, two hemispheres), in `label`: `mris_label2annot --s <subject> --hemi lh --ctab
<table> --l lh.BA1_exvivo.label ... --a BA_exvivo --maxstatwinner --noverbose`.

## 1. The command line

The version options first; no argument at all: the usage printed, status 1. Options in order (case counts); `--debug` prints each following option as `<arguments left> <option>`:

| Option | Meaning |
|---|---|
| `--s`, `--subject <subject>`; `--h`, `--hemi <hemi>`; `--sd <folder>` (sets `SUBJECTS_DIR`); `--surf <name>` (`orig`) | the surface `<SUBJECTS_DIR>/<subject>/surf/<hemi>.<name>` |
| `--ctab <file>` | the colour table (must be readable: else prints `ERROR: cannot find or read <file>`, status 1) |
| `--l <file>` | a label file (same check, on the name as given), as many as wanted |
| `--ldir <folder>` (`.`), `--ldir-default` (the subject's `label`) | where the labels are without `--l` |
| `--a`, `--annot <name>`; `--annot-path <file>` | the annotation: `<subject>/label/<hemi>.<name>.annot`, or this file |
| `--thresh <x>`; `--offset <n>` | the smallest value of a label's point (a `double`: a point written 0.35, a `float`, lies below 0.35); no effect of its own (FS-1943) |
| `--maxstatwinner`; `--do-unknown-stat` | the larger value wins; so may "unknown" |
| `--no-unknown`; `--dilate-into-unknown <label>` | vertices without a label left at 0; one label grown (prints `dilating label <label> into bordering unknown vertices`; FS-1942) |
| `--nhits <file>`; `--prn-ctab <file>` | the number of labels of each vertex, as a volume of `int`; the colour table used |
| `--noverbose`, `--debug`, `--checkopts`, `--nocheckopts` | the lines of the overlaps left out; the options printed; stop once the table is read (and without `--l` the labels of the table listed), status 0 |
| `--help`, `--version` | the usage and the help, the version (`8.2.0` on standard output); status 1 |

A missing value reports `ERROR: <option> flag needs 1 argument`, status 255; an unknown option reports `ERROR: Option <option> unknown` (after one dash also `       Did you really mean -<option> ?`), status 255.
A number that cannot be read leaves its setting (0) but the threshold is on. Then, each a printed line and status 1: `ERROR: need to specify subject`, `... hemi`, `... color table file`, `ERROR: cannot spec both
--annot and --annot-path`, `ERROR: need to specify annotation name`, `ERROR: SUBJECTS_DIR not defined in environment`.

Prints `Reading ctab <file>` and reads the table (`ERROR: reading <file>`, status 1); with `--dilate-into-unknown` prints `label <label> maps to index <i>, annot <hexadecimal>` (a name the table has not: `error: CTABannotationAtIndex: index -1 was OOB` and `annot 0`, and the run goes on); prints `Number of ctab entries <n>`.

**Without `--l`** prints `INFO: no labels specified, generating from ctab`; for each named entry in the table's order the file `<folder>/<hemi>.<name>.label`, if readable, is taken and printed (`%2d <file>`, the entry's
number). The table then becomes a shorter one: entry 0 `unknown` (no colour, alpha 0), entries 1, 2, ... those with a file, their colours; its file name is `none`. FreeSurfer's has as many entries as the given
table, the rest random (FS-1946, FS-1941).

## 2. The run

1. The run described: a blank line, the version, `cwd`, `cmdline`, `sysname`, `hostname`, `machine`, `user`, a blank line, `subject`, `hemi`, `SUBJECTS_DIR`, `ColorTable`, `AnnotName`, `AnnotPath`, `NHitsFile` (those
   given), `nlables <n>` (so spelled), `LabelThresh <0 or 1> <%f>`.
2. The subject's folder must exist (`ERROR: cannot find <folder>`), an annotation given by name must not (`ERROR: <file> already exists`); status 1. A file given with `--annot-path` is overwritten.
3. Prints `Loading <surface>`; read (status 1 after the reader's messages); prints `set_atable_from_ctable(): <n> entries`, `convert labels to annotation with label2annotationV2() ...`.
4. Each label file `k` = 0, 1, ...: prints `%2d reading <file>`; read as a label of the subject (a name without `/` is looked for in the subject's `label` folder first, then as given; failure: `ERROR: reading <file>`, status
   1). Its **name** is the file's name without its last extension and without `<hemi>.` in front; it must be in the table, letter case aside, the first match (`ERROR: <name> not found in CTAB <table's file>`,
   status 1). Prints `   <index> <annotation> <name> (<r> <g> <b> <alpha>)`. Then each point in the file's order:
   - a vertex below 0 or beyond the last prints `ERROR: <file without its extension>, n=<point>, vertex <v> out of range`, status 1 (FS-1648);
   - the vertex counts as *mapped* once more, and to label `k`;
   - with a threshold and without `--do-unknown-stat`, a value below it ends here;
   - with `--maxstatwinner`: with `--do-unknown-stat` the vertex's *rest* (1 at first, `float`) loses the value; a value below the vertex's best (0 at first, so negative values never win) prints `Keeping prior label for
     vtxno <v> (old_stat=<%f> > this_stat=<%f>)` unless `--noverbose`, and ends here; else it is the best (equal values: the later label);
   - the vertex gets the label's annotation, its count of labels grows by 1, `k` is the label selected.
5. `--prn-ctab`'s table written.
6. With `--maxstatwinner`, `--do-unknown-stat` and no threshold: prints a blank line and `Apply unknown stat ... (annot_unknown=<a> (0))` (`a`: entry 0's annotation, 0 for a table without an entry 0, as recon-all's `colortable_vpnl.txt`; the same in 8); each mapped vertex whose rest is above its best gets
   `a`, its count 0, no label selected (-1); each printed unless `--noverbose`: `unknown-stat-winner: vtxno=<v>, unknown-stat=<%f>, maxlabel-stat=<%f>`.
7. Prints two blank lines and `****** Vertices Mapped To Multiple Labels ******`; unless `--noverbose`, for each vertex mapped more than once `vertex #%8d mapped to <times> labels:  <k>, <k>, ... (label <k> selected)` (each label
   once; -1 for a vertex no label won); `Found <n> unmapped vertices out of <vertices>`; if any, `Found <n> unknown stat winners!!!`; 46 `*` and a blank line.
8. Unless `--no-unknown`: prints `Mapping unhit to unknown`; every vertex of count 0 gets entry 0's annotation; prints `Found <n> unhit vertices`.
9. `--dilate-into-unknown`: passes over the vertices in order; each vertex of the label gives its annotation to each direct neighbour that is unknown (FS-1944), which counts from then on in the same pass; each pass prints
   `iter <n>: <changed> annots changed`; it ends after a pass that changes none, or after 1,001.
10. Prints `Writing annot to <file>`; the annotation written with the table (by the file's type: an annotation file, GIFTI, or a volume), then `--nhits`; status 0 (FS-1945).

## 3. Threads

FreeSurfer runs it on one thread (the surface read aside).

## 4. The defects (`larmorx_core::defects`)

- FS-1648: a vertex equal to the number of vertices: FreeSurfer writes outside its memory (an abort **(observed)** with two labels on a small surface, a normal end with one); larmorx gives the message of step 4.
- FS-1649: more than 1,000 `--l`: the extra names land on other settings; larmorx has no limit.
- FS-1940: a file's name of 1,000 bytes or more, a hemisphere's name of 15 or more, a line of step 7 of 1,024 or more: an abort (status 134); a working folder of 2,000 or more: printed empty.
- FS-1941: without `--l`, when every entry has a file: a crash (status 139 **(observed)**).
- FS-1942: `--dilate-into-unknown` without its value (prints `(null)`, no dilation) or with a name the table does not hold (1,001 passes that change nothing); larmorx: the missing value's message; `ERROR: <label> not found in CTAB <table>`,
  status 1.
- FS-1943: `--offset` turns the threshold on (at 0): points of negative values are lost, step 6 skipped.
- FS-1944: step 9 takes only annotation 0 as unknown, so with a table whose entry 0 has a colour (all of FreeSurfer's parcellations: 25, 5, 25) nothing is dilated unless `--no-unknown`; larmorx takes entry 0's annotation too.
- FS-1945: files that cannot be written: status 0; larmorx status 1.
- FS-1946: without `--l`, the entries of the table without a file are `cluster<n>` in random colours seeded by the clock (`FREESURFER_SEED` fixes them); larmorx writes the labels' entries only.

## 5. Validation plan (for the clean room)

- The 108 recorded calls (72 without the one-thread runs): the annotation each run left and the official program's streams; on every third run the exvivo labels with the report and `--nhits`, with `--do-unknown-stat` and a dilation, and found through the
  table.
- Black-box cases on a surface of 482 vertices: overlapping labels, values above and below 0, a vertex listed twice, tables with holes in their numbers, with and without a colour at entry 0; every option and failure.
- Speed at 1, 4 and 8 threads against the official program, alternating, on recorded calls; memory against its peak (FreeSurfer keeps one number per label and vertex: the labels' points are enough).
