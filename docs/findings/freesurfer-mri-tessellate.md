# FreeSurfer's `mri_tessellate`: findings of the replica (track C, relay 63)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`mri_tessellate/mri_tessellate.cpp`; `docs/freesurfer/README.md`).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/mri_tessellate/` (queue item 3.4-13,
wave 3.4's first program). recon-all runs it twice per subject, `mri_tessellate
../mri/filled-pretess255.mgz 255 ../surf/lh.orig.nofix` and the same with `127` and `rh.`: the
first surface of each hemisphere, the quadrangles of the voxel faces between the hemisphere's
filled label and the rest.

## 1. How it runs

- `getAllInfo` (the command line for the surface's tag) comes before `handleVersionOption`, whose
  count is taken from `argc`. `FS_GII=.gii` turns on the library's tessellation (`MRIStessellate`,
  then `MRISwrite`, which then writes GIFTI); `-new` likewise, `-no-new` off.
- The options are compared without case (`stricmp`) but not uppercased: `--help`/`--usage` (help,
  status 0), `--version` (reached only by a spelling `handleVersionOption` does not take, such as
  `--VERSION`: `Version: ##version##` on standard error, status 0), `seed`, `maxv`/`max_vertices`
  (with a value), `new`, `no-new`; then the first letter after the dash: `H`, `A`, `N`, `?`/`U`
  (help, status 1), anything else `unknown option <arg>` on standard error, status 1. So `-help`
  with one dash is the hippocampus option (it prints its line and, with nothing else, the help with
  status 1): FreeSurfer's behaviour, kept.
- Two arguments after the options: the label from the output's file name (the letter before its
  first `h.`); three or more: `sscanf("%d")` of the second, the third the output (more are
  ignored).
- `read_images`: `MRIread`, and a volume not of bytes changed to bytes
  (`MRIchangeType(mri, MRI_UCHAR, 0, 0.999, TRUE)`). `-h`: every voxel whose label is not
  hippocampal set to 0 (`MRIreplaceValues` once per label present; in a byte volume only 17 and 53
  can be hippocampal, the other hippocampal labels are 500 to 557), then `-a` and the scanner's RAS.
- The program's own tessellation (`make_surface`): FreeSurfer allocates its quadrangles and
  vertices at their limits (`MAXFACES` 20,000,000 of 36 bytes, `MAXVERTICES` 10,000,000 of 52
  bytes) and tables of 600 and 800 slice planes of `int`s, of which it uses 6 planes and one plane
  plus a row and a column; untouched, these pages never become resident (34 MiB peak on a 256^3
  head). The port keeps lists that grow and tables of the planes used (27 MiB), but asks the
  system for the same five allocations first (released at once), so the machine's answer to an
  absurd `-maxv` is FreeSurfer's (`Cannot calloc()`, FS-174).
- The vertex's list of up to nine faces is filled but never written: not kept. A quadrangle's
  corner is found again through the two face tables of the current and previous slice, which are
  overwritten, never cleared (kept as they are).
- `write_binary_surface`: the quadrangle file of floats (magic `-3`), each vertex at
  `(j, i, imnr) - 0.5` through `surfaceRASFromVoxel_` (or `extract_i_to_r` with `-n`/`-h`) by
  `MatrixMultiply` in `float`; the tags `TAG_USEREALRAS` (the host's byte order), the volume's
  geometry after `TAG_OLD_SURF_GEOM` (not with the scanner's RAS) and the command line.

## 2. Defects (register rows in track C's HANDOFF, relay 63)

- **FS-1337** (class a, crash): `-seed`, `-maxv` or `-max_vertices` as the last argument: `atol`
  of the `NULL` after the arguments, a crash (status 139, standard output lost). Measured (golden
  case 20). larmorx: the option's name and the help, status 1; `reproduce` 139.
- **FS-1338** (class a, memory: a read outside the name): no label and an output name starting
  with `h.`: `*(cp - 1)` reads the byte before the name's buffer. Measured: the official build
  ends with the hemisphere error (status 253: the byte was neither `r` nor `l`; golden case 14).
  larmorx takes it as neither letter in both modes (the same error).
- **FS-1339** (class c, rule B): a label that is not a number leaves `value` at 0, so the program
  writes the surface of the background (golden case 13: status 0, the file written). larmorx: the
  error that the label is not a number, status 1; `reproduce` FreeSurfer's.
- **FS-1340** (class a): the tables' sizes `600 * height * width` and `800 * height * width` are
  `int` products: past 3,579,139 voxels per slice they wrap; a negative size fails (`Cannot
  calloc()`, status 0: measured on a 2,048 x 2,048 slice, `prog.py --extra`), a positive one too
  small would be written past. larmorx's tables are what it uses by default (noted);
  `reproduce` FreeSurfer's end.
- **FS-1395** (class a): `sprintf(ofpref, "%s", name)` into `char[1024]`, checked by the official
  build: a name of 1,024 bytes or more aborts (`*** buffer overflow detected ***`, status 134;
  measured with 1,100 bytes, `prog.py --extra`). larmorx takes the name whole (then the system's
  own limit on a name's length applies); `reproduce` the abort.
- FS-174 (existing): `Cannot calloc()` ends with status 0 (golden case 11: `-max_vertices -1`).

## 3. Measured

- Recorded steps (the replay tool, `oracles/freesurfer-8.2.0/runs/`): 24 steps (2 per run, 12
  runs), `reproduce` 24/24 and `fix` 24/24 REPRODUCED (only provenance differs: the command-line
  tag); standard output identical to FreeSurfer's on ds000005's call (the slice counts, the
  matrix).
- The whole program: 22 golden cases (every option, the label from the name, `-a`, `-n`, `-h`, a
  `float` input, `-new`, a label without voxels, the limits, the failures) give the official
  program's value with `reproduce`; four more cases against the official program (`prog.py
  --extra`): FS-1395, FS-1340, `FS_GII=.gii` (the GIFTI file) and `-no-new` with it: all the same.
- Memory (`tests/parity/test_memory_peak.py`, ds000005's filled volume, one thread): 27.0 MiB
  (`reproduce`) and 26.8 MiB (`fix`) against FreeSurfer's 34.0 MiB, both hemispheres.
- Speed: FreeSurfer's `mri_tessellate` has no OpenMP loop of its own; §4 has the figures at 1, 4
  and 8 threads. The port tests the twelve faces of a
  corner only where one of the eight voxels around it holds the label (with `-a`: two different
  values), the same vertices in the same order: ds000005's left hemisphere 0.24 to 0.33 s against
  FreeSurfer's 0.69 to 0.81 s (5 rounds alternating, one thread, three other relays running).

## 4. Speed at equal thread counts

`validation/probes/fs-speed/time_steps.py --steps mri_tessellate mri_tessellate:2` on four recordings (ds000005
classic, ds000228 v8, ds004173 classic, ds005454 v8: 8 steps), FreeSurfer (`OMP_NUM_THREADS`) and the port
(`--n-threads`, `reproduce`) alternating, 5 rounds, medians (track A's relay and the spec writer's relay ran
beside; log `<workspace>/oracles/logs/fs-found-c-r63-tess-runs2.log`): every step 0.24 to 0.27 s against
FreeSurfer's 0.58 to 0.72 s; the 8 steps 2.0 s against 5.5 s (1 thread), 4.8 s (4) and 5.0 s (8). FreeSurfer
is about 10 % faster at 4 and 8 threads than at one (an OpenMP loop in its reading or conversion of the volume);
the port's run is the same at every count (its tessellation has no threads: FreeSurfer's has none).
