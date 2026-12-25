# Findings: FreeSurfer 8.2.0's `mri_segreg` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source: `mri_segreg/mri_segreg.cpp`,
`utils/mri2.cpp`, `utils/fmriutils.cpp`). The behaviour is in `specs/mri_segreg.md`; the defects' texts in
`larmorx_core::defects` (FS-1925 to FS-1939, FS-2050 to FS-2053).

## 1. The evaluation

`GetSurfCosts` samples every `nsubsamp`-th vertex of four surfaces (`MRIvol2surfVSM`, one thread), the masked ones too, then loops over the
vertices once more. The port takes the counting vertices of each subsampling into arrays once (`cost.rs`, `Points`) and goes through them in
blocks of 64: the affine product (`AffineMV`'s order, `float`), `MRIsampleSeqVolume`'s eight products in `double` in its order, the contrast, `tanh`.
Each thread fills its part of an array; the sums are then taken on one thread in the vertices' order, so the bits are FreeSurfer's for any
number of threads.

- A NaN among the values decides the bits of what is printed (`-nan`), by SSE's operand order. The fast pass does not follow it: when a sum is a NaN the pass is
  done again with the careful operations (`CAREFUL`).
- `tanh` is glibc's with `reproduce`, correctly rounded by default. The cost returned to Powell is a `float`, which hides most of the last bits: on the
  five heads both modes give the same registration (the record).
- `d = sqrt(v->x*v->x + v->y*v->y + v->z*v->z)` with `float` arguments is C++'s `float` square root.
- Volumes of 8 and 16 bits are read into `float`s first (the same values). 32-bit integers are not: `MRIsampleSeqVolume` multiplies the integer in `double`,
  which a `float` cannot hold beyond 2^24. They, the shift maps, the B-spline and the sinc go through fs.surf's `vol2surf` (track F's).
- The B-spline's coefficients are made anew at every call (`MRItoBSpline degree 3` on standard output each time): kept, the lines are part of the output.

## 2. What is printed and not looked at

- `RelativeSurfCost`'s second value (`rcost`) goes to the summary's `RelMinCost` and `RelCostOptimum`; the `RelCost` line of the final costs prints `rcost0`. The `#C#` line prints
  `rmsDiffMean` and `rmsDiffMax` before they are computed. Both kept in both modes: the right numbers stand a few lines away, no program reads these.
- With `--dof 3` `compute_powell_cost` prints `pp[3]` to `pp[5]`, never set: garbage in the lines of new optima; the port prints the starting values. The
  registration is not touched (the probe masks these columns).
- `SegRegCostFile` (`--cost`) is named and passed on, never opened. `n1dmin`, the six `--*-mmd` lists and the sinc's width are never used. `out`, `ipr` and `bpr` neither.
- `Brute force`'s `n` is computed from the angles' range, whatever `--brute_trans` says.

## 3. The defects

- **FS-1925.** `srand48(SynthSeed)` stands before `parse_commandline` ("do this before parse"), with `SynthSeed` still -1, so with the clock's seed.
- **FS-1926.** `nargsused = 1` in the three branches. `bbregister` puts `--mask`, `--no-cortex-label`, `--vsm` after `--init-surf-cost-only` and `--initcost` after `--penalty-abs`.
- **FS-1927.** `nargs` is only looked at for "nothing else"; `argc -= nargs` is missing.
- **FS-1928.** `LabelRead(subject, ...)` asks the environment.
- **FS-1929.** No `fopen` is tested. **FS-1930.** Nor the answers of `regio_write_register`, `LTAwriteEx`, `MRIwrite`.
- **FS-1931.** "Restore" after the brute-force search sets `interpcode = SAMPLE_TRILINEAR` instead of what was asked. `bbregister` always searches, so its `--nearest` is without effect.
- **FS-1932.** `rmsDiffStd` is computed in the right hemisphere's block only.
- **FS-1933.** `lhcost` is filled when `lhcostfile` or `lhcost0file` is set; without `--surf-cost` it still holds the initial costs.
- **FS-1934.** For the same reason the vertices between keep them.
- **FS-1935.** `CTABentryNameToAnnotation(..., lhwm->ct)` in the right hemisphere's block.
- **FS-1936.** `MRIgetVoxVal` beyond the volume. **FS-1937.** `MRIread`'s answer is not tested.
- **FS-1938.** `double pp[12]` is not initialised beyond `dof`; with 4 parameters the official program began at a cost of 10 (rotations of 1e200 degrees) and kept that as its
  optimum in the probe. `--dof -1` ends in `std::bad_alloc`, `--dof -2` in `could not allocate vector(1, -2)`.
