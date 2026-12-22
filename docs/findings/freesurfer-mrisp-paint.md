# FreeSurfer 8.2.0 `mrisp_paint` and the maps on the sphere: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mrisp_paint.md`).

The program is `mrisp_paint/mrisp_paint.cpp` (387 lines); the replica is
`crates-freesurfer/larmorx-freesurfer-cortex/src/mrisp_paint/` on `larmorx-freesurfer-surf`'s new `mrisp.rs`
(`utils/mrisp.cpp`: `MRISPread`, `MRISfromParameterization`, `MRISfromParameterizationBarycentric`,
`MRISnormalizeFromParameterization`, `MRIScoordsFromParameterizationBarycentric`) and `field_code.rs`
(`utils/field_code.cpp`). `mris_curvature -param` runs on the same functions.

## 1. The arithmetic (from the unit oracle's object code, `mrisp.cpp.o`)

- `atan2(vertex->y / b, vertex->x / a)` and `atan2(sqrt(d), z)` with `float` arguments are the C++ overloads: glibc's
  `atan2f` and `sqrtss`. `2 * M_PI + theta` is a `double` sum stored as `float`; `PHI_DIM * phi / PHI_MAX` an `int` times
  a `float` divided by a `double`.
- GCC folds `MRISfromParameterization` into `MRISfromParameterizationBarycentric` (a jump): the source texts are the same but
  for a blank line.
- The four weighted pixels: `addss` adds the first term **to the second** in `MRISfromParameterization`; in
  `MRISnormalizeFromParameterization` the mean's sum keeps the source's order and the variance's adds the partial sum to the
  last term. Only NaN pixels tell them apart (`mrisp.rs`'s `Order`).
- `makeCenteredSphere` clones the surface when the centre is more than 0.1 away; the port moves the surface itself and puts
  its positions back (no copy: FreeSurfer's peak holds two surfaces there).
- `#if 1` in `main` keeps `MRIScoordsFromParameterizationBarycentric`; its message names another function
  (`MRIScoordsToParameterizationBarycentric`).

## 2. The defects' mechanisms

- **FS-1614**: `*IMAGEFseq_pix(ip, x, y, frame)` is `(float *)ip->image + frame * orows * ocols + y * ocols + x` without a
  check. Measured on the atlas (9 pages of 256 x 512 floats): `#9` gives values of -0.99 to 0.98 that belong to another
  block (the surface's), `#20` and `#100` a mix of zeros and pointers read as floats, `#500` and more and `#-1`, `#-3` signal 11
  (the 4.7 MB image is a mapping of its own); on the golden cases' 8 x 16 map (3.5 KB, in the heap) `#-1` ends with status 0.
  Rule B by default; `reproduce` zeros, status 139 for a negative frame of an image of `M_MMAP_THRESHOLD` (128 KiB) or more.
- **FS-1615**: the same macro on a `PFBYTE` (or `PFRGB`) image: 4 bytes read per 1-byte pixel.
- **FS-1616**: `u0 = floor(uf)` of a NaN is `INT_MIN` (`cvttss2si`), `-u0` stays `INT_MIN`: an address 8 GB before the image.
- **FS-1617**: `atoi(argv[2])`, `stricmp(argv[2], ...)`, `strcpy(subjects_dir, argv[2])`, `atoi(argv[4])` on `argv[argc]`
  (`NULL`). `-variance` alone: `argv[3]`, `argv[4]` are `envp[0]`, `envp[1]` (measured: the first environment string in the
  message), `atoi` of which is 0.
- **FS-1618**: `MRISsetNeighborhoodSizeAndDist(mris_var, -1)`, commented "back to max": `cheapAssert(1 <= nsize && nsize <
  4)` in `mrisurf_metricProperties.cpp` 4276 fails always. An older library took a negative size as `max_nsize`; the default
  does that (rule A).
- **FS-1619**: `ErrorExit(ERROR_BADPARM, "%s: could not load file %s\n", fname)`: the first `%s` gets `fname`, the second
  whatever the next argument register holds: signal 11 in `vsnprintf` after `ErrorExit` has written `errno`'s text.
- **FS-1620**: `MRISwriteCurvature`'s and `MRISwrite`'s answers are not read before `exit(0)`.
- **FS-1621**: `static char subjects_dir[STRLEN]` with `__strcpy_chk`.
- **FS-1622** (`mris_curvature -param`): `mrisp = MRISPread(param_file)` is not checked; `mrisp->Ip` through `NULL`.

## 3. What a crash leaves of the standard output

A crash loses what `stdout` still buffers. Every message through `std::cerr` flushes it first (`cerr` is tied to `cout`, which
is synchronised with `stdout`): the runs that end on FS-1618 (the assertion's `fflush`) and FS-1619 keep all of their output,
those that crash in the sampling (FS-1616) lose it unless the sphere was moved (`fs::warning`). `src/stdout.rs` holds the
output with the place of the last flush; `mris_curvature` uses it too.

## 4. Behaviour kept (rule C)

- A column at or past `U_DIM` is folded back without turning its row by half the rows (`MRISPfunctionVal_radiusR` turns it;
  these functions do not): the last half column at the -z pole blends with itself.
- `-NFRAMES` is not implemented; `-n` and the plain branch cut the template's name at its first `#` alike.
- `-variance` normalizes the painted curvatures too before they are written.

## 5. Validation (relay 1, 2026-12-22)

- Golden: 53 cases identical to the official program with `reproduce`; the default adds 6.
- Extra (Linux): 5 cases identical (`validation/probes/fs-cortex/mrisp_paint.py --extra`).
- The recorded calls, the replays, the memory and the speed: `docs/validation/freesurfer-mrisp-paint.md`. The default differs
  from FreeSurfer in the last bits (the correctly rounded `atan2f` against glibc's, GLIBC-07): at most 3.1e-6 of curvatures
  up to 1.6 on the first recorded heads.
