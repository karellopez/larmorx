# ANTs: what is complete and what is not

Everything ANTs 2.6.5's programs do (on ITK 5.4.5), beside what larmorx does of it. Made by
`validation/investigations/completeness/ants.py` from the originals' source, the parity
suites' cases and runs of both programs; larmorx v0.1.0rc1-4367-g2f0f6c60b. Not edited by hand.

The image formats are those the oracle's build registers: BMP, BioRad, Bruker2dseq, GDCM, GE4, GE5, Gipl, HDF5, JPEG, JPEG2000, LSM, MGH, MINC, MRC, Meta, Nifti, Nrrd, PNG, Stimulate, TIFF, VTK.

## The states

| State | Complete | Meaning |
|---|---|---|
| same | yes | both programs ran on the probe and wrote the same bytes |
| cases | yes | passing parity cases use it (their number is given) |
| both fail | yes | the original fails or crashes on the probe, and larmorx refuses it too |
| differs | no | both ran on the probe and the results differ |
| refused | no | the original does it; larmorx answers that it does not support it yet |
| fails | no | the original does it; larmorx fails with another message |
| missing | no | larmorx has no such operation yet |
| no case | no | larmorx accepts it, and no parity case uses it: nothing proves it |

## The counts

| Program | Items | Complete | Open | same | cases | both fail | differs | refused | fails | missing | no case |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ImageMath | 588 | 273 | 315 | 24 | 196 | 53 | 9 | 133 | 0 | 173 | 0 |
| ThresholdImage | 172 | 66 | 106 | 14 | 11 | 41 | 9 | 96 | 0 | 0 | 1 |
| MultiplyImages | 48 | 16 | 32 | 8 | 4 | 4 | 0 | 31 | 0 | 0 | 1 |
| SmoothImage | 52 | 24 | 28 | 8 | 9 | 7 | 0 | 28 | 0 | 0 | 0 |
| ResampleImage | 63 | 31 | 32 | 8 | 16 | 7 | 0 | 28 | 0 | 0 | 4 |
| ResampleImageBySpacing | 52 | 24 | 28 | 8 | 9 | 7 | 0 | 28 | 0 | 0 | 0 |
| N4BiasFieldCorrection | 66 | 34 | 32 | 8 | 19 | 7 | 0 | 28 | 0 | 0 | 4 |
| DenoiseImage | 66 | 32 | 34 | 7 | 18 | 7 | 1 | 28 | 0 | 0 | 5 |
| Atropos | 89 | 52 | 37 | 7 | 32 | 13 | 1 | 22 | 0 | 0 | 14 |
| antsAI | 80 | 54 | 26 | 7 | 37 | 10 | 0 | 26 | 0 | 0 | 0 |
| antsAffineInitializer | 47 | 19 | 28 | 9 | 4 | 6 | 0 | 28 | 0 | 0 | 0 |
| antsApplyTransforms | 149 | 89 | 60 | 8 | 63 | 18 | 0 | 26 | 9 | 0 | 25 |
| antsRegistration | 169 | 111 | 58 | 8 | 96 | 7 | 0 | 28 | 0 | 0 | 30 |
| **all** | 1641 | 825 | 816 | 124 | 514 | 187 | 20 | 530 | 9 | 173 | 84 |


## ImageMath

