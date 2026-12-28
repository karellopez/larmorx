# `mri_brainvol_stats` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-03: the command line, the statistics, the file, the messages and exit statuses, §5 the older version of the statistics
that other programs compute, and the validation plan). Written by the replica's author (track F, relay 2) as the spec writer, for the clean room, which works
from this file, the library modules' specs and black-box runs of the official program only: `specs/freesurfer-surfio.md` (the surface read), `specs/freesurfer-io.md`
(volumes, colour tables), `specs/freesurfer-volume.md` (reading a transform, the voxel-to-RAS matrix, the cached statistics' file), `specs/freesurfer-core.md` (the
argument parser, `fs::fatal`: `error: <text>`).

"Prints" is standard output; "reports" is standard error. recon-all runs `mri_brainvol_stats --subject <subject>` once a subject, in `mri`.

## 1. The command line

FreeSurfer's argument parser with `-s`/`--subject <subject>` (required) and `--sd <folder>`, no help text, no version output of its own (the parser's answers: status 2 for
no arguments or an unknown one, and for `--help` and `-h`, which it does not know; without a subject `No xml string passed.` comes before its message). No `--sd` and no `SUBJECTS_DIR`: `must set SUBJECTS_DIR or specify path with the --sd flag`, status 1. The library's messages name
the program `no name`.

## 2. The run

1. `<sd>/<subject>/mri/aseg.mgz` read (already corrected with the cortical ribbon). `V` is a voxel's volume: the float product of its three sizes. Prints
   `ComputeBrainVolumeStats2 VoxelVol=<%g>, KeepCSF=1`.
2. The volumes inside `surf/lh.white`, `surf/rh.white`, `surf/lh.pial`, `surf/rh.pial` (§3), `mri/brainmask.mgz`, `mri/transforms/talairach.xfm`, read in this order. Any of these that cannot
   be read: `cannot compute vol stats without <file>`, status 1, after its reader's own messages.
3. `$FREESURFER_HOME/ASegStatsLUT.txt` read (failure: prints `ERROR: reading <file>`, status 1).
4. The voxels counted, each count times `V`: **Mask** where the brain mask is above 0. Of the voxels whose label (cut to an integer) is not 0, inside the table's range, not the brain
   stem (16) nor the optic chiasm (85), and named in the table or a cortex (3, 42) or white matter (2, 41) label: **BrainSeg** all of them; **VentChor** 4, 5, 31, 43, 44, 63; **3rd4th5thCSF** 14, 15,
   72, 24; **SubCortGM** the labels of `IsSubCorticalGray` (thalamus, caudate, putamen, pallidum, hippocampus, amygdala, accumbens, ventral diencephalon, substantia nigra, both sides);
   **CC** 251 to 255; **lhCerebralWM** 2 and 78, **rhCerebralWM** 41 and 79, and 77 by its side: left when the first MNI305 coordinate of the voxel is 0 or below; **CerebellumGM** 8, 47;
   **Cerebellum** 7, 8, 46, 47.
   The MNI305 coordinate: the transform's matrix times the voxel-to-RAS matrix (float elements, sums in double), times (column, row, slice, 1).
5. `lhCtxGM = lh pial - lh white`, `rhCtxGM` likewise; half of CC added to each side's white matter; `SupraTent = BrainSeg - Cerebellum`; `SupraTentNotVent = SupraTent - VentChor -
   3rd4th5thCSF`; `BrainSegNotVent = BrainSeg - VentChor - 3rd4th5thCSF`; `TotalGray = SubCortGM + lhCtxGM + rhCtxGM + CerebellumGM`.
6. Prints twenty lines `  #CBVS2 <name, left-aligned in 19> <%10.1f>`: `MaskVol`, `BrainSegVol`, `BrainSegVolNotVent`, `SupraTentVol`, `SupraTentVolNotVent`, `lhWhiteVol`, `lhPialVol`, `lhCtxGM`, `rhWhiteVol`,
   `rhPialVol`, `rhCtxGM`, `lhCerebralWM`, `rhCerebralWM`, `SubCortGMVol`, `CerebellumVol`, `CerebellumGMVol`, `VentChorVol`, `3rd4th5thCSF`, `AllCSF`, `CCVol`.
7. `<sd>/<subject>/stats/brainvol.stats` written: sixteen lines `# Measure <names>, <%.12f>, mm^3` (`specs/freesurfer-volume.md`): BrainSeg, BrainSegNotVent, SupraTent,
   SupraTentNotVent, SubCortGM, lhCtxGM, rhCtxGM, their sum, TotalGray, lhCerebralWM, rhCerebralWM, their sum, Mask, SupraTentNotVent / V (a number of voxels, though the line says
   `mm^3`), BrainSegNotVent again (as the "from Surf" measure), VentChor. Not written: `could not open file <file> for writing`, status 1.

