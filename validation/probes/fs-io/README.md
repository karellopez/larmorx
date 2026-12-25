# fs-io: FreeSurfer 8.2.0's file helpers against the replica, case by case

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions; they may run the
probe as a black box). Queue item 3.1-25 (`fs.io`, piece 1): `fio.cpp`'s readers and writers of one
number on C streams and znz files, `fio_dirname`, `fio_basename`, `fio_extension`,
`fio_DirIsWritable`, `fio_FileExistsReadable`, `fio_IsDirectory`, `TSV::read` and `TSV::write`;
`bfileio.cpp`'s byte swaps; `MRIio_old.cpp`'s `lcalloc`.

- `fsio.cpp`: the official side. It calls FreeSurfer's own functions, linked with the unit oracle's
  `libutils.a` and packages as the official programs are (`build.sh`, Ubuntu's gcc-8 8.4.0). Each
  case runs in a forked child (1 GiB of address space, 5 seconds) inside a fixture directory made
  beside the cases (`f`, `d/i`, an unreadable `nr`, a read-only `ro`, links `ln`, `dln`, `bad`).
- `check.py`: generates the cases with the port's example `fs_io_probe` (`crates-freesurfer/
  larmorx-freesurfer-io/examples/`, cases in `tests/fs_io/cases.rs`), runs `fsio` through the
  oracle-output cache at one thread, runs the port with `reproduce` and `fix`, compares. A `?` digit
  in the port's line is a byte FreeSurfer takes from memory contents (FS-49, FS-167): it matches any
  digit. Lines the port marks `SKIP` (FreeSurfer crashes or reads for ever, or the port refuses:
  FS-169, FS-172, FS-173, FS-175) are counted, `VARY` (FS-168, FS-170) compared apart.
- Piece 2 (queue item 3.1-25's second piece, relay 11): the commands `vgw`/`vgr` (`VOL_GEOM::write`/`read`,
  names copied over earlier names), `fsw`/`fsr`/`fsl` (`FStagsIO`'s writers, a reader script over a tag stream,
  the `getlen_*` lengths; `fsl sizeof` prints `sizeof(MRI_FRAME)` and `sizeof(CTE)`), `ctw`/`ctr` (the binary
  colour tables on C streams and znz files), `tw`/`tr`/`ztw`/`ztr` (tags.cpp's tag functions), `cmdl`
  (`TAGmakeCommandLineString`); the port's side in `tests/fs_io/piece2.rs` (the cases' files built from the
  formats' rules, then cut or changed). The port marks `SKIP` where FreeSurfer crashes or its result depends on
  the machine (FS-179, FS-181, FS-183, FS-185, FS-188 past the entry, FS-189, FS-191, skips beyond 256 MiB) and
  `VARY` where it reads memory contents (FS-49 and FS-167 in these commands, FS-180, FS-187, FS-192).
- Piece 3 (relay 13): the commands `npy` (`fscnpy::npy2mri` on generated `.npy` files: NumPy's headers of
  every version, alignment, key order and value FreeSurfer meets, then cut or changed; the volume's extents,
  type, sizes and voxel bytes), `gda` and `gdv` (gifti.cpp's `static` helpers `gifti_alloc_and_add_darray`
  and `gifti_get_DA_value_2D`, reached through `gifti_statics.cpp`, which compiles FreeSurfer's gifti.cpp
  itself into `fsio` with gifti.cpp's own compile command from the unit oracle's `compile_commands.json`),
  `bvw` (`DTIwriteBValues`, `DTIwriteBVectors`), `psn` (`DTIparsePulseSeqName`), `bcs`
  (`DTIbvecChangeSpace` on a header with direction cosines and gradients); the port's side in
  `tests/fs_io/piece3.rs`. `SKIP` where FreeSurfer crashes or reads past what it was given (FS-199,
  FS-200, FS-201, FS-203, FS-204, FS-205, FS-207 without a shape, FS-211, FS-217, FS-219), `VARY` where its
  result is memory contents or an address (FS-202, FS-206 past the list's storage, FS-207, FS-209, FS-214,
  FS-218 and FS-220 past the matrix).
- Piece 4 (queue item 3.1-27, relay 14): the volume format probe. `sty` (`string_to_type`), `tts`
  (`type_to_string`), `mgvn` (`MRIgetVolumeName` with `MRIIO_Strip_Pound` on and off), `mid`
  (`mri_identify`), `isx` (each format's test: `is_cor` ... `is_nrrd`, `IDisCurv`, `is_signa`,
  `is_bruker`), `idf` (`IDstemFromName`, `IDextensionFromName`, `IDnameFromStem`, `IDtypeFromStem`, the
  `.bhdr` helpers, `checkBrukerFiles` with its messages), `dcm` (`IsDICOM`, `IsSiemensDICOM` and
  `mri_identify` in ten sequences, with and without `FS_DICOM_DEBUG`). A file case first makes its
  files in the fixture's folder `w` (`setup`: folders, and files of zero bytes with patches: the
  formats' headers built by `tests/fs_io/piece4.rs` from their layouts, right and broken, DICOM part 10
  and bare data sets in three transfer syntaxes with a Manufacturer element of many values and
  representations); `mid` and `dcm` end with CTN's condition stack dumped (`COND_DumpConditions`).
  CTN's messages name the file as the port opened it (joined to the fixture's path): the port's lines
  show it relative to the fixture, as `fsio` (which runs in the fixture) does. `SKIP` where FreeSurfer
  crashes or overflows (FS-221, FS-227, FS-228). `build.sh` adds CTN's include folder.
- Piece 5 (queue item 3.1-27's second piece, relay 15): mosaics and MATLAB files. `mvm` (`VolSS2MosSS`),
  `mmv` (`MosSS2VolSS`), each printing the return, the three outputs (-7 where untouched) and the
  out-of-bounds flag (7 where untouched, or not given), `mck` (`CheckMosaic`), `mlw` (`MatlabWrite` of a
  real or complex matrix of any float bits, then the file's bytes), `mlr` (`MatlabRead`), `mfr`
  (`MatFileRead` with a type; the structure's fields and data), `mrc` (`ReadMatlabFileContents`,
  `MLFCprint` to standard output, `MLFCfree`, then `ReadMatlabFileVariable`), the readers with `Gdiag`
  and `Gdiag_no` set; the `.mat` files built by `tests/fs_io/piece5.rs` from MATLAB's version 4 and 5
  formats (both byte orders, every numbers type, complex, small and normal names and numbers, 1 to 3
  dimensions, zlib-compressed, one compressing more than 100 to 1), cut or changed. A matrix of more
  than 65,536 numbers prints as `fnv<FNV-1a 64 of its floats' bytes>`. `SKIP` where FreeSurfer crashes,
  its outcome depends on the machine's memory or it passes the 5 seconds printing (FS-13, FS-229,
  FS-243, FS-248); `VARY` where it reads memory (FS-245, the addresses printed with `DIAG_SHOW` and
  `DIAG_VERBOSE`).
