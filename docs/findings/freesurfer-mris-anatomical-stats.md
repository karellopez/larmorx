# FreeSurfer 8.2.0 `mris_anatomical_stats` and `mri_brainvol_stats`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in `specs/mris_anatomical_stats.md`
and `specs/mri_brainvol_stats.md`).

The programs are `mris_anatomical_stats/mris_anatomical_stats.cpp` (1,742 lines) and `mri_brainvol_stats/mri_brainvol_stats.cpp` (47
lines on `utils/cma.cpp`'s `ComputeBrainVolumeStats2`); the replicas are `src/mris_anatomical_stats/` and `src/mri_brainvol_stats/` of
`crates-freesurfer/larmorx-freesurfer-cortex`, on two new files of `larmorx-freesurfer-surf`: `surfvol.rs` (`MRISvolumeInSurf`,
`MRISvolumeTH3`, `MRISsmoothMRI`) and `brainvol.rs` (both versions of the brain volume statistics).

## 1. How the port differs in form

- FreeSurfer loops over 50,000 places for each sum and, for each structure, over every vertex eleven times (the marks set as rips and
  taken back around `MRIScomputeAbsoluteCurvature` and `MRIScomputeCurvatureIndices`; the `-th3` volumes of every structure computed
  again for each). The port sums every structure in one pass: each structure's terms stay in the vertices' order, so the bits are the same.
- `MRIScomputeMetricProperties` runs six times in FreeSurfer; the port leaves out those whose positions have not changed (after `-l`,
  before the white surface).
- The voxel volume is a `float` product (24 bits), so the `+= VoxelVol` sums of `cma.cpp`, also under OpenMP's `reduction`, are exact and the port
  counts whole numbers on its threads.
- `volumes[i] /= 2` before `-th3` overwrites it has no effect.

## 2. The defects' mechanisms

- **FS-1635**: `atoi(argv[2])`, `atof(argv[2])`, `atof(argv[3])`, `strcpy(sdir, argv[2])`, `LabelRead(NULL, argv[2])` with `argv[argc]`. The text options only keep
  the `NULL` and print it (`(null)`); the run then ends with the help because no argument is left.
- **FS-1636**: `MRISreadCurvatureFile(mris, thickness_name)`'s answer is not read; `curv` stays 0.
- **FS-1637**: `fclose(log_fp)` inside the structures' loop, `log_fp` not reset: `fprintf` to and a second `fclose` of a freed `FILE`. Measured: signal 6 (`free():
  double free detected in tcache 2`) on ds000005 sub-01, signal 11 on the golden subject.
- **FS-1638**: `ignore_below` and `ignore_above` were `MRIScomputeCurvatureStats`' arguments, a function nothing calls any more. The default uses its rule (a vertex counts
  unless its thickness is below the first or above the second).
- **FS-1639**: `MRISvolumeTH3` indexes the pial surface with the white one's vertex numbers; `ComputeBrainVolumeStats` and `...2` index the ribbon, the fixed
  segmentation and the brain mask with the segmentation's extent. (A pial surface one vertex short: the memory after it held zeros, the port's stand-in.)
- **FS-1640**: `strcpy(sdir, cp)` into `static char sdir[1024]` (checked). `putenv(str)` then keeps a pointer to a local array: the later `getenv("SUBJECTS_DIR")`
  would read freed stack memory, but nothing asks for it.
- **FS-1641**: `CTABfindAnnotation(NULL, ...)` returns an error and leaves `index` unset; `mris->ct->entries[index]` reads through `NULL` at the first vertex. The message
  meant for it (`no color table loaded`) stands after that loop.
- **FS-1642**: `CTABwriteFileASCII`'s answer is not read.

## 3. Behaviour kept (rule C)

- `-h` reads the intensities' volume and writes a histogram that was only allocated: an empty file. There is no code to correct it by.
- `-nsmooth` smooths the vertices' areas as well, before `MRIScomputeMetricProperties` computes them again.
- `SupraTentVolNotVent/VoxelVol` is written as a volume in `mm^3`; the two differ only for voxels that are not 1 mm^3.
- `ComputeBrainVolumeStats` puts hypointensities (77) on a side by column 128, whatever the volume's size.
- Without the cache the default's supratentorial volumes are lower than FreeSurfer's by the thalamus voxels counted twice in `SupraTentorialVolCorrection` (FS-312): up to 258
  mm^3 on the six heads.
- `mri_segstats`' port stops where it would compute the older statistics (`not ported yet`): `larmorx_freesurfer_surf::brainvol::compute_brain_volume_stats` is that function now
  (`larmorx-freesurfer-volumes` already depends on fs.surf).

## 4. Validation (relay 2, 2026-12-22)

- Golden: `mris_anatomical_stats` and `mri_brainvol_stats` identical to the official programs in every case with `reproduce`.
- Extra (Linux), the recorded calls, the replays, the memory and the speed: `docs/validation/freesurfer-mris-anatomical-stats.md`,
  `docs/validation/freesurfer-mri-brainvol-stats.md`.
