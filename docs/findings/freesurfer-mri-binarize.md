# FreeSurfer's `mri_binarize` (8.2.0): findings of the replica

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source; the clean room
works from `specs/mri_binarize.md`). Track D, relay 48 (2026-11-21), queue item 3.2-19.

## 1. What the port is

`mri_binarize/mri_binarize.cpp` translated whole into `larmorx-freesurfer-volumes`
(`src/mri_binarize/`), its library calls on the ported modules (fs.io, fs.mri, fs.volume, fs.filter,
fs.surf), and two pieces it needs from later modules taken early into `larmorx-freesurfer-deform`
(`src/tess.rs`): `MRIStessellate` with its `TESS*` helpers (`utils/mrisurf_timeStep.cpp`, fs.deform,
queue item 3.4-06) and `MRIvolTopoFix` (`utils/mri2.cpp` 5752, fs.volume's code, placed above the
tessellation it calls). `RFglobalStats` (`utils/randomfields.cpp` 313, reached only by `--rmin` and
`--rmax`) is in the program's file: fs.core's `randomfields.rs` cannot read volumes. Nothing it
reaches waits for a later module. Every option of the parser (the card's list) is handled; the
second `--erode` branch of FreeSurfer's parser is unreachable (the first takes `--erode` as
`--erode-corner`), and `print_version` only through `--version`, which the version options take
first.

## 2. The defects (rules A to D)

- **FS-1018** (class b): the binarisation loop is `#pragma omp parallel for ... reduction(+ :
  nhits)` over columns, but the match loop's index `n` is `main`'s variable, shared by the threads
  (`int nargs, c, nhits, n, ...`; only `r`, `s`, `mergeval`, `maskval`, `val` and `Matched` are
  declared inside). With more than one thread a thread's `for (n = 0; n < nMatch; n++)` sees the
  others' `n`: a voxel can skip match values or test entries past `nMatch` (the global array's
  zeros: a voxel of 0 can match). Races are never reproduced: larmorx computes as one thread in both
  modes and notes FS-1018 when FreeSurfer would use more (`--threads` above 1, or
  `OMP_NUM_THREADS` above 1 or unset: OpenMP's default is the machine's cores, and
  `if_ROMP(assume_reproducible)` lets the loop run in parallel). The count loop's reduction is
  correct.
- **FS-1019** (class f, rule A): `--rmax` prints `Setting max thresh to %g` with `MinThresh`.
- **FS-1020** (class a, rule B): `MRIfdr2vwth`'s failures (a non-`float` input, no voxel) return
  before `*vwth` is set; `main` ignores the return and prints and uses the uninitialised local
  `FDRThresh`. `reproduce` takes 0 (the defined parts: the messages).
- **FS-1021** (class a, rule A): `MRIvolTopoFix` returns `binseg0` itself when its tessellation's
  Euler number is 2 already (`if(eno == 2) return(binseg0);`); `main` then `MRIfree(&OutVol)` and
  `OutVol = tmpvol`: the freed volume is written (and tessellated). Observed: a segmentation fault
  for the 16^3 cube and the ds000005 v8 hippocampus (after writing a volume), status 252 for two
  other v8 hippocampi (a write that failed on freed memory). larmorx keeps the volume; `reproduce`
  ends with status 139.
- **FS-1022** (class c, rule A): `MRIvolTopoFix`'s erosion loop protects the original voxels with
  `for(int k=1; k < crs.size(); k++)`: the first set voxel (columns outermost) is not protected and
  can be eroded away. Measured: the 20^3 block with a tunnel (`validation/investigations/
  freesurfer-mri-binarize-probe/`'s `torus_20.mgz`) loses voxel (4, 5, 3), its first; on real
  data, ds000005's classic hippocampus (`real.py`). larmorx protects every voxel (`reproduce` from
  the second) and notes FS-1022 when an erosion removed the first.