### ImageMath: operations (198 of 371 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `m`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `m`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 18 cases |
| `m`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 3 cases |
| `mresample`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `mresample`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 3 cases |
| `mresample`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `+`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `+`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 2 cases |
| `+`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `-`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `-`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 2 cases |
| `-`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `vm`, 2D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `vm`, 3D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `vm`, 4D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `vmresample`, 2D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `vmresample`, 3D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `vmresample`, 4D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `v+`, 2D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `v+`, 3D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `v+`, 4D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `v-`, 2D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `v-`, 3D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `v-`, 4D | ImageMath_Templates.hxx:5821, VImageMath, 139 lines | missing | ANTs writes o.nii.gz |
| `/`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `/`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 5 cases |
| `/`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `^`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `^`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 3 cases |
| `^`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `exp`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `exp`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 4 cases |
| `exp`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `max`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `max`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 2 cases |
| `max`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `abs`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `abs`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `abs`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `addtozero`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `addtozero`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 59 cases |
| `addtozero`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `overadd`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `overadd`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 3 cases |
| `overadd`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `total`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `total`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 3 cases |
| `total`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `vtotal`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `vtotal`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `vtotal`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `mean`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `mean`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 2 cases |
| `mean`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `Decision`, 2D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `Decision`, 3D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 2 cases |
| `Decision`, 4D | ImageMath_Templates.hxx:5583, ImageMath, 182 lines | cases | 1 cases |
| `Neg`, 2D | ImageMath_Templates.hxx:7495, NegativeImage, 666 lines | cases | 1 cases |
| `Neg`, 3D | ImageMath_Templates.hxx:7495, NegativeImage, 666 lines | cases | 4 cases |
| `Neg`, 4D | ImageMath_Templates.hxx:7495, NegativeImage, 666 lines | cases | 1 cases |
| `G`, 2D | ImageMath_Templates.hxx:8161, SmoothImage, 60 lines | cases | 1 cases |
| `G`, 3D | ImageMath_Templates.hxx:8161, SmoothImage, 60 lines | cases | 13 cases |
| `G`, 4D | ImageMath_Templates.hxx:8161, SmoothImage, 60 lines | cases | 1 cases |
| `Convolve`, 2D | ImageMath_Templates.hxx:13282, ConvolveImage, 44 lines | missing | ANTs writes o.nii.gz |
| `Convolve`, 3D | ImageMath_Templates.hxx:13282, ConvolveImage, 44 lines | missing | ANTs writes o.nii.gz |
| `Convolve`, 4D | ImageMath_Templates.hxx:13282, ConvolveImage, 44 lines | missing | ANTs writes o.nii.gz |
| `PeronaMalik`, 2D | ImageMath_Templates.hxx:13232, PMSmoothImage, 50 lines | missing | ANTs writes o.nii.gz |
| `PeronaMalik`, 3D | ImageMath_Templates.hxx:13232, PMSmoothImage, 50 lines | missing | ANTs writes o.nii.gz |
| `PeronaMalik`, 4D | ImageMath_Templates.hxx:13232, PMSmoothImage, 50 lines | missing | ANTs writes o.nii.gz |
| `InPaint`, 2D | ImageMath_Templates.hxx:13326, InPaint, 122 lines | missing | ANTs writes o.nii.gz |
| `InPaint`, 3D | ImageMath_Templates.hxx:13326, InPaint, 122 lines | missing | ANTs writes o.nii.gz |
| `InPaint`, 4D | ImageMath_Templates.hxx:13326, InPaint, 122 lines | missing | ANTs writes o.nii.gz |
| `D`, 2D | ImageMath_Templates.hxx:8801, DistanceMap, 37 lines | cases | 1 cases |
| `D`, 3D | ImageMath_Templates.hxx:8801, DistanceMap, 37 lines | cases | 11 cases |
| `D`, 4D | ImageMath_Templates.hxx:8801, DistanceMap, 37 lines | cases | 1 cases |
| `MaurerDistance`, 2D | ImageMath_Templates.hxx:8838, GenerateMaurerDistanceImage, 42 lines | cases | 1 cases |
| `MaurerDistance`, 3D | ImageMath_Templates.hxx:8838, GenerateMaurerDistanceImage, 42 lines | cases | 11 cases |
| `MaurerDistance`, 4D | ImageMath_Templates.hxx:8838, GenerateMaurerDistanceImage, 42 lines | cases | 1 cases |
| `Normalize`, 2D | ImageMath_Templates.hxx:9039, NormalizeImage, 107 lines | cases | 1 cases |
| `Normalize`, 3D | ImageMath_Templates.hxx:9039, NormalizeImage, 107 lines | cases | 11 cases |
| `Normalize`, 4D | ImageMath_Templates.hxx:9039, NormalizeImage, 107 lines | cases | 1 cases |
| `Grad`, 2D | ImageMath_Templates.hxx:9180, GradientImage, 55 lines | cases | 1 cases |
| `Grad`, 3D | ImageMath_Templates.hxx:9180, GradientImage, 55 lines | cases | 6 cases |
| `Grad`, 4D | ImageMath_Templates.hxx:9180, GradientImage, 55 lines | cases | 1 cases |
| `Laplacian`, 2D | ImageMath_Templates.hxx:9235, LaplacianImage, 53 lines | cases | 1 cases |
| `Laplacian`, 3D | ImageMath_Templates.hxx:9235, LaplacianImage, 53 lines | cases | 32 cases |
| `Laplacian`, 4D | ImageMath_Templates.hxx:9235, LaplacianImage, 53 lines | cases | 2 cases |
| `Canny`, 2D | ImageMath_Templates.hxx:9288, CannyImage, 55 lines | missing | ANTs writes o.nii.gz |
| `Canny`, 3D | ImageMath_Templates.hxx:9288, CannyImage, 55 lines | missing | ANTs writes o.nii.gz |
| `Canny`, 4D | ImageMath_Templates.hxx:9288, CannyImage, 55 lines | missing | ANTs writes o.nii.gz |
| `LabelSurfaceArea`, 2D | ImageMath_Templates.hxx:5229, LabelSurfaceArea, 60 lines | missing | ANTs writes o.nii.gz |
| `LabelSurfaceArea`, 3D | ImageMath_Templates.hxx:5229, LabelSurfaceArea, 60 lines | missing | ANTs writes o.nii.gz |
| `LabelSurfaceArea`, 4D | ImageMath_Templates.hxx:5229, LabelSurfaceArea, 60 lines | missing | ANTs writes o.nii.gz |
| `PH`, 2D | ImageMath_Templates.hxx:9146, PrintHeader, 34 lines | missing | **ANTs writes and prints nothing**, exit 0 |
| `PH`, 3D | ImageMath_Templates.hxx:9146, PrintHeader, 34 lines | missing | **ANTs writes and prints nothing**, exit 0 |
| `PH`, 4D | ImageMath_Templates.hxx:9146, PrintHeader, 34 lines | missing | **ANTs writes and prints nothing**, exit 0 |
| `CenterImage2inImage1`, 2D | ImageMath_Templates.hxx:2262, CenterImage2inImage1, 87 lines | cases | 1 cases |
| `CenterImage2inImage1`, 3D | ImageMath_Templates.hxx:2262, CenterImage2inImage1, 87 lines | cases | 3 cases |
| `CenterImage2inImage1`, 4D | ImageMath_Templates.hxx:2262, CenterImage2inImage1, 87 lines | cases | 1 cases |
| `Byte`, 2D | ImageMath_Templates.hxx:11388, ByteImage, 28 lines | cases | 1 cases |
| `Byte`, 3D | ImageMath_Templates.hxx:11388, ByteImage, 28 lines | cases | 6 cases |
| `Byte`, 4D | ImageMath_Templates.hxx:11388, ByteImage, 28 lines | cases | 1 cases |
| `ReflectionMatrix`, 2D | ImageMath_Templates.hxx:339, ReflectionMatrix, 63 lines | missing | ANTs writes o.mat |
| `ReflectionMatrix`, 3D | ImageMath_Templates.hxx:339, ReflectionMatrix, 63 lines | missing | ANTs writes o.mat |
| `ReflectionMatrix`, 4D | ImageMath_Templates.hxx:339, ReflectionMatrix, 63 lines | missing | ANTs writes o.mat |
| `MakeAffineTransform`, 2D | ImageMath_Templates.hxx:402, MakeAffineTransform, 27 lines | missing | ANTs writes o.mat |
| `MakeAffineTransform`, 3D | ImageMath_Templates.hxx:402, MakeAffineTransform, 27 lines | missing | ANTs writes o.mat |
| `MakeAffineTransform`, 4D | ImageMath_Templates.hxx:402, MakeAffineTransform, 27 lines | missing | ANTs writes o.mat |
| `ClosestSimplifiedHeaderMatrix`, 2D | ImageMath_Templates.hxx:291, ClosestSimplifiedHeaderMatrix, 48 lines | cases | 1 cases |
| `ClosestSimplifiedHeaderMatrix`, 3D | ImageMath_Templates.hxx:291, ClosestSimplifiedHeaderMatrix, 48 lines | cases | 4 cases |
| `ClosestSimplifiedHeaderMatrix`, 4D | ImageMath_Templates.hxx:291, ClosestSimplifiedHeaderMatrix, 48 lines | cases | 1 cases |
| `LabelStats`, 2D | ImageMath_Templates.hxx:10762, LabelStats, 155 lines | missing | ANTs writes o.csv |
| `LabelStats`, 3D | ImageMath_Templates.hxx:10762, LabelStats, 155 lines | missing | ANTs writes o.csv |
| `LabelStats`, 4D | ImageMath_Templates.hxx:10762, LabelStats, 155 lines | missing | ANTs writes o.csv |
| `ROIStatistics`, 2D | ImageMath_Templates.hxx:11038, ROIStatistics, 350 lines | missing | ANTs writes o.csv |
| `ROIStatistics`, 3D | ImageMath_Templates.hxx:11038, ROIStatistics, 350 lines | missing | ANTs writes o.csv |
| `ROIStatistics`, 4D | ImageMath_Templates.hxx:11038, ROIStatistics, 350 lines | missing | ANTs writes o.csv |
| `LabelThickness`, 2D | ImageMath_Templates.hxx:10917, LabelThickness, 121 lines | missing | ANTs writes o.nii.gz |
| `LabelThickness`, 3D | ImageMath_Templates.hxx:10917, LabelThickness, 121 lines | missing | ANTs writes o.nii.gz |
| `LabelThickness`, 4D | ImageMath_Templates.hxx:10917, LabelThickness, 121 lines | missing | ANTs writes o.nii.gz |
| `DiceAndMinDistSum`, 2D | ImageMath_Templates.hxx:9920, DiceAndMinDistSum, 333 lines | missing | ANTs writes d.nii.gz, o.nii.gz, o.nii.gz.csv, o.niidice.nii.gz, o.niimds.nii.gz |
| `DiceAndMinDistSum`, 3D | ImageMath_Templates.hxx:9920, DiceAndMinDistSum, 333 lines | missing | ANTs writes d.nii.gz, o.nii.gz, o.nii.gz.csv, o.niidice.nii.gz, o.niimds.nii.gz |
| `DiceAndMinDistSum`, 4D | ImageMath_Templates.hxx:9920, DiceAndMinDistSum, 333 lines | missing | ANTs writes d.nii.gz, o.nii.gz, o.nii.gz.csv, o.niidice.nii.gz, o.niimds.nii.gz |
| `Lipschitz`, 2D | ImageMath_Templates.hxx:10253, Lipschitz, 130 lines | missing | ANTs writes o.nii.gz |
| `Lipschitz`, 3D | ImageMath_Templates.hxx:10253, Lipschitz, 130 lines | missing | ANTs writes o.nii.gz |
| `Lipschitz`, 4D | ImageMath_Templates.hxx:10253, Lipschitz, 130 lines | missing | ANTs writes o.nii.gz |
| `InvId`, 2D | ImageMath_Templates.hxx:10427, InvId, 104 lines | missing | ANTs writes o.nii.gz |
| `InvId`, 3D | ImageMath_Templates.hxx:10427, InvId, 104 lines | missing | ANTs writes o.nii.gz |
| `InvId`, 4D | ImageMath_Templates.hxx:10427, InvId, 104 lines | missing | ANTs writes o.nii.gz |
| `ShiftImageSlicesInTime`, 2D | ImageMath_Templates.hxx:10629, ShiftImageSlicesInTime, 41 lines | cases | 1 cases |
| `ShiftImageSlicesInTime`, 3D | ImageMath_Templates.hxx:10629, ShiftImageSlicesInTime, 41 lines | cases | 3 cases |
| `ShiftImageSlicesInTime`, 4D | ImageMath_Templates.hxx:10629, ShiftImageSlicesInTime, 41 lines | cases | 2 cases |
| `ReplicateImage`, 2D | ImageMath_Templates.hxx:10670, ReplicateImage, 92 lines | cases | 1 cases |
| `ReplicateImage`, 3D | ImageMath_Templates.hxx:10670, ReplicateImage, 92 lines | cases | 1 cases |
| `ReplicateImage`, 4D | ImageMath_Templates.hxx:10670, ReplicateImage, 92 lines | cases | 1 cases |
| `ReplicateDisplacement`, 2D | ImageMath_Templates.hxx:10531, ReplicateDisplacement, 98 lines | missing | ANTs writes o.nii.gz |
| `ReplicateDisplacement`, 3D | ImageMath_Templates.hxx:10531, ReplicateDisplacement, 98 lines | missing | ANTs writes o.nii.gz |
| `ReplicateDisplacement`, 4D | ImageMath_Templates.hxx:10531, ReplicateDisplacement, 98 lines | missing | **ANTs fails on it**: signal 6: ITK ERROR: NiftiImageIO(0x62feaa85e9d0): Can not store a vector image of more than 4 dimensions in a Nifti file. Dimension=5 |
| `GetLargestComponent`, 2D | ImageMath_Templates.hxx:429, GetLargestComponent, 138 lines | cases | 1 cases |
| `GetLargestComponent`, 3D | ImageMath_Templates.hxx:429, GetLargestComponent, 138 lines | cases | 70 cases |
| `GetLargestComponent`, 4D | ImageMath_Templates.hxx:429, GetLargestComponent, 138 lines | cases | 1 cases |
| `ExtractVectorComponent`, 2D | ImageMath_Templates.hxx:10383, ExtractVectorComponent, 44 lines | missing | ANTs writes o.nii.gz |
| `ExtractVectorComponent`, 3D | ImageMath_Templates.hxx:10383, ExtractVectorComponent, 44 lines | missing | ANTs writes o.nii.gz |
| `ExtractVectorComponent`, 4D | ImageMath_Templates.hxx:10383, ExtractVectorComponent, 44 lines | missing | ANTs writes o.nii.gz |
| `ThresholdAtMean`, 2D | ImageMath_Templates.hxx:794, ThresholdAtMean, 59 lines | cases | 1 cases |
| `ThresholdAtMean`, 3D | ImageMath_Templates.hxx:794, ThresholdAtMean, 59 lines | cases | 4 cases |
| `ThresholdAtMean`, 4D | ImageMath_Templates.hxx:794, ThresholdAtMean, 59 lines | cases | 2 cases |
| `SetTimeSpacing`, 2D | ImageMath_Templates.hxx:853, SetTimeSpacing, 29 lines | cases | 1 cases |
| `SetTimeSpacing`, 3D | ImageMath_Templates.hxx:853, SetTimeSpacing, 29 lines | cases | 1 cases |
| `SetTimeSpacing`, 4D | ImageMath_Templates.hxx:853, SetTimeSpacing, 29 lines | cases | 2 cases |
| `SetTimeSpacingWarp`, 2D | ImageMath_Templates.hxx:882, SetTimeSpacingWarp, 30 lines | missing | ANTs writes o.nii.gz |
| `SetTimeSpacingWarp`, 3D | ImageMath_Templates.hxx:882, SetTimeSpacingWarp, 30 lines | missing | ANTs writes o.nii.gz |
| `SetTimeSpacingWarp`, 4D | ImageMath_Templates.hxx:882, SetTimeSpacingWarp, 30 lines | missing | ANTs writes o.nii.gz |
| `FlattenImage`, 2D | ImageMath_Templates.hxx:912, FlattenImage, 54 lines | cases | 1 cases |
| `FlattenImage`, 3D | ImageMath_Templates.hxx:912, FlattenImage, 54 lines | cases | 4 cases |
| `FlattenImage`, 4D | ImageMath_Templates.hxx:912, FlattenImage, 54 lines | cases | 1 cases |
| `CorruptImage`, 2D | ImageMath_Templates.hxx:1522, CorruptImage, 53 lines | cases | 1 cases |
| `CorruptImage`, 3D | ImageMath_Templates.hxx:1522, CorruptImage, 53 lines | cases | 4 cases |
| `CorruptImage`, 4D | ImageMath_Templates.hxx:1522, CorruptImage, 53 lines | cases | 1 cases |
| `Where`, 2D | ImageMath_Templates.hxx:1575, Where, 60 lines | cases | 1 cases |
| `Where`, 3D | ImageMath_Templates.hxx:1575, Where, 60 lines | cases | 2 cases |
| `Where`, 4D | ImageMath_Templates.hxx:1575, Where, 60 lines | cases | 1 cases |
| `Finite`, 2D | ImageMath_Templates.hxx:757, Finite, 37 lines | cases | 1 cases |
| `Finite`, 3D | ImageMath_Templates.hxx:757, Finite, 37 lines | cases | 2 cases |
| `Finite`, 4D | ImageMath_Templates.hxx:757, Finite, 37 lines | cases | 1 cases |
| `FillHoles`, 2D | ImageMath_Templates.hxx:8880, FillHoles, 159 lines | cases | 1 cases |
| `FillHoles`, 3D | ImageMath_Templates.hxx:8880, FillHoles, 159 lines | cases | 44 cases |
| `FillHoles`, 4D | ImageMath_Templates.hxx:8880, FillHoles, 159 lines | cases | 1 cases |
| `HistogramMatch`, 2D | ImageMath_Templates.hxx:1744, HistogramMatching, 52 lines | cases | 1 cases |
| `HistogramMatch`, 3D | ImageMath_Templates.hxx:1744, HistogramMatching, 52 lines | cases | 8 cases |
| `HistogramMatch`, 4D | ImageMath_Templates.hxx:1744, HistogramMatching, 52 lines | cases | 1 cases |
| `RescaleImage`, 2D | ImageMath_Templates.hxx:1796, RescaleImage, 34 lines | cases | 1 cases |
| `RescaleImage`, 3D | ImageMath_Templates.hxx:1796, RescaleImage, 34 lines | cases | 8 cases |
| `RescaleImage`, 4D | ImageMath_Templates.hxx:1796, RescaleImage, 34 lines | cases | 1 cases |
| `WindowImage`, 2D | ImageMath_Templates.hxx:1830, WindowImage, 38 lines | cases | 1 cases |
| `WindowImage`, 3D | ImageMath_Templates.hxx:1830, WindowImage, 38 lines | cases | 5 cases |
| `WindowImage`, 4D | ImageMath_Templates.hxx:1830, WindowImage, 38 lines | cases | 1 cases |
| `NeighborhoodStats`, 2D | ImageMath_Templates.hxx:1868, NeighborhoodStats, 87 lines | cases | 1 cases |
| `NeighborhoodStats`, 3D | ImageMath_Templates.hxx:1868, NeighborhoodStats, 87 lines | cases | 21 cases |
| `NeighborhoodStats`, 4D | ImageMath_Templates.hxx:1868, NeighborhoodStats, 87 lines | cases | 1 cases |
| `PadImage`, 2D | ImageMath_Templates.hxx:1955, PadImage, 102 lines | cases | 1 cases |
| `PadImage`, 3D | ImageMath_Templates.hxx:1955, PadImage, 102 lines | cases | 112 cases |
| `PadImage`, 4D | ImageMath_Templates.hxx:1955, PadImage, 102 lines | cases | 1 cases |
| `SigmoidImage`, 2D | ImageMath_Templates.hxx:2057, SigmoidImage, 42 lines | cases | 1 cases |
| `SigmoidImage`, 3D | ImageMath_Templates.hxx:2057, SigmoidImage, 42 lines | cases | 5 cases |
| `SigmoidImage`, 4D | ImageMath_Templates.hxx:2057, SigmoidImage, 42 lines | cases | 1 cases |
| `CoordinateComponentImages`, 2D | ImageMath_Templates.hxx:2099, CoordinateComponentImages, 53 lines | cases | 1 cases |
| `CoordinateComponentImages`, 3D | ImageMath_Templates.hxx:2099, CoordinateComponentImages, 53 lines | cases | 1 cases |
| `CoordinateComponentImages`, 4D | ImageMath_Templates.hxx:2099, CoordinateComponentImages, 53 lines | cases | 1 cases |
| `Sharpen`, 2D | ImageMath_Templates.hxx:2152, SharpenImage, 35 lines | missing | ANTs writes o.nii.gz |
| `Sharpen`, 3D | ImageMath_Templates.hxx:2152, SharpenImage, 35 lines | missing | ANTs writes o.nii.gz |
| `Sharpen`, 4D | ImageMath_Templates.hxx:2152, SharpenImage, 35 lines | missing | ANTs writes o.nii.gz |
| `UnsharpMask`, 2D | ImageMath_Templates.hxx:2187, UnsharpMaskImage, 75 lines | cases | 1 cases |
| `UnsharpMask`, 3D | ImageMath_Templates.hxx:2187, UnsharpMaskImage, 75 lines | cases | 4 cases |
| `UnsharpMask`, 4D | ImageMath_Templates.hxx:2187, UnsharpMaskImage, 75 lines | cases | 1 cases |
| `MakeImage`, 2D | ImageMath_Templates.hxx:5113, MakeImage, 116 lines | cases | 1 cases |
| `MakeImage`, 3D | ImageMath_Templates.hxx:5113, MakeImage, 116 lines | cases | 1 cases |
| `MakeImage`, 4D | ImageMath_Templates.hxx:5113, MakeImage, 116 lines | cases | 1 cases |
| `stack`, 2D | ImageMath_Templates.hxx:4916, StackImage, 147 lines | cases | 1 cases |
| `stack`, 3D | ImageMath_Templates.hxx:4916, StackImage, 147 lines | cases | 2 cases |
| `stack`, 4D | ImageMath_Templates.hxx:4916, StackImage, 147 lines | cases | 1 cases |
| `stack2`, 2D | ImageMath_Templates.hxx:5063, Stack2Images, 50 lines | cases | 1 cases |
| `stack2`, 3D | ImageMath_Templates.hxx:5063, Stack2Images, 50 lines | cases | 2 cases |
| `stack2`, 4D | ImageMath_Templates.hxx:5063, Stack2Images, 50 lines | cases | 1 cases |
| `CompareHeadersAndImages`, 2D | ImageMath_Templates.hxx:6802, CompareHeadersAndImages, 693 lines | missing | ANTs writes o.nii.gz |
| `CompareHeadersAndImages`, 3D | ImageMath_Templates.hxx:6802, CompareHeadersAndImages, 693 lines | missing | ANTs writes o.nii.gz |
| `CompareHeadersAndImages`, 4D | ImageMath_Templates.hxx:6802, CompareHeadersAndImages, 693 lines | missing | ANTs writes o.nii.gz |
| `CountVoxelDifference`, 2D | ImageMath_Templates.hxx:9851, CountVoxelDifference, 69 lines | cases | 1 cases |
| `CountVoxelDifference`, 3D | ImageMath_Templates.hxx:9851, CountVoxelDifference, 69 lines | cases | 2 cases |
| `CountVoxelDifference`, 4D | ImageMath_Templates.hxx:9851, CountVoxelDifference, 69 lines | cases | 1 cases |
| `RemoveLabelInterfaces`, 2D | ImageMath_Templates.hxx:9491, RemoveLabelInterfaces, 58 lines | missing | ANTs writes o.nii.gz |
| `RemoveLabelInterfaces`, 3D | ImageMath_Templates.hxx:9491, RemoveLabelInterfaces, 58 lines | missing | ANTs writes o.nii.gz |
| `RemoveLabelInterfaces`, 4D | ImageMath_Templates.hxx:9491, RemoveLabelInterfaces, 58 lines | missing | ANTs writes o.nii.gz |
| `ReplaceVoxelValue`, 2D | ImageMath_Templates.hxx:9549, ReplaceVoxelValue, 46 lines | cases | 2 cases |
| `ReplaceVoxelValue`, 3D | ImageMath_Templates.hxx:9549, ReplaceVoxelValue, 46 lines | cases | 3 cases |
| `ReplaceVoxelValue`, 4D | ImageMath_Templates.hxx:9549, ReplaceVoxelValue, 46 lines | cases | 1 cases |
| `PoissonDiffusion`, 2D | ImageMath_Templates.hxx:9343, PoissonDiffusion, 148 lines | missing | ANTs writes o.nii.gz |
| `PoissonDiffusion`, 3D | ImageMath_Templates.hxx:9343, PoissonDiffusion, 148 lines | missing | ANTs writes o.nii.gz |
| `PoissonDiffusion`, 4D | ImageMath_Templates.hxx:9343, PoissonDiffusion, 148 lines | missing | ANTs writes o.nii.gz |
| `EnumerateLabelInterfaces`, 2D | ImageMath_Templates.hxx:9595, EnumerateLabelInterfaces, 256 lines | missing | ANTs writes o.nii.gz, then ends with signal 6: ITK ERROR: NiftiImageIO(0x5a224e2fa400): ERROR: nifti library failed to write image: faceo.nii.gz |
| `EnumerateLabelInterfaces`, 3D | ImageMath_Templates.hxx:9595, EnumerateLabelInterfaces, 256 lines | missing | ANTs writes o.nii.gz, then ends with signal 6: ITK ERROR: NiftiImageIO(0x5c0f9d79d400): ERROR: nifti library failed to write image: faceo.nii.gz |
| `EnumerateLabelInterfaces`, 4D | ImageMath_Templates.hxx:9595, EnumerateLabelInterfaces, 256 lines | missing | ANTs writes o.nii.gz, then ends with signal 6: ITK ERROR: NiftiImageIO(0x62a59c45b400): ERROR: nifti library failed to write image: faceo.nii.gz |
| `ConvertImageToFile`, 2D | ImageMath_Templates.hxx:11963, ConvertImageToFile, 53 lines | cases | 1 cases |
| `ConvertImageToFile`, 3D | ImageMath_Templates.hxx:11963, ConvertImageToFile, 53 lines | cases | 2 cases |
| `ConvertImageToFile`, 4D | ImageMath_Templates.hxx:11963, ConvertImageToFile, 53 lines | cases | 1 cases |
| `PValueImage`, 2D | ImageMath_Templates.hxx:11416, PValueImage, 59 lines | cases | 1 cases |
| `PValueImage`, 3D | ImageMath_Templates.hxx:11416, PValueImage, 59 lines | cases | 10 cases |
| `PValueImage`, 4D | ImageMath_Templates.hxx:11416, PValueImage, 59 lines | cases | 1 cases |
| `CorrelationUpdate`, 2D | ImageMath_Templates.hxx:12016, CorrelationUpdate, 82 lines | cases | 1 cases |
| `CorrelationUpdate`, 3D | ImageMath_Templates.hxx:12016, CorrelationUpdate, 82 lines | cases | 5 cases |
| `CorrelationUpdate`, 4D | ImageMath_Templates.hxx:12016, CorrelationUpdate, 82 lines | cases | 1 cases |
| `ConvertImageSetToMatrix`, 2D | ImageMath_Templates.hxx:11475, ConvertImageSetToMatrix, 199 lines | missing | ANTs writes o.csv |
| `ConvertImageSetToMatrix`, 3D | ImageMath_Templates.hxx:11475, ConvertImageSetToMatrix, 199 lines | missing | ANTs writes o.csv |
| `ConvertImageSetToMatrix`, 4D | ImageMath_Templates.hxx:11475, ConvertImageSetToMatrix, 199 lines | missing | ANTs writes o.csv |
| `RandomlySampleImageSetToCSV`, 2D | ImageMath_Templates.hxx:11674, RandomlySampleImageSetToCSV, 97 lines | missing | ANTs writes o.csv |
| `RandomlySampleImageSetToCSV`, 3D | ImageMath_Templates.hxx:11674, RandomlySampleImageSetToCSV, 97 lines | missing | ANTs writes o.csv |
| `RandomlySampleImageSetToCSV`, 4D | ImageMath_Templates.hxx:11674, RandomlySampleImageSetToCSV, 97 lines | missing | ANTs writes o.csv |
| `ConvertImageSetToEigenvectors`, 2D | ImageMath_Templates.hxx:11771, ConvertImageSetToEigenvectors, 192 lines | missing | **ANTs fails on it**: signal 11: |
| `ConvertImageSetToEigenvectors`, 3D | ImageMath_Templates.hxx:11771, ConvertImageSetToEigenvectors, 192 lines | missing | **ANTs fails on it**: signal 11: |
| `ConvertImageSetToEigenvectors`, 4D | ImageMath_Templates.hxx:11771, ConvertImageSetToEigenvectors, 192 lines | missing | **ANTs fails on it**: signal 11: |
| `ConvertVectorToImage`, 2D | ImageMath_Templates.hxx:1461, ConvertVectorToImage, 61 lines | cases | 1 cases |
| `ConvertVectorToImage`, 3D | ImageMath_Templates.hxx:1461, ConvertVectorToImage, 61 lines | cases | 1 cases |
| `ConvertVectorToImage`, 4D | ImageMath_Templates.hxx:1461, ConvertVectorToImage, 61 lines | cases | 1 cases |
| `ExtractContours`, 2D | ImageMath_Templates.hxx:8291, ExtractContours, 34 lines | cases | 1 cases |
| `ExtractContours`, 3D | ImageMath_Templates.hxx:8291, ExtractContours, 34 lines | cases | 9 cases |
| `ExtractContours`, 4D | ImageMath_Templates.hxx:8291, ExtractContours, 34 lines | cases | 1 cases |
| `PropagateLabelsThroughMask`, 2D | ImageMath_Templates.hxx:8625, itkPropagateLabelsThroughMask, 176 lines | missing | ANTs writes o.nii.gz |
| `PropagateLabelsThroughMask`, 3D | ImageMath_Templates.hxx:8625, itkPropagateLabelsThroughMask, 176 lines | missing | ANTs writes o.nii.gz |
| `PropagateLabelsThroughMask`, 4D | ImageMath_Templates.hxx:8625, itkPropagateLabelsThroughMask, 176 lines | missing | ANTs writes o.nii.gz |
| `FastMarchingExtension`, 2D | ImageMath_Templates.hxx:8514, FastMarchingExtension, 111 lines | missing | ANTs writes o.nii.gz |
| `FastMarchingExtension`, 3D | ImageMath_Templates.hxx:8514, FastMarchingExtension, 111 lines | missing | ANTs writes o.nii.gz |
| `FastMarchingExtension`, 4D | ImageMath_Templates.hxx:8514, FastMarchingExtension, 111 lines | missing | ANTs writes o.nii.gz |
| `FastMarchingSegmentation`, 2D | ImageMath_Templates.hxx:8325, FastMarchingSegmentation, 11 lines | missing | ANTs prints: o.nii.gz7 This function has been disabled --- see PropagateLabelsThroughMask |
| `FastMarchingSegmentation`, 3D | ImageMath_Templates.hxx:8325, FastMarchingSegmentation, 11 lines | missing | ANTs prints: o.nii.gz7 This function has been disabled --- see PropagateLabelsThroughMask |
| `FastMarchingSegmentation`, 4D | ImageMath_Templates.hxx:8325, FastMarchingSegmentation, 11 lines | missing | ANTs prints: o.nii.gz7 This function has been disabled --- see PropagateLabelsThroughMask |
| `TruncateImageIntensity`, 2D | ImageMath_Templates.hxx:966, TruncateImageIntensity, 154 lines | cases | 1 cases |
| `TruncateImageIntensity`, 3D | ImageMath_Templates.hxx:966, TruncateImageIntensity, 154 lines | cases | 49 cases |
| `TruncateImageIntensity`, 4D | ImageMath_Templates.hxx:966, TruncateImageIntensity, 154 lines | cases | 1 cases |
| `ExtractSlice`, 2D | ImageMath_Templates.hxx:677, ExtractSlice, 80 lines | cases | 1 cases |
| `ExtractSlice`, 3D | ImageMath_Templates.hxx:677, ExtractSlice, 80 lines | cases | 3 cases |
| `ExtractSlice`, 4D | ImageMath_Templates.hxx:677, ExtractSlice, 80 lines | cases | 2 cases |
| `ClusterThresholdVariate`, 2D | ImageMath_Templates.hxx:567, ClusterThresholdVariate, 110 lines | missing | ANTs writes o.nii.gz |
| `ClusterThresholdVariate`, 3D | ImageMath_Templates.hxx:567, ClusterThresholdVariate, 110 lines | missing | ANTs writes o.nii.gz |
| `ClusterThresholdVariate`, 4D | ImageMath_Templates.hxx:567, ClusterThresholdVariate, 110 lines | missing | ANTs writes o.nii.gz |
| `MajorityVoting`, 2D | ImageMath_Templates.hxx:12098, MajorityVoting, 156 lines | cases | 1 cases |
| `MajorityVoting`, 3D | ImageMath_Templates.hxx:12098, MajorityVoting, 156 lines | cases | 5 cases |
| `MajorityVoting`, 4D | ImageMath_Templates.hxx:12098, MajorityVoting, 156 lines | cases | 1 cases |
| `MostLikely`, 2D | ImageMath_Templates.hxx:12254, MostLikely, 60 lines | cases | 1 cases |
| `MostLikely`, 3D | ImageMath_Templates.hxx:12254, MostLikely, 60 lines | cases | 4 cases |
| `MostLikely`, 4D | ImageMath_Templates.hxx:12254, MostLikely, 60 lines | cases | 1 cases |
| `CorrelationVoting`, 2D | ImageMath_Templates.hxx:12456, CorrelationVoting, 167 lines | missing | ANTs writes o.nii.gz |
| `CorrelationVoting`, 3D | ImageMath_Templates.hxx:12456, CorrelationVoting, 167 lines | missing | ANTs writes o.nii.gz |
| `CorrelationVoting`, 4D | ImageMath_Templates.hxx:12456, CorrelationVoting, 167 lines | missing | ANTs writes o.nii.gz |
| `PearsonCorrelation`, 2D | ImageMath_Templates.hxx:12768, PearsonCorrelation, 69 lines | cases | 1 cases |
| `PearsonCorrelation`, 3D | ImageMath_Templates.hxx:12768, PearsonCorrelation, 69 lines | cases | 7 cases |
| `PearsonCorrelation`, 4D | ImageMath_Templates.hxx:12768, PearsonCorrelation, 69 lines | cases | 1 cases |
| `Translate`, 2D | ImageMath_Templates.hxx:12893, Translate, 41 lines | cases | 1 cases |
| `Translate`, 3D | ImageMath_Templates.hxx:12893, Translate, 41 lines | cases | 4 cases |
| `Translate`, 4D | ImageMath_Templates.hxx:12893, Translate, 41 lines | cases | 1 cases |
| `NeighborhoodCorrelation`, 2D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -0.127678 |
| `NeighborhoodCorrelation`, 3D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -0.0455864 |
| `NeighborhoodCorrelation`, 4D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -0.016808 |
| `NormalizedCorrelation`, 2D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -4.19061e-06 |
| `NormalizedCorrelation`, 3D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -0.00020146 |
| `NormalizedCorrelation`, 4D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -1.16247e-05 |
| `Demons`, 2D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | **ANTs writes and prints nothing**, exit 0 |
| `Demons`, 3D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | **ANTs writes and prints nothing**, exit 0 |
| `Demons`, 4D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | **ANTs writes and prints nothing**, exit 0 |
| `Mattes`, 2D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -0.183607 |
| `Mattes`, 3D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -0.0141241 |
| `Mattes`, 4D | ImageMath_Templates.hxx:12623, ImageMetrics, 145 lines | missing | ANTs prints: -0.00141733 |
| `MinMaxMean`, 2D | ImageMath_Templates.hxx:12934, MinMaxMean, 230 lines | cases | 1 cases |
| `MinMaxMean`, 3D | ImageMath_Templates.hxx:12934, MinMaxMean, 230 lines | cases | 1 cases |
| `MinMaxMean`, 4D | ImageMath_Templates.hxx:12934, MinMaxMean, 230 lines | cases | 1 cases |
| `PureTissueN4WeightMask`, 2D | ImageMath_Templates.hxx:13164, PureTissueN4WeightMask, 68 lines | missing | ANTs writes o.nii.gz |
| `PureTissueN4WeightMask`, 3D | ImageMath_Templates.hxx:13164, PureTissueN4WeightMask, 68 lines | missing | ANTs writes o.nii.gz |
| `PureTissueN4WeightMask`, 4D | ImageMath_Templates.hxx:13164, PureTissueN4WeightMask, 68 lines | missing | ANTs writes o.nii.gz |
| `BlobDetector`, 2D | ImageMath_Templates.hxx:13911, BlobDetector, 265 lines | missing | ANTs writes o.nii.gz |
| `BlobDetector`, 3D | ImageMath_Templates.hxx:13911, BlobDetector, 265 lines | missing | ANTs writes o.nii.gz |
| `BlobDetector`, 4D | ImageMath_Templates.hxx:13911, BlobDetector, 265 lines | missing | ANTs writes o.nii.gz |
| `MatchBlobs`, 2D | ImageMath_Templates.hxx:14176, MatchBlobs, 258 lines | missing | ANTs writes o.nii.gzconf2.nii.gz, o.nii.gzlm1.nii.gz, o.nii.gzlm2.nii.gz, temp_corrmat.csv, temp_distmat2.csv |
| `MatchBlobs`, 3D | ImageMath_Templates.hxx:14176, MatchBlobs, 258 lines | missing | ANTs writes o.nii.gzconf2.nii.gz, o.nii.gzlm1.nii.gz, o.nii.gzlm2.nii.gz, temp_corrmat.csv, temp_distmat2.csv |
| `MatchBlobs`, 4D | ImageMath_Templates.hxx:14176, MatchBlobs, 258 lines | missing | **ANTs fails on it**: exit 124: stopped after 120 s |
| `Project`, 2D | ImageMath_Templates.hxx:12837, Project, 56 lines | cases | 1 cases |
| `Project`, 3D | ImageMath_Templates.hxx:12837, Project, 56 lines | cases | 12 cases |
| `Project`, 4D | ImageMath_Templates.hxx:12837, Project, 56 lines | cases | 1 cases |
| `ComponentToVector`, 2D | ImageMath_Templates.hxx:5960, ComponentToVector, 51 lines | missing | ANTs writes o.nii.gz |
| `ComponentToVector`, 3D | ImageMath_Templates.hxx:5960, ComponentToVector, 51 lines | missing | ANTs writes o.nii.gz |
| `ComponentToVector`, 4D | ImageMath_Templates.hxx:5960, ComponentToVector, 51 lines | missing | ANTs writes o.nii.gz |
| `TileImages`, 2D | ImageMath_Templates.hxx:1120, TileImages, 130 lines | cases | 3 cases |
| `TimeSeriesRegionCorr`, 2D | ImageMath_Templates.hxx:3199, TimeSeriesRegionCorr, 135 lines | missing | ANTs writes o.nii.gz |
| `TimeSeriesRegionSCCA`, 2D | ImageMath_Templates.hxx:3024, TimeSeriesRegionSCCA, 175 lines | missing | **ANTs fails on it**: signal 11: |
| `AverageLabels`, 2D | ImageMath_Templates.hxx:12377, AverageLabels, 79 lines | both fail | 1 cases: ANTs fails whatever it is given; larmorx's default does it |
| `AverageLabels`, 3D | ImageMath_Templates.hxx:12377, AverageLabels, 79 lines | cases | 1 cases |
| `Check3TissueLabeling`, 2D | ImageMath_Templates.hxx:13569, Check3TissueLabeling, 342 lines | missing | ANTs writes o.nii.gz |
| `Check3TissueLabeling`, 3D | ImageMath_Templates.hxx:13569, Check3TissueLabeling, 342 lines | missing | ANTs writes o.nii.gz |
| `oldPropagateLabelsThroughMask`, 2D | ImageMath_Templates.hxx:8336, PropagateLabelsThroughMask, 178 lines | missing | ANTs writes o.nii.gz, o_label.nii.gz, o_speed.nii.gz |
| `oldPropagateLabelsThroughMask`, 3D | ImageMath_Templates.hxx:8336, PropagateLabelsThroughMask, 178 lines | missing | ANTs writes o.nii.gz, o_label.nii.gz, o_speed.nii.gz |
| `SetOrGetPixel`, 2D | ImageMath_Templates.hxx:1635, SetOrGetPixel, 109 lines | cases | 2 cases |
| `SetOrGetPixel`, 3D | ImageMath_Templates.hxx:1635, SetOrGetPixel, 109 lines | cases | 4 cases |
| `STAPLE`, 2D | ImageMath_Templates.hxx:12314, STAPLE, 63 lines | missing | ANTs writes o0001.nii.gz, o0002.nii.gz, o0003.nii.gz |
| `STAPLE`, 3D | ImageMath_Templates.hxx:12314, STAPLE, 63 lines | missing | ANTs writes o0001.nii.gz, o0002.nii.gz, o0003.nii.gz |
| `KinematicTensor`, 2D | ImageMath_Templates.hxx:14434, KinematicTensor, 158 lines | missing | ANTs writes o.nii.gz |
| `KinematicTensor`, 3D | ImageMath_Templates.hxx:14434, KinematicTensor, 158 lines | missing | ANTs writes o.nii.gz |
| `ConvertLandmarkFile`, 3D | ImageMath_Templates.hxx:1250, ConvertLandmarkFile, 44 lines | missing | ANTs writes o.vtk |
| `ConvertLandmarkFile`, 4D | ImageMath_Templates.hxx:1250, ConvertLandmarkFile, 44 lines | missing | ANTs writes o.vtk |
| `PASLQuantifyCBF`, 3D | ImageMath_Templates.hxx:3334, PASLQuantifyCBF, 87 lines | missing | **ANTs fails on it**: signal 6: ITK ERROR: PulsedArterialSpinLabeledCerebralBloodFlowImageFilter(0x64fa39e73d60): Subclass should override this method!!! If old behavior is desired invoke this |
| `PASLQuantifyCBF`, 4D | ImageMath_Templates.hxx:3334, PASLQuantifyCBF, 87 lines | missing | **ANTs fails on it**: signal 6: ITK ERROR: PulsedArterialSpinLabeledCerebralBloodFlowImageFilter(0x55e1e88b1d60): Subclass should override this method!!! If old behavior is desired invoke this |
| `PASL`, 3D | ImageMath_Templates.hxx:3805, PASL, 195 lines | missing | ANTs writes o.nii.gz |
| `PASL`, 4D | ImageMath_Templates.hxx:3805, PASL, 195 lines | missing | ANTs writes o.nii.gz |
| `pCASL`, 3D | ImageMath_Templates.hxx:4000, pCASL, 193 lines | missing | ANTs writes o.nii.gz |
| `pCASL`, 4D | ImageMath_Templates.hxx:4000, pCASL, 193 lines | missing | ANTs writes o.nii.gz |
| `TriPlanarView`, 3D | ImageMath_Templates.hxx:1294, TriPlanarView, 167 lines | cases | 5 cases |
| `TriPlanarView`, 4D | ImageMath_Templates.hxx:1294, TriPlanarView, 167 lines | cases | 1 cases |
| `4DTensorTo3DTensor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `ComponentTo3DTensor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `FuseNImagesIntoNDVectorField`, 3D | ImageMath_Templates.hxx:5765, FuseNImagesIntoNDVectorField, 56 lines | missing | ANTs writes o.nii.gz |
| `ExtractComponentFrom3DTensor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `FSLTensorToITK`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `ITKTensorToFSL`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `MTR`, 3D | ImageMath_Templates.hxx:4193, MTR, 58 lines | missing | ANTs writes o.nii.gz |
| `SmoothTensorImage`, 3D | ImageMath_Templates.hxx:6011, SmoothTensorImage, 33 lines | missing | ANTs writes o.nii.gz |
| `TensorAxialDiffusion`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorColor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorEigenvalue`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorFA`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorFANumerator`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorFADenominator`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorIOTest`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorMask`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorMeanDiffusion`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorRadialDiffusion`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorToLocalSpace`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorToPhysicalSpace`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorToVectorComponent`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `TensorToVector`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `ValidTensor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `AverageOverDimension`, 4D | ImageMath_Templates.hxx:2983, AverageOverDimension, 41 lines | cases | 5 cases |
| `CompCorrAuto`, 4D | ImageMath_Templates.hxx:4251, CompCorrAuto, 295 lines | missing | **ANTs fails on it**: signal 11: |
| `ComputeTimeSeriesLeverage`, 4D | ImageMath_Templates.hxx:3502, ComputeTimeSeriesLeverage, 136 lines | missing | ANTs writes o.csv |
| `nvols`, 4D | ImageMath_Templates.hxx:9146, PrintHeader, 34 lines | cases | 1 cases |
| `SliceTimingCorrection`, 4D | ImageMath_Templates.hxx:2857, SliceTimingCorrection, 126 lines | missing | ANTs prints: Slice Dimension Size = 12 |
| `SplitAlternatingTimeSeries`, 4D | ImageMath_Templates.hxx:2805, SplitAlternatingTimeSeries, 52 lines | both fail | 1 cases: ANTs fails whatever it is given; larmorx's default does it |
| `ThreeTissueConfounds`, 4D | ImageMath_Templates.hxx:4546, ThreeTissueConfounds, 370 lines | missing | ANTs writes o_compcorr.csv |
| `TimeSeriesMask`, 4D | ImageMath_Templates.hxx:2349, TimeSeriesMask, 57 lines | cases | 3 cases |
| `TimeSeriesAssemble`, 4D | ImageMath_Templates.hxx:2481, TimeSeriesAssemble, 86 lines | cases | 3 cases |
| `TimeSeriesDisassemble`, 4D | ImageMath_Templates.hxx:2406, TimeSeriesDisassemble, 75 lines | cases | 2 cases |
| `TimeSeriesInterpolationSubtraction`, 4D | ImageMath_Templates.hxx:2701, TimeSeriesInterpolationSubtraction, 104 lines | missing | ANTs writes o.nii.gz, then ends with signal 6: double free or corruption (!prev) |
| `TimeSeriesSimpleSubtraction`, 4D | ImageMath_Templates.hxx:2644, TimeSeriesSimpleSubtraction, 57 lines | cases | 3 cases |
| `TimeSeriesSubset`, 4D | ImageMath_Templates.hxx:2567, TimeSeriesSubset, 77 lines | cases | 3 cases |
| `TimeSeriesToMatrix`, 4D | ImageMath_Templates.hxx:3638, TimeSeriesToMatrix, 167 lines | missing | ANTs writes o.csv |

### ImageMath: operations named only by the help (4 of 4 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `TimeSeriesSurroundSubtraction` | ImageMath.cxx:288 | both fail | no dispatch table has it: 'not found or not supported', exit 1, in both |
| `TimeSeriesSincSubtraction` | ImageMath.cxx:291 | both fail | no dispatch table has it: 'not found or not supported', exit 1, in both |
| `FrobeniusNormOfMatrixDifference` | ImageMath.cxx:442 | both fail | no dispatch table has it: 'not found or not supported', exit 1, in both |
| `ConvertToGaussian` | ImageMath.cxx:462 | both fail | no dispatch table has it: 'not found or not supported', exit 1, in both |

### ImageMath: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Dimension 1 is not supported |
| 1D vector image | exit 1 | both fail | the original: exit 1: Dimension 1 is not supported |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Dimension 1 is not supported |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Dimension 5 is not supported |

### ImageMath: formats written (40 of 117 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D float | signal 6 | both fail | the original: signal 6: ITK ERROR: BMPImageIO(0x56ec3df1ea40): BMPImageIO supports unsigned char only |
| BMP `.bmp`, 3D float | signal 6 | both fail | the original: signal 6: ITK ERROR: BMPImageIO(0x5ee8df582500): BMPImageIO cannot write images with a dimension != 2 |
| BMP `.bmp`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: BMPImageIO(0x5a62f8abdcc0): BMPImageIO cannot write images with a dimension != 2 |
| BioRad `.pic`, 2D float | signal 6 | both fail | the original: signal 6: ITK ERROR: BioRadImageIO(0x5b7aa1106520): Component type not supported. |
| BioRad `.pic`, 3D float | signal 6 | both fail | the original: signal 6: ITK ERROR: BioRadImageIO(0x5da6dfb0c520): Component type not supported. |
| BioRad `.pic`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: BioRadImageIO(0x5d3a021a2520): BioRad Writer can only write 2 or 3-dimensional images |
| GDCM `.dcm`, 2D float | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x617271355be0): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dcm`, 3D float | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x5ba1c7782be0): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dcm`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x587300dadbe0): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dicom`, 2D float | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x57d1057c6be0): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dicom`, 3D float | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x5a5266373be0): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dicom`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x5740c6fdcbe0): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| HDF5 `.hdf`, 2D float | writes o.hdf | refused | larmorx: cannot write 'o.hdf': o.hdf: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf`, 3D float | writes o.hdf | refused | larmorx: cannot write 'o.hdf': o.hdf: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf`, 4D float | writes o.hdf | refused | larmorx: cannot write 'o.hdf': o.hdf: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h4`, 2D float | writes o.h4 | refused | larmorx: cannot write 'o.h4': o.h4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h4`, 3D float | writes o.h4 | refused | larmorx: cannot write 'o.h4': o.h4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h4`, 4D float | writes o.h4 | refused | larmorx: cannot write 'o.h4': o.h4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf4`, 2D float | writes o.hdf4 | refused | larmorx: cannot write 'o.hdf4': o.hdf4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf4`, 3D float | writes o.hdf4 | refused | larmorx: cannot write 'o.hdf4': o.hdf4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf4`, 4D float | writes o.hdf4 | refused | larmorx: cannot write 'o.hdf4': o.hdf4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h5`, 2D float | writes o.h5 | refused | larmorx: cannot write 'o.h5': o.h5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h5`, 3D float | writes o.h5 | refused | larmorx: cannot write 'o.h5': o.h5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h5`, 4D float | writes o.h5 | refused | larmorx: cannot write 'o.h5': o.h5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf5`, 2D float | writes o.hdf5 | refused | larmorx: cannot write 'o.hdf5': o.hdf5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf5`, 3D float | writes o.hdf5 | refused | larmorx: cannot write 'o.hdf5': o.hdf5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf5`, 4D float | writes o.hdf5 | refused | larmorx: cannot write 'o.hdf5': o.hdf5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he4`, 2D float | writes o.he4 | refused | larmorx: cannot write 'o.he4': o.he4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he4`, 3D float | writes o.he4 | refused | larmorx: cannot write 'o.he4': o.he4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he4`, 4D float | writes o.he4 | refused | larmorx: cannot write 'o.he4': o.he4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he5`, 2D float | writes o.he5 | refused | larmorx: cannot write 'o.he5': o.he5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he5`, 3D float | writes o.he5 | refused | larmorx: cannot write 'o.he5': o.he5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he5`, 4D float | writes o.he5 | refused | larmorx: cannot write 'o.he5': o.he5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hd5`, 2D float | writes o.hd5 | refused | larmorx: cannot write 'o.hd5': o.hd5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hd5`, 3D float | writes o.hd5 | refused | larmorx: cannot write 'o.hd5': o.hd5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hd5`, 4D float | writes o.hd5 | refused | larmorx: cannot write 'o.hd5': o.hd5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG `.jpg`, 2D float | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x58849b8f0120): JPEG supports unsigned char only |
| JPEG `.jpg`, 3D float | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x565e0f310120): JPEG Writer can only write 2-dimensional images |
| JPEG `.jpg`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x58296054c120): JPEG Writer can only write 2-dimensional images |
| JPEG `.jpeg`, 2D float | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x587777ed3120): JPEG supports unsigned char only |
| JPEG `.jpeg`, 3D float | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x63501513a120): JPEG Writer can only write 2-dimensional images |
| JPEG `.jpeg`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x62b4facb4120): JPEG Writer can only write 2-dimensional images |
| JPEG2000 `.j2k`, 2D float | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.j2k`, 3D float | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.j2k`, 4D float | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jp2`, 2D float | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jp2`, 3D float | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jp2`, 4D float | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jpt`, 2D float | signal 6 | both fail | the original: signal 6: Reason: opj_create_compress(CODEC_JPT) returns nullptr |
| JPEG2000 `.jpt`, 3D float | signal 6 | both fail | the original: signal 6: Reason: opj_create_compress(CODEC_JPT) returns nullptr |
| JPEG2000 `.jpt`, 4D float | signal 6 | both fail | the original: signal 6: Reason: opj_create_compress(CODEC_JPT) returns nullptr |
| LSM `.lsm`, 2D float | signal 6 | both fail | the original: signal 6: ITK ERROR: LSMImageIO(0x5efb1f0035d0): TIFF supports unsigned char and unsigned short |
| LSM `.lsm`, 3D float | signal 6 | both fail | the original: signal 6: ITK ERROR: LSMImageIO(0x5cdf884c65d0): TIFF supports unsigned char and unsigned short |
| LSM `.lsm`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: LSMImageIO(0x63b9ae9e65d0): TIFF supports unsigned char and unsigned short |
| MGH `.mgh`, 2D float | writes o.mgh | refused | larmorx: cannot write 'o.mgh': o.mgh: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgh`, 3D float | writes o.mgh | refused | larmorx: cannot write 'o.mgh': o.mgh: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgh`, 4D float | writes o.mgh | refused | larmorx: cannot write 'o.mgh': o.mgh: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgz`, 2D float | writes o.mgz | refused | larmorx: cannot write 'o.mgz': o.mgz: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgz`, 3D float | writes o.mgz | refused | larmorx: cannot write 'o.mgz': o.mgz: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgz`, 4D float | writes o.mgz | refused | larmorx: cannot write 'o.mgz': o.mgz: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc`, 2D float | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc`, 3D float | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc`, 4D float | signal 11 | both fail | the original: signal 11: |
| MINC `.mnc2`, 2D float | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc2`, 3D float | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc2`, 4D float | signal 11 | both fail | the original: signal 11: |
| MRC `.mrc`, 2D float | writes o.mrc | refused | larmorx: cannot write 'o.mrc': o.mrc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.mrc`, 3D float | writes o.mrc | refused | larmorx: cannot write 'o.mrc': o.mrc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.mrc`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: MRCImageIO(0x594d6575b5b0): MRC Writer can not write more than 3-dimensional images |
| MRC `.rec`, 2D float | writes o.rec | refused | larmorx: cannot write 'o.rec': o.rec: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.rec`, 3D float | writes o.rec | refused | larmorx: cannot write 'o.rec': o.rec: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.rec`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: MRCImageIO(0x62c01b2525b0): MRC Writer can not write more than 3-dimensional images |
| Meta `.mha`, 2D float | writes o.mha | refused | larmorx: cannot write 'o.mha': o.mha: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mha`, 3D float | writes o.mha | refused | larmorx: cannot write 'o.mha': o.mha: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mha`, 4D float | writes o.mha | refused | larmorx: cannot write 'o.mha': o.mha: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mhd`, 2D float | writes o.mhd, o.zraw | refused | larmorx: cannot write 'o.mhd': o.mhd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mhd`, 3D float | writes o.mhd, o.zraw | refused | larmorx: cannot write 'o.mhd': o.mhd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mhd`, 4D float | writes o.mhd, o.zraw | refused | larmorx: cannot write 'o.mhd': o.mhd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nia`, 2D float | writes o.nia | refused | larmorx: cannot write 'o.nia': o.nia: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nia`, 3D float | writes o.nia | refused | larmorx: cannot write 'o.nia': o.nia: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nia`, 4D float | writes o.nia | refused | larmorx: cannot write 'o.nia': o.nia: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nii`, 2D float | writes o.nii | same |  |
| Nifti `.nii`, 3D float | writes o.nii | same |  |
| Nifti `.nii`, 4D float | writes o.nii | same |  |
| Nifti `.nii.gz`, 2D float | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D float | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 4D float | writes o.nii.gz | same |  |
| Nifti `.hdr`, 2D float | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.hdr`, 3D float | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.hdr`, 4D float | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img`, 2D float | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img`, 3D float | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img`, 4D float | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img.gz`, 2D float | writes o.hdr.gz, o.img.gz | differs | the files differ: o.hdr.gz |
| Nifti `.img.gz`, 3D float | writes o.hdr.gz, o.img.gz | differs | the files differ: o.hdr.gz |
| Nifti `.img.gz`, 4D float | writes o.hdr.gz, o.img.gz | differs | the files differ: o.hdr.gz |
| Nrrd `.nrrd`, 2D float | writes o.nrrd | refused | larmorx: cannot write 'o.nrrd': o.nrrd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nrrd`, 3D float | writes o.nrrd | refused | larmorx: cannot write 'o.nrrd': o.nrrd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nrrd`, 4D float | writes o.nrrd | refused | larmorx: cannot write 'o.nrrd': o.nrrd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nhdr`, 2D float | writes o.nhdr, o.raw.gz | refused | larmorx: cannot write 'o.nhdr': o.nhdr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nhdr`, 3D float | writes o.nhdr, o.raw.gz | refused | larmorx: cannot write 'o.nhdr': o.nhdr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nhdr`, 4D float | writes o.nhdr, o.raw.gz | refused | larmorx: cannot write 'o.nhdr': o.nhdr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| PNG `.png`, 2D float | signal 6 | both fail | the original: signal 6: PNG supports unsigned char and unsigned short |
| PNG `.png`, 3D float | signal 6 | both fail | the original: signal 6: PNG supports unsigned char and unsigned short |
| PNG `.png`, 4D float | signal 6 | both fail | the original: signal 6: PNG supports unsigned char and unsigned short |
| Stimulate `.spr`, 2D float | writes o.sdt, o.spr | refused | larmorx: cannot write 'o.spr': o.spr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Stimulate `.spr`, 3D float | writes o.sdt, o.spr | refused | larmorx: cannot write 'o.spr': o.spr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Stimulate `.spr`, 4D float | writes o.sdt, o.spr | refused | larmorx: cannot write 'o.spr': o.spr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tif`, 2D float | writes o.tif | refused | larmorx: cannot write 'o.tif': o.tif: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tif`, 3D float | writes o.tif | refused | larmorx: cannot write 'o.tif': o.tif: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tif`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: TIFFImageIO(0x622b66d328d0): TIFF Writer can only write 2-d or 3-d images |
| TIFF `.tiff`, 2D float | writes o.tiff | refused | larmorx: cannot write 'o.tiff': o.tiff: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tiff`, 3D float | writes o.tiff | refused | larmorx: cannot write 'o.tiff': o.tiff: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tiff`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: TIFFImageIO(0x5f24af4e38d0): TIFF Writer can only write 2-d or 3-d images |
| VTK `.vtk`, 2D float | writes o.vtk | refused | larmorx: cannot write 'o.vtk': o.vtk: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| VTK `.vtk`, 3D float | writes o.vtk | refused | larmorx: cannot write 'o.vtk': o.vtk: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| VTK `.vtk`, 4D float | signal 6 | both fail | the original: signal 6: ITK ERROR: VTKImageIO(0x6529b3430aa0): VTK Writer can only write 1, 2 or 3-dimensional images |

