# FreeSurfer 8.2.0's `mri_vol2vol`: findings of the replica (queue item 3.2-38)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source:
`mri_vol2vol/mri_vol2vol.cpp`, `utils/chklc.cpp`, `utils/mri2.cpp`; the behaviour is
`specs/mri_vol2vol.md`). Track A, relay 53 (part 1: every option's reading and checks and the
linear paths) and relay 54 (part 2, §6: the morphs, `--gcam`, `--spm-warp`, `--map-point`,
`--disp`, `--cost`; also `utils/transform.cpp`, `utils/gcamorph.cpp`, `utils/gca.cpp`,
`utils/mrifilter.cpp`). The replica: `crates-freesurfer/larmorx-freesurfer-volumes/src/mri_vol2vol/`.

## 1. The defects (their texts: `larmorx_core::defects`; the register's rows in the handoff)

- **FS-1177** (`check_options`): the test `if(targvolfile == NULL){ if(lta && !invert) ... else
  if(DownSample[0]==0){ "ERROR: No target volume supplied."; exit(1); } }` runs before the later
  one that exempts `--crop` (`if(!fstal && !DoCrop && !fstarg && targvolfile == NULL && ...)`): the
  crop path in `main`, which never reads a target, is reached only with an LTA or `--downsample`.
  Rule A: by default the first test also exempts `--crop`.
