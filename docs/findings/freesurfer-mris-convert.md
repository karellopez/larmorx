# FreeSurfer 8.2.0 `mris_convert`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mris_convert.md`).

The program is `mris_convert/mris_convert.cpp` (1,411 lines); the replica is
`crates-freesurfer/larmorx-freesurfer-cortex/src/mris_convert/` on fs.surf's new `overlay.rs` (`MRISurfOverlay`) and `upsample.rs`
(`MRISupsampleSplit`, `MRISshiftCRAS`, `MRIScopyCoords`).

- **FS-1962**: `get_option` never counts its arguments: `sscanf(argv[2], ...)`, `MRISread(argv[2])` with the `NULL` after the last. An
  option that only keeps the pointer (`--annot`, `-t`, ...) then ends for lack of files, which is a right answer. Two values short, `argv[4]` is
  the first variable of the environment (measured: `--volume` alone looks for `./(null)/surf/PATH=....white`).
- **FS-1963**: `MRISurfOverlay::__readOneOverlay` drops `MRISreadCurvatureFile`'s answer and returns `NO_ERROR`; `curv` is still 0 from
  `MRISread`.
- **FS-1964**: `main` ends in `exit(0)` whatever `MRISwrite`, `MRIwrite`, `MRISwritePatch`, `MRISwriteNormals` or the overlay's writer answered;
  with `-a`, `fprintf(NULL, ...)`.
- **FS-1965**: after `LabelRead` the test is `if (NULL == labelname)`, the name for the label: `label->n_points` of a `NULL`.
- **FS-1966**: `char label[STRLEN]; float val;` are declared inside the loop and never set; `sscanf`'s count is not looked at. The stack keeps the
  line's before.
- **FS-2145** (with FS-394, `freesurfer-surfio.md`): `MRISurfOverlay::separateGIFTIDataArray` writes a statistics overlay as `<folder>/<__foverlay>.gii`, and the reader gives every one the input's whole name: with a folder in it the file cannot be opened, without one each goes over the other; its intent comes from `getGIFTIIntent(200)`, which is none, so the file has no data array. Default: `<folder>/<file>.<kind>.gii`, whole (rule A).
- **FS-1967**: `__splitGIFTI` returns `NULL`, `main` goes on to `MRISaddCommandLine(mris, ...)`.
- **FS-1968**: `char name[100]` and `FileNameOnly(in_fname, name)`; `strncpy(hemi, cp-2, 2)`. A name of 123 bytes was measured to have no visible
  effect.
- **FS-1969**: `atoi(fgetl(...))`; `vno` keeps its value when `sscanf` reads none.
- **FS-1970**: `MatrixInverse` returns `NULL` for a geometry of zeros and `ras2vox->rptr` is read.
- **FS-1971**: "OK, this is a little crazy, but save it and read it back in so that everything that should be set gets set": the surface's
  name is then `/tmp/MRISupsample.tmpsurf.XXXXXX`, whose first letter gives no hemisphere. The name goes into the GIFTI file's `Name` and the text file's
  first line; the missing hemisphere leaves `AnatomicalStructurePrimary` without a side.
- `acos(v->nx)` in `computeAngles` is the C++ `float` overload, `acos(...)` of the volume's axes the `double` one: the first is glibc's `acosf` with
  `reproduce` and the correctly rounded one by default.
- `-c` takes every following argument up to the last two, a single-dash option too (`-c a.curv -n in out` reads `-n` as an overlay; kept).
- An STL file holds the faces' own normals, which `MRISread` computes with the areas: it is the one output for which the port reads the surface in full
  although nothing changes it.

Validation: `docs/validation/freesurfer-mris-convert.md`.