### ImageMath: formats read (24 of 83 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 2D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf`, 4D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 2D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 4D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 2D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 4D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 2D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 4D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 2D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 4D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 2D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 4D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 2D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 4D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 2D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 4D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 2D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.j2k`, 3D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.j2k`, 4D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.jp2`, 2D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| JPEG2000 `.jp2`, 3D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| JPEG2000 `.jp2`, 4D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| MGH `.mgh`, 2D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgh`, 4D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 2D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 4D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 2D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 2D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 2D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 2D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 2D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 4D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 2D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 4D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 2D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nia`, 4D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 2D | writes o.nii.gz | same |  |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii`, 4D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 2D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 4D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 2D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 4D | writes o.nii.gz | same |  |
| Nifti `.img`, 2D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 4D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 2D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 4D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 2D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nrrd`, 4D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 2D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 4D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 2D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 4D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 2D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 2D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 2D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

## ThresholdImage

### ThresholdImage: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D vector image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |

### ThresholdImage: formats written (40 of 117 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: BMPImageIO(0x5f8854bfdbb0): BMPImageIO supports unsigned char only |
| BMP `.bmp`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: BMPImageIO(0x5cf77a05cbe0): BMPImageIO cannot write images with a dimension != 2 |
| BMP `.bmp`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: BMPImageIO(0x61f3ab0ecb30): BMPImageIO cannot write images with a dimension != 2 |
| BioRad `.pic`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: BioRadImageIO(0x5e14d587e450): Component type not supported. |
| BioRad `.pic`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: BioRadImageIO(0x60d33cf43450): Component type not supported. |
| BioRad `.pic`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: BioRadImageIO(0x57378183d450): BioRad Writer can only write 2 or 3-dimensional images |
| GDCM `.dcm`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x63f6f4d04b10): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dcm`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x5a9f34429b10): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dcm`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x6478f8cceb10): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dicom`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x555ec8de6b10): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dicom`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x5fd049497b10): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| GDCM `.dicom`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: GDCMImageIO(0x618b47f86b10): A Floating point buffer was passed but the stored pixel type was not specified.This is currently not supported |
| HDF5 `.hdf`, 2D (its own pixel type) | writes o.hdf | refused | larmorx: cannot write 'o.hdf': o.hdf: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf`, 3D (its own pixel type) | writes o.hdf | refused | larmorx: cannot write 'o.hdf': o.hdf: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf`, 4D (its own pixel type) | writes o.hdf | refused | larmorx: cannot write 'o.hdf': o.hdf: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h4`, 2D (its own pixel type) | writes o.h4 | refused | larmorx: cannot write 'o.h4': o.h4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h4`, 3D (its own pixel type) | writes o.h4 | refused | larmorx: cannot write 'o.h4': o.h4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h4`, 4D (its own pixel type) | writes o.h4 | refused | larmorx: cannot write 'o.h4': o.h4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf4`, 2D (its own pixel type) | writes o.hdf4 | refused | larmorx: cannot write 'o.hdf4': o.hdf4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf4`, 3D (its own pixel type) | writes o.hdf4 | refused | larmorx: cannot write 'o.hdf4': o.hdf4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf4`, 4D (its own pixel type) | writes o.hdf4 | refused | larmorx: cannot write 'o.hdf4': o.hdf4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h5`, 2D (its own pixel type) | writes o.h5 | refused | larmorx: cannot write 'o.h5': o.h5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h5`, 3D (its own pixel type) | writes o.h5 | refused | larmorx: cannot write 'o.h5': o.h5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.h5`, 4D (its own pixel type) | writes o.h5 | refused | larmorx: cannot write 'o.h5': o.h5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf5`, 2D (its own pixel type) | writes o.hdf5 | refused | larmorx: cannot write 'o.hdf5': o.hdf5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf5`, 3D (its own pixel type) | writes o.hdf5 | refused | larmorx: cannot write 'o.hdf5': o.hdf5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hdf5`, 4D (its own pixel type) | writes o.hdf5 | refused | larmorx: cannot write 'o.hdf5': o.hdf5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he4`, 2D (its own pixel type) | writes o.he4 | refused | larmorx: cannot write 'o.he4': o.he4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he4`, 3D (its own pixel type) | writes o.he4 | refused | larmorx: cannot write 'o.he4': o.he4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he4`, 4D (its own pixel type) | writes o.he4 | refused | larmorx: cannot write 'o.he4': o.he4: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he5`, 2D (its own pixel type) | writes o.he5 | refused | larmorx: cannot write 'o.he5': o.he5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he5`, 3D (its own pixel type) | writes o.he5 | refused | larmorx: cannot write 'o.he5': o.he5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.he5`, 4D (its own pixel type) | writes o.he5 | refused | larmorx: cannot write 'o.he5': o.he5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hd5`, 2D (its own pixel type) | writes o.hd5 | refused | larmorx: cannot write 'o.hd5': o.hd5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hd5`, 3D (its own pixel type) | writes o.hd5 | refused | larmorx: cannot write 'o.hd5': o.hd5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| HDF5 `.hd5`, 4D (its own pixel type) | writes o.hd5 | refused | larmorx: cannot write 'o.hd5': o.hd5: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG `.jpg`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x62b229132050): JPEG supports unsigned char only |
| JPEG `.jpg`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x635d334fc050): JPEG Writer can only write 2-dimensional images |
| JPEG `.jpg`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x60f19d71f050): JPEG Writer can only write 2-dimensional images |
| JPEG `.jpeg`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x5a6edec70050): JPEG supports unsigned char only |
| JPEG `.jpeg`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x5e5763c56050): JPEG Writer can only write 2-dimensional images |
| JPEG `.jpeg`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: JPEGImageIO(0x5cf537bb2050): JPEG Writer can only write 2-dimensional images |
| JPEG2000 `.j2k`, 2D (its own pixel type) | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.j2k`, 3D (its own pixel type) | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.j2k`, 4D (its own pixel type) | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jp2`, 2D (its own pixel type) | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jp2`, 3D (its own pixel type) | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jp2`, 4D (its own pixel type) | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| JPEG2000 `.jpt`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: Reason: opj_create_compress(CODEC_JPT) returns nullptr |
| JPEG2000 `.jpt`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: Reason: opj_create_compress(CODEC_JPT) returns nullptr |
| JPEG2000 `.jpt`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: Reason: opj_create_compress(CODEC_JPT) returns nullptr |
| LSM `.lsm`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: LSMImageIO(0x62f8fdf0b500): TIFF supports unsigned char and unsigned short |
| LSM `.lsm`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: LSMImageIO(0x625421224500): TIFF supports unsigned char and unsigned short |
| LSM `.lsm`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: LSMImageIO(0x6438c44d4500): TIFF supports unsigned char and unsigned short |
| MGH `.mgh`, 2D (its own pixel type) | writes o.mgh | refused | larmorx: cannot write 'o.mgh': o.mgh: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgh`, 3D (its own pixel type) | writes o.mgh | refused | larmorx: cannot write 'o.mgh': o.mgh: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgh`, 4D (its own pixel type) | writes o.mgh | refused | larmorx: cannot write 'o.mgh': o.mgh: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgz`, 2D (its own pixel type) | writes o.mgz | refused | larmorx: cannot write 'o.mgz': o.mgz: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgz`, 3D (its own pixel type) | writes o.mgz | refused | larmorx: cannot write 'o.mgz': o.mgz: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MGH `.mgz`, 4D (its own pixel type) | writes o.mgz | refused | larmorx: cannot write 'o.mgz': o.mgz: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc`, 2D (its own pixel type) | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc`, 3D (its own pixel type) | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc`, 4D (its own pixel type) | signal 11 | both fail | the original: signal 11: |
| MINC `.mnc2`, 2D (its own pixel type) | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc2`, 3D (its own pixel type) | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MINC `.mnc2`, 4D (its own pixel type) | signal 11 | both fail | the original: signal 11: |
| MRC `.mrc`, 2D (its own pixel type) | writes o.mrc | refused | larmorx: cannot write 'o.mrc': o.mrc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.mrc`, 3D (its own pixel type) | writes o.mrc | refused | larmorx: cannot write 'o.mrc': o.mrc: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.mrc`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: MRCImageIO(0x5aac61bf34e0): MRC Writer can not write more than 3-dimensional images |
| MRC `.rec`, 2D (its own pixel type) | writes o.rec | refused | larmorx: cannot write 'o.rec': o.rec: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.rec`, 3D (its own pixel type) | writes o.rec | refused | larmorx: cannot write 'o.rec': o.rec: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| MRC `.rec`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: MRCImageIO(0x59c4fe1e54e0): MRC Writer can not write more than 3-dimensional images |
| Meta `.mha`, 2D (its own pixel type) | writes o.mha | refused | larmorx: cannot write 'o.mha': o.mha: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mha`, 3D (its own pixel type) | writes o.mha | refused | larmorx: cannot write 'o.mha': o.mha: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mha`, 4D (its own pixel type) | writes o.mha | refused | larmorx: cannot write 'o.mha': o.mha: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mhd`, 2D (its own pixel type) | writes o.mhd, o.zraw | refused | larmorx: cannot write 'o.mhd': o.mhd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mhd`, 3D (its own pixel type) | writes o.mhd, o.zraw | refused | larmorx: cannot write 'o.mhd': o.mhd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Meta `.mhd`, 4D (its own pixel type) | writes o.mhd, o.zraw | refused | larmorx: cannot write 'o.mhd': o.mhd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nia`, 2D (its own pixel type) | writes o.nia | refused | larmorx: cannot write 'o.nia': o.nia: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nia`, 3D (its own pixel type) | writes o.nia | refused | larmorx: cannot write 'o.nia': o.nia: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nia`, 4D (its own pixel type) | writes o.nia | refused | larmorx: cannot write 'o.nia': o.nia: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nifti `.nii`, 2D (its own pixel type) | writes o.nii | same |  |
| Nifti `.nii`, 3D (its own pixel type) | writes o.nii | same |  |
| Nifti `.nii`, 4D (its own pixel type) | writes o.nii | same |  |
| Nifti `.nii.gz`, 2D (its own pixel type) | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D (its own pixel type) | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 4D (its own pixel type) | writes o.nii.gz | same |  |
| Nifti `.hdr`, 2D (its own pixel type) | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.hdr`, 3D (its own pixel type) | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.hdr`, 4D (its own pixel type) | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img`, 2D (its own pixel type) | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img`, 3D (its own pixel type) | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img`, 4D (its own pixel type) | writes o.hdr, o.img | differs | the files differ: o.hdr |
| Nifti `.img.gz`, 2D (its own pixel type) | writes o.hdr.gz, o.img.gz | differs | the files differ: o.hdr.gz |
| Nifti `.img.gz`, 3D (its own pixel type) | writes o.hdr.gz, o.img.gz | differs | the files differ: o.hdr.gz |
| Nifti `.img.gz`, 4D (its own pixel type) | writes o.hdr.gz, o.img.gz | differs | the files differ: o.hdr.gz |
| Nrrd `.nrrd`, 2D (its own pixel type) | writes o.nrrd | refused | larmorx: cannot write 'o.nrrd': o.nrrd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nrrd`, 3D (its own pixel type) | writes o.nrrd | refused | larmorx: cannot write 'o.nrrd': o.nrrd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nrrd`, 4D (its own pixel type) | writes o.nrrd | refused | larmorx: cannot write 'o.nrrd': o.nrrd: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nhdr`, 2D (its own pixel type) | writes o.nhdr, o.raw.gz | refused | larmorx: cannot write 'o.nhdr': o.nhdr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nhdr`, 3D (its own pixel type) | writes o.nhdr, o.raw.gz | refused | larmorx: cannot write 'o.nhdr': o.nhdr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Nrrd `.nhdr`, 4D (its own pixel type) | writes o.nhdr, o.raw.gz | refused | larmorx: cannot write 'o.nhdr': o.nhdr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| PNG `.png`, 2D (its own pixel type) | signal 6 | both fail | the original: signal 6: PNG supports unsigned char and unsigned short |
| PNG `.png`, 3D (its own pixel type) | signal 6 | both fail | the original: signal 6: PNG supports unsigned char and unsigned short |
| PNG `.png`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: PNG supports unsigned char and unsigned short |
| Stimulate `.spr`, 2D (its own pixel type) | writes o.sdt, o.spr | refused | larmorx: cannot write 'o.spr': o.spr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Stimulate `.spr`, 3D (its own pixel type) | writes o.sdt, o.spr | refused | larmorx: cannot write 'o.spr': o.spr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| Stimulate `.spr`, 4D (its own pixel type) | writes o.sdt, o.spr | refused | larmorx: cannot write 'o.spr': o.spr: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tif`, 2D (its own pixel type) | writes o.tif | refused | larmorx: cannot write 'o.tif': o.tif: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tif`, 3D (its own pixel type) | writes o.tif | refused | larmorx: cannot write 'o.tif': o.tif: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tif`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: TIFFImageIO(0x5f6e634a33c0): TIFF Writer can only write 2-d or 3-d images |
| TIFF `.tiff`, 2D (its own pixel type) | writes o.tiff | refused | larmorx: cannot write 'o.tiff': o.tiff: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tiff`, 3D (its own pixel type) | writes o.tiff | refused | larmorx: cannot write 'o.tiff': o.tiff: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| TIFF `.tiff`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: TIFFImageIO(0x5a362d2623c0): TIFF Writer can only write 2-d or 3-d images |
| VTK `.vtk`, 2D (its own pixel type) | writes o.vtk | refused | larmorx: cannot write 'o.vtk': o.vtk: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| VTK `.vtk`, 3D (its own pixel type) | writes o.vtk | refused | larmorx: cannot write 'o.vtk': o.vtk: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img) |
| VTK `.vtk`, 4D (its own pixel type) | signal 6 | both fail | the original: signal 6: ITK ERROR: VTKImageIO(0x5f6839b3c9d0): VTK Writer can only write 1, 2 or 3-dimensional images |

### ThresholdImage: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: BinaryThresholdImageFilter(0x56728a9584e0): Input Primary is required but not set. |
| JPEG2000 `.jp2`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: BinaryThresholdImageFilter(0x60fd3cbde4e0): Input Primary is required but not set. |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: BinaryThresholdImageFilter(0x5577d66769d0): Input Primary is required but not set. |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### ThresholdImage: options and values (10 of 10 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 () | ThresholdImage.cxx:521 | cases | 53 cases |
| argument 2 () | ThresholdImage.cxx:426 | cases | 53 cases |
| argument 3 () | ThresholdImage.cxx:460 | cases | 53 cases |
| argument 4 () | ThresholdImage.cxx:435 | cases | 53 cases |
| argument 5 (stoi) | ThresholdImage.cxx:438 | cases | 53 cases |
| argument 6 () | ThresholdImage.cxx:431 | cases | 23 cases |
| argument 7 (atof) | ThresholdImage.cxx:454 | cases | 16 cases |
| argument 1 = 2 | ThresholdImage.cxx:532 | cases | 2 cases |
| argument 1 = 3 | ThresholdImage.cxx:537 | cases | 49 cases |
| argument 1 = 4 | ThresholdImage.cxx:542 | cases | 2 cases |

### ThresholdImage: names the source compares (1 of 2 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `Otsu` | ThresholdImage.cxx:436 | cases | 22 uses |
| `Kmeans` | ThresholdImage.cxx:440 | no case |  |

## MultiplyImages

### MultiplyImages: dimensions and image kinds (4 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | writes o.nii.gz | refused | larmorx: MultiplyImages: dimension 1 is not supported yet |
| 1D vector image | writes o.nii.gz | refused | larmorx: MultiplyImages: dimension 1 is not supported yet |
| 1D tensor image | writes o.nii.gz | refused | larmorx: MultiplyImages: dimension 1 is not supported yet |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: not supported 5 |

### MultiplyImages: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 6 | both fail | the original: signal 6: Reason: opj_read_header returns false |
| JPEG2000 `.jp2`, 3D | signal 6 | both fail | the original: signal 6: Reason: opj_read_header returns false |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### MultiplyImages: options and values (4 of 5 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 () | MultiplyImages.cxx:190 | cases | 57 cases |
| argument 2 () | MultiplyImages.cxx:57 | cases | 57 cases |
| argument 3 () | MultiplyImages.cxx:58 | cases | 57 cases |
| argument 4 (SetFileName) | MultiplyImages.cxx:127 | cases | 57 cases |
| argument 1 = 1 | MultiplyImages.cxx:208 | no case |  |

## SmoothImage

### SmoothImage: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D vector image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |

### SmoothImage: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.jp2`, 3D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### SmoothImage: options and values (9 of 9 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 () | SmoothImage.cxx:177 | cases | 36 cases |
| argument 2 () | SmoothImage.cxx:35 | cases | 35 cases |
| argument 3 () | SmoothImage.cxx:31 | cases | 35 cases |
| argument 4 () | SmoothImage.cxx:116 | cases | 35 cases |
| argument 5 (stoi) | SmoothImage.cxx:48 | cases | 19 cases |
| argument 6 (stoi) | SmoothImage.cxx:53 | cases | 12 cases |
| argument 1 = 2 | SmoothImage.cxx:186 | cases | 2 cases |
| argument 1 = 3 | SmoothImage.cxx:191 | cases | 28 cases |
| argument 1 = 4 | SmoothImage.cxx:196 | cases | 5 cases |

