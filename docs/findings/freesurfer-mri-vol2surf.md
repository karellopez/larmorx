# FreeSurfer 8.2.0 `mri_vol2surf`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mri_vol2surf.md`).

The program is `mri_vol2surf/mri_vol2surf.cpp` (2,473 lines); the replica is `crates-freesurfer/larmorx-freesurfer-cortex/src/mri_vol2surf/`
on `larmorx-freesurfer-surf`'s `vol2surf.rs` (`vol2surf_linear`, `MRIvol2surfVSM`, `MRISsampleProfile`, `MRISnorm2Pointset`, `ClosestVertex`).
Its own `MRIvol2surf` is never called.

- **FS-1981**: `MRIvol2surfVSM`'s `ProjType` is 0 for a distance and 1 for a part of the thickness; `main` passes `ProjDistFlag`, 1 for a
  distance. With `--use-new --projdist 1` the thickness is not read (`ProjDistFlag` is set), `curv` is 0 and the white surface itself is sampled.
  `--vol2surf` passes its own number, which is right.
- **FS-1978**: `MRIsincSampleVolume` reads frame 0; the loop over the frames calls it each time. **FS-1979**: `interpolation_code("cubic")` is
  `SAMPLE_CUBIC_BSPLINE`, which `vol2surf_linear`'s `switch` does not have: `srcval` stays 0.
- **FS-1980**: `if (framesave > 0)`. **FS-1982**: each step's sampler sets `SrcHitVol` to 0 first.
- **FS-1983**: `SurfOut->nvertices` before `SurfOut = TrgSurfReg`. **FS-1984**: `TrgSurfReg->nvertices` when no other target was read.
- **FS-1985**: `for (ProjFrac = Min; ProjFrac <= Max; ProjFrac += Delta)`; without a step `MRImultiplyConst(NULL, ...)`.
- **FS-1990**: `mri_sampled` is a byte volume that holds `vno + 1`: `MRIsetVoxVal` keeps at most 255, the comparison with `vno + 1` then never
  holds. **FS-1991**: `int srcval`. **FS-1992**: `MRIgetVoxVal` with rows and slices past the end: rows of other pointers; the official program
  crashed on every black-box case with a point outside, and agrees to the byte with the replica on those without (two cases, 482 vertices).
- **FS-1993**: `LabelMarkSurface` returns at the first vertex out of range; its answer is not read.
- `float2int_src` is never set since the registration is read by `LTAread`: the method in a `register.dat` counts for nothing (rounding), the
  help still says it does (kept, documentation only).
- `ComputeQFWD`'s matrix is printed when `Gdiag_no >= 0`: `--v 0` prints it (compared); a vertex above 0 is a diagnostic level, which the official
  program is never run with here: those lines are from the source alone.
- A vertex outside the volume keeps 0 and counts in the mean of `--projfrac-avg` (rule C: kept; it lowers the values at the edge of a volume
  that does not cover the head).
- `MRISsampleProfile` without a step makes a volume of no frames; FreeSurfer writes an empty list of frames after it, larmorx's writer (fs.io)
  none: 12 bytes, not compared.
- Memory: FreeSurfer allocates `SrcHitVol`, a `float` volume as large as the source (64 MiB for 256^3), and a second array of values per step;
  the port keeps the voxels' numbers and adds in place.

Validation: `docs/validation/freesurfer-mri-vol2surf.md`.