## 3. The volume inside a surface

The double sum over the faces of `(centroid . unit normal) x area`, a third of it: the edges from the first corner, their cross product `n`, its length, the unit normal (`n` times the float
inverse of its length; as it is when the length is below 1.2e-7), the dot product, all in float; the centroid's coordinates the float sum of the corners' over 3 in double, kept as
floats; the area half the length in float. Its sign is turned when the surface's volume geometry has a voxel-to-RAS matrix of positive determinant.

## 4. Threads

FreeSurfer counts on its OpenMP threads. `V` has 24 significant bits, so every partial sum is exact and no count depends on the threads or the order.

## 5. The older statistics (`mris_anatomical_stats`, `mri_segstats` without the cache)

Prints `computing (and caching) brain volume statistics`. The same four surfaces first, `mri/brainmask.mgz`, then `mri/aseg.presurf.mgz` (missing: prints `<file> doesn't exist - using old naming
conventions` and takes `mri/aseg.mgz`, else `mri/aseg.long.mgz`), `mri/ribbon.mgz` when readable (else reports `warning: <file> does not exist - ribbon based measurements will be inaccurate`: the
segmentation stands for it and for the corrected one, and the cortical volumes are 0 in the file). `fixed` is the segmentation with its labels 0, 2, 3, 41, 42 replaced by the ribbon's.
Prints `ComputeBrainVolumeStats using version with fixed volume (VoxelVol=<V as C++ prints it>)`. Counts (times V), with `a` the segmentation's label, `f` the fixed one, `r` the ribbon's:

- CC: `a` 251 to 255; lhGMcor: `r = 3` and `a` not 3, 2, 0; rhGMcor: `r = 42` and `a` not 42, 41, 0; lhWMcor: `r = 2` and `f` not 2, 77, 251 to 255; rhWMcor: `r = 41` and `f` not 41, 77, 251 to 255; SubCortGM of
  `f`; CerebellumGM, Cerebellum, VentChor of `a`; TFFC `a` 14, 15, 72, 24; Vessel `a` 30, 62; OptChiasm `a` 85; CSF `a` 24; BrainSeg `f` not 0 and not 16; Mask; lhGMcount `f` 3; rhGMcount `f` 42; lhWMcount `f` 2,
  78, and 77 in the columns before 128; rhWMcount `f` 41, 79, and 77 from column 128 on; half of CC added to the last two.
- lhCtxGM = lh pial - lh white - lhGMcor; lhCtxWM = lh white - lhWMcor (rh alike). SupraTent = both pial + the correction (`specs/freesurfer-volume.md`, `SupraTentorialVolCorrection`);
  SupraTentNotVent = SupraTent - VentChor. eSTV = the four counts + SubCortGM + VentChor + Vessel; eSTVnv without VentChor; eBSV = eSTV + Cerebellum + CSF + OptChiasm; eBSVnvSurf = lhCtxGM + rhCtxGM + lhCtxWM +
  rhCtxWM + SubCortGM + Cerebellum + Vessel (each sum in the order written); BrainSegNotVent = BrainSeg - VentChor - TFFC; TotalGray = SubCortGM + lhCtxGM + rhCtxGM + CerebellumGM.
- Prints, for lhCtxGM, rhCtxGM, lhCtxWM, rhCtxWM (each against its count), then `SubCortGMVol  %9.3f`, then SupraTentVol (eSTV), SupraTentVolNotVent (eSTVnv), BrainSegVol (eBSV), BrainSegVolNotVent
  (eBSVnvSurf): `<name>: %9.3f (%9.3f)  diff=%7.1f  pctdiff=%6.3f` (the last `100 (v - c) / v`); then `CerebellumVol %9.3f`, `VentChorVol   %9.3f`, `3rd4th5thCSF  %9.3f`, `CSFVol %9.3f, OptChiasmVol %9.3f`,
  `MaskVol %9.3f`.
- The sixteen statistics: BrainSeg, BrainSegNotVent, SupraTent, SupraTentNotVent, SubCortGM, lhCtxGM, rhCtxGM, their sum, TotalGray, lhCtxWM, rhCtxWM, their sum, Mask, eSTVnv, eBSVnvSurf, VentChor.

## 6. The defects

- FS-1639: volumes of different sizes: FreeSurfer reads outside the smaller ones; larmorx takes 0 there in both modes, noted.

## 7. Validation plan (for the clean room)

- The 18 recorded calls: the file each run left, byte for byte, and the official program's streams. The older version through `mris_anatomical_stats -no-th3 -f` without the cache on every third
  run **(observed: the same bytes for the replica)**.
- Black-box cases on small subjects (voxels of 1 and of 1.5 mm^3, every kind of label, each file missing in turn, the parser's answers).
- Speed at 1, 4 and 8 threads against the official program, alternating, on recorded calls; memory against its peak.