## ResampleImage

### ResampleImage: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D vector image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |

### ResampleImage: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.jp2`, 3D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### ResampleImage: options and values (16 of 20 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 () | ResampleImage.cxx:324 | cases | 52 cases |
| argument 2 () | ResampleImage.cxx:35 | cases | 51 cases |
| argument 3 () | ResampleImage.cxx:253 | cases | 51 cases |
| argument 4 () | ResampleImage.cxx:87 | cases | 51 cases |
| argument 5 (stoi) | ResampleImage.cxx:89 | cases | 40 cases |
| argument 6 (stoi) | ResampleImage.cxx:152 | cases | 35 cases |
| argument 7 () | ResampleImage.cxx:147 | cases | 20 cases |
| argument 8 (atof) | ResampleImage.cxx:186 | cases | 1 cases |
| argument 1 = 1 | ResampleImage.cxx:362 | no case |  |
| argument 1 = 2 | ResampleImage.cxx:342 | cases | 3 cases |
| argument 1 = 3 | ResampleImage.cxx:347 | cases | 46 cases |
| argument 1 = 4 | ResampleImage.cxx:352 | cases | 2 cases |
| argument 1 = 5 | ResampleImage.cxx:451 | no case |  |
| argument 1 = 6 | ResampleImage.cxx:473 | no case |  |
| argument 1 = 7 | ResampleImage.cxx:495 | no case |  |
| argument 6 = 0 | ResampleImage.cxx:156 | cases | 10 cases |
| argument 6 = 1 | ResampleImage.cxx:162 | cases | 8 cases |
| argument 6 = 2 | ResampleImage.cxx:167 | cases | 4 cases |
| argument 6 = 3 | ResampleImage.cxx:193 | cases | 4 cases |
| argument 7 = 0 | ResampleImage.cxx:339 | cases | 3 cases |