- **FS-1023** (class a, rule A): `MatchValues`, `SrcReplace`, `TrgReplace`, `SrcReplaceNN` and
  `ReplaceWindowNN` are `int[1000]` globals filled without a bound. Measured with `--match 1 2 ... n`
  on the official binary: up to 1,006 values run normally, 1,008 overwrite `frame` (`ERROR:
  requested frame=1007 >= nframes=1`: entry 1007 lies on `frame`), 1,012 and more the threshold
  flags (`ERROR: cannot specify threshold and match values`); `--match-ctab` with
  `FreeSurferColorLUT.txt` (more than 1,000 valid entries) crashes without output. The overwritten
  globals are the binary's layout: not reproduced; larmorx keeps every entry in both modes.
- **FS-1024** (class f, rule A): `--dilate-vertex` with fewer than four arguments prints the usage
  line of `--dilate-vertex-sum`.
- **FS-1025** (class a, rule B): `MRIremoveVolumeIslands` and `MRIremoveVolumeHoles` return `NULL`
  for `nKeep == 0`, and `main` passes `BinVal` as `nKeep`: with `--inv`, `--gm` or `--binval 0` the
  output becomes `NULL` and a later step dereferences it (the next of these, `MRIwrite`, the count's
  `OutVol->width`). `MRIvolTopoFix` gives `NULL` after more than 1,000 dilations (a binarisation
  without voxels never reaches Euler number 2: an empty surface has 0); in practice FS-1027 ends it
  first. larmorx ends with a message (status 1); `reproduce` with status 139.