- Piece 6 (relay 16, for track D's surfaces): reading volumes and registration files. `mrh` (`MRIreadHeader` with a
  type), `mri` (`MRIreadInfo`), `mrd` (`mri_read` with voxels, called directly: `MRIreadType`'s licence check exits
  without `FREESURFER_HOME`), `mgr` (`mghRead` with or without voxels and a frame), `rrr` (`regio_read_register`), with
  `Gdiag`, the frame-list switch, `FS_SKIP_TAGS` and `FS_MGZIO_USEVOXELBUFREAD`; the MGH files (plain and compressed, whole
  or cut) built by `tests/fs_io/piece6.rs` from the format with every tag kind and `.xfm` files beside them; each volume
  printed as its header fields, transforms, tags' values and an FNV-1a hash of its voxels. Names and messages are printed
  with the fixture's path removed on both sides (`fsio` prints names escaped with an `n` before them; its piece-6
  messages lose the fixture's path), and standard error is oriented first (glibc's `perror` then leaves `errno` alone).
  `SKIP` for formats not ported yet, `.lta` names (fs.volume's `LTAread`), crashes (FS-76, FS-249, FS-253 to FS-258) and
  skips beyond 256 MiB (FS-178); `VARY` for numbers from memory (FS-49, FS-167).
- Piece 7 (relay 17): Bruker ParaVision studies. `bsp` (`splitParameterValue` on one line), `bd3`, `brc`, `bacq`
  (`readBrukerD3proc`, `readBrukerReco`, `readBrukerAcqp` on a generated file, the caller's values at -7), `bvx`
  (`buildVoxToRASTransform` of a given transform on a header of given extents), `bkr` (`brukerRead`, header or voxels)
  and `bmr` (`mri_read` of the study, type 18); the parameter files and studies built by `tests/fs_io/piece7.rs` from
  ParaVision's `##$NAME=value` form (most complete; missing, odd, CR LF, overlong and cut lines; unsupported types; 2dseq
  files of the right length, half, a byte more). `SKIP` for FS-259 and FS-403, `VARY` for FS-401 (values never written).
  Seed 13, 3,815 piece-7 cases: `reproduce` identical on 3,221, 0 different.
- Piece 8 (relay 18): FreeSurfer's 2-D images (`image.cpp`, `filter.cpp`'s pyramid reduction). Each case starts with
  `Gerror`'s value and ends by printing it: `ial` (`ImageAlloc`), `icp` (`ImageCopy`), `ica` (`ImageClearArea`), `ick`
  (`ImageCheckSize`), `iss` (`ImageSetSize`), `icf` (`ImageCopyFrames`), `irs` (`ImageRescale`), `isd`/`isu`
  (`ImageScaleDown`/`ImageScaleUp` called directly), `ird` (`ImageReduce`), `ic1`/`ir1` (`ImageConvolve1d`/
  `ImageReduce1d` with a given kernel); an image is given as `ImageAlloc`'s arguments, its extents in use (-7: as
  allocated), its pixel sizes and its bytes (`N`: none), built by `tests/fs_io/piece8.rs` (up to 13 by 13 pixels and 3
  frames, every format, odd extents, frames and buffers, floats of every kind) and printed as its fields and its bytes
  (hex up to 128, else FNV-1a 64; the probe keeps the length of the buffers it made and forgets an image FreeSurfer is
  about to free). `SKIP` for FS-405 (outside the pixels) and FS-409 (an image used after it is freed). Seed 11, 1,068
  piece-8 cases: `reproduce` identical on 949, 0 different; seed 13, 5,292: identical on 4,605, 0 different.
- Piece 9 (relay 18): fs.core's `ArgumentParser` (`argparse.cpp`, the newer programs' command lines). `apa`: a
  configuration (`A1`/`A2` `addArgument`, `H` `addHelp` with an empty or an XML text; the seven programs' own or
  random ones), a command line (its first word the program's name; made for the configuration half of the time) and
  `exists`/`retrieve` queries; `parsed` and the answers, or `EXIT` with the messages. Built by
  `tests/fs_io/piece9.rs`. `SKIP` where an XML help text is rendered (FreeSurfer's help renderer, `fsPrintHelp.cpp`,
  is not ported yet), `VARY` where the answer depends on the name index's order (libstdc++'s hash order: two names
  match) or on the time (`--all-info`). Seed 13, 2,352 cases: `reproduce` identical on 2,265, 0 different.