## ResampleImageBySpacing

### ResampleImageBySpacing: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 0 | both fail | the original: exit 0: |
| 1D vector image | exit 0 | both fail | the original: exit 0: |
| 1D tensor image | exit 0 | both fail | the original: exit 0: |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 0 | both fail | the original: exit 0: |

### ResampleImageBySpacing: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.jp2`, 3D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### ResampleImageBySpacing: options and values (9 of 9 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 () | ResampleImageBySpacing.cxx:77 | cases | 35 cases |
| argument 2 () | ResampleImageBySpacing.cxx:97 | cases | 34 cases |
| argument 3 () | ResampleImageBySpacing.cxx:213 | cases | 34 cases |
| argument 4 (atof) | ResampleImageBySpacing.cxx:112 | cases | 34 cases |
| argument 5 (atof) | ResampleImageBySpacing.cxx:116 | cases | 34 cases |
| argument 6 (stoi) | ResampleImageBySpacing.cxx:120 | cases | 33 cases |
| argument 7 (stoi) | ResampleImageBySpacing.cxx:125 | cases | 14 cases |
| argument 8 (stoi) | ResampleImageBySpacing.cxx:258 | cases | 10 cases |
| argument 9 (stoi) | ResampleImageBySpacing.cxx:263 | cases | 6 cases |

## N4BiasFieldCorrection

### N4BiasFieldCorrection: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D vector image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |

### N4BiasFieldCorrection: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.jp2`, 3D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### N4BiasFieldCorrection: options and values (19 of 23 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --image-dimensionality 2` | N4BiasFieldCorrection.cxx:580 | cases | 2 cases |
| `-d --image-dimensionality 3` | N4BiasFieldCorrection.cxx:580 | cases | 111 cases |
| `-d --image-dimensionality 4` | N4BiasFieldCorrection.cxx:580 | cases | 1 cases |
| `-i --input-image inputImageFilename` | N4BiasFieldCorrection.cxx:594 | cases | 115 cases |
| `-x --mask-image maskImageFilename` | N4BiasFieldCorrection.cxx:619 | cases | 8 cases |
| `-r --rescale-intensities 0` | N4BiasFieldCorrection.cxx:636 | cases | 2 cases |
| `-r --rescale-intensities 1` | N4BiasFieldCorrection.cxx:636 | no case |  |
| `-w --weight-image weightImageFilename` | N4BiasFieldCorrection.cxx:654 | cases | 41 cases |
| `-s --shrink-factor 1` | N4BiasFieldCorrection.cxx:670 | cases | 1 cases |
| `-s --shrink-factor 2` | N4BiasFieldCorrection.cxx:670 | cases | 7 cases |
| `-s --shrink-factor 3` | N4BiasFieldCorrection.cxx:670 | cases | 1 cases |
| `-s --shrink-factor 4` | N4BiasFieldCorrection.cxx:670 | cases | 48 cases |
| `-c --convergence [<numberOfIterations=50x50x50x50>,<convergenceThreshold=0.0>]` | N4BiasFieldCorrection.cxx:687 | cases | 67 cases |
| `-b --bspline-fitting [splineDistance,<splineOrder=3>]` | N4BiasFieldCorrection.cxx:708 | cases | 68 cases |
| `-b --bspline-fitting [initialMeshResolution,<splineOrder=3>]` | N4BiasFieldCorrection.cxx:708 | cases | 68 cases |
| `-t --histogram-sharpening [<FWHM=0.15>,<wienerNoise=0.01>,<numberOfHistogramBins=200>]` | N4BiasFieldCorrection.cxx:723 | cases | 3 cases |
| `-o --output correctedImage` | N4BiasFieldCorrection.cxx:736 | cases | 85 cases |
| `-o --output [correctedImage,<biasField>]` | N4BiasFieldCorrection.cxx:736 | cases | 30 cases |
| `--version` | N4BiasFieldCorrection.cxx:747 | no case |  |
| `-v --verbose 0` | N4BiasFieldCorrection.cxx:756 | no case |  |
| `-v --verbose 1` | N4BiasFieldCorrection.cxx:756 | cases | 1 cases |
| `-h` | N4BiasFieldCorrection.cxx:767 | no case |  |
| `--help` | N4BiasFieldCorrection.cxx:776 | cases | 1 cases |

