# FreeSurfer 8.2.0 `mris_label2annot`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mris_label2annot.md`).

The program is `mris_label2annot/mris_label2annot.cpp` (981 lines); the replica is
`crates-freesurfer/larmorx-freesurfer-cortex/src/mris_label2annot/`. `label2annotation()`, the older function, is not
called by anything and is not translated.

- **FS-1648**: `if (vtxno < 0 || vtxno > mris->nvertices)`. The writes that follow go to `labelStat` (column
  `nvertices` is vertex 0 of the next row), one `int` past `nhits` and to the vertex after the last. Measured on 482
  vertices: with one label the program ends normally (the byte past the buffer is the allocator's), with two it aborts
  (`double free or corruption (!prev)`, status 134). `reproduce` leaves the point out, noted.
- **FS-1649**: `char *LabelFiles[1000]`; the compiler lays the globals declared before it (`SUBJECTS_DIR`, `hemi`,
  `subject`, `tmpstr`) right after it. Measured: with 1,001 labels the last is read as the subjects folder, with 1,002
  the hemisphere is the label's name, with 1,005 the subject too. `reproduce` keeps the first three, and crashes at a
  name read from `tmpstr`.
- **FS-1940**: `sprintf` into `tmpstr[1000]`, `hemistr[16]` and `report[1024]`, checked in the official build. The report
  is built with itself as an argument (`sprintf(report, "%s%s%d", report, ...)`), undefined in C; the official program
  gives the whole line. Without `--l`, `snprintf` cuts the name (`check_options: Truncation on line 626`) and the label
  is then skipped as unreadable.
- **FS-1941, FS-1946**: `ctab2 = CTABalloc(ctab->nentries)`: random colours for every entry, `randomNumber` seeded by
  the clock, then entries 1 to `nlabels` overwritten. Two runs two seconds apart give files that differ in the colours of
  `cluster3` on.
- **FS-1942**: `dilate_label_name = pargv[0]` without the check of the other options; `CTABfindName` gives -1 and
  `CTABannotationAtIndex` an error, `dilate_label_annot` stays 0 and `annotation != 0` lets every unknown vertex "change".
- **FS-1943**: `--offset` was copied from `--thresh` with its `DoLabelThresh = 1`; `IndexOffset` is read only by the
  function that is no longer called.
- **FS-1944**: `vn->annotation != 0` in `dilate_label_into_unknown`, though `main` has just given the unhit vertices
  `index_to_annotation(0)`.
- **FS-1945**: the answers of `MRISwriteAnnotation`, `MRIwrite` and `CTABwriteFileASCII` are not read.
- `--l`'s name is checked as given (the working folder), but `LabelRead` looks in the subject's `label` folder first for a
  name without `/`: another file may be read than the one checked (kept, rule C: recon-all runs it in that folder).
- `basename` and the cut of the extension change the name itself: the message of a vertex out of range has it without its
  extension (kept).

Validation: `docs/validation/freesurfer-mris-label2annot.md`.