- Piece 10 (relay 19): fs.labels' text colour tables and lookups (`colortab.cpp`). `cra` (`CTABreadASCII2` with or
  without the duplicate-name check; `ctabDuplicates` set to -7 before and printed after), `crt`
  (`CTABreadASCIIttHeader`), `ctd` (`CTABreadDefault` with `FREESURFER_HOME`, `SUBJECTS_DIR`, `FS_DESIRED_BVEC_SPACE`
  set or unset: `N` or `x<hex>`), `cal` (`setRandomSeed`, then `CTABalloc`), `cun` (`CTABunique`), `ccr`
  (`CTABcountRepeats`), `cq` (a list of lookups: `v t e h r n a x y i f F g m d`, each answer after the function's
  status, outputs preset to -7), `cpw` (`CTABwriteFileASCII` and the file's bytes, `Gdiag` given), `cps`
  (`CTABprintASCII` to standard output), `cts` (`TissueTypeSchema` of a given table or of the default one), `cme`
  (`CTABmerge`). A table is given as `<version> <nentries> <idbase> <fname> <k>` and `k` entries `<index> <name> <r>
  <g> <b> <a> <tissue type> <count>`; printed as its fields, its non-empty entries (float colours as bits; tissue type
  and count left out for `CTABalloc`'s entries, memory contents in FreeSurfer) and its tissue-type table after `T`;
  `Gerror` last. Table files are built by `tests/fs_io/piece10.rs` (entry lines with every separator, sign, overflow
  and stray character; comments, CR LF, long lines, NUL bytes, `#ctTType` lines whole and broken, lines of vertical
  tabs and form feeds; the default table's first rows). `errno` is set to 0 after each case's files are made (making
  them leaves `EISDIR`). `SKIP` where FreeSurfer crashes or writes outside its tables (FS-413, FS-414's crashes and
  outside stores, FS-416, FS-417, FS-418), where the port refuses a size the machine decides (FS-420), or a name
  overflows `stricmp` (FS-11); `VARY` for FS-414's memory never written. Seed 13, 1,664 piece-10 cases: `reproduce`
  identical on 1,415, 0 different.
  Registration files (3.1-34): `rpr` (`regio_print_register` to standard output), `rwr` (`regio_write_register` and
  the file's bytes), `rrx` (`regio_read_mincxfm` with or without the file information), `rwx` (`regio_write_mincxfm`,
  `FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING` set, `Progname` `fsio`), `rrm` (`regio_read_registermat`); the
  matrices as `4` and 16 float bits. Seed 13, 710 such cases: identical in both modes.
- Piece 11 (relay 20): fs.labels' labels, control points, annotation tables and point sets. `lrd` (`LabelRead` with or
  without a subject; `SUBJECTS_DIR` given, unset or wrong; label files built by `tests/fs_io/piece11.rs` with every
  first-line, count and point-line form, and the subject's `talairach.xfm`), `lwr` (`LabelWrite` of a given label, then
  every file under `w` with its bytes), `lal` (`LabelAlloc`), `lre` (`LabelRealloc`), `lcp` (`LabelCopy`), `ldu`
  (`LabelRemoveDuplicates` with `Gdiag`), `lhv` (`LabelHasVertex`), `crd` (`MRIreadControlPoints` of control-point and
  `.label` files; count and `useRealRAS` preset to -7), `cwr` (`MRIwriteControlPoints`, the creation time fixed by
  `FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING`, the user's name shown as `U`), `cfp` (`MRIfillPoints` on a small
  volume given by its extent, type, voxel sizes, axes, centre and voxels; its voxels as FNV-1a 64), `atr` (the
  annotation table from files, `FREESURFER_HOME` and `annotation_table_file` given, then `R`/`N` reads and the
  lookups `i n a m` and printers `p c`), `ats` (`set_atable_from_ctable` of a piece-10 table, then the same), `pss`
  (an `fsPointSet` built, then `save`, `save_as_ctrlpoint`, `print`, `printCoords`, `writeCoords`,
  `writeCentroidTable`, `get`, `set`, `add`, `remove`, `clear`; the files under `w`). A label is printed as its fields,
  places (FNV-1a 64 beyond 2,000 characters), vertex indices and transforms. `SKIP` for FS-423, FS-424, FS-426,
  FS-427, FS-429, FS-430, FS-431 and FS-11. Seed 13, 2,678 piece-11 cases: `reproduce` identical on 2,594, 0
  different; seed 7, 8,034: identical on 7,783, 0 different.
- Piece 12 (relay 21): `mgi` (`mri_read` of generated GIFTI files, as `mrd` with the volume flag; the volume
  printed as piece 6's with its colour table), `mwr` (`MRIwrite` of one to three volumes given by extent, type,
  frames, geometry, repetition time, name suffix and voxels, with `FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING`
  and `SURFER_SIDEDOOR` set; every file under `w` printed, `.gii` files in any case with fs-surfio's `gii_normal`:
  the user name `U`, each payload Base64-decoded and inflated), `lps` (`loadfsPointSet`; the set's `vox2ras`, points),
  `hlp` (`outputHelpXml` of a text or NULL; the text printed and the status). The GIFTI files, point-set files and
  help texts are built by `tests/fs_io/piece12.rs`. `SKIP` for the writers not ported yet, FS-521, FS-255, the
  GIFTI reader's crashes, FS-434 and help texts that are not well formed; `VARY` for FS-214's address. Seed 7, 1,800
  `mgi`/`mwr`/`lps` cases: `reproduce` identical on 1,589, 0 different; FreeSurfer 8.2.0's 86 `.help.xml` files
  (`hlp x<hex of the file>`): identical; seed 13, 594 `hlp` cases: identical on 465, 0 different.
- Piece 13 (relay 22): `lcv` (`LabelToScannerRAS`, `LabelToSurfaceRAS`, `LabelToVoxel`, `LabelVoxelToSurfaceRAS`
  of a label given as piece 11's, a volume header as piece 11's `cfp`, into a new label, itself or a given label,
  optionally with a surface, `MRISalloc(0, 0)` with its volume geometry read as piece 2's; the result printed as
  piece 11's labels), `mwf` (`MRIwriteFrame` of piece 12's volumes; the status, `errno`, every file under `w` as
  `mwr`). The port's side is in larmorx-freesurfer-volume (its `tests/fs_io13/piece13.rs`, including fs.io's
  `cases.rs`; example `fs_io13_probe`): `check.py --package larmorx-freesurfer-volume --example fs_io13_probe`.
  `SKIP` for the writers not ported yet and FS-429. Seed 7, 1,000 cases: `reproduce` identical on 947, 0 different;
  seed 13, 3,000: 2,823 identical, 0 different. The recorded test `fs_io13_official` (seed 1's 1,200: `--seed 1
  --n 1200 --portable --light`).
- Piece 14 (track A relay 23): `mgw` (`mghWrite` with a chosen frame and an intent, or `MRIwrite` with b-values beside
  the volume, `FS_MGZIO_USEVOXELBUFWRITE` set or not) of a volume given with every field the MGH writer writes (`read_mri14`:
  extent, type, frames, voxels or none, geometry and RAS flag, TR, TE, TI, field of view, flip angle, field strength,
  degrees of freedom, the buffer's bytes, the transform's name, the phase-encoding direction, command lines, the first
  frame's label and threshold, the auto-align and original RAS-to-voxel matrices, a GCA morph's fields, a piece-10
  colour table, b-values); printed: the status, `errno`, the volume's intent, version and voxels after the call, every
  file under `w`, and one case in two the file read back with `mghRead` (piece 6's printing). Every written file whose
  bytes start a gzip stream is printed inflated (`gz:` and the stream's bytes: zlib 1.2.11's compressed bytes here,
  zlib-rs's in the port), in pieces 12, 13 and 14 alike. After the write `fsio` calls `fflush(NULL)`, so a file
  FreeSurfer leaves open (FS-439) shows what the program's end would write. `SKIP` for FS-58, FS-441, FS-444, FS-445,
  FS-446 and the read back of files whose header does not match their data (piece 6's rules); `VARY` for FS-49,
  FS-167, FS-421. Seed 7, 588 `mgw` cases: `reproduce` identical on 495, 0 different; seed 13, 10,294 cases of `mgw`,
  `mwr`, `mgr`, `mrd`, `mrh`, `mri`, `mgi`: identical on 8,056, 0 different. Since relay 23 `mgi` prints the GIFTI
  reader's colour-table entries without their tissue type and count (memory contents in FreeSurfer). NIfTI (`niiWrite`) through
  `MRIwrite` with `.nii`, `.nii.gz`, `.NII` names, the ico7 shape and 32,768 rows, axes permuted with signs: seed 13,
  3,920 `mgw`/`mwr` cases: identical on 3,603, 0 different. Since relay 24 `mgw`'s `how` 2 calls
  `MRIwriteType(name, NIFTI1_FILE, intent)` (`nifti1Write`: the `.hdr`/`.img` pair) with the names `w/o.img`,
  `w/o.hdr`, `w/o`, `w/O.IMG`, `w/a.b.img.gz`, `w/.hdr`, `w/no/o.img`: seed 13, 1,470 `mgw` cases (195 pairs):
  identical on 1,322, 0 different.
- Piece 15 (track A relay 25): `nrd` and `nrh` (`mri_read` with voxels and `MRIreadHeader`, as piece 6's `mrd` and
  `mrh`, after a `Gdiag_no`: `niiPrintHdr` above 0) of NIfTI files built by `tests/fs_io/piece15.rs`: headers field by
  field (both byte orders, every data type scaled or not, extents past `dim[0]`, `glmin` columns, the ico7 shapes,
  units, slice codes, forms with NaN quaternions, odd voxel offsets, texts without NUL bytes), extensions (none,
  another program's, odd codes, FreeSurfer's with random tags, the file ending at the extender), voxels cut or
  doubled; and files the port's `niiWrite` wrote from piece 14's volumes, then changed; `.nii`, `.nii.gz`, NIfTI-1
  pairs by `.hdr` names and stems. Piece 6's environment bits 4 (`TAG_RAS_XFORM_DEBUG`) and 8
  (`VOL_GEOM_THRESH=0.25`). Since relay 25 piece 14's read back uses the writer's reader (`mghRead` after
  `mghWrite`, `mri_read` after `MRIwrite`, `mri_read` with `NIFTI1_FILE` after the pair writer). `SKIP` for FS-644
  (FreeSurfer crashes) and `.img` names (`analyzeRead`, not ported); `VARY` for FS-641 and FS-642 (memory). Seed 13,
  5,769 `nrd`/`nrh`/`mgw` cases: `reproduce` identical on 5,323, 0 different; seed 7, 8,075 with piece 6's readers:
  6,919 identical, 0 different.
- Piece 16 (track A relay 26): `ard` and `arh` (`mri_read` with voxels and `MRIreadHeader`, as piece 6's `mrd` and
  `mrh`, after a `Gdiag_no`, `N_Zero_Pad_Input` and `SPM_START_FRAME`, `N` for unset; piece 6's environment bits 16
  `ATROPHY_SIMULATOR` and 32 `FS_ANALYZE_NO_RESCALE`) of ANALYZE 7.5 pairs and SPM series built by
  `tests/fs_io/piece16.rs` field by field (both byte orders, `sizeof_hdr` 0, 349 or 540 with big-endian fields, every
  data type taken and some refused, extents -1 to 4, odd voxel sizes, offsets, scale factors and orientation codes,
  voxel files cut or longer), `.mat` files (MATLAB version 4 matrices of 4 x 4 and other shapes, piece 5's files),
  NIfTI-1 headers in the `.hdr` (a pair, a single file, a series of pairs, a `.nii` beside the `.img`) and missing
  files; `awr` (piece 14's `mgw` after a `Gdiag_no`, `N_Zero_Pad_Output` and the read back's `N_Zero_Pad_Input`, with
  `how` 3 `MRIwriteType(MRI_ANALYZE_FILE)` and 4 `MRIwriteType(MRI_ANALYZE4D_FILE)`; `N_Zero_Pad_Output` printed after
  the write; the read back with the writer's type). `SKIP` for FS-646, FS-648, FS-650, FS-651 (FreeSurfer crashes or
  aborts), piece 5's classes for the `.mat` reader, piece 14's for the writers (FS-58, FS-53); `VARY` for FS-645 and
  `DIAG_SHOW`'s addresses. Seed 7, 840 piece-16 cases: `reproduce` identical on 758, 0 different; seed 13, 7,569 cases
  with pieces 6, 14 and 15's readers and writers: 6,692 identical, 0 different. Since relay 26 piece 15's `.img` names
  reach `analyzeRead` (compared).
- Piece 17 (track A relay 27): COR folders and bshort/bfloat volumes. `vrd` and `vrh` (`mri_read` with voxels and
  `MRIreadHeader`, as piece 6's `mrd` and `mrh`, the type -1, 0, 8, 9 or 23) of COR folders (`COR-.info` headers line
  by line, a field missing, without its number or given twice, short and long flip lines, direction cosines,
  Talairach transforms beside the slices, in `../transforms` or missing; slices cut or missing) and bvolumes
  (slices and `.hdr` headers in both byte orders, whole or broken; `.bhdr` geometry files of every line form, a final
  line without a newline, a NUL-started line, a folder in its place) built by `tests/fs_io/piece17.rs`; `vwr`
  (piece 14's `mgw` after a subject name, `SUBJECTS_DIR` and `BFILE_LITTLE_ENDIAN`, `how` 10 + the type:
  `MRIwriteType` as COR 0, bshort 8, bfloat 9 or bhdr 23, the read back with that type). `SKIP` for FS-661, FS-665,
  FS-669, FS-671, FS-672 and FS-660's crash; `VARY` for FS-657, FS-662 and FS-658's memory contents. Seed 13, 2,181
  piece-17 cases: `reproduce` identical on 1,852, 0 different.
- Piece 18 (track A relay 27): GDF and Varian SDT volumes. `xrd` and `xrh` (piece 6's `mrd` and `mrh` after the GDF
  crop flag, `mriio_set_gdf_crop_flag`) of GDF headers (every field, missing or without its value, units,
  orientations, axes, offsets, crop boxes, a bare `DATA_TYPE`) with their slice files (plain or zero-padded numbers,
  cut, missing), and SDT volumes (`.spr` headers of every line form, a last line without a newline, a folder in its
  place, a folder name with a `.`; voxels of the four types) built by `tests/fs_io/piece18.rs`; GDF writes through
  piece 17's `vwr`, whose prefix ends with the GDF image stem (`N`: none). `SKIP` for FS-674, `VARY` for FS-676 and
  FS-677's memory contents. Seed 13, 1,428 piece-18 cases: `reproduce` identical on 1,300, 0 different.
- Piece 19 (track A relay 28): GE Genesis and GE Signa LX series. `grd` and `grh` (piece 6's `mrd` and `mrh`,
  the type -1, 4 or 5, piece 6's environment bits 64 `GE_ODD`, 128 `GE_EVEN`, 256 `KILLIANY_SWAP`):
  FreeSurfer crashes once the series is found (FS-680; the result `CRASH 11` after its lines, which
  `reproduce` prints before its status 139, shown as `CRASH 11`). `gfd` and `gfh` (voxels, header):
  `genesisReadFixed` and `gelxReadFixed` (type 4 or 5), FreeSurfer's two functions compiled from the tag
  with FS-680's line corrected and nothing else changed (`build.sh` generates `ge_fixed.cpp` from the
  unit oracle's `mriio.cpp`: its include block without `_MRIIO_SRC`, the two functions renamed, their
  `__FUNCTION__` spelled as the originals, `#line` keeping `__LINE__`; compiled with `mriio.cpp`'s own
  command: its object code is the official one's but for that line), against the port's
  `genesis_read_as_patched` and `gelx_read_as_patched`. The series built by `tests/fs_io/piece19.rs`:
  `I.<nnn>`, `<stem><n>.MR`, `<stem><nnn>.MR` and `e<n>s<n>i<n>` files, headers field by field, cut,
  folders and gaps. `SKIP` for FS-682 and files taken for DICOM; `VARY` for FS-49, FS-167's memory
  contents and FS-685. Seed 7, 2,032 piece-19 cases: `reproduce` identical on 1,892, 0 different.
  `build.sh` must run with a clean `PATH` (no other toolchain's `ld`): `PATH=/usr/bin:/bin`.
- Piece 20 (track A relay 28): GE Signa and GE XIMG series. `srd` and `srh` (piece 6's `mrd` and `mrh`, the
  type -1, 14 or 19, the environment bits 64, 128, 256) of Signa series built by `tests/fs_io/piece20.rs` (a
  14,336-byte header of 16-bit integers and Data General floats: extents, sizes, timing, image counts,
  echoes, plane types; slices `I.001` ... beside it, cut or missing, a header file by another name) and
  XIMG series (Genesis files with XIMG's offsets). `SKIP` for FS-686's writes past the slice table and
  FS-682. Seed 13, 1,016 piece-20 cases: `reproduce` identical on 994, 0 different.
- Piece 21 (track A relay 29): old Siemens `.ima` series. `imd` and `imh` (piece 6's `mrd` and `mrh`, the type
  -1 or 6) of `.ima` series built by `tests/fs_io/piece21.rs` (a complete 6,144-byte header followed by the
  voxels, every field FreeSurfer reads at its fixed big-endian offset, with its sibling files
  `<study>-<series>-<n>.ima`; structural and mosaic series, scouts, bad slice directions and matrix sizes,
  non-divisible counts, short headers, unparsable names). `SKIP` for FS-688 (FreeSurfer aborts on a short
  header) and FS-692 (it writes past a transposed raw volume); `VARY` for FS-689 (geometry read past the
  header). Seeds 7, 13, 21, 99 (150 cases each): `reproduce` identical on every comparable case, 0 different.
- Piece 22 (track A relay 30): AFNI datasets, curvature files and annotations read as volumes, the AFNI and
  NRRD writers. `afd` and `afh` (piece 6's `mrd` and `mrh`, the type -1 or 7) of `.HEAD`/`.BRIK` pairs built by
  `tests/fs_io/piece22.rs` attribute by attribute (every attribute FreeSurfer reads, AFNI's spacing or none, CR
  LF lines, unknown attributes, AFNI's order or shuffled, then one fault: an attribute missing or of another
  type, too few or too many numbers, a bad token, a negative, zero or bare count, a string without its `'` or
  `~`, long strings, a count before any type line, an unknown type, a last line without a newline, orientations
  out of range or degenerate, other byte orders and brick types, frames of mixed factors), BRIKs right, cut,
  longer, missing or a folder, and frame lists; `cud` and `cuh` (the type -1 or 25) of curvature files (whole,
  cut, old-format, values per vertex 0 to 3, NaN values, a folder); `and` and `anh` (the type -1 or 33) of
  annotations (vertex numbers in and out of range, colour tables of both versions, another tag, none, cut);
  `kwr` (mapped to piece 17's `vwr`, `how` 17 for AFNI or 36 for NRRD). `SKIP` for FS-693, FS-697, FS-709,
  FS-710, FS-712, FS-715, FS-716, FS-53 (and FS-672, FS-717 in every piece-6 command); `VARY` for FS-695,
  FS-696's memory contents, FS-701, FS-711, FS-713, FS-714. Seed 7, 1,099 piece-22 cases; seeds 13, 21, 99,
  2,200 each: `reproduce` identical on every comparable case, 0 different.
- Piece 23 (track A relay 31): image files and ITK warps. `ixd` and `ixh` (piece 6's `mrd` and `mrh`, the type
  -1 or 21) of SGI images built by `tests/fs_io/piece23.rs` (both byte orders, uncompressed and run-length,
  1- and 2-byte pixels, 0 to 4 planes, 1 to 3 dimensions and wrong ones, rows of 16,384 to 40,000 2-byte
  pixels; one fault: a wrong magic number, an unknown storage type or pixel size, a cut header, table or row,
  run-length lengths of -1, 4,000 or 65,536, rows without their final 0 or past the width), piece 5's MATLAB
  files, HIPS names (other extensions, `@<image type>` names, a folder), PGM, PPM, PBM, TIFF and JPEG names,
  missing files, `#` frames; `ixw` (piece 17's `vwr`: `how` 31, `MRIwriteType` as an image, or 1, `MRIwrite`
  by the name; 41, an ITK warp) of volumes of every type and shape onto SGI, MATLAB, PGM, PPM, PBM, HIPS,
  TIFF, JPEG, `#` and folder names and plain or compressed NIfTI names, the SGI images read back. FreeSurfer's
  side (`fsio.cpp`) maps the three to `mrd`, `mrh` and `vwr`, and zeroes an SGI file's descriptor and address
  bytes (108 to 111, 144 to 151; FS-722) before hashing it, as the port's listing does. `SKIP` for FS-719,
  FS-724, FS-726, FS-729, fs.volume's FS-290, FS-58, FS-465, piece 5's rules and the codecs not ported (TIFF,
  JPEG); `VARY` for FS-720 (FreeSurfer's allocator aborts after it, as the heap lies), FS-727, piece 5's
  FS-245 and `MatReadHeader`'s addresses. Seeds 7, 13 and 21 (690 piece-23 cases each): `reproduce` identical
  on every comparable case (1,379), 0 different.
- Piece 24 (track A relay 32): NRRD volumes. `nnd` and `nnh` (piece 6's `mrd` and `mrh`, the type -1 or 26, or
  `@nrrd`) of NRRD files built by `tests/fs_io/piece24.rs` field by field: attached and detached (the data file
  beside the header, in a sub-folder; missing, a folder, cut), the raw, ASCII and hex encodings in both byte
  orders, every sample type, two to five axes, the spaces (RAS, LAS, LPS, scanner, right- and left-handed, with
  time, a bare space dimension, none), space directions diagonal, flipped, oblique, of length 0 or `none`, with
  and without an origin, kinds, key/value pairs, comments, a content line, a wrong magic; samples past the range
  of FreeSurfer's types. FreeSurfer's side maps the two to `mrd` and `mrh`. `SKIP` for NrrdIO's undefined paths
  (FS-761, FS-762, FS-765 to FS-768, FS-771) and FS-739. Seeds 7, 13 and 21 (908 piece-24 cases each): `reproduce`
  identical on every case (2,724), 0 different.
- Piece 25 (track A relay 33): MINC 1 volumes. `mcd` and `mch` (piece 6's `mrd` and `mrh`, the type -1 or 1, names
  `.mnc`, `.MNC`, `@minc`, `.mnc.gz`, or a `.bin` file found by its `CDF` magic) of netCDF classic files built by
  `tests/fs_io/piece25.rs`: an `image` of every type and sign over the spatial dimensions in any order, with or
  without `time` (the record dimension or not), fewer or more dimensions (five), steps, starts and direction
  cosines, valid ranges, `image-max`/`image-min` per volume, slice or slice and frame, `Gdiag` 0x10000040; and
  faults (no file, a folder, garbage, not netCDF, no image, cut). FreeSurfer's side maps the two to `mrd` and
  `mrh`. `SKIP` under `reproduce` for FS-745 (five dimensions: names past mincRead's array) and the library's
  memory-contents defects (track C's list). Seeds 7 (298 piece-25 cases), 13 and 21 (894 each): `reproduce`
  identical on every compared case (1,815), 0 different; `fix` differs only with notices.
- Piece 26 (track A relay 34): MINC 1 volumes written. `mcw` (piece 17's `vwr`: `how` 11, `MRIwriteType` as type 1,
  or 1, `MRIwrite` of a `.mnc` name) of volumes built by `tests/fs_io/piece26.rs`: bytes, 16- and 32-bit integers,
  longs, floats (and unsigned 16-bit, RGB, complex and tensor volumes, refused), one to three frames or none, with
  voxels or header-only; voxel sizes ordinary, negative, 0, tiny, huge; direction cosines coronal, permuted, oblique,
  neither unit nor orthogonal, of length 0, with a NaN or an infinity; centres; the good-RAS flag 1, 0, -1; values
  constant, small, or at the types' edges (integers past 2^24 and at the 32-bit limits, longs past 32 bits, NaNs,
  infinities, subnormals, -0); `.mnc`, `.MNC`, `.mnc.gz`, bare names, a blank, a sub-folder, an older file, a
  missing folder, under a file, a folder; the file read back now and then (piece 25's reader). FreeSurfer's side maps
  `mcw` to `vwr`. `SKIP` for FS-58 and the library's undefined writes (FS-781, FS-789, FS-798 to FS-801), and the
  read back's piece-25 list under `reproduce`. Seeds 7, 13 and 21 (888 piece-26 cases each): `reproduce` identical on
  every compared case (2,353), 0 different, 311 skipped; `fix` differs only with notices (FS-746 to FS-748, FS-797,
  the reader's FS-744, FS-01).
- Piece 27 (track A relay 35): GCA atlases read as volumes. `gcd` and `gch` (piece 6's `mrd` and `mrh`: type -1 or
  22, `.gca` names, `.gcz` names of type 22, `@gca`) of atlas files built by `tests/fs_io/piece27.rs` as `GCAwrite`
  lays them out: versions 5, 4, 3, 2, 1, 0.5 and refused ones (4.5, 6, -1, NaN); spacings ordinary, fractional,
  equal, inverted, 0, negative, NaN over training extents of 0 to 6 voxels (grids stored and computed agreeing or
  not), now and then a stored node size one larger; 0 to 3 inputs, -1, 101, 109, 110, 50,000, 70,000; flags 0, 1,
  0x10; classes, labels, means, covariances, neighbour lists and priors with NaN, infinite, subnormal values and
  ties; at most one anomaly per file (a count or label past 16 bits or negative); the tagged section (type, MR
  parameters, a binary colour table, the geometry, unknown tags, junk before it); frames none, `#0` to `#3`, `#0:2`;
  faults (cut, missing, a folder, not an atlas, empty, `.gcz`). FreeSurfer's side maps `gcd`/`gch` to `mrd`/`mrh`.
  `SKIP` for FS-750, FS-755 to FS-759 and FS-167 under `reproduce`. Seeds 7, 13 and 21 (1,750 piece-27 cases each):
  `reproduce` identical on every compared case (4,619), 0 different, 631 skipped; `fix` differs only with notices
  (FS-01, FS-17, FS-749, FS-751, FS-753, FS-754). FreeSurfer 8.2.0's own atlases against the official `mri_convert`:
  `crates-freesurfer/larmorx-freesurfer-gca/examples/gca_volume.rs` (findings Part 29).
- Piece 28 (track A relay 36): `MRIread` and `MRIreadEx`. `mrr` (`MRIread(name, NULL)`, now and then twice in one
  process: the NaN line is printed once per process) and `mrx` (`MRIreadEx`, frames -1, 0, 1, 2, 5) of small MGH
  files (`tests/fs_io/piece28.rs`: bytes, ints, shorts, floats with no, one, some in one column of x, or many
  non-finite voxels), `FS_LEAVE_NANS` set or not, wildcard names (two matches, one, none), `#` frame lists, missing
  files. `MRIread` runs FreeSurfer's licence check: `fsio` sets `FREESURFER_HOME` to a folder that does not exist
  and `FS_LICENSE` to `/usr/local/freesurfer/license.txt` unless the environment names one (the machine's licence
  file is needed). Seeds 7, 13 and 21 (286, 862, 862 cases): `reproduce` identical on all 2,010; `fix` differs only
  with notices (FS-01, FS-841).
- Piece 29 (track A relay 36): `cnf` (`mriConformed`, `MRIfindMinSize`, `MRIfindRightSize` of one geometry) and
  `acl` (`MRIaddCommandLine` 0 to 1,001 times). `SKIP` for FS-842 (the 1,001st line). Seeds 7, 13 and 21 (850 cases
  each): `reproduce` identical on all 2,368 compared, 182 skipped; `fix` differs only with notices (FS-12, FS-17).
- Piece 30 (track A relay 37): `reo` (`MRIreorder` of a volume the case makes, into `NULL`, a given volume with
  voxels or a header without them), `sxl` (`is_sxa_volume`, `ld_sxadat_from_stem` or `ld_sxadat`,
  `sxa_framepower`), `sxw` (`sv_sxadat_by_stem` or `sv_sxadat` of a header read; the file after `fflush(NULL)`) and
  `lro` (`LabelRemoveOverlap`). `SKIP` for FS-843 (FreeSurfer crashes), FS-844 and FS-58, FS-845 where the port
  refuses, FS-848, FS-847 where the port refuses, FS-849. Seeds 7, 13 and 21 (1,100 cases each): `reproduce`
  identical on all 2,880 compared, 420 skipped; `fix` differs only with notices (FS-01, FS-847).
- Piece 31 (track A relay 38): GCA morphs read as volumes. `m3d` and `m3h` (piece 6's `mrd` and `mrh`: type -1 or
  29, `.m3z` and `.m3d` names, `.dat@m3z`, and MGH warp volumes named `@m3z`) of morph files built by
  `tests/fs_io/piece31.rs` as `GCAMwrite` lays them out: versions 1.0, 2.0, 0.999, NaN; grids of 1 to 5 nodes a side,
  0, negative sizes, 2,000 x 2,000 x 1,000 or 2,000 (FS-851); spacings 1, 2, 3, 0, -2, 1,291 (FS-853), -2,000; nodes
  displaced (now and then mirrored: negative volumes), with invalid positions, NaN, infinite, subnormal values; tags
  in any order (labels, geometries, type, affine, unknown tags), a tag 0 or the file's end; `FS_SKIP_TAGS`, `SHOW_NEG`
  (the environment bit 512, both sides); frames none, 0 to 24, 7 to 9 (through the inverse: a small valid image), 11,
  12, 25; faults (cut, missing, a folder, not a morph, empty, damaged compressed data). `fsio` sets `FREESURFER_HOME`
  and `FS_LICENSE` as for `mrr` (a warp volume is read with `MRIread`). `SKIP` for FS-851, FS-855 and FS-854 by
  default; `VARY` for FS-167 and FS-854 under `reproduce`. Seeds 7, 13 and 21 (816 piece-31 cases each): `reproduce`
  identical on every compared case (592, 584, 596), 0 different; `fix` differs only with notices. The recorded heads'
  `talairach.m3z` through `mrd` with absolute names (frames none, 0, 3-6, 13-24): 108 of 108 identical (findings
  Part 33).
- Piece 32 (track A relay 39): GCA morphs written, and transforms. `m3w` (piece 17's `vwr`: `MRIwrite` of `.m3z`,
  `.m3d`, `@m3z` names, `MRIwriteType(..., MGH_MORPH)` of `.mgz`, `.mgh`, `.nii`, `.nii.gz`, `.m3z`, `.img` and
  extension-less names) of three-frame volumes (one, two or four now and then) of float displacements (NaN, infinite,
  subnormal now and then), bytes, shorts or ints, the files inflated and half the time read back with `mri_read`;
  `gcw` (`GCAMread` of piece 31's morphs and warp volumes, then `GCAMwrite` under a morph or warp name in each of the
  four warp formats: `mri_convert`'s path for a morph); `trs` (`TransformRead` of `.lta` files of types 0, 1, 14 and
  11 with one, two or no transforms, MNI `.xfm`, `register.dat`, `identity.nofile`, piece 31's morphs, missing files;
  `TransformInvert` not, without a volume or with a header of the source geometry; then up to six queries: `s`, `r`,
  `R` (`TransformSample`, `...Real`, `...Real2`), `i`, `f`, `v` (`TransformSampleInverse`, `...Float`, `...Voxel`), `d`
  (`TransformSampleDirection`), `a` (`TransformSourceVoxelToAtlas`), `g` (the two geometries), `w`
  (`TransformSwapInverse`), `m` (the geometry setters); `TransformFree`). `fsio` sets `FREESURFER_HOME` and `FS_LICENSE`
  as for `mrr`. Built by `tests/fs_io/piece32.rs`. `SKIP` for FS-851, FS-855, FS-857 to FS-861 and FS-58; `VARY` for
  FS-167, FS-49 and FS-53. Seeds 7 and 13 (1,200 piece-32 cases each): `reproduce` identical on every compared case
  (958, 945), 0 different. The six recorded heads' `talairach.m3z` through `gcw` (`.m3z`, `.mgz` in formats 0 and 3,
  `.nii.gz`, `.nii`): 30 of 30 identical in both modes (`heads_gcw.py <worktree> <folder>` inside `boxed.sh`:
  the case lines are `gcw 0 0 <head> - <out> <format>`); their `.m3d` outputs pass `fsio`'s 64 MiB file limit (`SIGXFSZ`). Since relay 39
  piece 23 writes real JPEG files (track C's `larmorx_io::jpeg::cases`, now and then damaged) for its `.jpg` and
  `.jpeg` names: seeds 7 and 13, 1,200 image cases each, identical on every compared case.
- Since relay 40 piece 23 writes real TIFF files for its `.tif`, `.tiff`, `.svs` names (track C's
  `larmorx_io::tiff::cases::make`, one to three pages, now and then damaged; kept only when libtiff reads them alike
  with 768 MiB and 16 GiB and their images stay under 256 MiB: `fsio` runs with 1 GiB), frames up to `#0:7`, `Gdiag`
  0x10000000 now and then and the environment bit 1024 (`FS_TIFF_DEBUG`, compared apart: its lines print heap
  addresses; `fsio` REBUILT); writes of `.tif`/`.tiff` names read back. `SKIP` for FS-863, FS-865, FS-871, FS-873 and
  FS-405; `VARY` for FS-867 (memory contents: measured, see `docs/findings/freesurfer-io.md` Part 35) and libtiff's
  memory-dependent defects (track C's fs-tiff list). The port's example runs its cases in a short temporary folder
  (libtiff cuts file names to 100 bytes in some messages). Seeds 7 and 13 (1,200 piece-23 cases each): `reproduce`
  identical on every compared case (877, 867), 0 different. `tiff_hand_cases.py`: 16 hand-made files for the
  measurements of Part 35 (`python3 -P tiff_hand_cases.py > hand.txt`, then `fsio hand.txt` and `fs_io_probe run
  hand.txt reproduce`, each inside `boxed.sh`).
- Piece 32 since relay 41: `trs` draws 0 to 2 more queries per case from a generator seeded by the case's text (the
  earlier cases of every seed keep their stream): `I` (`TransformApplyInverseType`, or `TransformApplyInverse` for
  interpolation -1), `V` (`TransformVox2Ras`), `X` (`TransformRas2Vox`), `O` (`TransformCompose` into a new transform
  or into itself), the transform printed after `V`, `X`, `O` (`ptrans`). `SKIP` also for FS-928 and track C's FS-504
  and FS-957. Seeds 7, 13 and 21 (about 400 `trs` cases each): `reproduce` identical on every compared case (238, 248,
  244), 0 different (`fsio` REBUILT). `gcw_nifti_difference.txt`: one `gcw` case (a NIfTI warp written from a warp
  volume without geometries) whose written file `fsio` makes from memory contents after other cases (identical to
  the port's when run alone; findings Part 37): `fsio gcw_nifti_difference.txt`, the same after 4,376 cases of the
  recorded set, and `fs_io_probe run gcw_nifti_difference.txt reproduce`, each inside `boxed.sh`. Relay 42 found the
  read (findings Part 38): the warp volume's morph geometries' validity and sizes, never set without their tags; the
  case now notes FS-855 (`SKIP` in piece 32) and FS-929 (`VARY` in every piece: a warp volume without those
  geometries written).
- Piece 32 since relay 43: the `A`, `D` and `I` queries of morphs are compared (a morph's resamplings: `GCAMmorphToAtlas`,
  its density form, `GCAMmorphFromAtlas`); `trs` draws 0 to 2 more queries from a third case-seeded generator: `K`
  (`TransformConcat` of the case's transform with itself read again, an identity on its source or destination
  geometry before or after it, or a copy whose image is its atlas) and `P` (`TransformInvertReplace` without a volume or
  with a header of the source or destination geometry), printed by `ptrans43` (a morph's nodes, inverse and full
  geometries, name buffers hashed whole). Cases past `fsio`'s limits are not run on the port's side (`fs_io_probe: a
  morph resampling past fsio's limits, not run`, `SKIP`): an inverse of an image of more than 2^20 voxels without one,
  a sinc sample of a grid of more than 2^20 voxels, a composition or inverse of more than 2^20 nodes. `SKIP` for
  FS-933 to FS-936, `VARY` for FS-931. Seeds 7, 13 and 21 (about 390 `trs` cases each): `reproduce` identical on every
  compared case (258, 271, 267), 0 different; `fix` differs only with notices. `fsio` REBUILT (old binary
  `<scratch>/A/rl43/fsio.before-rl43`).
- Relay 42 (FS-167 at mghRead's readers, findings Part 38): `mgf` (piece 6's `mgr`, then every frame's fields; hand
  cases only, not drawn by the generator) and `mgh_slot_cases.py` (21 hand-made `.mgh`/`.mgz` files cut inside
  mghRead's header, tags 10, 12, 13 and 42: `reproduce` identical on every case of the read slots, `fix` different;
  `python3 -P mgh_slot_cases.py` inside `boxed.sh`). `fsio` REBUILT for `mgf`.
- Piece 33 (track A relay 41): stacked autoencoders read as volumes. `aed` and `aeh` (piece 6's `mrd` and `mrh`: type
  -1 or 30, `.sae`, `.ae`, `.csae`, `.SAE`, `.dat@sae` names) of autoencoder files built by `tests/fs_io/piece33.rs` as
  FreeSurfer's training programs write them: the header line (windows of one to seven voxels a side, one voxel now and
  then: the reader's check run and dumped; negative or past 32 bits, FS-879; 0 to 3 levels; scales ordinary, 0, NaN,
  infinite, huge; the focused and 2-D types; 0 to 5 layers; numbers missing, FS-877), the geometry block (valid or
  not, cut short, small 2-D extents, the training volume's), per layer its seven matrices (real, complex, an unknown
  type; the window's inputs, fewer: FS-880, FS-925, more; vectors of other sizes; special weights in a sixth of the
  files) and its kernel size; frames none, `#0` to `#3`, `#5` (a later layer: FS-921, FS-927; past the count: the
  program's end); faults (cut, missing, a folder, empty, not an autoencoder). The environment bit 2048 sets
  `FREESURFER_SEED` to 4711 on both sides (`fsio` REBUILT). The port's side sets the process name `fsio` (printed by
  `randomNumber` without a seed). `SKIP` for FS-878, FS-922, FS-923, FS-924, FS-926, FS-927, FS-53 and FS-13; `VARY`
  for FS-877, FS-925, FS-49 and the clock's random weights printed by the check (FS-04 under `reproduce`). Seeds 7, 13
  and 21 (about 790 piece-33 cases each, `subset.py ... aed,aeh`): `reproduce` identical on every compared case (423,
  435, 442), 0 different; `fix` differs only with notices.
- Piece 30 since relay 44: `ro4` (`MRIreorder4` of a source made as `reo`'s, every voxel type, the value-less ones
  now and then; the order every permutation of 1 to 4, now and then a value repeated (FS-938) or outside 1 to 4
  (FS-937: `SKIP`)). `fsio` REBUILT. Seeds 7 and 13 (`subset.py ... ro4,reo`): `reproduce` identical on every compared
  case (362 and 370 `ro4`), 0 different; `fix` differs only with notices.
- `pictures.py` (relay 87): JPEG, SVS and MATLAB files given to `mri_convert` by name and with each `-it` of a picture, plainly and with
  `-odt float`: 156 calls, `reproduce` FreeSurfer's in all; by default a colour picture's numbers are Pillow's (FS-1199).
- `reorder_triples.py` (relay 37): dimension numbers that pass `MRIreorder`'s check only through 32-bit overflow
  (FS-843; `python3 -P reorder_triples.py [count]`); official `mri_convert -r <a> <b> <c>` with them ends with a
  segmentation fault (status 139).
- `subset.py` (relay 36): the probe on a subset of its kinds (`subset.py <worktree> <seed> <n> <kind,...>`, inside
  `boxed.sh`): the official and the port's lines of those kinds, a JSON summary and the first differing cases.
- `frames_probe.py` (relay 36): MGH files of one voxel per frame with 2,000,000 to 449,657,401 frames, a command run
  on each, its exit status, peak memory and last lines (FS-760: `boxed.sh 12 python3 frames_probe.py <dir>
  <mri_info>`, with FreeSurfer 8.2.0's `mri_info` or fs.io's example `read_volume`).
- `nrrd_itk_geometry.py` (relay 32): the default's NRRD geometry (FS-736 to FS-738) against ITK 5.4.5's NRRD
  reader (ANTs 2.6.5's `PrintHeader`, through the oracle-output cache): 400 seeded files, the voxel-to-RAS
  matrices compared: `python -P validation/probes/fs-io/nrrd_itk_geometry.py --seed 1 --n 400` (prints
  `PASS` when the default agrees with ITK on every file; 2026-11-15: 400 of 400, FreeSurfer's reading 42).
  ITK's own LAS conversion is taken back (findings Part 26).
- `sscanf_empty.c` (relay 27): glibc's `sscanf` of an empty or blank text gives `EOF` with `errno` 0 (the end rule
  of `larmorx_freesurfer_core::cscan`; FS-658's short flip lines).
- `nifti1_long_names.py` (relay 24): nine `mgw` cases of the pair writer under names of 1,019 to 1,027 bytes in four
  nested folders (FS-451: the names cut to 1,023 bytes with FreeSurfer's two messages, one file for both from a stem
  of 1,022 bytes, the C library's overflow abort from a name of 1,024 bytes), compared in both modes:
  `python -P validation/probes/fs-io/nifti1_long_names.py` (Linux; prints `PASS` when `reproduce` is identical on
  every case and `fix` differs only with FS-451).
- `fs49_slot_cases.py` (relay 25 of track A): 16 hand-made `tr` and `ctr` cases where the file cuts a number
  read right after another (FS-49: `TAGreadStart`'s tag-30 length, the binary colour tables' runs of numbers on
  C streams), and after an allocation, a name or a print (memory contents), compared with `reproduce`:
  `python -P validation/probes/fs-io/fs49_slot_cases.py` (prints `PASS` when every line is identical or marked
  `SKIP`/`VARY` by the port; 13 identical, 3 memory contents, 2026-11-14). Relay 26 added four `ztr` cases
  (FS-167: `znzTAGreadStart`'s tag-30 length and 64-bit length, plain and compressed) and the znzlib colour table
  is compared: 20 cases, 17 identical, 3 memory contents. Since relay 26 lines whose FS-167 notices end "as in
  FreeSurfer" are compared in every piece (pieces 2, 6, 14).
- `matfile_scipy.py`: 400 matrices written by SciPy's `savemat` (version 4; version 5 plain and
  compressed; doubles, singles, signed and unsigned 8- to 32-bit integers, complex) read by the port's
  `MatlabRead`: the default (`fix`) must read each as SciPy wrote it; FreeSurfer's reading
  (`reproduce`) is counted per format.
- `scanf_lf.c`: glibc's `sscanf("%lf")` as a black box (bits, `errno`, bytes read), the measurements
  behind `larmorx-freesurfer-core::cscan`'s `%lf` test.

Run (inside a memory box; the port and FreeSurfer run on generated inputs):

    validation/probes/fs-io/build.sh <workspace>
    scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-io/check.py --seed 1 --n 1100
    scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-io/check.py --seed 1 --n 4800 --portable
    scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-io/check.py --seed 1 --n 4800 --portable --light
    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-io/check.py --seed 7 --n 86000
    scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-io/matfile_scipy.py

The light run's hash (`official_sha256_skip` with `--light`: the portable cases without the six that
take seconds in a debug build, `cases::HEAVY_SEED1`, measured by `tests/fs_io_heavy.rs`) is
`tests/fs_io_official.rs`'s, checked on every platform; the portable run keeps the six. Results (2026-11-13): `docs/findings/freesurfer-io.md`.
- Piece 34 (track A relay 45): `gro` (`MRIreadGeRoi(name, n_slices)`, `mri_convert --roi`) of a series made in the
  fixture's folder `w` by `tests/fs_io/piece34.rs`: names in seven forms, the named file a slice, a file of its own
  (cut before its width or height now and then: FS-944), a name whose digits run on, a missing file, a folder, a name
  without three digits; extents 0 to 5, 0, -1, long rows, 65,536 x 65,536 (FS-947); 0 to 5 slices, 12, or 1,002 (the
  slices 1,000 and 1,001: four-digit names); slices present or not, offsets in the header, 0, past the end,
  negative, rows whole or cut, files cut before or inside their offset (FS-945, FS-946). `SKIP` for FS-944, FS-945,
  FS-947 and for volumes (or, with a negative extent, slice buffers) past `fsio`'s 1 GiB (not run on the port's side).
  `fsio` REBUILT (old binary `<scratch>/A/rl45/fsio.before-rl45`). Seeds 7, 13 and 21 (389 `gro` cases each,
  `subset.py ... gro`): `reproduce` identical on every compared case (296, 302, 294), 0 different; `fix` differs only
  with notices (FS-01's byte, FS-946).
- Relay 71 of track A (FS-1485, findings Part 46): `mgh_frame_tail_cases.py` (30 hand-made `.mgh`/`.mgz` cases read
  by `mgr` with a frame: 0, 1 and 2, the first two, all three and every frame, with and without
  `FS_MGZIO_USEVOXELBUFREAD`, and a volume whose frames are followed by nothing; `python3 -P mgh_frame_tail_cases.py`
  inside `boxed.sh`): `reproduce` FreeSurfer's line on every comparable case (16), the other 14 marked `SKIP`/`VARY`;
  `fix` FS-1485's notice exactly where frames are left after those read; PASS. `fsio` unchanged.