- **FS-1026** (class a, rule B): the stand-alone options read numbers into uninitialised locals
  (`rasCenter[3]`, `voxFoVRAS[3]`, `int id` in the keep loop, `int vno`, `double radius`, `double
  targetSum`; `--match-ctab`'s `int xid`) with an unchecked `sscanf`. `reproduce` takes 0.
- **FS-1027** (class a, rule A): `MRIStessellate` `lcalloc`s its working lists at their limits
  (`MAXFACES` = 20,000,000 `tface_type`s of 36 bytes, two face tables of `600 * height * width`
  ints, `MAXVERTICES` = 10,000,000 `tvertex_type`s of 52 bytes, a vertex table of `800 * height *
  width` ints: about 1.25 GB of address space for a 32^3 volume) and frees none. Only the touched
  pages cost memory, so one tessellation is cheap, but `MRIvolTopoFix` tessellates at every step:
  the address space or a memory limit runs out, and `lcalloc`'s `MGHprint_error` prints `Cannot
  calloc()` and calls `exit(0)` (status 0, nothing written). Observed for the empty binarisation:
  after 55 dilations under the oracle-output cache's runner, a crash after 865 in a 4 GiB box.
  larmorx's lists grow with what they hold and are released; FS-1027 is noted from the 32nd
  tessellation of a fix (so the probe counts such runs, not compares them).
- **FS-269 and FS-268, the library's** (decided by track C's relay 45, batch 93; the measurement in
  `validation/investigations/freesurfer-fs269-bbox/`): `--bb`/`--crop` crops to
  `REGIONgetBoundingBox(OutVol, npad)`, whose size `max - min + 2 npad` is one voxel short on each
  axis. With `--bb 0` (or a negative pad) the box ends before the mask's last voxels: by default
  fs.volume's `region.rs` gives that axis one more voxel and notes FS-269 (`reproduce`
  FreeSurfer's); with a pad of 1 or more both modes keep FreeSurfer's box (rule C: it holds every
  mask voxel). `--crop-around-ras` calls `MRIcropAroundRAS`, whose fields of view go to the voxel
  axes the other way round for orientations that move all three axes (FS-268): by default each
  voxel axis takes the field of view of its own RAS direction (`mri2ops.rs`), noted. The program
  itself is unchanged. Checked here (relay 53, 2026-11-23): the open probe's three new cases
  (`--bb 0`, `--bb -2`, an `SRA` volume cropped with fields of view 10, 12, 14) identical to the
  official program in `reproduce`, the default differing with the notice (the `SRA` crop 14 x 10 x
  12 voxels by default, FreeSurfer's 12 x 14 x 10; `--bb -2` of a small label fails in FreeSurfer,
  status 1 in both programs' `reproduce`, as the box's size reaches 0, and succeeds by default);
  the golden cases gain `--bb 0`; recon-all's calls (none with `--bb`; `mri_vsinus_seg`'s crop of a
  conformed volume) unchanged.
- `--copy <volume>` (no ID: rule C, documentation only): the volume is read and its dimensions
  checked (with the merge volume's message), then never used; the help says it copies values.
  Kept in both modes.

## 3. Notes on the translation

- The binarisation's `double mergeval = BinValNot` is reset only once per column (it is declared
  in the column loop), so with a merge volume each voxel overwrites it and without one it stays
  `BinValNot`: the same in the port.
- `MRIframeSum(InVol, InVol)` writes each voxel's sum into frame 0 of the input itself (the input's
  type: a `uchar` sum saturates at 255) and keeps its frames; `--frame-and`'s minimum is
  `InVol->nframes - 0.5` after it, the frame count unchanged. `MRImultiplyConst(InVol, -1.0, InVol)`
  writes in the input's type. Both are loops on the input in the port (no copy).
- `--replace` without `--replaceonly` discards the binarisation (`OutVol = MRIreplaceList(InVol,
  ...)`), while the first count printed is the binarisation's; the second count is the replaced
  volume's voxels equal to `binval`. FreeSurfer's behaviour, kept.
- The nearest-neighbour distance is `sqrt((float) dc * dc + dr * dr + ds * ds)`: C's left-to-right
  sum, a `float` plus each `int` square (exact for any window FreeSurfer can allocate).
- `getcwd(cwd, 2000)` into a zeroed global: a longer path leaves `cwd` empty.
- The tessellation's face tables persist across slices (`face_index_table1` is never cleared, and
  becomes `face_index_table0` after each slice), and `TESScheckFace` assigns corners `n` of 1 to 3
  through whatever face number the table holds at that place, a stale one included; the port
  keeps both tables as they are (six planes of `height * width`, all FreeSurfer indexes). The
  vertex table `TESSaddVertex` fills is never read and the `tvertex_type`'s face list is never
  used: neither is kept.
- `mri_normalize`'s writes (relay 47) passed an intent of 0 to fs.io's `MRIwrite` where FreeSurfer
  calls `MRIwrite(mri, name)` with its default `MGZ_INTENT_UNKNOWN` (-1); with 0 the MGH writer
  resets the volume's intent and version to the MRI ones (no change for every recorded and probe
  input, which have them). Corrected to -1 (`main.rs`, `helpers.rs`, fs.filter's `normalize.rs`):
  its hash tests unchanged.

## 4. Validation

`docs/validation/freesurfer-mri-binarize.md`: the open probe's 133 command lines (seeds 1 and 2),
the real calls on the recorded heads (`validation/probes/fs-binarize/real.py`: 81 calls on 6 runs),
the golden cases and the memory entry. Speed (`real.py`'s first run, nothing served from the
cache, one thread): the 81 calls took FreeSurfer 177 s, the port 204 s (`reproduce`) and 212 s
(`fix`): about 15 % slower, the per-voxel `MRIgetVoxVal`/`MRIsetVoxVal` paths (the speed relay
planned in `freesurfer-mri-normalize.md` §2, fs.mri's in-extent fast path, would serve this program
too). Memory: 2 to 4 % below FreeSurfer's peak on the four measured calls.

## 5. Threads (relay 61; the user's rule of 2026-11-30)

- **FreeSurfer's threads.** The binarisation (`mri_binarize.cpp` 457-519) and the final count
  (642-656) are `#pragma omp parallel for if_ROMP(assume_reproducible) reduction(+ : nhits)` over
  the columns: in the official build both run on OpenMP's threads (`--threads`/`--nthreads` as
  `omp_set_num_threads`, else `OMP_NUM_THREADS`, else every logical CPU). The replacements, the
  nearest-neighbour replacements and the rest run on one thread.