- **FS-1178**: `sprintf` into the global `char tmpstr[2000]` (`--fstarg`'s two names, `--tal`'s
  target, `--mni152reg`'s `$FSLDIR` name and its `reg.mni152.2mm.dat`, the default
  `mni152.register.dat`) and into `main`'s `char regfile0[1000]` (`%s.lta`, `%s.reg` of the
  output). The official build is fortified (`__sprintf_chk`): a longer name aborts with `***
  buffer overflow detected ***: terminated` (status 134; measured: a 1,005-byte output folder with
  `--save-reg` writes the volume, then aborts; a 1,005-byte `SUBJECTS_DIR` with `--fstarg` aborts
  in the checks). `gcamfile[1000]` (the morph's name) is part 2's. Also unfortified:
  `parse_commandline`'s `char tmp[1000]` receives `FileNameExtension(regfile, tmp)` for `--lta`
  (a `strcpy` through a pointer: an extension of 1,000 bytes or more overwrites the stack without
  an abort; no case reaches it: a path component holds at most 255 bytes, so the extension must
  run through folders, `x.<...>/f`); not given an ID (no case), noted here.
- **FS-1179** (`main`'s downsample branch): `targ->width = ceil( mov->width / DownSample[0])` is an
  `int` division (the `ceil` does nothing): a second or third factor of 0 divides by 0 (SIGFPE,
  status 136; the first factor 0 never gets here: `check_options`' `DownSample[0]==0` test asks for
  a target); a factor below 0 makes negative extents, which `MRIvol2VolFill`'s allocation refuses
  (`MRI::Shape::Shape(): volume size must be greater than 0 in every dimension`, `error: could not
  allocate memory for slice 1 out of 5`, status 1). Rule B: by default an error.
- **FS-1180**: with `--inv` and an LTA, `movvolfile` may be `NULL` (`check_options` allows it);
  `--keep-precision` then calls `MRIreadHeader(NULL, ...)`, and the LTA-with-target block prints
  `printf("%s %s\n", movvolfile, targvolfile)` (`(null)`) and calls `MRIreadHeader(NULL, ...)`:
  `strchr(NULL)` crashes (status 139, measured for both). Rule B.
- **FS-1181** (`main`'s crop): `MRIcrop(mov, box.x, box.y, box.z, box.x+box.dx, box.y+box.dy,
  box.z+box.dz)`: `MRIcrop`'s end point is inclusive and `MRIboundingBox`'s `dx` is the extent, so
  the cut has one more column, row and slice than the box (measured: a 4 x 4 x 5 box gives a 5 x 5
  x 6 cut, 10 x 10 x 12 at scale 2). When the box reaches a volume's last voxel the end point is
  outside: `MRIcrop` prints `MRIcrop(): end point ... out of range` and returns `NULL`, and
  `crop->width` crashes (status 139, measured). Rule A: by default the box (`dx - 1`); an empty box
  (`dx = 2 - width`) keeps FreeSurfer's points (its allocation fails with status 1 either way).
- **FS-1182**: `cropnew = MRIalloc(nint(crop->width*CropScale), ...)`: a scale of 0 gives a 0 x 0 x
  0 volume (`MRI::Shape::Shape()` prints its message three times, the allocation goes on), its voxel
  sizes `xsize/0` (infinite), written with status 0 (measured, 78 bytes); a negative scale fails in
  the allocation (status 1). Rule B: by default an error for any extent that rounds to 0 or below.
- **FS-1183** (the largest): `--reg <file>` reads the file twice: `regio_read_register` (tkregister's
  matrix), then "Now read it as an lta to have the lta" `lta = LTAread(regfile)`. For a
  register.dat, `LTAreadEx` gives a `REGISTER_DAT` array whose geometries are not valid (no volumes
  given). `check_options` then runs, whenever there is a target (`--targ` or `--fstarg`, the help's
  examples 1.A to 1.D), `lta = LTAchangeType(lta, LINEAR_RAS_TO_RAS)`, which refuses invalid
  geometries: `ErrorExit(ERROR_BADPARM, "LTAchangeType: src geometry must be valid")` (status 252).
  So FreeSurfer 8.2.0's `mri_vol2vol` never applies a register.dat with a target (measured on the
  probe: every such case, 87 of a 600-case run of seed 1). Rule A: by default the block is skipped for an array
  read from a name not ending in `.lta` whose geometry is not valid, and the register.dat's matrix
  (`regio_read_register`'s) is the registration, as the help documents.

## 2. Behaviours that are not defects (kept, both modes)

- **The version options keep `argc`** (FS-07's variant): `main` calls `handleVersionOption` but never
  subtracts its count, so the moved arguments' last places are read again (`--mov a --version`:
  the version twice, then `print_version`'s `8.2.0` and status 1). The replica's fs.core gained
  `handle_version_option_whole` for this.
- **`--lta identity.nofile` is refused**: `stricmp(FileNameExtension(regfile, tmp),
  "identity.nofile")` compares the extension (`nofile`) with the whole name, so the second test
  never passes; allowing it would end at the next check anyway (`identity.nofile` has no valid
  geometry: `ERROR LTA identity.nofile has no valid src geometry!`). Rule C (no gain).
- **The noise seed is always printed** (`SynthSeed  <n>`): `PDFtodSeed()` runs unless `--seed` is
  given (which also sets `--synth`), so every run without `--seed` prints a time of day (FS-29: the
  replica's default prints 1). The probes mask the line; the oracle-output cache treats it as
  volatile (`Policy.volatile`).
- **`--copy-ctab`** sets `FS_COPY_HEADER_CTAB`, which no function of 8.2.0's library reads.
- **`--nomr`** sets the same flag as the default (the input's pulse parameters copied), despite its
  help text.

## 3. The library: two behaviours the probe found

- **The licence check leaves `errno` at 0.** `chklc()` (first call of `MRIread`, `MRIreadEx`,
  `MRIreadType`, `MRIwrite` and the surface readers) reads the licence file with `fscanf(lfile,
  "%s\n%s\n%s\n%s\n", ...)`; glibc's `__vfscanf_internal` sets `errno` to 0 at the end of the file
  (measured with a gdb watchpoint on `errno` in the official `mri_vol2vol`: `mkdir(".")`'s `EEXIST`
  survives until the licence check's last `fscanf`, which leaves 0). So `check_options`' `EEXIST`
  never reaches `ErrorExit`'s `strerror` line in FreeSurfer, and did in the replica (3 probe cases
  differed). fs.core's `chklc_env(g, env)` now clears `g.errno` on the run's first check
  (`Globals::chklc_done`), unless `SURFER_SIDEDOOR` is set: FreeSurfer then returns before reading
  the file (`if (getenv("SURFER_SIDEDOOR") != NULL) return 1;`), and the fs.surfio probe's harness
  sets it (`fssurfio.cpp`), so its errors keep the `errno` of earlier calls (the first form of this
  change, which cleared `errno` always, made 22 of `fs_surfio_official`'s 1,980 cases differ). The
  volume readers and writer of fs.io (`mri_read_type`, `mri_read_ex_frames`, `mri_write`) call
  `chklc_env`; the surface readers of fs.surf (`readwrite.rs`, track D's file: two calls), which
  only the side-door harness reaches first today, call `chklc(g)`, which marks the check as made
  and leaves `errno`. No other program's recorded result changes.
- **`MRIvol2VolVSM`'s transform**: `mri2.cpp` changes a copy of `vsmlta` to `LINEAR_VOX_TO_VOX`
  (`LTAchangeType`); fs.volume's replica ended with "needs LTAchangeType (3.1-39, not yet ported)"
  for any other type. Now `mri_vol2vol_vsm_env` (the program's environment, for the FSL type's
  `FSLOUTPUTTYPE`) does it, and `mri_vol2vol_vsm` calls it with an empty environment (track C's
  file, `larmorx-freesurfer-volume/src/vol2vol.rs`; its probes do not reach another type).

## 4. The licence's lines and `--gdiagno`

`chklc()` prints the licence's e-mail, key and derived keys when `Gdiag_no > 0` on its first call
(`if (Gdiag_no > 0 && first_time) printf("email %s\n", ...)`), not only above 1. `mri_vol2vol
--gdiagno <n>` sets `Gdiag_no` after the options and before the first volume read: any `n` of 1 or
more prints them. The probe's generator never uses `--gdiagno` above 0, and `check.py` refuses a
case with `DIAG_NO` or `--gdiagno` other than `0` or `-1`.

## 5. Measured

- Probe (`validation/probes/fs-vol2vol/`), relay 53 (part 1): seed 1, 400 cases: 387 identical
  with `reproduce`, 13 `SKIP` (5 crashes, 8 paths of part 2), 0 different; seed 2, 1,500 cases:
  1,487 identical, 13 `SKIP`, 0 different. Relay 54 (part 2): the record
  (`docs/validation/freesurfer-mri-vol2vol.md`).
- The recorded calls: see the record.
- Speed (relay 60 of track A, one thread, ds000005's v8 volumes, FreeSurfer and the port
  alternately, two rounds; the outputs' headers and voxels identical): `--regheader --interp
  nearest` of `aseg.mgz` onto `rawavg.mgz` 0.68-0.72 s against the port's 0.62-0.73 s; trilinear
  `nu.mgz` onto `rawavg.mgz` 1.50 s against 2.19-2.43 s; `--cubic` 2.90-3.24 s against 3.28-3.51 s;
  the vsinus prior through an `.lta` 0.89-0.96 s against 1.43-1.50 s. A sampling profile of the
  trilinear call: half of the port's time is the output's deflate (the zlib port's
  `longest_match`; FreeSurfer's deflate takes most of its own run too), a quarter the sampler
  (fs.volume's `MRIsampleSeqVolume` through `rows::read`, about four times FreeSurfer's). Follow-ups:
  the sampler's reads (as `MRIresampleFill`'s, relay 60) and the zlib port's match search.

## 6. Part 2 (relay 54)

### 6.1 The defects

- **FS-1184** (`--map-point`): `double a,b,c; int incoords, outcoords;` are locals read with
  `sscanf` whose return is not checked: a word that is not a number leaves stack contents
  (measured: `--map-point 1 2 3 y r.lta 2 nofile` prints `intype=246765545`, `... z ...`
  `outtype=30104`). Rule B: by default an error at the word; `reproduce` 0 (the probe's `MEMORY`).
- **FS-1185** (`SegRegCost`, `utils/transform.cpp` 4664): `// Should check that f and regseg have
  consistent dims`: the loops run over `f`'s extent and read `MRIgetVoxVal(regseg, c, r, s, 0)`:
  a smaller segmentation is read past its rows (the next rows' voxels), slices and slice table
  (memory). Measured: s2's 3 x 3 x 2 segmentation against a 5 x 6 x 4 output gave 12 white-matter
  voxels in FreeSurfer, 6 with the replica's zeros. Rule B by default.
- **FS-1186**: `fp = fopen(SegRegCostFile,"a")` is not checked; `fprintf(NULL, ...)` crashes
  (measured: signal 11). Rule B.
- **FS-1187**: `main`'s `double costs[8]` is not initialised and `SegRegCost`'s refusals (`return
  (NULL)` before writing it) are not checked: the line holds stack contents (measured: `0.6932`,
  `0.3343`, `0.2000` among zeros). Rule B by default (status 1, nothing appended).
- **FS-1188** (`MRIvol2volGCAM`, `mri_vol2vol.cpp` 2514-2526): the branch without a morph reads
  `if(vg_isEqual(&dstlta->xforms[0].dst, &srcltacopy->xforms[0].src)) InvertDstLTA=0; if(vg_isEqual(
  &dstlta->xforms[0].src, ...)) InvertDstLTA=1; else { error }`: the second `if` lacks its `else`,
  so a destination LTA whose destination matches (the first test's case) reaches the error. Rule
  A: by default the first match is kept (measured: `--gcam m.mgz ta.lta 0 dm.lta 0 1 o.mgz` refused
  by FreeSurfer, written by the replica's default).
- **FS-1189** (`MRIvol2volGCAM` 2600-2601): `if(pedir<0) dvsm *= dvsm; crsSrc->rptr[pedir][1] +=
  dvsm;`: a negative direction squares the shift (a sign change was meant) and indexes the row
  pointers at a negative place (inside the matrix's header: measured signal 11 for -1, -2, -3);
  0 reads the null `rptr[0]` (signal 11), 4 the homogeneous coordinate (overwritten by the next
  `MatrixMultiply`: no effect, measured identical), 5 and more past the row table (signal 11). The
  program's global `pedir` (2 by default, `--vsm-pedir`, `--vsm`'s second word) is the one read
  before `--gcam`. Rule A for -1..-3 (the sign, as `MRIvol2VolVSM`'s `FSIGN(pedir)`), rule B for
  the others.
- **FS-1190** (`MRIvol2volGCAM0`): `vgdst_src = &(dstlta->xforms[0].src)` with `dstlta` NULL (`0`, or
  `LTAread`'s NULL: `--gcam` does not check `dstlta`'s read): signal 11. Rule B.
- **FS-1191**: `sprintf(gcamfile, "%s/%s/mri/transforms/%s", ...)` and `sprintf(gcamfile, "%s",
  m3zfile)` into the global `char gcamfile[1000]` (fortified: abort 134). The whole name by default.
- **FS-1192** (`MRImodeFilter`, `utils/mrifilter.cpp` 5712): `histo = calloc(max_val + 1, ...)`
  with `max_val = (int)ceil(fmax)`, indexed by `nint(value)` and `start_val` (the voxel's value
  truncated): values below -0.5 index before the array (heap memory: `histo[start_val]` reads
  allocator data, `histo[val]++` corrupts it); NaN gives `INT_MIN`. Measured: different labels on
  a morphed intensity volume with negative values (cases 297, 529 of seed 1), and `CRASH 6`
  (`free()` detecting the corruption) for an inverse morph of a float volume with `--filter`. Rule
  A by default (bins below 0).
- **FS-1193**: `fspec = IDnameFromStem(tmpstr)` (NULL when no file matches) is passed to `MRIread`,
  which crashes on the null name (signal 11). Rule B.
- **FS-931** in this program: the sinc interpolation of the inverse morph gives a first voxel whose
  `val` (`GCAMmorphFromAtlas`'s uninitialised `double`) the official build leaves non-zero
  (seed 2's case 586: an `o.mgz` of 110 bytes against the replica's 106); counted as memory.

### 6.2 Behaviours that are not defects (kept)

- **The inverse morph ignores the registration.** `GCAMapplyTransform(gcam, Rtransform)` moves the
  nodes after `GCAMinvert` made the inverse's index volumes, and `GCAMmorphFromAtlas` samples
  through those (the transform type of `Rtransform` is `calloc`'s 0, `LINEAR_VOX_TO_VOX`, so
  `TransformSample` converts its RAS LTA). With `gcam->gca` set (`gcaAllocMax(1, 1, 1, <in's
  extent>, 0, 0)`), `GCAMmorphFromAtlas` maps each voxel by `GCAsourceVoxelToPriorReal`
  (`TransformSample` of the morph, then the prior grid of the default coronal geometry, clamped):
  every voxel is written. Measured: the same output with `--regheader`, `--lta r.lta` and `--rot`.
- **The forward morph ignores `R` too** (`Rtransform` is made and not used): identical outputs for
  every registration in the probe.
- **`--filter` keeps only frame 0** (`MRIclone` of the source, then frame 0 set): a multi-frame
  morph output loses its other frames' values. Not a defect (a label volume has one frame).
- **`SegRegCost` returns 0** (`return (0)`, its `costs` pointer intended): the caller ignores it.
- **`--spm-warp`'s `argnerr(option, 6)`** asks for 6 arguments where it needs 5 (message only;
  kept).
- **`MRIvol2volGCAM`'s `dstlta` of `TransformRegDat2LTA(&gcam->atlas, &gcam->atlas, NULL)`**: the
  atlas to itself, voxel to voxel (the identity).

### 6.3 The library pieces added

- fs.gca `ltamatrix.rs`: `LTA::get_matrix` (`transform.cpp` 66-148: the `VOL_GEOM` methods of
  `include/mri.h` 213-218 through `MRIxfmCRS2XYZ`, `MRIxfmCRS2XYZtkreg`, `VGras2tkreg`,
  `VGtkreg2RAS`), `SegRegCost`, `MRIaffineDisplacment` (its differences `float - float` widened to
  `double`: a first form subtracting in `double` made 6 probe outputs differ by one ulp).
- fs.gca `transform.rs`: `GCAMapplyTransform` (`gcamorph.cpp` 9762; the `MORPH_3D_TYPE` tail is not
  ported, no program the port runs reaches it) and `transform_sample_gcam` (the morph half of
  `TransformSample`, split out); `gca.rs`: `GCAsourceVoxelToPriorReal`'s end (`gca.cpp` 21878);
  `morph.rs`: `GCAMmorphFromAtlas`'s `gcam->gca` branch (`gcamorph.cpp` 3927-3931).
- fs.filter `mode.rs` (track D's crate, a new file): `MRImodeFilter`.
- The real heads (`real.py`'s classic calls): `--morph` of `norm.mgz` 4.9 s against FreeSurfer's
  2.7 s (548 against 582 MB), `--inv-morph` 28.9 s against 28.2 s (1,090 against 1,832 MB), outputs
  identical (ds000005 classic).

### 6.4 Two more crashes (relay 87; found by the spec writer)

- **FS-1747**: `check_options` is content with `--disp` in the place of `--o`, but `--crop` and `--soap` write their volume and end before any displacement: `MRIwrite`
  of a null name (139). Rule B: `ERROR: No output volume supplied.`, status 1, before the work.
- **FS-2194**: with `--inv` the moving volume is read as a header only, and `--soap` smooths that very volume (139). Rule B: `ERROR: --soap smooths the
  moving volume and cannot go with --inv`, status 1. Both: `validation/probes/fs-convert/decided.py`.

## 7. Threads and speed (relay 62 of track C)

- FreeSurfer runs `MRIvol2Vol`'s loop over the target's columns on OpenMP's threads (`if_ROMP(assume_reproducible)`,
  on by default; `OMP_NUM_THREADS`), each thread with one value vector made once (zeroed) and reused from voxel to
  voxel. A voxel's vector is not fully written only where its sampler refuses the source's type (`MRIsampleSeqVolume`
  for trilinear, `MRIsincSampleVolume` for sinc), and then FreeSurfer's output could depend on which voxels a thread
  sampled before. Measured (`validation/probes/fs-vol2vol/threads_carry.py`: an `MRI_TENSOR` MGH source of 6 x 5 x 4
  voxels and 9 frames, `--regheader`, `--interp trilin` and `--interp sinc 3`, `OMP_NUM_THREADS` 1, 2, 4 and 8): every
  run's voxels are 0 (observed), identical at every count, with 120 (trilinear) and 1,080 (sinc) `unsupported type`
  lines; the samplers refuse before any value is written, so no vector holds a sampled value. The port gives the
  same at `--n-threads` 1, 2, 4 and 8 in both modes.
- The port runs the loop on larmorx's thread count with one answer for any count: the target's slices handed out in
  turn, each thread with a copy of the state, each voxel's values stored as `MRIsetVoxVal` stores them; the first
  message, notice or error sends the whole call to the serial loop (which then gives the one-thread carry-over).
  `MRIlrswapSeg` (`mri_convert --left-right-swap-label-table`, always parallel in FreeSurfer, its count a
  reduction) likewise. Thread tests at 2, 3, 5 and 8 threads (fs.volume `vol2vol.rs`, `cma.rs`); the real calls
  (`real.py`: 96 calls on 12 runs) identical in both modes with the port at 8 and at 3 threads.
- Timings (ds000005's v8 volumes, `validation/probes/fs-speed/time_vol2vol_threads.sh`, 3 rounds, both sides
  alternating in one box, medians, FreeSurfer against the port, `fix`; track A's and the spec writer's relays ran
  beside): at 1 / 4 / 8 threads the vsinus prior through its `.lta` 0.98 / 0.74 / 0.71 s against 0.85 / 0.44 / 0.40;
  `--interp nearest` 0.80 / 0.55 / 0.49 against 0.53 / 0.25 / 0.23; trilinear 1.56 / 1.42 / 1.43 against 1.59 / 1.34 /
  1.30 (with the CRC change below, 5 rounds at 1 thread: 1.534 against 1.501); `--cubic` 3.27 / 1.93 / 1.67 against
  3.22 / 1.58 / 1.47; `--interp sinc 3` (`--regheader`) 3.62 / 1.54 / 1.28 against 2.92 / 1.33 / 1.05; every output's
  header and voxels identical to FreeSurfer's. The one slower figure: `--interp sinc 3` through the oblique vsinus
  `.lta` at 1 thread, 5.12 against 6.14 s (4 and 8 threads: 2.13 / 1.40 against 1.74 / 1.07): the sinc weights'
  `sin` and `cos` (36 per voxel) are larmorx's correctly rounded ones by default, and CORE-MATH's pinned `cos` is its
  older algorithm, about twice its `sin`'s cost; `reproduce` (glibc's bits) takes 5.18 s. A faster correctly rounded
  `cos` is a library item (`larmorx_core::math`).
- What changed (bit for bit): the sinc sampler's weights normalised once per axis and kept per axis for the next
  point (11.9 to 2.9 s on the aligned call); `MRIsampleSeqVolume`, the sinc window and the B-spline window read a
  plain buffer straight and sum in plain arithmetic, again with SSE's NaN rules only when the sum is a NaN; the
  output's gzip CRC eight bytes at a time (`larmorx_core::zlib`).
- Relay 63 of track C (2026-12-15): `larmorx_core::math::cos` is CORE-MATH's newer cosine (commit `6a07bac94dfc`,
  the same bits: `validation/probes/coremath-cos/`, 6.6 ns per call against the older algorithm's 38.9 ns). The sinc
  calls again (`time_vol2vol_threads.sh 5 "1 4 8" "^sinc"`, 5 rounds, FreeSurfer, the port before and the port after
  alternating in one box, medians, `fix`; track A's relay, the spec writer's relay and a short build of this relay
  ran beside; log `<workspace>/oracles/logs/fs-found-c-r63-sinc-time.log`): the oblique `.lta` at 1 / 4 / 8 threads
  5.52 / 2.29 / 1.61 s against 5.37 / 1.54 / 0.96 (before: 6.44 / 1.80 / 1.05), the port faster in each of the 5
  one-thread rounds (5.24 to 5.51 s against 5.50 to 5.57); `--regheader` 4.03 / 1.72 / 1.37 against 2.96 / 1.29 /
  1.04 (before: 3.21 / 1.36 / 1.08); all 12 outputs' header and voxels identical to FreeSurfer's. At one thread the
  oblique call's profile: the Hamming-windowed sinc's weights 66 % (its `cos` 20 %, `sin` 16 %, the rest its two
  divisions and products), the 216-point sum 20 %, the compressed output 4 %.