## DenoiseImage

### DenoiseImage: dimensions and image kinds (6 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D vector image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | differs | the files differ: o.nii.gz |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |

### DenoiseImage: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.jp2`, 3D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### DenoiseImage: options and values (16 of 21 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --image-dimensionality 2` | DenoiseImage.cxx:383 | cases | 3 cases |
| `-d --image-dimensionality 3` | DenoiseImage.cxx:383 | cases | 30 cases |
| `-d --image-dimensionality 4` | DenoiseImage.cxx:383 | cases | 2 cases |
| `-i --input-image inputImageFilename` | DenoiseImage.cxx:394 | cases | 63 cases |
| `-n --noise-model Rician` | DenoiseImage.cxx:405 | cases | 50 cases |
| `-n --noise-model Gaussian` | DenoiseImage.cxx:405 | cases | 2 cases |
| `-x --mask-image maskImageFilename` | DenoiseImage.cxx:417 | cases | 9 cases |
| `-s --shrink-factor 1` | DenoiseImage.cxx:431 | cases | 26 cases |
| `-s --shrink-factor 2` | DenoiseImage.cxx:431 | cases | 5 cases |
| `-s --shrink-factor 3` | DenoiseImage.cxx:431 | cases | 1 cases |
| `-p --patch-radius 1` | DenoiseImage.cxx:442 | no case |  |
| `-p --patch-radius 1x1x1` | DenoiseImage.cxx:442 | cases | 4 cases |
| `-r --search-radius 2` | DenoiseImage.cxx:454 | no case |  |
| `-r --search-radius 2x2x2` | DenoiseImage.cxx:454 | cases | 4 cases |
| `-o --output correctedImage` | DenoiseImage.cxx:469 | cases | 44 cases |
| `-o --output [correctedImage,<noiseImage>]` | DenoiseImage.cxx:469 | cases | 18 cases |
| `--version` | DenoiseImage.cxx:480 | no case |  |
| `-v --verbose 0` | DenoiseImage.cxx:489 | no case |  |
| `-v --verbose 1` | DenoiseImage.cxx:489 | cases | 1 cases |
| `-h` | DenoiseImage.cxx:500 | no case |  |
| `--help` | DenoiseImage.cxx:509 | cases | 1 cases |

### DenoiseImage: names the source compares (2 of 2 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `rician` | DenoiseImage.cxx:166 | cases | 50 uses |
| `gaussian` | DenoiseImage.cxx:170 | cases | 2 uses |

## Atropos

### Atropos: dimensions and image kinds (6 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D vector image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Unsupported dimension |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz | differs | the files differ: o.nii.gz |
| 4D vector image | writes o.nii.gz | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Unsupported dimension |

### Atropos: formats read (14 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | exit 1 | both fail | the original: exit 1: Input intensity image could not be read. |
| JPEG2000 `.jp2`, 3D | exit 1 | both fail | the original: exit 1: Input intensity image could not be read. |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | exit 1 | both fail | the original: exit 1: |
| MRC `.rec`, 3D | exit 1 | both fail | the original: exit 1: |
| Meta `.mha`, 3D | writes o.nii.gz | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | exit 1 | both fail | the original: exit 1: Input intensity image could not be read. |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | exit 1 | both fail | the original: exit 1: |
| TIFF `.tif`, 3D | exit 1 | both fail | the original: exit 1: |
| TIFF `.tiff`, 3D | exit 1 | both fail | the original: exit 1: |
| VTK `.vtk`, 3D | exit 1 | both fail | the original: exit 1: |

### Atropos: options and values (32 of 46 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --image-dimensionality 2` | Atropos.cxx:1201 | cases | 1 cases |
| `-d --image-dimensionality 3` | Atropos.cxx:1201 | cases | 68 cases |
| `-d --image-dimensionality 4` | Atropos.cxx:1201 | cases | 1 cases |
| `-a --intensity-image [intensityImage,<adaptiveSmoothingWeight>]` | Atropos.cxx:1226 | cases | 1 cases |
| `-b --bspline [<numberOfLevels=6>,<initialMeshResolution=1x1x...>,<splineOrder=3>]` | Atropos.cxx:1240 | cases | 1 cases |
| `-i --initialization Random[numberOfClasses]` | Atropos.cxx:1266 | cases | 3 cases |
| `-i --initialization Otsu[numberOfTissueClasses]` | Atropos.cxx:1266 | cases | 2 cases |
| `-i --initialization KMeans[numberOfTissueClasses,<clusterCenters(in ascending order and for first intensity image only)>]` | Atropos.cxx:1266 | cases | 45 cases |
| `-i --initialization PriorProbabilityImages[numberOfTissueClasses,fileSeriesFormat(index=1 to numberOfClasses) or vectorImage,priorWeighting,<priorProbabilityThreshold>]` | Atropos.cxx:1266 | cases | 17 cases |
| `-i --initialization PriorLabelImage[numberOfTissueClasses,labelImage,priorWeighting]` | Atropos.cxx:1266 | cases | 4 cases |
| `-s --partial-volume-label-set label1xlabel2` | Atropos.cxx:1297 | cases | 8 cases |
| `-s --partial-volume-label-set label1xlabel2xlabel3` | Atropos.cxx:1297 | cases | 8 cases |
| `--use-partial-volume-likelihoods 1` | Atropos.cxx:1314 | cases | 3 cases |
| `--use-partial-volume-likelihoods 0` | Atropos.cxx:1314 | no case |  |
| `--use-partial-volume-likelihoods true` | Atropos.cxx:1314 | no case |  |
| `--use-partial-volume-likelihoods false` | Atropos.cxx:1314 | no case |  |
| `-p --posterior-formulation Socrates[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]` | Atropos.cxx:1344 | cases | 10 cases |
| `-p --posterior-formulation Plato[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]` | Atropos.cxx:1344 | no case |  |
| `-p --posterior-formulation Aristotle[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]` | Atropos.cxx:1344 | no case |  |
| `-p --posterior-formulation Sigmoid[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]]` | Atropos.cxx:1344 | no case |  |
| `-x --mask-image maskImageFilename` | Atropos.cxx:1369 | cases | 71 cases |
| `-c --convergence numberOfIterations` | Atropos.cxx:1385 | no case |  |
| `-c --convergence [<numberOfIterations=5>,<convergenceThreshold=0.001>]` | Atropos.cxx:1385 | cases | 70 cases |
| `-k --likelihood-model Gaussian` | Atropos.cxx:1404 | cases | 10 cases |
| `-k --likelihood-model HistogramParzenWindows[<sigma=1.0>,<numberOfBins=32>]` | Atropos.cxx:1404 | cases | 2 cases |
| `-k --likelihood-model ManifoldParzenWindows[<pointSetSigma=1.0>,<evaluationKNeighborhood=50>,<CovarianceKNeighborhood=0>,<kernelSigma=0>]` | Atropos.cxx:1404 | cases | 3 cases |
| `-k --likelihood-model JointShapeAndOrientationProbability[<shapeSigma=1.0>,<numberOfShapeBins=64>, <orientationSigma=1.0>, <numberOfOrientationBins=32>]` | Atropos.cxx:1404 | no case |  |
| `-k --likelihood-model LogEuclideanGaussian` | Atropos.cxx:1404 | cases | 1 cases |
| `-m --mrf [<smoothingFactor=0.3>,<radius=1x1x...>]` | Atropos.cxx:1431 | cases | 22 cases |
| `-m --mrf [<mrfCoefficientImage>,<radius=1x1x...>]` | Atropos.cxx:1431 | cases | 22 cases |
| `-g --icm [<useAsynchronousUpdate=1>,<maximumNumberOfICMIterations=1>,<icmCodeImage=''>]` | Atropos.cxx:1451 | cases | 1 cases |
| `-g --icm [...]` parameter 3: `<icmCodeImage=''>` | Atropos.cxx:1451 | no case |  |
| `-r --use-random-seed 0` | Atropos.cxx:1463 | cases | 65 cases |
| `-r --use-random-seed 1` | Atropos.cxx:1463 | cases | 2 cases |
| `-o --output [classifiedImage,<posteriorProbabilityImageFileNameFormat>]` | Atropos.cxx:1479 | cases | 65 cases |
| `-u --minimize-memory-usage 0` | Atropos.cxx:1495 | no case |  |
| `-u --minimize-memory-usage 1` | Atropos.cxx:1495 | cases | 1 cases |
| `-w --winsorize-outliers BoxPlot[<lowerPercentile=0.25>,<upperPercentile=0.75>,<whiskerLength=1.5>]` | Atropos.cxx:1510 | cases | 3 cases |
| `-w --winsorize-outliers GrubbsRosner[<significanceLevel=0.05>,<winsorizingLevel=0.10>]` | Atropos.cxx:1510 | cases | 3 cases |
| `-e --use-euclidean-distance 0` | Atropos.cxx:1529 | cases | 6 cases |
| `-e --use-euclidean-distance 1` | Atropos.cxx:1529 | cases | 2 cases |
| `-l --label-propagation whichLabel[lambda=0.0,<boundaryProbability=1.0>]` | Atropos.cxx:1549 | no case |  |
| `-v --verbose 0` | Atropos.cxx:1560 | no case |  |
| `-v --verbose 1` | Atropos.cxx:1560 | cases | 5 cases |
| `-h` | Atropos.cxx:1571 | no case |  |
| `--help` | Atropos.cxx:1580 | no case |  |

## antsAI

### antsAI: dimensions and image kinds (9 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: Unrecognized dimensionality. Please see help menu. |
| 1D vector image | exit 1 | both fail | the original: exit 1: Unrecognized dimensionality. Please see help menu. |
| 1D tensor image | exit 1 | both fail | the original: exit 1: Unrecognized dimensionality. Please see help menu. |
| 2D scalar image | writes o.mat | same |  |
| 2D vector image | writes o.mat | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.mat | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.mat | same |  |
| 3D vector image | writes o.mat | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.mat | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | exit 1 | both fail | the original: exit 1: Unrecognized dimensionality. Please see help menu. |
| 4D vector image | exit 1 | both fail | the original: exit 1: Unrecognized dimensionality. Please see help menu. |
| 4D tensor image | exit 1 | both fail | the original: exit 1: Unrecognized dimensionality. Please see help menu. |
| 5D scalar image | exit 1 | both fail | the original: exit 1: Unrecognized dimensionality. Please see help menu. |

### antsAI: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.mat | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.mat | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.mat | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.mat | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.mat | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.mat | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.mat | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.mat | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: ImageMomentsCalculator(0x62936fc9e940): GetCenterOfGravity() invoked, but the moments have not been computed. Call Compute() first. |
| JPEG2000 `.jp2`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: ImageMomentsCalculator(0x6414fc15d360): GetCenterOfGravity() invoked, but the moments have not been computed. Call Compute() first. |
| MGH `.mgh`, 3D | writes o.mat | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.mat | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.mat | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.mat | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.mat | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.mat | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.mat | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.mat | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: ImageMomentsCalculator(0x583697b9ab80): GetCenterOfGravity() invoked, but the moments have not been computed. Call Compute() first. |
| Nifti `.nii`, 3D | writes o.mat | same |  |
| Nifti `.nii.gz`, 3D | writes o.mat | same |  |
| Nifti `.hdr`, 3D | writes o.mat | same |  |
| Nifti `.img`, 3D | writes o.mat | same |  |
| Nifti `.img.gz`, 3D | writes o.mat | same |  |
| Nrrd `.nrrd`, 3D | writes o.mat | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.mat | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.mat | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.mat | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.mat | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.mat | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### antsAI: options and values (26 of 26 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --dimensionality 2` | antsAI.cxx:1564 | cases | 17 cases |
| `-d --dimensionality 3` | antsAI.cxx:1564 | cases | 104 cases |
| `-m --metric Mattes[fixedImage,movingImage,<numberOfBins=32>,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>]` | antsAI.cxx:1577 | cases | 109 cases |
| `-m --metric GC[fixedImage,movingImage,<radius=NA>,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>]` | antsAI.cxx:1577 | cases | 6 cases |
| `-m --metric MI[fixedImage,movingImage,<numberOfBins=32>,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>]` | antsAI.cxx:1577 | cases | 4 cases |
| `-t --transform Rigid[gradientStep]` | antsAI.cxx:1602 | cases | 75 cases |
| `-t --transform Affine[gradientStep]` | antsAI.cxx:1602 | cases | 24 cases |
| `-t --transform Similarity[gradientStep]` | antsAI.cxx:1602 | cases | 6 cases |
| `-t --transform AlignGeometricCenters` | antsAI.cxx:1602 | cases | 10 cases |
| `-t --transform AlignCentersOfMass` | antsAI.cxx:1602 | cases | 5 cases |
| `-p --align-principal-axes` | antsAI.cxx:1618 | cases | 14 cases |
| `-b --align-blobs numberOfBlobsToExtract` | antsAI.cxx:1629 | cases | 30 cases |
| `-b --align-blobs [numberOfBlobsToExtract,<numberOfBlobsToMatch=numberOfBlobsToExtract>]` | antsAI.cxx:1629 | cases | 5 cases |
| `-s --search-factor searchFactor` | antsAI.cxx:1642 | cases | 1 cases |
| `-s --search-factor [searchFactor=20,<arcFraction=1.0>]` | antsAI.cxx:1642 | cases | 57 cases |
| `-g --translation-search-grid [stepSize=25, AxBxC=0x0x0]` | antsAI.cxx:1656 | cases | 12 cases |
| `-c --convergence numberOfIterations` | antsAI.cxx:1667 | cases | 10 cases |
| `-c --convergence [numberOfIterations,<convergenceThreshold=1e-6>,<convergenceWindowSize=10>]` | antsAI.cxx:1667 | cases | 56 cases |
| `-x --masks fixedImageMask` | antsAI.cxx:1678 | cases | 14 cases |
| `-x --masks [fixedImageMask,movingImageMask]` | antsAI.cxx:1678 | cases | 2 cases |
| `-o --output outputFileName` | antsAI.cxx:1690 | cases | 116 cases |
| `--random-seed seedValue` | antsAI.cxx:1705 | cases | 3 cases |
| `-v --verbose 0` | antsAI.cxx:1715 | cases | 1 cases |
| `-v --verbose 1` | antsAI.cxx:1715 | cases | 116 cases |
| `-h` | antsAI.cxx:1726 | cases | 2 cases |
| `--help` | antsAI.cxx:1735 | cases | 2 cases |

### antsAI: names the source compares (11 of 11 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `none` | antsAI.cxx:678 | cases | 7 uses |
| `regular` | antsAI.cxx:682 | cases | 87 uses |
| `random` | antsAI.cxx:686 | cases | 5 uses |
| `affine` | antsAI.cxx:816 | cases | 26 uses |
| `rigid` | antsAI.cxx:821 | cases | 81 uses |
| `similarity` | antsAI.cxx:826 | cases | 6 uses |
| `aligngeometriccenters` | antsAI.cxx:831 | cases | 10 uses |
| `aligncentersofmass` | antsAI.cxx:832 | cases | 5 uses |
| `mattes` | antsAI.cxx:1172 | cases | 109 uses |
| `mi` | antsAI.cxx:1188 | cases | 4 uses |
| `gc` | antsAI.cxx:1205 | cases | 6 uses |

## antsAffineInitializer

### antsAffineInitializer: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | signal 6 | both fail | the original: signal 6: ITK ERROR: RecursiveGaussianImageFilter(0x557e6acd4bd0): The number of pixels along direction 1 is less than 4. This filter requires a minimum of four pixels al |
| 1D vector image | signal 6 | both fail | the original: signal 6: ITK ERROR: RecursiveGaussianImageFilter(0x59008e4d3bd0): The number of pixels along direction 1 is less than 4. This filter requires a minimum of four pixels al |
| 1D tensor image | signal 6 | both fail | the original: signal 6: ITK ERROR: RecursiveGaussianImageFilter(0x5abbc4a96e30): The number of pixels along direction 1 is less than 4. This filter requires a minimum of four pixels al |
| 2D scalar image | writes o.mat | same |  |
| 2D vector image | writes o.mat | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.mat | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.mat | same |  |
| 3D vector image | writes o.mat | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.mat | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.mat | same |  |
| 4D vector image | writes o.mat | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.mat | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | writes o.mat | same |  |

