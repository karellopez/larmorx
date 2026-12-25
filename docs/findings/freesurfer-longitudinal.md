# Findings: the longitudinal stream's last programs (FreeSurfer 8.2.0, replicas, track A)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source:
`mri_concatenate_lta/mri_concatenate_lta.cpp`, `mri_map_cpdat/mri_map_cpdat.cpp`, `utils/ctrpoints.cpp`,
`mri_fuse_segmentations/mri_fuse_segmentations.cpp`, `mri_compile_edits/mri_compile_edits.cpp`, `mri_diff/mri_diff.cpp`).
The behaviour: `specs/freesurfer-longitudinal.md`. Relay 84 of track A, 2026-12-23.

## The defects

- **FS-2086** (a crash, rule B). `(LTA *)trans->xform` of the null pointer `TransformRead` returns, and `lta2->type` of
  the one the program's own `ltaMNIreadEx` returns; the test `if (!lta1)` after it is never reached.
- **FS-2087** (memory). `TransformRead` gives a `GCA_MORPH` for a name ending in `.m3z`, `.mgz`, `.nii`; the program casts it
  to an `LTA`. The official program crashed on every case tried.
- **FS-2088** (rule A). Nobody looks at what `ltaMNIwrite`, `MRIwriteControlPoints` and `MRIwrite` return; `mri_diff --avg-diff` and
  `mri_compile_edits`' table use `fopen`'s null pointer (a crash). `mri_diff` by default does the whole comparison, then ends with
  status 1 ("errors encountered", as its help says).
- **FS-2089** (crashes). With `-rmsdiff` two names are left and `argv[3]` is null: `TransformFileNameType(NULL)` in the
  `identity.nofile` branch; `fopen`'s null pointer for the distance's file.
- **FS-2090** (crashes). `atoi(NULL)`, `MRIreadHeader(NULL)`, `sscanf(NULL)`, `strcpy(sdir, NULL)`. `-subject` without its value ends with
  the usage (nothing is left for the names).
- **FS-2091**. `snprintf(fname, STRLEN, ...)` in `mri_compile_edits` prints `main: Truncation on line <n>` and goes on with the cut
  name; a cut folder then overflows a buffer of the volumes' reader (status 134). `sprintf` and `fscanf("%s")` into
  `tmpstr[2000]` in `ctrpoints.cpp`: not compared (memory).
- **FS-2092** (rule A). `GetTalControlPoints` reads each file's `useRealRAS` into `CPUseRealRAS` and never uses it:
  `ControlPoints2TalMatrix` starts from tkregister's coordinates. No script of FreeSurfer 8.2.0 calls `-slf`.
- **FS-2093, FS-2094** (memory). `MRIgetVoxVal` checks negative indices only; `std::vector<double> label_pvals(MAX_CMA_LABELS)` (5,308) is
  indexed with the label. The official program aborted on labels 11101 and -3 (heap corruption).
- **FS-2095** (rule A). `MRIclone(mri_in)`: recon-all's input is `norm.mgz`, bytes. A label above 255 is clipped to 255, `CC_Anterior`, and
  the second pass turns it into white matter. FreeSurfer's own `aseg.mgz` has none above 255: recon-all is not touched.
- **FS-2098** (rule A). `if (maxdiff < diff)` after `diff` lost its absolute value; `maxdiff` starts at `fabs(val1 - val2)` of the first
  voxel whatever the measure is (`--diffabs` of v and -v ended with 106 for that voxel alone).
- **FS-2100** (rule A). `int navg = width * height * depth * nframes`. Read from the source; no case of more than 2^31 values
  was run.
- **FS-2101** (a crash). `GCAMread`'s null pointer; both files are read first.
- **FS-2102** (memory). `MRIapplyEdits` walks the old volume's voxels in all three. The official outputs differ from run to run.
- **FS-1823** (rule A), in `recon-all -show-edits`. `ErrorPrintf`'s messages end in a zero byte (FS-01); `mri_compile_edits` prints one for each volume
  that is not there; `grep mri_compile_edits_found $compile_edits` then says `binary file matches` on standard error and prints nothing, so
  `$vol_edits` is empty. A subject without `brain.finalsurfs.mgz` (one stopped after `-autorecon1`) shows it.

## Kept (rule C)

- `mri_diff --rms` ("over all non-zero voxel") divides all voxels' squares by the number of voxels that are 0 in neither volume. Over those voxels
  alone two volumes could differ and have a mean of 0; both ways are questionable, FreeSurfer's stays.
- `mri_diff --geo-thresh` turns the voxel sizes' check on, not the geometry's; `--segdiff` never changes the exit status; `--notallow-type` and
  `--rgb-thresh` do nothing.
- `mri_fuse_segmentations` leaves a voxel without a label where every weight is 0 in a `double` (at sigma 3 an intensity difference
  above about 115 for every time point), even when all agree. Such voxels lie where the input is masked and the time points are not, or the other
  way round: 0 is the sensible answer there. Counted on the longitudinal reference (ds000114 sub-01, two time points; relay 87): 0 of 16,777,216
  voxels, as the two scans and the base's average are masked alike.
- `mri_compile_edits` takes every voxel of value 1 or 255 for an edit: those are the values the editors write, and intensities of `brain.mgz`
  can have them too.
- A volume with voxels that are not numbers never reaches `mri_diff`: `MRIread` makes them 0 (its warning).

- `mri_diff --diffpct` of two voxels that are 0 is not a number, and so are that voxel of the difference volume and the mean of `--avg-diff` (`-nan`); `--rms` is not a number for two
  equal volumes without a voxel that is above or below 0 in both. Kept. The sign is the official build's on every platform (`larmorx_freesurfer_core::sse`; found by the NaN trap run: on AArch64 the port would have printed `nan`).

## What a crash keeps (fs.io)

`IsDICOM` and `IsSiemensDICOM` call `fflush(stdout)`, and `mri_identify` reaches them for every name whose extension does not
settle the format (a morph's among them): what a program printed before is on the pipe when it crashes later. The port's
`dicom_probe` now flushes there too (found with `gdb` on `mri_diff m1.m3z gone.m3z`).

## Checked

`validation/probes/fs-longitudinal/` (its README): seeds 1 and 2, 4,200 cases, none different with `reproduce` but those where FreeSurfer crashes or
reads memory it does not own; by default different only with a notice. `real.py`: eight calls on ds000005's volumes, the same files.

- `--diag-debug` of `mri_diff` is translated and never compared: it sets a diagnostic flag, which the rule about the licence file keeps out of
  every official run.