- **FS-1939.** `fMRIframe` gives NULL after its message.
- **FS-2050.** `n += nsubsamp`, `x += delta`. `--brute_trans` alone leaves the angles' three numbers 0.
- **FS-2051.** `costs[7] = 10.0` when `nhits == 0`; every evaluation is the same, Powell stops where it began.
- **FS-2052.** `p[PreOptDim]`. **FS-2053.** `pargv[0]` past the end is `NULL`; `--surf` has a second branch that tests it, never reached.

## 4. Kept

- `--label`'s vertices are taken in both hemispheres (the label's file does not say whose it is).
- `--surf` with a file's own name works for the left hemisphere only (the right one stops with the library's message).
- `--init-surf-cost-only` without `--init-surf-cost` is without effect.
- `--regheader` prints `MatrixPrint: mat = NULL!` twice on standard error (the registration is not computed yet when the settings are printed).

## 5. Not reproduced

- File names of 2,000 bytes and more (`sprintf` into `tmpstr[2000]`): glibc's checked copy ends FreeSurfer (`*** buffer overflow detected ***`, status 134). The port takes them in both modes.
- The watched vertex of a diagnostic level (`Gdiag_no`): its value is not printed at each evaluation (a diagnostic setting is never given to the official program).
- `--profile` prints the port's own times.

## 6. The `.lta` names its two volumes the wrong way round (FS-2024; track C, relays 85 and 86)

`--out-reg <file>.lta` writes the matrix of a `register.dat` (from the anatomical volume's tkregister coordinates to the moved
volume's) as an array of tkregister's type, with the anatomical volume as its source and the moved one as its destination
(`mri_segreg.cpp` 914-915). FreeSurfer's readers of that type take the source for the moved volume and the destination for the
anatomical one (`LTAchangeType`), so whatever reads the file applies the matrix between the wrong grids. Measured with FreeSurfer's own
programs on ds000005 (its `rawavg.mgz` registered to itself from the scanner's coordinates, `--nsub 50 --nmax 2`, and then resampled onto
`orig.mgz` with `mri_vol2vol --reg <file>.lta --fstarg`):

| The registration | Correlation with `orig.mgz` |
|---|---|
| `mri_segreg`'s `.lta` as it is; through `lta_convert` | 0.420; 0.420 (the head turned by half a turn: `lta_convert` gives `diag(1, -1, -1)` where the identity is right) |
| the same file with its two geometries exchanged | 0.999 |
| no file (`--regheader`) | 0.999 |

`mri_segreg --init-reg <file>.lta` reads its own file back rightly (it takes the matrix alone). `bbregister` is not touched: it lets
`mri_segreg` write a `register.dat` and has `tkregister2_cmdl` make the `.lta`, so fMRIPrep and recon-all never meet it. **Corrected by
default since 2026-12-25 (rule A)**: the moved volume is the source (with its file's name), the anatomical one the destination, noted;
`reproduce` writes FreeSurfer's file. The same call with the corrected file, read by FreeSurfer's own `mri_vol2vol`: 0.999 (0.420 with
`reproduce`'s); larmorx's `mri_vol2vol` gives the same two values.