### antsAffineInitializer: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.mat | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.mat | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.mat | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.mat | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.mat | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.mat | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.mat | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.mat | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: ImageMomentsCalculator(0x6009f098a320): GetTotalMass() invoked, but the moments have not been computed. Call Compute() first. |
| JPEG2000 `.jp2`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: ImageMomentsCalculator(0x62eed1620cb0): GetTotalMass() invoked, but the moments have not been computed. Call Compute() first. |
| MGH `.mgh`, 3D | writes o.mat | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.mat | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.mat | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.mat | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.mat | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.mat | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.mat | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.mat | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 6 | both fail | the original: signal 6: ITK ERROR: ImageMomentsCalculator(0x591dcad31c90): GetTotalMass() invoked, but the moments have not been computed. Call Compute() first. |
| Nifti `.nii`, 3D | writes o.mat | same |  |
| Nifti `.nii.gz`, 3D | writes o.mat | same |  |
| Nifti `.hdr`, 3D | writes o.mat | same |  |
| Nifti `.img`, 3D | writes o.mat | same |  |
| Nifti `.img.gz`, 3D | writes o.mat | same |  |
| Nrrd `.nrrd`, 3D | writes o.mat | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.mat | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.mat | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.mat | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.mat | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.mat | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### antsAffineInitializer: options and values (4 of 4 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 (stoi) | antsAffineInitializer.cxx:612 | cases | 59 cases |
| argument 1 = 2 | antsAffineInitializer.cxx:614 | cases | 2 cases |
| argument 1 = 3 | antsAffineInitializer.cxx:618 | cases | 50 cases |
| argument 1 = 4 | antsAffineInitializer.cxx:622 | cases | 2 cases |

## antsApplyTransforms

### antsApplyTransforms: dimensions and image kinds (18 of 31 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: |
| 1D vector image | exit 1 | both fail | the original: exit 1: |
| 1D tensor image | exit 1 | both fail | the original: exit 1: |
| 2D scalar image | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 2 |
| 2D vector image | exit 1 | both fail | the original: exit 1: |
| 2D tensor image | exit 1 | both fail | the original: exit 1: |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | exit 1 | both fail | the original: exit 1: |
| 3D tensor image | exit 1 | both fail | the original: exit 1: |
| 4D scalar image | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 4 |
| 4D vector image | exit 1 | both fail | the original: exit 1: |
| 4D tensor image | exit 1 | both fail | the original: exit 1: |
| 5D scalar image | exit 1 | both fail | the original: exit 1: |
| -e 0 (scalar), -d 2 | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 2 |
| -e 0 (scalar), -d 3 | writes o.nii.gz | same |  |
| -e 0 (scalar), -d 4 | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 4 |
| -e 1 (vector), -d 2 | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 2 |
| -e 1 (vector), -d 3 | writes o.nii.gz | refused | larmorx: input image type '1' is not supported yet (scalar and time-series are) |
| -e 1 (vector), -d 4 | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 4 |
| -e 2 (tensor), -d 2 | exit 1 | both fail | the original: exit 1: |
| -e 2 (tensor), -d 3 | writes o.nii.gz | refused | larmorx: input image type '2' is not supported yet (scalar and time-series are) |
| -e 2 (tensor), -d 4 | exit 0 | both fail | the original: exit 0: |
| -e 3 (time series), -d 2 | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 2 |
| -e 3 (time series), -d 3 | writes o.nii.gz | same |  |
| -e 3 (time series), -d 4 | exit 0 | both fail | the original: exit 0: |
| -e 4 (multichannel), -d 2 | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 2 |
| -e 4 (multichannel), -d 3 | writes o.nii.gz | refused | larmorx: input image type '4' is not supported yet (scalar and time-series are) |
| -e 4 (multichannel), -d 4 | writes o.nii.gz | fails | exit 1: larmorx: only 3D images are supported yet (-d 3), not -d 4 |
| -e 5 (five-dimensional), -d 2 | signal 6 | both fail | the original: signal 6: malloc_consolidate(): invalid chunk size |
| -e 5 (five-dimensional), -d 3 | writes o.nii.gz | refused | larmorx: input image type '5' is not supported yet (scalar and time-series are) |
| -e 5 (five-dimensional), -d 4 | signal 11 | both fail | the original: signal 11: |

### antsApplyTransforms: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz | refused | Unable to read image o.hdf: o.hdf: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| HDF5 `.h4`, 3D | writes o.nii.gz | refused | Unable to read image o.h4: o.h4: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | refused | Unable to read image o.hdf4: o.hdf4: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| HDF5 `.h5`, 3D | writes o.nii.gz | refused | Unable to read image o.h5: o.h5: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | refused | Unable to read image o.hdf5: o.hdf5: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| HDF5 `.he4`, 3D | writes o.nii.gz | refused | Unable to read image o.he4: o.he4: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| HDF5 `.he5`, 3D | writes o.nii.gz | refused | Unable to read image o.he5: o.he5: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| HDF5 `.hd5`, 3D | writes o.nii.gz | refused | Unable to read image o.hd5: o.hd5: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| JPEG2000 `.j2k`, 3D | signal 6 | both fail | the original: signal 6: Reason: opj_read_header returns false |
| JPEG2000 `.jp2`, 3D | signal 6 | both fail | the original: signal 6: Reason: opj_read_header returns false |
| MGH `.mgh`, 3D | writes o.nii.gz | refused | Unable to read image o.mgh: o.mgh: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| MGH `.mgz`, 3D | writes o.nii.gz | refused | Unable to read image o.mgz: o.mgz: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| MINC `.mnc`, 3D | writes o.nii.gz | refused | Unable to read image o.mnc: o.mnc: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| MINC `.mnc2`, 3D | writes o.nii.gz | refused | Unable to read image o.mnc2: o.mnc2: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| MRC `.mrc`, 3D | writes o.nii.gz | refused | Unable to read image o.mrc: o.mrc: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| MRC `.rec`, 3D | writes o.nii.gz | refused | Unable to read image o.rec: o.rec: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| Meta `.mha`, 3D | writes o.nii.gz | refused | Unable to read image o.mha: o.mha: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| Meta `.mhd`, 3D | writes o.nii.gz | refused | Unable to read image o.mhd: o.mhd: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | refused | Unable to read image o.nrrd: o.nrrd: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | refused | Unable to read image o.nhdr: o.nhdr: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| Stimulate `.spr`, 3D | writes o.nii.gz | refused | Unable to read image o.spr: o.spr: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| TIFF `.tif`, 3D | writes o.nii.gz | refused | Unable to read image o.tif: o.tif: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| TIFF `.tiff`, 3D | writes o.nii.gz | refused | Unable to read image o.tiff: o.tiff: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |
| VTK `.vtk`, 3D | writes o.nii.gz | refused | Unable to read image o.vtk: o.vtk: not a NIfTI file name (expected .nii, .nii.gz, .hdr, .img, .hdr.gz or .img.gz) |

### antsApplyTransforms: options and values (37 of 52 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --dimensionality 2` | antsApplyTransforms.cxx:1023 | no case |  |
| `-d --dimensionality 3` | antsApplyTransforms.cxx:1023 | cases | 414 cases |
| `-d --dimensionality 4` | antsApplyTransforms.cxx:1023 | no case |  |
| `-e --input-image-type 0` | antsApplyTransforms.cxx:1041 | no case |  |
| `-e --input-image-type 1` | antsApplyTransforms.cxx:1041 | no case |  |
| `-e --input-image-type 2` | antsApplyTransforms.cxx:1041 | no case |  |
| `-e --input-image-type 3` | antsApplyTransforms.cxx:1041 | cases | 13 cases |
| `-e --input-image-type 4` | antsApplyTransforms.cxx:1041 | no case |  |
| `-e --input-image-type 5` | antsApplyTransforms.cxx:1041 | no case |  |
| `-e --input-image-type 6` | antsApplyTransforms.cxx:1041 | no case |  |
| `-e --input-image-type scalar` | antsApplyTransforms.cxx:1041 | cases | 15 cases |
| `-e --input-image-type vector` | antsApplyTransforms.cxx:1041 | cases | 15 cases |
| `-e --input-image-type tensor` | antsApplyTransforms.cxx:1041 | cases | 15 cases |
| `-e --input-image-type time-series` | antsApplyTransforms.cxx:1041 | cases | 15 cases |
| `-e --input-image-type multichannel` | antsApplyTransforms.cxx:1041 | cases | 15 cases |
| `-e --input-image-type five-dimensional` | antsApplyTransforms.cxx:1041 | cases | 15 cases |
| `-e --input-image-type physical-vector` | antsApplyTransforms.cxx:1041 | cases | 15 cases |
| `--time-index <timeIndex>` | antsApplyTransforms.cxx:1056 | cases | 2 cases |
| `-i --input inputFileName` | antsApplyTransforms.cxx:1068 | cases | 626 cases |
| `-r --reference-image imageFileName` | antsApplyTransforms.cxx:1081 | cases | 636 cases |
| `-o --output warpedOutputFileName` | antsApplyTransforms.cxx:1101 | cases | 658 cases |
| `-o --output DisplacementField[compositeDFFileName]` | antsApplyTransforms.cxx:1101 | cases | 9 cases |
| `-o --output CompositeTransform[compositeTransformFileName]` | antsApplyTransforms.cxx:1101 | cases | 14 cases |
| `-o --output Linear[collapsedAffine.mat, invert=0]` | antsApplyTransforms.cxx:1101 | cases | 10 cases |
| `-o --output [collapsedDisplacementField,1]` | antsApplyTransforms.cxx:1101 | cases | 1 cases |
| `-n --interpolation Linear` | antsApplyTransforms.cxx:1121 | cases | 145 cases |
| `-n --interpolation NearestNeighbor` | antsApplyTransforms.cxx:1121 | cases | 32 cases |
| `-n --interpolation MultiLabel[<sigma=imageSpacing>,<alpha=4.0>]` | antsApplyTransforms.cxx:1121 | cases | 2 cases |
| `-n --interpolation MultiLabel[...]` parameter 2: `<alpha=4.0>` | antsApplyTransforms.cxx:1121 | no case |  |
| `-n --interpolation Gaussian[<sigma=imageSpacing>,<alpha=1.0>]` | antsApplyTransforms.cxx:1121 | cases | 4 cases |
| `-n --interpolation BSpline[<order=3>]` | antsApplyTransforms.cxx:1121 | cases | 10 cases |
| `-n --interpolation CosineWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 2 cases |
| `-n --interpolation WelchWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 2 cases |
| `-n --interpolation HammingWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 2 cases |
| `-n --interpolation LanczosWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 128 cases |
| `-n --interpolation GenericLabel[<interpolator=Linear>]` | antsApplyTransforms.cxx:1121 | no case |  |
| `-u --output-data-type char` | antsApplyTransforms.cxx:1148 | cases | 2 cases |
| `-u --output-data-type uchar` | antsApplyTransforms.cxx:1148 | cases | 19 cases |
| `-u --output-data-type short` | antsApplyTransforms.cxx:1148 | cases | 4 cases |
| `-u --output-data-type int` | antsApplyTransforms.cxx:1148 | cases | 24 cases |
| `-u --output-data-type float` | antsApplyTransforms.cxx:1148 | cases | 2 cases |
| `-u --output-data-type double` | antsApplyTransforms.cxx:1148 | cases | 2 cases |
| `-u --output-data-type default` | antsApplyTransforms.cxx:1148 | cases | 2 cases |
| `-t --transform transformFileName` | antsApplyTransforms.cxx:1180 | cases | 521 cases |
| `-t --transform [transformFileName,useInverse]` | antsApplyTransforms.cxx:1180 | cases | 262 cases |
| `-f --default-value value` | antsApplyTransforms.cxx:1196 | cases | 426 cases |
| `-z --static-cast-for-R value` | antsApplyTransforms.cxx:1206 | no case |  |
| `--float` | antsApplyTransforms.cxx:1218 | cases | 534 cases |
| `-v --verbose 0` | antsApplyTransforms.cxx:1228 | no case |  |
| `-v --verbose 1` | antsApplyTransforms.cxx:1228 | no case |  |
| `-h` | antsApplyTransforms.cxx:1239 | no case |  |
| `--help` | antsApplyTransforms.cxx:1248 | no case |  |

### antsApplyTransforms: names the source compares (26 of 36 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `linear` | antsApplyTransforms.cxx:419 | cases | 161 uses |
| `compositetransform` | antsApplyTransforms.cxx:440 | cases | 14 uses |
| `gaussian` | antsApplyTransforms.cxx:581 | cases | 144 uses |
| `multilabel` | antsApplyTransforms.cxx:581 | cases | 139 uses |
| `displacementfield` | antsApplyTransforms.cxx:700 | cases | 9 uses |
| `.h5` | antsApplyTransforms.cxx:721 | no case |  |
| `.hdf5` | antsApplyTransforms.cxx:722 | no case |  |
| `.xfm` | antsApplyTransforms.cxx:723 | no case |  |
| `scalar` | antsApplyTransforms.cxx:1414 | no case |  |
| `0` | antsApplyTransforms.cxx:1414 | cases | 678 uses |
| `vector` | antsApplyTransforms.cxx:1418 | no case |  |
| `1` | antsApplyTransforms.cxx:1418 | cases | 708 uses |
| `tensor` | antsApplyTransforms.cxx:1422 | no case |  |
| `2` | antsApplyTransforms.cxx:1422 | cases | 6 uses |
| `time-series` | antsApplyTransforms.cxx:1426 | cases | 2 uses |
| `3` | antsApplyTransforms.cxx:1426 | cases | 429 uses |
| `multichannel` | antsApplyTransforms.cxx:1430 | no case |  |
| `4` | antsApplyTransforms.cxx:1430 | cases | 2 uses |
| `five-dimensional` | antsApplyTransforms.cxx:1434 | no case |  |
| `5` | antsApplyTransforms.cxx:1434 | cases | 2 uses |
| `physical-vector` | antsApplyTransforms.cxx:1438 | no case |  |
| `6` | antsApplyTransforms.cxx:1438 | no case |  |
| `char` | antsApplyTransforms.cxx:1477 | cases | 2 uses |
| `uchar` | antsApplyTransforms.cxx:1479 | cases | 19 uses |
| `short` | antsApplyTransforms.cxx:1481 | cases | 4 uses |
| `int` | antsApplyTransforms.cxx:1483 | cases | 24 uses |
| `float` | antsApplyTransforms.cxx:1485 | cases | 540 uses |
| `double` | antsApplyTransforms.cxx:1487 | cases | 2 uses |
| `nearestneighbor` | make_interpolator_snip.tmpl:24 | cases | 32 uses |
| `bspline` | make_interpolator_snip.tmpl:30 | cases | 56 uses |
| `cosinewindowedsinc` | make_interpolator_snip.tmpl:77 | cases | 2 uses |
| `hammingwindowedsinc` | make_interpolator_snip.tmpl:84 | cases | 2 uses |
| `lanczoswindowedsinc` | make_interpolator_snip.tmpl:91 | cases | 128 uses |
| `blackmanwindowedsinc` | make_interpolator_snip.tmpl:98 | cases | 2 uses |
| `welchwindowedsinc` | make_interpolator_snip.tmpl:105 | cases | 2 uses |
| `genericlabel` | make_interpolator_snip.tmpl:112 | cases | 9 uses |

## antsRegistration

### antsRegistration: dimensions and image kinds (7 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | both fail | the original: exit 1: |
| 1D vector image | exit 1 | both fail | the original: exit 1: |
| 1D tensor image | exit 1 | both fail | the original: exit 1: |
| 2D scalar image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 2D vector image | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: vector2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 2D tensor image | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: tensor2.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D scalar image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 3D vector image | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: vector3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 3D tensor image | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: tensor3.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D scalar image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 4D vector image | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: vector4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 4D tensor image | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: tensor4.nii.gz: vector, tensor and multi-component images are not supported yet |
| 5D scalar image | exit 1 | both fail | the original: exit 1: |

### antsRegistration: formats read (8 of 30 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| HDF5 `.hdf`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.hdf: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h4`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.h4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf4`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.hdf4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.h5`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.h5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hdf5`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.hdf5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he4`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.he4: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.he5`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.he5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| HDF5 `.hd5`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.hd5: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| JPEG2000 `.j2k`, 3D | signal 11 | both fail | the original: signal 11: file o.j2k |
| JPEG2000 `.jp2`, 3D | signal 11 | both fail | the original: signal 11: file o.jp2 |
| MGH `.mgh`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.mgh: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MGH `.mgz`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.mgz: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.mnc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MINC `.mnc2`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.mnc2: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.mrc`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.mrc: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| MRC `.rec`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.rec: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mha`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.mha: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Meta `.mhd`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.mhd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nifti `.nia`, 3D | signal 11 | both fail | the original: signal 11: file o.nia is not recognized as a supported image format . |
| Nifti `.nii`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.img`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.nrrd: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Nrrd `.nhdr`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.nhdr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| Stimulate `.spr`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.spr: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tif`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.tif: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| TIFF `.tiff`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.tiff: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |
| VTK `.vtk`, 3D | writes o.nii.gz, o0GenericAffine.mat | refused | larmorx: o.vtk: only NIfTI images (.nii, .nii.gz, .hdr/.img) are supported |