- **The port** (`mri_binarize/loops.rs`): both loops on `Globals::threads` (the run's settings;
  `--threads`/`--nthreads` set it as FreeSurfer's call does, between 1 and 128), runs of whole
  slices shared out, each thread reading the input, mask and merge volume through their frame
  readers and writing its slices of the output frame directly, each value converted as
  `MRIsetVoxVal` converts it (fs.mri's `int_voxel_value` and the new `uchar_voxel_value`) on its own
  copy of the globals; the counts are sums. Where one thread's answer needs FreeSurfer's per-voxel
  functions (a volume `MRIgetVoxVal` reads otherwise, a read outside a volume, a merge volume with
  fewer frames than the input, an output that is not one contiguous `int` or `uchar` buffer) or a
  conversion notes a defect (FS-12 of a merge value: the threads' notices in another order would
  keep another first detail), the frame is computed again on one thread in FreeSurfer's column
  order, which writes every voxel of the frame again. So the output, the counts, both streams and
  the notices are one thread's for any thread count, in both modes.
- **Checked** (each test made to fail first by a wrong threaded path: the notices not checked, a
  slice dropped from the split, slices numbered from 0 in every thread):
  `loops.rs`'s `the_threads_give_the_serial_loop_s_answer` (four input types, both output types,
  mask, merge volumes with NaNs and values beyond `int` from their bits, edges, matches and
  thresholds, two frames, 1 to 8 and 13 threads on a 7 x 5 x 9 extent, against the serial loop)
  and `the_first_notice_is_the_first_column_s`; `tests/mri_binarize_golden.rs`'s
  `the_thread_counts_give_one_thread_s_answer` (the golden cases but the surface's and the
  topology fix's, and six cases of the merge values' notices, the frame loop with a mask and
  edges, `--threads 4`, a merge volume with fewer frames, a float input with a NaN; each on 2, 3,
  5 or 8 threads against one: status, both streams, every file); the open probe's 133 cases
  (seed 1) with the port on 1, 2, 3, 5 and 8 threads (`validation/probes/fs-speed/probe_threads.py`):
  the same row for every case on every count (124 identical, 8 counted, 1 differing on every count
  and in the build before this relay: `--all-info`'s `PlatformVersion`, the kernel's release in a
  cached official run of 2026-11-23, the oracle cache's known follow-up); `real.py`'s 81 real calls
  with the port on 1 and on 8 threads (`--threads 8`): 78 identical, 3 counted (FS-1021), 0
  different in both, `fix` 77 identical and 1 explained (FS-1022), as before the relay.
- **FS-1018, measured** (`validation/probes/fs-binarize/race.sh`): the official program with
  `--match` of 43 labels on ds000005 classic's `aseg.mgz` (1,098,725 voxels in range), ten runs at
  `OMP_NUM_THREADS=1` and ten at 8: the same count and the same voxels in all twenty. The shared
  counter's race is not seen there (GCC may keep the counter in a register inside the outlined
  loop; not traced in the object code); the register row can say "not seen in 10 runs at 8
  threads". The port matches every voxel as one thread does in both modes and keeps the notice.
- **Timings** (`validation/probes/fs-speed/time_threads.py`, `real.py`'s nine calls of recon-all,
  `mri_nu_correct.mni`, `mri_mcadura_seg`, `mri_vsinus_seg` and `seg2cc` on ds000005 classic,
  FreeSurfer and the port alternately, the best of three rounds, the same thread count on both
  sides; every exit status FreeSurfer's): the nine calls together, FreeSurfer 8.34 / 5.60 / 5.51 s
  at 1 / 4 / 8 threads, the port 4.09 / 2.99 / 2.80 s; the port before this relay (no threads: the
  same at every count) 7.36 s at one thread against FreeSurfer's 8.21 s in the same rounds. Per
  call at one thread FreeSurfer 0.80 to 1.12 s, the port 0.29 to 0.52 s (before 0.64 to 0.93 s), at
  8 threads FreeSurfer 0.50 to 0.79 s, the port 0.15 to 0.38 s. Most of the one-thread gain is the
  loops' reads and stores through the frame readers and the buffers (no `MRIgetVoxVal` and
  `MRIsetVoxVal` per voxel); the threads take the rest.
- **The sign of a NaN** (track G's remark, relay 82 of track D, 2026-12-24): `--rmin` and `--rmax` on a volume whose NaNs are
  kept (`FS_LEAVE_NANS`): `RFglobalStats`' object code adds the sum of squares to the new square, so of two NaNs the newer one's
  sign goes on: with a NaN of each sign FreeSurfer prints `mean = -nan, std = nan` or `mean = nan, std = -nan`; the port gave the
  standard deviation the other sign. The same order now, and a test (`the_signs_of_the_statistics_nans`); no finite value changes.