### antsRegistration: options and values (59 of 75 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `--version` | antsRegistration.cxx:36 | no case |  |
| `-d --dimensionality 2` | antsRegistration.cxx:47 | cases | 58 cases |
| `-d --dimensionality 3` | antsRegistration.cxx:47 | cases | 339 cases |
| `-d --dimensionality 4` | antsRegistration.cxx:47 | cases | 27 cases |
| `-o --output outputTransformPrefix` | antsRegistration.cxx:70 | cases | 303 cases |
| `-o --output [outputTransformPrefix,<outputWarpedImage>,<outputInverseWarpedImage>]` | antsRegistration.cxx:70 | cases | 121 cases |
| `-j --save-state saveStateAsTransform` | antsRegistration.cxx:91 | cases | 2 cases |
| `-k --restore-state restoreStateAsATransform` | antsRegistration.cxx:106 | cases | 4 cases |
| `-a --write-composite-transform 1` | antsRegistration.cxx:119 | cases | 27 cases |
| `-a --write-composite-transform 0` | antsRegistration.cxx:119 | no case |  |
| `-p --print-similarity-measure-interval <unsignedIntegerValue>` | antsRegistration.cxx:153 | cases | 7 cases |
| `--write-interval-volumes <unsignedIntegerValue>` | antsRegistration.cxx:169 | cases | 7 cases |
| `-z --collapse-output-transforms 1` | antsRegistration.cxx:188 | no case |  |
| `-z --collapse-output-transforms 0` | antsRegistration.cxx:188 | cases | 39 cases |
| `-i --initialize-transforms-per-stage 1` | antsRegistration.cxx:204 | cases | 9 cases |
| `-i --initialize-transforms-per-stage 0` | antsRegistration.cxx:204 | no case |  |
| `-n --interpolation Linear` | antsRegistration.cxx:219 | no case |  |
| `-n --interpolation NearestNeighbor` | antsRegistration.cxx:219 | cases | 3 cases |
| `-n --interpolation MultiLabel[<sigma=imageSpacing>,<alpha=4.0>]` | antsRegistration.cxx:219 | cases | 1 cases |
| `-n --interpolation MultiLabel[...]` parameter 2: `<alpha=4.0>` | antsRegistration.cxx:219 | no case |  |
| `-n --interpolation Gaussian[<sigma=imageSpacing>,<alpha=1.0>]` | antsRegistration.cxx:219 | cases | 2 cases |
| `-n --interpolation BSpline[<order=3>]` | antsRegistration.cxx:219 | cases | 4 cases |
| `-n --interpolation CosineWindowedSinc` | antsRegistration.cxx:219 | no case |  |
| `-n --interpolation WelchWindowedSinc` | antsRegistration.cxx:219 | cases | 1 cases |
| `-n --interpolation HammingWindowedSinc` | antsRegistration.cxx:219 | cases | 1 cases |
| `-n --interpolation LanczosWindowedSinc` | antsRegistration.cxx:219 | cases | 2 cases |
| `-n --interpolation GenericLabel[<interpolator=Linear>]` | antsRegistration.cxx:219 | no case |  |
| `-g --restrict-deformation PxQxR` | antsRegistration.cxx:248 | no case |  |
| `-q --initial-fixed-transform initialTransform` | antsRegistration.cxx:267 | cases | 8 cases |
| `-q --initial-fixed-transform [initialTransform,<useInverse>]` | antsRegistration.cxx:267 | cases | 3 cases |
| `-q --initial-fixed-transform [fixedImage,movingImage,initializationFeature]` | antsRegistration.cxx:267 | cases | 3 cases |
| `-r --initial-moving-transform initialTransform` | antsRegistration.cxx:288 | cases | 27 cases |
| `-r --initial-moving-transform [initialTransform,<useInverse>]` | antsRegistration.cxx:288 | cases | 24 cases |
| `-r --initial-moving-transform [fixedImage,movingImage,initializationFeature]` | antsRegistration.cxx:288 | cases | 24 cases |
| `-m --metric CC[fixedImage,movingImage,metricWeight,radius,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 72 cases |
| `-m --metric MI[fixedImage,movingImage,metricWeight,numberOfBins,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 4 cases |
| `-m --metric MI[...]` parameter 7: `<useGradientFilter=false>` | antsRegistration.cxx:314 | no case |  |
| `-m --metric Mattes[fixedImage,movingImage,metricWeight,numberOfBins,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 131 cases |
| `-m --metric MeanSquares[fixedImage,movingImage,metricWeight,radius=NA,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 183 cases |
| `-m --metric MeanSquares[...]` parameter 7: `<useGradientFilter=false>` | antsRegistration.cxx:314 | no case |  |
| `-m --metric Demons[fixedImage,movingImage,metricWeight,radius=NA,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 7 cases |
| `-m --metric GC[fixedImage,movingImage,metricWeight,radius=NA,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 11 cases |
| `-m --metric GC[...]` parameter 7: `<useGradientFilter=false>` | antsRegistration.cxx:314 | no case |  |
| `-m --metric ICP[fixedPointSet,movingPointSet,metricWeight,<samplingPercentage=[0,1]>,<boundaryPointsOnly=0>]` | antsRegistration.cxx:314 | cases | 59 cases |
| `-m --metric PSE[fixedPointSet,movingPointSet,metricWeight,<samplingPercentage=[0,1]>,<boundaryPointsOnly=0>,<pointSetSigma=1>,<kNeighborhood=50>]` | antsRegistration.cxx:314 | cases | 8 cases |
| `-m --metric JHCT[fixedPointSet,movingPointSet,metricWeight,<samplingPercentage=[0,1]>,<boundaryPointsOnly=0>,<pointSetSigma=1>,<kNeighborhood=50>,<alpha=1.1>,<useAnisotropicCovariances=1>]` | antsRegistration.cxx:314 | cases | 20 cases |
| `-m --metric IGDM[fixedImage,movingImage,metricWeight,fixedMask,movingMask,<neighborhoodRadius=0x0>,<intensitySigma=0>,<distanceSigma=0>,<kNeighborhood=1>,<gradientSigma=1>]` | antsRegistration.cxx:314 | cases | 27 cases |
| `-t --transform Rigid[gradientStep]` | antsRegistration.cxx:359 | cases | 147 cases |
| `-t --transform Affine[gradientStep]` | antsRegistration.cxx:359 | cases | 68 cases |
| `-t --transform CompositeAffine[gradientStep]` | antsRegistration.cxx:359 | cases | 7 cases |
| `-t --transform Similarity[gradientStep]` | antsRegistration.cxx:359 | cases | 8 cases |
| `-t --transform Translation[gradientStep]` | antsRegistration.cxx:359 | cases | 11 cases |
| `-t --transform BSpline[gradientStep,meshSizeAtBaseLevel]` | antsRegistration.cxx:359 | cases | 27 cases |
| `-t --transform GaussianDisplacementField[gradientStep,updateFieldVarianceInVoxelSpace,totalFieldVarianceInVoxelSpace]` | antsRegistration.cxx:359 | cases | 24 cases |
| `-t --transform BSplineDisplacementField[gradientStep,updateFieldMeshSizeAtBaseLevel,<totalFieldMeshSizeAtBaseLevel=0>,<splineOrder=3>]` | antsRegistration.cxx:359 | cases | 20 cases |
| `-t --transform TimeVaryingVelocityField[gradientStep,numberOfTimeIndices,updateFieldVarianceInVoxelSpace,updateFieldTimeVariance,totalFieldVarianceInVoxelSpace,totalFieldTimeVariance]` | antsRegistration.cxx:359 | cases | 24 cases |
| `-t --transform TimeVaryingBSplineVelocityField[gradientStep,velocityFieldMeshSize,<numberOfTimePointSamples=4>,<splineOrder=3>]` | antsRegistration.cxx:359 | cases | 22 cases |
| `-t --transform SyN[gradientStep,<updateFieldVarianceInVoxelSpace=3>,<totalFieldVarianceInVoxelSpace=0>]` | antsRegistration.cxx:359 | cases | 71 cases |
| `-t --transform BSplineSyN[gradientStep,updateFieldMeshSizeAtBaseLevel,<totalFieldMeshSizeAtBaseLevel=0>,<splineOrder=3>]` | antsRegistration.cxx:359 | cases | 29 cases |
| `-t --transform Exponential[gradientStep,updateFieldVarianceInVoxelSpace,velocityFieldVarianceInVoxelSpace,<numberOfIntegrationSteps>]` | antsRegistration.cxx:359 | cases | 26 cases |
| `-t --transform BSplineExponential[gradientStep,updateFieldMeshSizeAtBaseLevel,<velocityFieldMeshSizeAtBaseLevel=0>,<numberOfIntegrationSteps>,<splineOrder=3>]` | antsRegistration.cxx:359 | cases | 12 cases |
| `-c --convergence MxNxO` | antsRegistration.cxx:400 | no case |  |
| `-c --convergence [MxNxO,<convergenceThreshold=1e-6>,<convergenceWindowSize=10>]` | antsRegistration.cxx:400 | cases | 443 cases |
| `-s --smoothing-sigmas MxNxO...` | antsRegistration.cxx:415 | cases | 498 cases |
| `-f --shrink-factors MxNxO...` | antsRegistration.cxx:427 | cases | 498 cases |
| `-u --use-histogram-matching` | antsRegistration.cxx:438 | cases | 6 cases |
| `-w --winsorize-image-intensities [lowerQuantile,upperQuantile]` | antsRegistration.cxx:458 | cases | 3 cases |
| `-x --masks [fixedImageMask,movingImageMask]` | antsRegistration.cxx:475 | cases | 15 cases |
| `--float` | antsRegistration.cxx:486 | cases | 36 cases |
| `--minc` | antsRegistration.cxx:495 | no case |  |
| `--random-seed seedValue` | antsRegistration.cxx:507 | no case |  |
| `-v --verbose 0` | antsRegistration.cxx:517 | no case |  |
| `-v --verbose 1` | antsRegistration.cxx:517 | cases | 421 cases |
| `-h` | antsRegistration.cxx:528 | cases | 1 cases |
| `--help` | antsRegistration.cxx:538 | cases | 1 cases |

### antsRegistration: names the source compares (37 of 51 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `float` | antsRegistration.cxx:729 | cases | 47 uses |
| `random` | antsRegistrationTemplateHeader.h:1043 | cases | 16 uses |
| `regular` | antsRegistrationTemplateHeader.h:1047 | cases | 122 uses |
| `none` | antsRegistrationTemplateHeader.h:1051 | cases | 6 uses |
| `igdm` | antsRegistrationTemplateHeader.h:1081 | cases | 27 uses |
| `gaussian` | antsRegistrationTemplateHeader.h:1253 | cases | 4 uses |
| `multilabel` | antsRegistrationTemplateHeader.h:1253 | cases | 3 uses |
| `identity` | itkantsRegistrationHelper.h:1402 | cases | 4 uses |
| `Identity` | itkantsRegistrationHelper.h:1403 | cases | 4 uses |
| `cc` | itkantsRegistrationHelper.hxx:142 | cases | 72 uses |
| `mi2` | itkantsRegistrationHelper.hxx:146 | cases | 10 uses |
| `mattes` | itkantsRegistrationHelper.hxx:150 | cases | 136 uses |
| `mi` | itkantsRegistrationHelper.hxx:150 | cases | 4 uses |
| `meansquares` | itkantsRegistrationHelper.hxx:154 | cases | 183 uses |
| `msq` | itkantsRegistrationHelper.hxx:154 | no case |  |
| `ssd` | itkantsRegistrationHelper.hxx:154 | no case |  |
| `demons` | itkantsRegistrationHelper.hxx:158 | cases | 7 uses |
| `gc` | itkantsRegistrationHelper.hxx:162 | cases | 11 uses |
| `icp` | itkantsRegistrationHelper.hxx:166 | cases | 59 uses |
| `pse` | itkantsRegistrationHelper.hxx:170 | cases | 8 uses |
| `jhct` | itkantsRegistrationHelper.hxx:174 | cases | 20 uses |
| `rigid` | itkantsRegistrationHelper.hxx:189 | cases | 148 uses |
| `affine` | itkantsRegistrationHelper.hxx:193 | cases | 71 uses |
| `compositeaffine` | itkantsRegistrationHelper.hxx:197 | cases | 7 uses |
| `compaff` | itkantsRegistrationHelper.hxx:197 | no case |  |
| `similarity` | itkantsRegistrationHelper.hxx:201 | cases | 16 uses |
| `translation` | itkantsRegistrationHelper.hxx:205 | cases | 12 uses |
| `bspline` | itkantsRegistrationHelper.hxx:209 | cases | 49 uses |
| `ffd` | itkantsRegistrationHelper.hxx:209 | no case |  |
| `gaussiandisplacementfield` | itkantsRegistrationHelper.hxx:213 | cases | 24 uses |
| `gdf` | itkantsRegistrationHelper.hxx:213 | no case |  |
| `bsplinedisplacementfield` | itkantsRegistrationHelper.hxx:217 | cases | 20 uses |
| `dmffd` | itkantsRegistrationHelper.hxx:217 | no case |  |
| `timevaryingvelocityfield` | itkantsRegistrationHelper.hxx:221 | cases | 24 uses |
| `tvf` | itkantsRegistrationHelper.hxx:221 | cases | 1 uses |
| `timevaryingbsplinevelocityfield` | itkantsRegistrationHelper.hxx:225 | cases | 22 uses |
| `tvdmffd` | itkantsRegistrationHelper.hxx:225 | no case |  |
| `syn` | itkantsRegistrationHelper.hxx:229 | cases | 89 uses |
| `symmetricnormalization` | itkantsRegistrationHelper.hxx:229 | no case |  |
| `bsplinesyn` | itkantsRegistrationHelper.hxx:233 | cases | 35 uses |
| `exp` | itkantsRegistrationHelper.hxx:237 | cases | 1 uses |
| `exponential` | itkantsRegistrationHelper.hxx:237 | cases | 38 uses |
| `bsplineexponential` | itkantsRegistrationHelper.hxx:241 | cases | 12 uses |
| `Translation` | itkantsRegistrationHelper.hxx:4097 | cases | 12 uses |
| `TranslationTransform` | itkantsRegistrationHelper.hxx:4102 | no case |  |
| `Euler2D` | itkantsRegistrationHelper.hxx:4122 | no case |  |
| `Euler3D` | itkantsRegistrationHelper.hxx:4122 | no case |  |
| `Euler3DTransform` | itkantsRegistrationHelper.hxx:4139 | no case |  |
| `Euler2DTransform` | itkantsRegistrationHelper.hxx:4139 | no case |  |
| `Affine` | itkantsRegistrationHelper.hxx:4159 | cases | 71 uses |
| `AffineTransform` | itkantsRegistrationHelper.hxx:4191 | no case |  |

## Where larmorx's code answers "not supported"

- `crates/larmorx-ants/src/cli/apply_transforms.rs:208`: larmorx: input image type '{}' is not supported yet (scalar and time-series are)
- `crates/larmorx-ants/src/cli/apply_transforms.rs:341`: larmorx: transform initializers (-t [fixed,moving,feature]) are not supported yet
- `crates/larmorx-ants/src/cli/apply_transforms.rs:451`: larmorx: only 3D images are supported yet (-d 3), not -d {dimension}
- `crates/larmorx-ants/src/cli/apply_transforms.rs:551`: larmorx: {}D time series are not supported
- `crates/larmorx-ants/src/cli/apply_transforms.rs:715`: larmorx: {}D time series are not supported
- `crates/larmorx-ants/src/cli/apply_transforms.rs:805`: larmorx: {path}: MINC transform files (.xfm) are not supported
- `crates/larmorx-ants/src/cli/image_math/grids.rs:60`: larmorx: {op}: {kind} spacing is not supported and may result in undefined behavior. (ANTs aborts: ITK throws)
- `crates/larmorx-ants/src/cli/image_math/mod.rs:683`: larmorx: ImageMath operation '{op}' is not supported yet (supported: {})
- `crates/larmorx-ants/src/cli/image_math/morphology.rs:82`: larmorx: {}: a radius of {rad} is not supported ({what})
- `crates/larmorx-ants/src/cli/multiply_images.rs:130`: larmorx: MultiplyImages: dimension 1 is not supported yet
- `crates/larmorx-ants/src/cli/registration.rs:736`: MINC transform files (--minc 1) are not supported yet
- `crates/larmorx-ants/src/cli/registration.rs:1166`: {} transforms among the initial transforms are not supported yet in {D} dimensions
- `crates/larmorx-ants/src/cli/registration.rs:1204`: displacement fields among the initial transforms are not supported yet
- `crates/larmorx-ants/src/cli/registration.rs:3129`: MINC transform files (--minc 1) are not supported yet
- `crates/larmorx-ants/src/cli/resample_image_by_spacing.rs:113`: larmorx: ResampleImageBySpacing: dimension {dim} is not supported (2, 3 or 4)
- `crates/larmorx-ants/src/cli/threshold_image.rs:208`: larmorx: ThresholdImage Kmeans is not supported yet (Otsu and range thresholds are)
- `crates/larmorx-ants/src/image.rs:631`: vector, tensor and multi-component images are not supported yet
- `crates/larmorx-ants/src/registration/helper.rs:2049`: larmorx: antsRegistration: {what} are not supported yet\n
