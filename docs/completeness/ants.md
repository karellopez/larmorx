# ANTs: what is complete and what is not

Everything ANTs 2.6.5's programs do (on ITK 5.4.5), beside what larmorx does of it. Made by
`validation/investigations/completeness/ants.py` from the originals' source, the parity
suites' cases and runs of both programs; larmorx v0.1.0rc1-4667-g7f39e49ba. Not edited by hand.

The image formats are those the oracle's build registers: BMP, BioRad, Bruker2dseq, GDCM, GE4, GE5, Gipl, HDF5, JPEG, JPEG2000, LSM, MGH, MINC, MRC, Meta, Nifti, Nrrd, PNG, Stimulate, TIFF, VTK.

## The states

| State | Complete | Meaning |
|---|---|---|
| same | yes | both programs ran on the probe and wrote the same bytes |
| cases | yes | passing parity cases use it (their number is given) |
| both fail | yes | the original fails or crashes on the probe, and larmorx refuses it too |
| dead | yes | the original refuses this whatever is given (the detail names its line), larmorx too |
| memory | yes | the original's file holds memory it never wrote, so no two runs agree; larmorx writes the rest alike and zeros there, and by default the right file |
| differs | no | both ran on the probe and the results differ |
| refused | no | the original does it; larmorx answers that it does not support it yet |
| fails | no | the original does it; larmorx fails with another message |
| missing | no | larmorx has no such operation yet |
| unproved | no | both fail on the probe, and nothing the original accepts here has been tried |
| no case | no | larmorx accepts it, and no parity case uses it: nothing proves it |

## The counts

| Program | Items | Complete | Open | same | cases | both fail | dead | memory | differs | refused | fails | missing | unproved | no case |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ImageMath | 717 | 554 | 163 | 242 | 237 | 0 | 67 | 8 | 0 | 22 | 8 | 129 | 4 | 0 |
| ThresholdImage | 183 | 164 | 19 | 109 | 12 | 0 | 39 | 4 | 0 | 10 | 6 | 3 | 0 | 0 |
| MultiplyImages | 59 | 50 | 9 | 43 | 5 | 0 | 2 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| SmoothImage | 63 | 54 | 9 | 40 | 9 | 0 | 5 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| ResampleImage | 74 | 61 | 13 | 40 | 16 | 0 | 5 | 0 | 0 | 0 | 6 | 3 | 0 | 4 |
| ResampleImageBySpacing | 63 | 54 | 9 | 40 | 9 | 0 | 5 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| N4BiasFieldCorrection | 77 | 68 | 9 | 40 | 23 | 0 | 5 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| DenoiseImage | 77 | 68 | 9 | 40 | 23 | 0 | 5 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| Atropos | 99 | 90 | 9 | 40 | 45 | 0 | 5 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| antsAI | 91 | 82 | 9 | 37 | 37 | 0 | 8 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| antsAffineInitializer | 58 | 49 | 9 | 41 | 4 | 0 | 4 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| antsApplyTransforms | 159 | 148 | 11 | 47 | 86 | 0 | 15 | 0 | 0 | 0 | 6 | 3 | 2 | 0 |
| antsRegistration | 168 | 159 | 9 | 40 | 114 | 0 | 5 | 0 | 0 | 0 | 6 | 3 | 0 | 0 |
| **all** | 1888 | 1601 | 287 | 799 | 620 | 0 | 170 | 12 | 0 | 32 | 80 | 165 | 6 | 4 |


## ImageMath

### ImageMath: operations (245 of 371 complete)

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
| `LabelSurfaceArea`, 2D | ImageMath_Templates.hxx:5229, LabelSurfaceArea, 60 lines | cases | 1 cases |
| `LabelSurfaceArea`, 3D | ImageMath_Templates.hxx:5229, LabelSurfaceArea, 60 lines | cases | 2 cases |
| `LabelSurfaceArea`, 4D | ImageMath_Templates.hxx:5229, LabelSurfaceArea, 60 lines | cases | 1 cases |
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
| `LabelStats`, 2D | ImageMath_Templates.hxx:10762, LabelStats, 155 lines | cases | 1 cases |
| `LabelStats`, 3D | ImageMath_Templates.hxx:10762, LabelStats, 155 lines | cases | 5 cases |
| `LabelStats`, 4D | ImageMath_Templates.hxx:10762, LabelStats, 155 lines | cases | 1 cases |
| `ROIStatistics`, 2D | ImageMath_Templates.hxx:11038, ROIStatistics, 350 lines | cases | 1 cases |
| `ROIStatistics`, 3D | ImageMath_Templates.hxx:11038, ROIStatistics, 350 lines | cases | 5 cases |
| `ROIStatistics`, 4D | ImageMath_Templates.hxx:11038, ROIStatistics, 350 lines | cases | 1 cases |
| `LabelThickness`, 2D | ImageMath_Templates.hxx:10917, LabelThickness, 121 lines | cases | 1 cases |
| `LabelThickness`, 3D | ImageMath_Templates.hxx:10917, LabelThickness, 121 lines | cases | 2 cases |
| `LabelThickness`, 4D | ImageMath_Templates.hxx:10917, LabelThickness, 121 lines | cases | 1 cases |
| `DiceAndMinDistSum`, 2D | ImageMath_Templates.hxx:9920, DiceAndMinDistSum, 333 lines | cases | 1 cases |
| `DiceAndMinDistSum`, 3D | ImageMath_Templates.hxx:9920, DiceAndMinDistSum, 333 lines | cases | 5 cases |
| `DiceAndMinDistSum`, 4D | ImageMath_Templates.hxx:9920, DiceAndMinDistSum, 333 lines | cases | 1 cases |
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
| `ReplicateDisplacement`, 4D | ImageMath_Templates.hxx:10531, ReplicateDisplacement, 98 lines | missing | **ANTs fails on it**: signal 6: ITK ERROR: NiftiImageIO(0x60d2af3e59d0): Can not store a vector image of more than 4 dimensions in a Nifti file. Dimension=5 |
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
| `RemoveLabelInterfaces`, 2D | ImageMath_Templates.hxx:9491, RemoveLabelInterfaces, 58 lines | cases | 1 cases |
| `RemoveLabelInterfaces`, 3D | ImageMath_Templates.hxx:9491, RemoveLabelInterfaces, 58 lines | cases | 1 cases |
| `RemoveLabelInterfaces`, 4D | ImageMath_Templates.hxx:9491, RemoveLabelInterfaces, 58 lines | cases | 1 cases |
| `ReplaceVoxelValue`, 2D | ImageMath_Templates.hxx:9549, ReplaceVoxelValue, 46 lines | cases | 2 cases |
| `ReplaceVoxelValue`, 3D | ImageMath_Templates.hxx:9549, ReplaceVoxelValue, 46 lines | cases | 3 cases |
| `ReplaceVoxelValue`, 4D | ImageMath_Templates.hxx:9549, ReplaceVoxelValue, 46 lines | cases | 1 cases |
| `PoissonDiffusion`, 2D | ImageMath_Templates.hxx:9343, PoissonDiffusion, 148 lines | missing | ANTs writes o.nii.gz |
| `PoissonDiffusion`, 3D | ImageMath_Templates.hxx:9343, PoissonDiffusion, 148 lines | missing | ANTs writes o.nii.gz |
| `PoissonDiffusion`, 4D | ImageMath_Templates.hxx:9343, PoissonDiffusion, 148 lines | missing | ANTs writes o.nii.gz |
| `EnumerateLabelInterfaces`, 2D | ImageMath_Templates.hxx:9595, EnumerateLabelInterfaces, 256 lines | same | with an output in the current folder; ANTs aborts for one in another |
| `EnumerateLabelInterfaces`, 3D | ImageMath_Templates.hxx:9595, EnumerateLabelInterfaces, 256 lines | same | with an output in the current folder; ANTs aborts for one in another |
| `EnumerateLabelInterfaces`, 4D | ImageMath_Templates.hxx:9595, EnumerateLabelInterfaces, 256 lines | same | with an output in the current folder; ANTs aborts for one in another |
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
| `ExtractSlice`, 2D | ImageMath_Templates.hxx:677, ExtractSlice, 80 lines | cases | 3 cases |
| `ExtractSlice`, 3D | ImageMath_Templates.hxx:677, ExtractSlice, 80 lines | cases | 3 cases |
| `ExtractSlice`, 4D | ImageMath_Templates.hxx:677, ExtractSlice, 80 lines | cases | 2 cases |
| `ClusterThresholdVariate`, 2D | ImageMath_Templates.hxx:567, ClusterThresholdVariate, 110 lines | cases | 1 cases |
| `ClusterThresholdVariate`, 3D | ImageMath_Templates.hxx:567, ClusterThresholdVariate, 110 lines | cases | 4 cases |
| `ClusterThresholdVariate`, 4D | ImageMath_Templates.hxx:567, ClusterThresholdVariate, 110 lines | cases | 1 cases |
| `MajorityVoting`, 2D | ImageMath_Templates.hxx:12098, MajorityVoting, 156 lines | cases | 1 cases |
| `MajorityVoting`, 3D | ImageMath_Templates.hxx:12098, MajorityVoting, 156 lines | cases | 5 cases |
| `MajorityVoting`, 4D | ImageMath_Templates.hxx:12098, MajorityVoting, 156 lines | cases | 1 cases |
| `MostLikely`, 2D | ImageMath_Templates.hxx:12254, MostLikely, 60 lines | cases | 1 cases |
| `MostLikely`, 3D | ImageMath_Templates.hxx:12254, MostLikely, 60 lines | cases | 4 cases |
| `MostLikely`, 4D | ImageMath_Templates.hxx:12254, MostLikely, 60 lines | cases | 1 cases |
| `CorrelationVoting`, 2D | ImageMath_Templates.hxx:12456, CorrelationVoting, 167 lines | cases | 1 cases |
| `CorrelationVoting`, 3D | ImageMath_Templates.hxx:12456, CorrelationVoting, 167 lines | cases | 3 cases |
| `CorrelationVoting`, 4D | ImageMath_Templates.hxx:12456, CorrelationVoting, 167 lines | cases | 1 cases |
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
| `PureTissueN4WeightMask`, 2D | ImageMath_Templates.hxx:13164, PureTissueN4WeightMask, 68 lines | cases | 1 cases |
| `PureTissueN4WeightMask`, 3D | ImageMath_Templates.hxx:13164, PureTissueN4WeightMask, 68 lines | cases | 3 cases |
| `PureTissueN4WeightMask`, 4D | ImageMath_Templates.hxx:13164, PureTissueN4WeightMask, 68 lines | cases | 1 cases |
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
| `AverageLabels`, 2D | ImageMath_Templates.hxx:12377, AverageLabels, 79 lines | dead | ImageMath_Templates.hxx:12420: the images it averages into are never stored (ANTS-169); larmorx's default does it |
| `AverageLabels`, 3D | ImageMath_Templates.hxx:12377, AverageLabels, 79 lines | cases | 1 cases |
| `Check3TissueLabeling`, 2D | ImageMath_Templates.hxx:13569, Check3TissueLabeling, 342 lines | cases | 1 cases |
| `Check3TissueLabeling`, 3D | ImageMath_Templates.hxx:13569, Check3TissueLabeling, 342 lines | cases | 6 cases |
| `oldPropagateLabelsThroughMask`, 2D | ImageMath_Templates.hxx:8336, PropagateLabelsThroughMask, 178 lines | missing | ANTs writes o.nii.gz, o_label.nii.gz, o_speed.nii.gz |
| `oldPropagateLabelsThroughMask`, 3D | ImageMath_Templates.hxx:8336, PropagateLabelsThroughMask, 178 lines | missing | ANTs writes o.nii.gz, o_label.nii.gz, o_speed.nii.gz |
| `SetOrGetPixel`, 2D | ImageMath_Templates.hxx:1635, SetOrGetPixel, 109 lines | cases | 2 cases |
| `SetOrGetPixel`, 3D | ImageMath_Templates.hxx:1635, SetOrGetPixel, 109 lines | cases | 4 cases |
| `STAPLE`, 2D | ImageMath_Templates.hxx:12314, STAPLE, 63 lines | cases | 1 cases |
| `STAPLE`, 3D | ImageMath_Templates.hxx:12314, STAPLE, 63 lines | cases | 3 cases |
| `KinematicTensor`, 2D | ImageMath_Templates.hxx:14434, KinematicTensor, 158 lines | missing | ANTs writes o.nii.gz |
| `KinematicTensor`, 3D | ImageMath_Templates.hxx:14434, KinematicTensor, 158 lines | missing | ANTs writes o.nii.gz |
| `ConvertLandmarkFile`, 3D | ImageMath_Templates.hxx:1250, ConvertLandmarkFile, 44 lines | missing | ANTs writes o.vtk |
| `ConvertLandmarkFile`, 4D | ImageMath_Templates.hxx:1250, ConvertLandmarkFile, 44 lines | missing | ANTs writes o.vtk |
| `PASLQuantifyCBF`, 3D | ImageMath_Templates.hxx:3334, PASLQuantifyCBF, 87 lines | dead | itkImageSource.hxx:266: its filter has no method for ITK 5's threads (ANTS-203); larmorx's default does it |
| `PASLQuantifyCBF`, 4D | ImageMath_Templates.hxx:3334, PASLQuantifyCBF, 87 lines | dead | itkImageSource.hxx:266: its filter has no method for ITK 5's threads (ANTS-203); larmorx's default does it |
| `PASL`, 3D | ImageMath_Templates.hxx:3805, PASL, 195 lines | cases | 1 cases |
| `PASL`, 4D | ImageMath_Templates.hxx:3805, PASL, 195 lines | cases | 5 cases |
| `pCASL`, 3D | ImageMath_Templates.hxx:4000, pCASL, 193 lines | cases | 1 cases |
| `pCASL`, 4D | ImageMath_Templates.hxx:4000, pCASL, 193 lines | cases | 3 cases |
| `TriPlanarView`, 3D | ImageMath_Templates.hxx:1294, TriPlanarView, 167 lines | cases | 5 cases |
| `TriPlanarView`, 4D | ImageMath_Templates.hxx:1294, TriPlanarView, 167 lines | cases | 1 cases |
| `4DTensorTo3DTensor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `ComponentTo3DTensor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `FuseNImagesIntoNDVectorField`, 3D | ImageMath_Templates.hxx:5765, FuseNImagesIntoNDVectorField, 56 lines | missing | ANTs writes o.nii.gz |
| `ExtractComponentFrom3DTensor`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `FSLTensorToITK`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `ITKTensorToFSL`, 3D | ImageMath_Templates.hxx:6044, TensorFunctions, 758 lines | missing | ANTs writes o.nii.gz |
| `MTR`, 3D | ImageMath_Templates.hxx:4193, MTR, 58 lines | cases | 2 cases |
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
| `CompCorrAuto`, 4D | ImageMath_Templates.hxx:4251, CompCorrAuto, 295 lines | cases | 4 cases |
| `ComputeTimeSeriesLeverage`, 4D | ImageMath_Templates.hxx:3502, ComputeTimeSeriesLeverage, 136 lines | cases | 7 cases |
| `nvols`, 4D | ImageMath_Templates.hxx:9146, PrintHeader, 34 lines | cases | 1 cases |
| `SliceTimingCorrection`, 4D | ImageMath_Templates.hxx:2857, SliceTimingCorrection, 126 lines | dead | itkImageSource.hxx:266: its filter has no method for ITK 5's threads (ANTS-199); larmorx's default does it |
| `SplitAlternatingTimeSeries`, 4D | ImageMath_Templates.hxx:2805, SplitAlternatingTimeSeries, 52 lines | dead | itkImageSource.hxx:266: its filter has no method for ITK 5's threads (ANTS-184); larmorx's default does it |
| `ThreeTissueConfounds`, 4D | ImageMath_Templates.hxx:4546, ThreeTissueConfounds, 370 lines | cases | 2 cases |
| `TimeSeriesMask`, 4D | ImageMath_Templates.hxx:2349, TimeSeriesMask, 57 lines | cases | 3 cases |
| `TimeSeriesAssemble`, 4D | ImageMath_Templates.hxx:2481, TimeSeriesAssemble, 86 lines | cases | 3 cases |
| `TimeSeriesDisassemble`, 4D | ImageMath_Templates.hxx:2406, TimeSeriesDisassemble, 75 lines | cases | 2 cases |
| `TimeSeriesInterpolationSubtraction`, 4D | ImageMath_Templates.hxx:2701, TimeSeriesInterpolationSubtraction, 104 lines | cases | 6 cases |
| `TimeSeriesSimpleSubtraction`, 4D | ImageMath_Templates.hxx:2644, TimeSeriesSimpleSubtraction, 57 lines | cases | 3 cases |
| `TimeSeriesSubset`, 4D | ImageMath_Templates.hxx:2567, TimeSeriesSubset, 77 lines | cases | 3 cases |
| `TimeSeriesToMatrix`, 4D | ImageMath_Templates.hxx:3638, TimeSeriesToMatrix, 167 lines | cases | 2 cases |

### ImageMath: operations named only by the help (4 of 4 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `TimeSeriesSurroundSubtraction` | ImageMath.cxx:288 | dead | ImageMath.cxx:731: named by the help alone |
| `TimeSeriesSincSubtraction` | ImageMath.cxx:291 | dead | ImageMath.cxx:731: named by the help alone |
| `FrobeniusNormOfMatrixDifference` | ImageMath.cxx:442 | dead | ImageMath.cxx:731: named by the help alone |
| `ConvertToGaussian` | ImageMath.cxx:462 | dead | ImageMath.cxx:731: named by the help alone |

### ImageMath: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | ImageMath.cxx:725: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | ImageMath.cxx:725: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | ImageMath.cxx:725: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same |  |
| 4D tensor image | writes o.nii.gz | same |  |
| 5D scalar image | exit 1 | dead | ImageMath.cxx:725: its switch has 2, 3 and 4 |

### ImageMath: formats written (208 of 234 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D float | signal 6 | dead | itkBMPImageIO.cxx:711: 8 bits only |
| BMP `.bmp`, 2D unsigned char | writes o.bmp | same |  |
| BMP `.bmp`, 3D float | signal 6 | dead | itkBMPImageIO.cxx:706: 2D only |
| BMP `.bmp`, 3D unsigned char | signal 6 | dead | itkBMPImageIO.cxx:706: 2D only |
| BMP `.bmp`, 4D float | signal 6 | dead | itkBMPImageIO.cxx:706: 2D only |
| BMP `.bmp`, 4D unsigned char | signal 6 | dead | itkBMPImageIO.cxx:706: 2D only |
| BioRad `.pic`, 2D float | signal 6 | dead | itkBioRadImageIO.cxx:455: 8 or 16 bits |
| BioRad `.pic`, 2D unsigned char | writes o.pic | same |  |
| BioRad `.pic`, 3D float | signal 6 | dead | itkBioRadImageIO.cxx:455: 8 or 16 bits |
| BioRad `.pic`, 3D unsigned char | writes o.pic | same |  |
| BioRad `.pic`, 4D float | signal 6 | dead | itkBioRadImageIO.cxx:408: 2D or 3D |
| BioRad `.pic`, 4D unsigned char | signal 6 | dead | itkBioRadImageIO.cxx:408: 2D or 3D |
| GDCM `.dcm`, 2D float | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dcm`, 2D unsigned char | signal 11 | unproved | the original: signal 11: |
| GDCM `.dcm`, 3D float | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dcm`, 3D unsigned char | signal 11 | unproved | the original: signal 11: |
| GDCM `.dcm`, 4D float | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dcm`, 4D unsigned char | writes o.dcm | refused | larmorx: cannot write 'o.dcm': o.dcm: files of ITK's GDCMImageIO are not supported yet |
| GDCM `.dicom`, 2D float | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dicom`, 2D unsigned char | signal 11 | unproved | the original: signal 11: |
| GDCM `.dicom`, 3D float | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dicom`, 3D unsigned char | signal 11 | unproved | the original: signal 11: |
| GDCM `.dicom`, 4D float | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dicom`, 4D unsigned char | writes o.dicom | refused | larmorx: cannot write 'o.dicom': o.dicom: files of ITK's GDCMImageIO are not supported yet |
| HDF5 `.hdf`, 2D float | writes o.hdf | same |  |
| HDF5 `.hdf`, 2D unsigned char | writes o.hdf | same |  |
| HDF5 `.hdf`, 3D float | writes o.hdf | same |  |
| HDF5 `.hdf`, 3D unsigned char | writes o.hdf | same |  |
| HDF5 `.hdf`, 4D float | writes o.hdf | same |  |
| HDF5 `.hdf`, 4D unsigned char | writes o.hdf | same |  |
| HDF5 `.h4`, 2D float | writes o.h4 | same |  |
| HDF5 `.h4`, 2D unsigned char | writes o.h4 | same |  |
| HDF5 `.h4`, 3D float | writes o.h4 | same |  |
| HDF5 `.h4`, 3D unsigned char | writes o.h4 | same |  |
| HDF5 `.h4`, 4D float | writes o.h4 | same |  |
| HDF5 `.h4`, 4D unsigned char | writes o.h4 | same |  |
| HDF5 `.hdf4`, 2D float | writes o.hdf4 | same |  |
| HDF5 `.hdf4`, 2D unsigned char | writes o.hdf4 | same |  |
| HDF5 `.hdf4`, 3D float | writes o.hdf4 | same |  |
| HDF5 `.hdf4`, 3D unsigned char | writes o.hdf4 | same |  |
| HDF5 `.hdf4`, 4D float | writes o.hdf4 | same |  |
| HDF5 `.hdf4`, 4D unsigned char | writes o.hdf4 | same |  |
| HDF5 `.h5`, 2D float | writes o.h5 | same |  |
| HDF5 `.h5`, 2D unsigned char | writes o.h5 | same |  |
| HDF5 `.h5`, 3D float | writes o.h5 | same |  |
| HDF5 `.h5`, 3D unsigned char | writes o.h5 | same |  |
| HDF5 `.h5`, 4D float | writes o.h5 | same |  |
| HDF5 `.h5`, 4D unsigned char | writes o.h5 | same |  |
| HDF5 `.hdf5`, 2D float | writes o.hdf5 | same |  |
| HDF5 `.hdf5`, 2D unsigned char | writes o.hdf5 | same |  |
| HDF5 `.hdf5`, 3D float | writes o.hdf5 | same |  |
| HDF5 `.hdf5`, 3D unsigned char | writes o.hdf5 | same |  |
| HDF5 `.hdf5`, 4D float | writes o.hdf5 | same |  |
| HDF5 `.hdf5`, 4D unsigned char | writes o.hdf5 | same |  |
| HDF5 `.he4`, 2D float | writes o.he4 | same |  |
| HDF5 `.he4`, 2D unsigned char | writes o.he4 | same |  |
| HDF5 `.he4`, 3D float | writes o.he4 | same |  |
| HDF5 `.he4`, 3D unsigned char | writes o.he4 | same |  |
| HDF5 `.he4`, 4D float | writes o.he4 | same |  |
| HDF5 `.he4`, 4D unsigned char | writes o.he4 | same |  |
| HDF5 `.he5`, 2D float | writes o.he5 | same |  |
| HDF5 `.he5`, 2D unsigned char | writes o.he5 | same |  |
| HDF5 `.he5`, 3D float | writes o.he5 | same |  |
| HDF5 `.he5`, 3D unsigned char | writes o.he5 | same |  |
| HDF5 `.he5`, 4D float | writes o.he5 | same |  |
| HDF5 `.he5`, 4D unsigned char | writes o.he5 | same |  |
| HDF5 `.hd5`, 2D float | writes o.hd5 | same |  |
| HDF5 `.hd5`, 2D unsigned char | writes o.hd5 | same |  |
| HDF5 `.hd5`, 3D float | writes o.hd5 | same |  |
| HDF5 `.hd5`, 3D unsigned char | writes o.hd5 | same |  |
| HDF5 `.hd5`, 4D float | writes o.hd5 | same |  |
| HDF5 `.hd5`, 4D unsigned char | writes o.hd5 | same |  |
| JPEG `.jpg`, 2D float | signal 6 | dead | itkJPEGImageIO.cxx:466: 8 bits only |
| JPEG `.jpg`, 2D unsigned char | writes o.jpg | same |  |
| JPEG `.jpg`, 3D float | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpg`, 3D unsigned char | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpg`, 4D float | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpg`, 4D unsigned char | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpeg`, 2D float | signal 6 | dead | itkJPEGImageIO.cxx:466: 8 bits only |
| JPEG `.jpeg`, 2D unsigned char | writes o.jpeg | same |  |
| JPEG `.jpeg`, 3D float | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpeg`, 3D unsigned char | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpeg`, 4D float | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpeg`, 4D unsigned char | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG2000 `.j2k`, 2D float | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.j2k`, 2D unsigned char | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.j2k`, 3D float | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.j2k`, 3D unsigned char | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.j2k`, 4D float | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.j2k`, 4D unsigned char | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 2D float | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 2D unsigned char | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 3D float | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 3D unsigned char | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 4D float | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 4D unsigned char | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jpt`, 2D float | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| JPEG2000 `.jpt`, 2D unsigned char | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| JPEG2000 `.jpt`, 3D float | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| JPEG2000 `.jpt`, 3D unsigned char | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| JPEG2000 `.jpt`, 4D float | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| JPEG2000 `.jpt`, 4D unsigned char | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| LSM `.lsm`, 2D float | signal 6 | dead | itkLSMImageIO.cxx:264: 8 or 16 bits |
| LSM `.lsm`, 2D unsigned char | writes o.lsm | same |  |
| LSM `.lsm`, 3D float | signal 6 | dead | itkLSMImageIO.cxx:264: 8 or 16 bits |
| LSM `.lsm`, 3D unsigned char | writes o.lsm | same |  |
| LSM `.lsm`, 4D float | signal 6 | dead | itkLSMImageIO.cxx:264: 8 or 16 bits |
| LSM `.lsm`, 4D unsigned char | writes o.lsm | same |  |
| MGH `.mgh`, 2D float | writes o.mgh | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgh`, 2D unsigned char | writes o.mgh | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgh`, 3D float | writes o.mgh | same |  |
| MGH `.mgh`, 3D unsigned char | writes o.mgh | same |  |
| MGH `.mgh`, 4D float | writes o.mgh | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgh`, 4D unsigned char | writes o.mgh | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgz`, 2D float | writes o.mgz | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgz`, 2D unsigned char | writes o.mgz | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgz`, 3D float | writes o.mgz | same |  |
| MGH `.mgz`, 3D unsigned char | writes o.mgz | same |  |
| MGH `.mgz`, 4D float | writes o.mgz | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgz`, 4D unsigned char | writes o.mgz | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MINC `.mnc`, 2D float | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc`, 2D unsigned char | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc`, 3D float | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc`, 3D unsigned char | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc`, 4D float | signal 11 | dead | itkMINCImageIO.cxx:958: a fourth dimension is written beyond its arrays before it is refused |
| MINC `.mnc`, 4D unsigned char | signal 6 | dead | itkMINCImageIO.cxx:958: a fourth dimension is written beyond its arrays before it is refused |
| MINC `.mnc2`, 2D float | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc2`, 2D unsigned char | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc2`, 3D float | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc2`, 3D unsigned char | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc2`, 4D float | signal 11 | dead | itkMINCImageIO.cxx:958: a fourth dimension is written beyond its arrays before it is refused |
| MINC `.mnc2`, 4D unsigned char | signal 6 | dead | itkMINCImageIO.cxx:958: a fourth dimension is written beyond its arrays before it is refused |
| MRC `.mrc`, 2D float | writes o.mrc | same |  |
| MRC `.mrc`, 2D unsigned char | writes o.mrc | same |  |
| MRC `.mrc`, 3D float | writes o.mrc | same |  |
| MRC `.mrc`, 3D unsigned char | writes o.mrc | same |  |
| MRC `.mrc`, 4D float | signal 6 | dead | itkMRCImageIO.cxx:352: up to 3D |
| MRC `.mrc`, 4D unsigned char | signal 6 | dead | itkMRCImageIO.cxx:352: up to 3D |
| MRC `.rec`, 2D float | writes o.rec | same |  |
| MRC `.rec`, 2D unsigned char | writes o.rec | same |  |
| MRC `.rec`, 3D float | writes o.rec | same |  |
| MRC `.rec`, 3D unsigned char | writes o.rec | same |  |
| MRC `.rec`, 4D float | signal 6 | dead | itkMRCImageIO.cxx:352: up to 3D |
| MRC `.rec`, 4D unsigned char | signal 6 | dead | itkMRCImageIO.cxx:352: up to 3D |
| Meta `.mha`, 2D float | writes o.mha | same |  |
| Meta `.mha`, 2D unsigned char | writes o.mha | same |  |
| Meta `.mha`, 3D float | writes o.mha | same |  |
| Meta `.mha`, 3D unsigned char | writes o.mha | same |  |
| Meta `.mha`, 4D float | writes o.mha | same |  |
| Meta `.mha`, 4D unsigned char | writes o.mha | same |  |
| Meta `.mhd`, 2D float | writes o.mhd, o.zraw | same |  |
| Meta `.mhd`, 2D unsigned char | writes o.mhd, o.zraw | same |  |
| Meta `.mhd`, 3D float | writes o.mhd, o.zraw | same |  |
| Meta `.mhd`, 3D unsigned char | writes o.mhd, o.zraw | same |  |
| Meta `.mhd`, 4D float | writes o.mhd, o.zraw | same |  |
| Meta `.mhd`, 4D unsigned char | writes o.mhd, o.zraw | same |  |
| Nifti `.nia`, 2D float | writes o.nia | same |  |
| Nifti `.nia`, 2D unsigned char | writes o.nia | same |  |
| Nifti `.nia`, 3D float | writes o.nia | same |  |
| Nifti `.nia`, 3D unsigned char | writes o.nia | same |  |
| Nifti `.nia`, 4D float | writes o.nia | same |  |
| Nifti `.nia`, 4D unsigned char | writes o.nia | same |  |
| Nifti `.nii`, 2D float | writes o.nii | same |  |
| Nifti `.nii`, 2D unsigned char | writes o.nii | same |  |
| Nifti `.nii`, 3D float | writes o.nii | same |  |
| Nifti `.nii`, 3D unsigned char | writes o.nii | same |  |
| Nifti `.nii`, 4D float | writes o.nii | same |  |
| Nifti `.nii`, 4D unsigned char | writes o.nii | same |  |
| Nifti `.nii.gz`, 2D float | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 2D unsigned char | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D float | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D unsigned char | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 4D float | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 4D unsigned char | writes o.nii.gz | same |  |
| Nifti `.hdr`, 2D float | writes o.hdr, o.img | same |  |
| Nifti `.hdr`, 2D unsigned char | writes o.hdr, o.img | same |  |
| Nifti `.hdr`, 3D float | writes o.hdr, o.img | same |  |
| Nifti `.hdr`, 3D unsigned char | writes o.hdr, o.img | same |  |
| Nifti `.hdr`, 4D float | writes o.hdr, o.img | same |  |
| Nifti `.hdr`, 4D unsigned char | writes o.hdr, o.img | same |  |
| Nifti `.img`, 2D float | writes o.hdr, o.img | same |  |
| Nifti `.img`, 2D unsigned char | writes o.hdr, o.img | same |  |
| Nifti `.img`, 3D float | writes o.hdr, o.img | same |  |
| Nifti `.img`, 3D unsigned char | writes o.hdr, o.img | same |  |
| Nifti `.img`, 4D float | writes o.hdr, o.img | same |  |
| Nifti `.img`, 4D unsigned char | writes o.hdr, o.img | same |  |
| Nifti `.img.gz`, 2D float | writes o.hdr.gz, o.img.gz | same |  |
| Nifti `.img.gz`, 2D unsigned char | writes o.hdr.gz, o.img.gz | same |  |
| Nifti `.img.gz`, 3D float | writes o.hdr.gz, o.img.gz | same |  |
| Nifti `.img.gz`, 3D unsigned char | writes o.hdr.gz, o.img.gz | same |  |
| Nifti `.img.gz`, 4D float | writes o.hdr.gz, o.img.gz | same |  |
| Nifti `.img.gz`, 4D unsigned char | writes o.hdr.gz, o.img.gz | same |  |
| Nrrd `.nrrd`, 2D float | writes o.nrrd | same |  |
| Nrrd `.nrrd`, 2D unsigned char | writes o.nrrd | same |  |
| Nrrd `.nrrd`, 3D float | writes o.nrrd | same |  |
| Nrrd `.nrrd`, 3D unsigned char | writes o.nrrd | same |  |
| Nrrd `.nrrd`, 4D float | writes o.nrrd | same |  |
| Nrrd `.nrrd`, 4D unsigned char | writes o.nrrd | same |  |
| Nrrd `.nhdr`, 2D float | writes o.nhdr, o.raw.gz | same |  |
| Nrrd `.nhdr`, 2D unsigned char | writes o.nhdr, o.raw.gz | same |  |
| Nrrd `.nhdr`, 3D float | writes o.nhdr, o.raw.gz | same |  |
| Nrrd `.nhdr`, 3D unsigned char | writes o.nhdr, o.raw.gz | same |  |
| Nrrd `.nhdr`, 4D float | writes o.nhdr, o.raw.gz | same |  |
| Nrrd `.nhdr`, 4D unsigned char | writes o.nhdr, o.raw.gz | same |  |
| PNG `.png`, 2D float | signal 6 | dead | itkPNGImageIO.cxx:544: 8 or 16 bits |
| PNG `.png`, 2D unsigned char | writes o.png | same |  |
| PNG `.png`, 3D float | signal 6 | dead | itkPNGImageIO.cxx:544: 8 or 16 bits |
| PNG `.png`, 3D unsigned char | writes o.png | same |  |
| PNG `.png`, 4D float | signal 6 | dead | itkPNGImageIO.cxx:544: 8 or 16 bits |
| PNG `.png`, 4D unsigned char | writes o.png | same |  |
| Stimulate `.spr`, 2D float | writes o.sdt, o.spr | same |  |
| Stimulate `.spr`, 2D unsigned char | writes o.sdt, o.spr | same |  |
| Stimulate `.spr`, 3D float | writes o.sdt, o.spr | same |  |
| Stimulate `.spr`, 3D unsigned char | writes o.sdt, o.spr | same |  |
| Stimulate `.spr`, 4D float | writes o.sdt, o.spr | same |  |
| Stimulate `.spr`, 4D unsigned char | writes o.sdt, o.spr | same |  |
| TIFF `.tif`, 2D float | writes o.tif | same |  |
| TIFF `.tif`, 2D unsigned char | writes o.tif | same |  |
| TIFF `.tif`, 3D float | writes o.tif | same |  |
| TIFF `.tif`, 3D unsigned char | writes o.tif | same |  |
| TIFF `.tif`, 4D float | signal 6 | dead | itkTIFFImageIO.cxx:566: 2D or 3D |
| TIFF `.tif`, 4D unsigned char | signal 6 | dead | itkTIFFImageIO.cxx:566: 2D or 3D |
| TIFF `.tiff`, 2D float | writes o.tiff | same |  |
| TIFF `.tiff`, 2D unsigned char | writes o.tiff | same |  |
| TIFF `.tiff`, 3D float | writes o.tiff | same |  |
| TIFF `.tiff`, 3D unsigned char | writes o.tiff | same |  |
| TIFF `.tiff`, 4D float | signal 6 | dead | itkTIFFImageIO.cxx:566: 2D or 3D |
| TIFF `.tiff`, 4D unsigned char | signal 6 | dead | itkTIFFImageIO.cxx:566: 2D or 3D |
| VTK `.vtk`, 2D float | writes o.vtk | same |  |
| VTK `.vtk`, 2D unsigned char | writes o.vtk | same |  |
| VTK `.vtk`, 3D float | writes o.vtk | same |  |
| VTK `.vtk`, 3D unsigned char | writes o.vtk | same |  |
| VTK `.vtk`, 4D float | signal 6 | dead | itkVTKImageIO.cxx:645: up to 3D |
| VTK `.vtk`, 4D unsigned char | signal 6 | dead | itkVTKImageIO.cxx:645: up to 3D |

### ImageMath: formats read (84 of 95 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 2D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 4D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 2D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 4D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 2D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 4D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 2D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 4D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 2D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 4D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 2D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 4D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 2D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 4D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 2D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 4D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| LSM `.lsm`, 4D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 4D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 2D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'o.mnc' (ANTs crashes here: it uses the null image) |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'o.mnc' (ANTs crashes here: it uses the null image) |
| MINC `.mnc2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'o.mnc2' (ANTs crashes here: it uses the null image) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'o.mnc2' (ANTs crashes here: it uses the null image) |
| MRC `.mrc`, 2D | writes o.nii.gz | same |  |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 2D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 2D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 4D | writes o.nii.gz | same |  |
| Meta `.mhd`, 2D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 4D | writes o.nii.gz | same |  |
| Nifti `.nia`, 2D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nia`, 4D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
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
| Nrrd `.nrrd`, 2D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 4D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 2D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 4D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| PNG `.png`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 4D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 4D | writes o.nii.gz | same |  |
| TIFF `.tif`, 2D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 2D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 2D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'k_a.jp2' (ANTs crashes here: it uses the null image) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'k_a.j2k' (ANTs crashes here: it uses the null image) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'd_mr.dcm' (ANTs crashes here: it uses the null image) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: cannot read image 'd_mr.dicom' (ANTs crashes here: it uses the null image) |
| MGH `.mgh`, 2D | writes o.nii.gz | same |  |
| MGH `.mgz`, 2D | writes o.nii.gz | same |  |
| MGH `.mgz`, 4D | writes o.nii.gz | same |  |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

## ThresholdImage

### ThresholdImage: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | ThresholdImage.cxx:548: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | ThresholdImage.cxx:548: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | ThresholdImage.cxx:548: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same |  |
| 4D tensor image | writes o.nii.gz | same |  |
| 5D scalar image | exit 1 | dead | ThresholdImage.cxx:548: its switch has 2, 3 and 4 |

### ThresholdImage: formats written (107 of 117 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D (its own pixel type) | signal 6 | dead | itkBMPImageIO.cxx:711: 8 bits only |
| BMP `.bmp`, 3D (its own pixel type) | signal 6 | dead | itkBMPImageIO.cxx:706: 2D only |
| BMP `.bmp`, 4D (its own pixel type) | signal 6 | dead | itkBMPImageIO.cxx:706: 2D only |
| BioRad `.pic`, 2D (its own pixel type) | signal 6 | dead | itkBioRadImageIO.cxx:455: 8 or 16 bits |
| BioRad `.pic`, 3D (its own pixel type) | signal 6 | dead | itkBioRadImageIO.cxx:455: 8 or 16 bits |
| BioRad `.pic`, 4D (its own pixel type) | signal 6 | dead | itkBioRadImageIO.cxx:408: 2D or 3D |
| GDCM `.dcm`, 2D (its own pixel type) | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dcm`, 3D (its own pixel type) | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dcm`, 4D (its own pixel type) | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dicom`, 2D (its own pixel type) | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dicom`, 3D (its own pixel type) | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| GDCM `.dicom`, 4D (its own pixel type) | signal 6 | dead | itkGDCMImageIO.cxx:1226: no floating point without a stored type, which no ANTs program names |
| HDF5 `.hdf`, 2D (its own pixel type) | writes o.hdf | same |  |
| HDF5 `.hdf`, 3D (its own pixel type) | writes o.hdf | same |  |
| HDF5 `.hdf`, 4D (its own pixel type) | writes o.hdf | same |  |
| HDF5 `.h4`, 2D (its own pixel type) | writes o.h4 | same |  |
| HDF5 `.h4`, 3D (its own pixel type) | writes o.h4 | same |  |
| HDF5 `.h4`, 4D (its own pixel type) | writes o.h4 | same |  |
| HDF5 `.hdf4`, 2D (its own pixel type) | writes o.hdf4 | same |  |
| HDF5 `.hdf4`, 3D (its own pixel type) | writes o.hdf4 | same |  |
| HDF5 `.hdf4`, 4D (its own pixel type) | writes o.hdf4 | same |  |
| HDF5 `.h5`, 2D (its own pixel type) | writes o.h5 | same |  |
| HDF5 `.h5`, 3D (its own pixel type) | writes o.h5 | same |  |
| HDF5 `.h5`, 4D (its own pixel type) | writes o.h5 | same |  |
| HDF5 `.hdf5`, 2D (its own pixel type) | writes o.hdf5 | same |  |
| HDF5 `.hdf5`, 3D (its own pixel type) | writes o.hdf5 | same |  |
| HDF5 `.hdf5`, 4D (its own pixel type) | writes o.hdf5 | same |  |
| HDF5 `.he4`, 2D (its own pixel type) | writes o.he4 | same |  |
| HDF5 `.he4`, 3D (its own pixel type) | writes o.he4 | same |  |
| HDF5 `.he4`, 4D (its own pixel type) | writes o.he4 | same |  |
| HDF5 `.he5`, 2D (its own pixel type) | writes o.he5 | same |  |
| HDF5 `.he5`, 3D (its own pixel type) | writes o.he5 | same |  |
| HDF5 `.he5`, 4D (its own pixel type) | writes o.he5 | same |  |
| HDF5 `.hd5`, 2D (its own pixel type) | writes o.hd5 | same |  |
| HDF5 `.hd5`, 3D (its own pixel type) | writes o.hd5 | same |  |
| HDF5 `.hd5`, 4D (its own pixel type) | writes o.hd5 | same |  |
| JPEG `.jpg`, 2D (its own pixel type) | signal 6 | dead | itkJPEGImageIO.cxx:466: 8 bits only |
| JPEG `.jpg`, 3D (its own pixel type) | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpg`, 4D (its own pixel type) | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpeg`, 2D (its own pixel type) | signal 6 | dead | itkJPEGImageIO.cxx:466: 8 bits only |
| JPEG `.jpeg`, 3D (its own pixel type) | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG `.jpeg`, 4D (its own pixel type) | signal 6 | dead | itkJPEGImageIO.cxx:461: 2D only |
| JPEG2000 `.j2k`, 2D (its own pixel type) | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.j2k`, 3D (its own pixel type) | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.j2k`, 4D (its own pixel type) | writes o.j2k | refused | larmorx: cannot write 'o.j2k': o.j2k: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 2D (its own pixel type) | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 3D (its own pixel type) | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jp2`, 4D (its own pixel type) | writes o.jp2 | refused | larmorx: cannot write 'o.jp2': o.jp2: files of ITK's JPEG2000ImageIO are not supported yet |
| JPEG2000 `.jpt`, 2D (its own pixel type) | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| JPEG2000 `.jpt`, 3D (its own pixel type) | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| JPEG2000 `.jpt`, 4D (its own pixel type) | signal 6 | dead | itkJPEG2000ImageIO.cxx:227: no writer of JPIP streams |
| LSM `.lsm`, 2D (its own pixel type) | signal 6 | dead | itkLSMImageIO.cxx:264: 8 or 16 bits |
| LSM `.lsm`, 3D (its own pixel type) | signal 6 | dead | itkLSMImageIO.cxx:264: 8 or 16 bits |
| LSM `.lsm`, 4D (its own pixel type) | signal 6 | dead | itkLSMImageIO.cxx:264: 8 or 16 bits |
| MGH `.mgh`, 2D (its own pixel type) | writes o.mgh | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgh`, 3D (its own pixel type) | writes o.mgh | same |  |
| MGH `.mgh`, 4D (its own pixel type) | writes o.mgh | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgz`, 2D (its own pixel type) | writes o.mgz | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MGH `.mgz`, 3D (its own pixel type) | writes o.mgz | same |  |
| MGH `.mgz`, 4D (its own pixel type) | writes o.mgz | memory | the file holds memory ANTs never wrote; larmorx writes zeros |
| MINC `.mnc`, 2D (its own pixel type) | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc`, 3D (its own pixel type) | writes o.mnc | refused | larmorx: cannot write 'o.mnc': o.mnc: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc`, 4D (its own pixel type) | signal 11 | dead | itkMINCImageIO.cxx:958: a fourth dimension is written beyond its arrays before it is refused |
| MINC `.mnc2`, 2D (its own pixel type) | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc2`, 3D (its own pixel type) | writes o.mnc2 | refused | larmorx: cannot write 'o.mnc2': o.mnc2: files of ITK's MINCImageIO are not supported yet |
| MINC `.mnc2`, 4D (its own pixel type) | signal 11 | dead | itkMINCImageIO.cxx:958: a fourth dimension is written beyond its arrays before it is refused |
| MRC `.mrc`, 2D (its own pixel type) | writes o.mrc | same |  |
| MRC `.mrc`, 3D (its own pixel type) | writes o.mrc | same |  |
| MRC `.mrc`, 4D (its own pixel type) | signal 6 | dead | itkMRCImageIO.cxx:352: up to 3D |
| MRC `.rec`, 2D (its own pixel type) | writes o.rec | same |  |
| MRC `.rec`, 3D (its own pixel type) | writes o.rec | same |  |
| MRC `.rec`, 4D (its own pixel type) | signal 6 | dead | itkMRCImageIO.cxx:352: up to 3D |
| Meta `.mha`, 2D (its own pixel type) | writes o.mha | same |  |
| Meta `.mha`, 3D (its own pixel type) | writes o.mha | same |  |
| Meta `.mha`, 4D (its own pixel type) | writes o.mha | same |  |
| Meta `.mhd`, 2D (its own pixel type) | writes o.mhd, o.zraw | same |  |
| Meta `.mhd`, 3D (its own pixel type) | writes o.mhd, o.zraw | same |  |
| Meta `.mhd`, 4D (its own pixel type) | writes o.mhd, o.zraw | same |  |
| Nifti `.nia`, 2D (its own pixel type) | writes o.nia | same |  |
| Nifti `.nia`, 3D (its own pixel type) | writes o.nia | same |  |
| Nifti `.nia`, 4D (its own pixel type) | writes o.nia | same |  |
| Nifti `.nii`, 2D (its own pixel type) | writes o.nii | same |  |
| Nifti `.nii`, 3D (its own pixel type) | writes o.nii | same |  |
| Nifti `.nii`, 4D (its own pixel type) | writes o.nii | same |  |
| Nifti `.nii.gz`, 2D (its own pixel type) | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D (its own pixel type) | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 4D (its own pixel type) | writes o.nii.gz | same |  |
| Nifti `.hdr`, 2D (its own pixel type) | writes o.hdr, o.img | same |  |
| Nifti `.hdr`, 3D (its own pixel type) | writes o.hdr, o.img | same |  |
| Nifti `.hdr`, 4D (its own pixel type) | writes o.hdr, o.img | same |  |
| Nifti `.img`, 2D (its own pixel type) | writes o.hdr, o.img | same |  |
| Nifti `.img`, 3D (its own pixel type) | writes o.hdr, o.img | same |  |
| Nifti `.img`, 4D (its own pixel type) | writes o.hdr, o.img | same |  |
| Nifti `.img.gz`, 2D (its own pixel type) | writes o.hdr.gz, o.img.gz | same |  |
| Nifti `.img.gz`, 3D (its own pixel type) | writes o.hdr.gz, o.img.gz | same |  |
| Nifti `.img.gz`, 4D (its own pixel type) | writes o.hdr.gz, o.img.gz | same |  |
| Nrrd `.nrrd`, 2D (its own pixel type) | writes o.nrrd | same |  |
| Nrrd `.nrrd`, 3D (its own pixel type) | writes o.nrrd | same |  |
| Nrrd `.nrrd`, 4D (its own pixel type) | writes o.nrrd | same |  |
| Nrrd `.nhdr`, 2D (its own pixel type) | writes o.nhdr, o.raw.gz | same |  |
| Nrrd `.nhdr`, 3D (its own pixel type) | writes o.nhdr, o.raw.gz | same |  |
| Nrrd `.nhdr`, 4D (its own pixel type) | writes o.nhdr, o.raw.gz | same |  |
| PNG `.png`, 2D (its own pixel type) | signal 6 | dead | itkPNGImageIO.cxx:544: 8 or 16 bits |
| PNG `.png`, 3D (its own pixel type) | signal 6 | dead | itkPNGImageIO.cxx:544: 8 or 16 bits |
| PNG `.png`, 4D (its own pixel type) | signal 6 | dead | itkPNGImageIO.cxx:544: 8 or 16 bits |
| Stimulate `.spr`, 2D (its own pixel type) | writes o.sdt, o.spr | same |  |
| Stimulate `.spr`, 3D (its own pixel type) | writes o.sdt, o.spr | same |  |
| Stimulate `.spr`, 4D (its own pixel type) | writes o.sdt, o.spr | same |  |
| TIFF `.tif`, 2D (its own pixel type) | writes o.tif | same |  |
| TIFF `.tif`, 3D (its own pixel type) | writes o.tif | same |  |
| TIFF `.tif`, 4D (its own pixel type) | signal 6 | dead | itkTIFFImageIO.cxx:566: 2D or 3D |
| TIFF `.tiff`, 2D (its own pixel type) | writes o.tiff | same |  |
| TIFF `.tiff`, 3D (its own pixel type) | writes o.tiff | same |  |
| TIFF `.tiff`, 4D (its own pixel type) | signal 6 | dead | itkTIFFImageIO.cxx:566: 2D or 3D |
| VTK `.vtk`, 2D (its own pixel type) | writes o.vtk | same |  |
| VTK `.vtk`, 3D (its own pixel type) | writes o.vtk | same |  |
| VTK `.vtk`, 4D (its own pixel type) | signal 6 | dead | itkVTKImageIO.cxx:645: up to 3D |

### ThresholdImage: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: ThresholdImage: cannot read image 'o.mnc' (ANTs crashes here) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: ThresholdImage: cannot read image 'o.mnc2' (ANTs crashes here) |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 6 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ThresholdImage: cannot read image 'k_a.jp2' (ANTs crashes here) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ThresholdImage: cannot read image 'k_a.j2k' (ANTs crashes here) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ThresholdImage: cannot read image 'd_mr.dcm' (ANTs crashes here) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ThresholdImage: cannot read image 'd_mr.dicom' (ANTs crashes here) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### ThresholdImage: options and values (10 of 10 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 () | ThresholdImage.cxx:521 | cases | 65 cases |
| argument 2 () | ThresholdImage.cxx:426 | cases | 65 cases |
| argument 3 () | ThresholdImage.cxx:460 | cases | 65 cases |
| argument 4 () | ThresholdImage.cxx:435 | cases | 65 cases |
| argument 5 (stoi) | ThresholdImage.cxx:438 | cases | 65 cases |
| argument 6 () | ThresholdImage.cxx:431 | cases | 26 cases |
| argument 7 (atof) | ThresholdImage.cxx:454 | cases | 16 cases |
| argument 1 = 2 | ThresholdImage.cxx:532 | cases | 3 cases |
| argument 1 = 3 | ThresholdImage.cxx:537 | cases | 59 cases |
| argument 1 = 4 | ThresholdImage.cxx:542 | cases | 3 cases |

### ThresholdImage: names the source compares (2 of 2 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `Otsu` | ThresholdImage.cxx:436 | cases | 22 uses |
| `Kmeans` | ThresholdImage.cxx:440 | cases | 12 uses |

## MultiplyImages

### MultiplyImages: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | writes o.nii.gz | same |  |
| 1D vector image | writes o.nii.gz | same |  |
| 1D tensor image | writes o.nii.gz | same |  |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same |  |
| 4D tensor image | writes o.nii.gz | same |  |
| 5D scalar image | exit 1 | dead | MultiplyImages.cxx:317: its switch has 2, 3 and 4 |

### MultiplyImages: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: MultiplyImages: cannot read image 'o.mnc' (ANTs crashes here) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: MultiplyImages: cannot read image 'o.mnc2' (ANTs crashes here) |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: MultiplyImages: cannot read image 'k_a.jp2' (ANTs crashes here) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: MultiplyImages: cannot read image 'k_a.j2k' (ANTs crashes here) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: MultiplyImages: cannot read image 'd_mr.dcm' (ANTs crashes here) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: MultiplyImages: cannot read image 'd_mr.dicom' (ANTs crashes here) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### MultiplyImages: options and values (5 of 5 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 () | MultiplyImages.cxx:190 | cases | 70 cases |
| argument 2 () | MultiplyImages.cxx:57 | cases | 70 cases |
| argument 3 () | MultiplyImages.cxx:58 | cases | 70 cases |
| argument 4 (SetFileName) | MultiplyImages.cxx:127 | cases | 70 cases |
| argument 1 = 1 | MultiplyImages.cxx:208 | cases | 3 cases |

## SmoothImage

### SmoothImage: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | SmoothImage.cxx:202: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | SmoothImage.cxx:202: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | SmoothImage.cxx:202: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same |  |
| 4D tensor image | writes o.nii.gz | same |  |
| 5D scalar image | exit 1 | dead | SmoothImage.cxx:202: its switch has 2, 3 and 4 |

### SmoothImage: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: SmoothImage: cannot read image 'o.mnc' (ANTs crashes here) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: SmoothImage: cannot read image 'o.mnc2' (ANTs crashes here) |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: SmoothImage: cannot read image 'k_a.jp2' (ANTs crashes here) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: SmoothImage: cannot read image 'k_a.j2k' (ANTs crashes here) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: SmoothImage: cannot read image 'd_mr.dcm' (ANTs crashes here) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: SmoothImage: cannot read image 'd_mr.dicom' (ANTs crashes here) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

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

### ResampleImage: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | ResampleImage.cxx:358: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | ResampleImage.cxx:358: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | ResampleImage.cxx:358: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same |  |
| 4D tensor image | writes o.nii.gz | same |  |
| 5D scalar image | exit 1 | dead | ResampleImage.cxx:358: its switch has 2, 3 and 4 |

### ResampleImage: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImage: cannot read image 'o.mnc' (ANTs crashes here) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImage: cannot read image 'o.mnc2' (ANTs crashes here) |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImage: cannot read image 'k_a.jp2' (ANTs crashes here) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImage: cannot read image 'k_a.j2k' (ANTs crashes here) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImage: cannot read image 'd_mr.dcm' (ANTs crashes here) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImage: cannot read image 'd_mr.dicom' (ANTs crashes here) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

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

### ResampleImageBySpacing: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 0 | dead | ResampleImageBySpacing.cxx:349: it does 2, 3 and 4 and nothing for another, with exit 0 |
| 1D vector image | exit 0 | dead | ResampleImageBySpacing.cxx:349: it does 2, 3 and 4 and nothing for another, with exit 0 |
| 1D tensor image | exit 0 | dead | ResampleImageBySpacing.cxx:349: it does 2, 3 and 4 and nothing for another, with exit 0 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same |  |
| 4D tensor image | writes o.nii.gz | same |  |
| 5D scalar image | exit 0 | dead | ResampleImageBySpacing.cxx:349: it does 2, 3 and 4 and nothing for another, with exit 0 |

### ResampleImageBySpacing: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImageBySpacing: cannot read image 'o.mnc' (ANTs crashes here) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImageBySpacing: cannot read image 'o.mnc2' (ANTs crashes here) |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImageBySpacing: cannot read image 'k_a.jp2' (ANTs crashes here) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImageBySpacing: cannot read image 'k_a.j2k' (ANTs crashes here) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImageBySpacing: cannot read image 'd_mr.dcm' (ANTs crashes here) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: ResampleImageBySpacing: cannot read image 'd_mr.dicom' (ANTs crashes here) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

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

### N4BiasFieldCorrection: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | N4BiasFieldCorrection.cxx:942: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | N4BiasFieldCorrection.cxx:942: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | N4BiasFieldCorrection.cxx:942: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same | with correctly rounded maths preloaded into the original |
| 4D tensor image | writes o.nii.gz | same | with correctly rounded maths preloaded into the original |
| 5D scalar image | exit 1 | dead | N4BiasFieldCorrection.cxx:942: its switch has 2, 3 and 4 |

### N4BiasFieldCorrection: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: N4BiasFieldCorrection: cannot read the input image (ANTs crashes here) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: N4BiasFieldCorrection: cannot read the input image (ANTs crashes here) |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: N4BiasFieldCorrection: cannot read the input image (ANTs crashes here) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: N4BiasFieldCorrection: cannot read the input image (ANTs crashes here) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: N4BiasFieldCorrection: cannot read the input image (ANTs crashes here) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: N4BiasFieldCorrection: cannot read the input image (ANTs crashes here) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### N4BiasFieldCorrection: options and values (23 of 23 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --image-dimensionality 2` | N4BiasFieldCorrection.cxx:580 | cases | 3 cases |
| `-d --image-dimensionality 3` | N4BiasFieldCorrection.cxx:580 | cases | 113 cases |
| `-d --image-dimensionality 4` | N4BiasFieldCorrection.cxx:580 | cases | 1 cases |
| `-i --input-image inputImageFilename` | N4BiasFieldCorrection.cxx:594 | cases | 118 cases |
| `-x --mask-image maskImageFilename` | N4BiasFieldCorrection.cxx:619 | cases | 9 cases |
| `-r --rescale-intensities 0` | N4BiasFieldCorrection.cxx:636 | cases | 2 cases |
| `-r --rescale-intensities 1` | N4BiasFieldCorrection.cxx:636 | cases | 1 cases |
| `-w --weight-image weightImageFilename` | N4BiasFieldCorrection.cxx:654 | cases | 41 cases |
| `-s --shrink-factor 1` | N4BiasFieldCorrection.cxx:670 | cases | 2 cases |
| `-s --shrink-factor 2` | N4BiasFieldCorrection.cxx:670 | cases | 7 cases |
| `-s --shrink-factor 3` | N4BiasFieldCorrection.cxx:670 | cases | 1 cases |
| `-s --shrink-factor 4` | N4BiasFieldCorrection.cxx:670 | cases | 50 cases |
| `-c --convergence [<numberOfIterations=50x50x50x50>,<convergenceThreshold=0.0>]` | N4BiasFieldCorrection.cxx:687 | cases | 70 cases |
| `-b --bspline-fitting [splineDistance,<splineOrder=3>]` | N4BiasFieldCorrection.cxx:708 | cases | 68 cases |
| `-b --bspline-fitting [initialMeshResolution,<splineOrder=3>]` | N4BiasFieldCorrection.cxx:708 | cases | 68 cases |
| `-t --histogram-sharpening [<FWHM=0.15>,<wienerNoise=0.01>,<numberOfHistogramBins=200>]` | N4BiasFieldCorrection.cxx:723 | cases | 3 cases |
| `-o --output correctedImage` | N4BiasFieldCorrection.cxx:736 | cases | 88 cases |
| `-o --output [correctedImage,<biasField>]` | N4BiasFieldCorrection.cxx:736 | cases | 30 cases |
| `--version` | N4BiasFieldCorrection.cxx:747 | cases | 1 cases |
| `-v --verbose 0` | N4BiasFieldCorrection.cxx:756 | cases | 1 cases |
| `-v --verbose 1` | N4BiasFieldCorrection.cxx:756 | cases | 1 cases |
| `-h` | N4BiasFieldCorrection.cxx:767 | cases | 1 cases |
| `--help` | N4BiasFieldCorrection.cxx:776 | cases | 2 cases |

## DenoiseImage

### DenoiseImage: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | DenoiseImage.cxx:670: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | DenoiseImage.cxx:670: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | DenoiseImage.cxx:670: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same | with correctly rounded maths preloaded into the original |
| 4D vector image | writes o.nii.gz | same | with correctly rounded maths preloaded into the original |
| 4D tensor image | writes o.nii.gz | same | with correctly rounded maths preloaded into the original |
| 5D scalar image | exit 1 | dead | DenoiseImage.cxx:670: its switch has 2, 3 and 4 |

### DenoiseImage: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: larmorx: DenoiseImage: cannot read the input image (ANTs crashes here) |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: larmorx: DenoiseImage: cannot read the input image (ANTs crashes here) |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: larmorx: DenoiseImage: cannot read the input image (ANTs crashes here) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: larmorx: DenoiseImage: cannot read the input image (ANTs crashes here) |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: larmorx: DenoiseImage: cannot read the input image (ANTs crashes here) |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: larmorx: DenoiseImage: cannot read the input image (ANTs crashes here) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### DenoiseImage: options and values (21 of 21 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --image-dimensionality 2` | DenoiseImage.cxx:383 | cases | 4 cases |
| `-d --image-dimensionality 3` | DenoiseImage.cxx:383 | cases | 32 cases |
| `-d --image-dimensionality 4` | DenoiseImage.cxx:383 | cases | 2 cases |
| `-i --input-image inputImageFilename` | DenoiseImage.cxx:394 | cases | 66 cases |
| `-n --noise-model Rician` | DenoiseImage.cxx:405 | cases | 50 cases |
| `-n --noise-model Gaussian` | DenoiseImage.cxx:405 | cases | 2 cases |
| `-x --mask-image maskImageFilename` | DenoiseImage.cxx:417 | cases | 9 cases |
| `-s --shrink-factor 1` | DenoiseImage.cxx:431 | cases | 26 cases |
| `-s --shrink-factor 2` | DenoiseImage.cxx:431 | cases | 5 cases |
| `-s --shrink-factor 3` | DenoiseImage.cxx:431 | cases | 1 cases |
| `-p --patch-radius 1` | DenoiseImage.cxx:442 | cases | 1 cases |
| `-p --patch-radius 1x1x1` | DenoiseImage.cxx:442 | cases | 5 cases |
| `-r --search-radius 2` | DenoiseImage.cxx:454 | cases | 1 cases |
| `-r --search-radius 2x2x2` | DenoiseImage.cxx:454 | cases | 6 cases |
| `-o --output correctedImage` | DenoiseImage.cxx:469 | cases | 47 cases |
| `-o --output [correctedImage,<noiseImage>]` | DenoiseImage.cxx:469 | cases | 18 cases |
| `--version` | DenoiseImage.cxx:480 | cases | 1 cases |
| `-v --verbose 0` | DenoiseImage.cxx:489 | cases | 1 cases |
| `-v --verbose 1` | DenoiseImage.cxx:489 | cases | 1 cases |
| `-h` | DenoiseImage.cxx:500 | cases | 1 cases |
| `--help` | DenoiseImage.cxx:509 | cases | 2 cases |

### DenoiseImage: names the source compares (2 of 2 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `rician` | DenoiseImage.cxx:166 | cases | 50 uses |
| `gaussian` | DenoiseImage.cxx:170 | cases | 2 uses |

## Atropos

### Atropos: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | Atropos.cxx:1727: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | Atropos.cxx:1727: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | Atropos.cxx:1727: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | writes o.nii.gz | same |  |
| 2D tensor image | writes o.nii.gz | same |  |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | writes o.nii.gz | same |  |
| 3D tensor image | writes o.nii.gz | same |  |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | writes o.nii.gz | same |  |
| 4D tensor image | writes o.nii.gz | same |  |
| 5D scalar image | exit 1 | dead | Atropos.cxx:1727: its switch has 2, 3 and 4 |

### Atropos: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: Input intensity image could not be read. |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: Input intensity image could not be read. |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | exit 1 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: Input intensity image could not be read. |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: Input intensity image could not be read. |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: Input intensity image could not be read. |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: Input intensity image could not be read. |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### Atropos: options and values (45 of 45 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --image-dimensionality 2` | Atropos.cxx:1201 | cases | 1 cases |
| `-d --image-dimensionality 3` | Atropos.cxx:1201 | cases | 102 cases |
| `-d --image-dimensionality 4` | Atropos.cxx:1201 | cases | 1 cases |
| `-a --intensity-image [intensityImage,<adaptiveSmoothingWeight>]` | Atropos.cxx:1226 | cases | 1 cases |
| `-b --bspline [<numberOfLevels=6>,<initialMeshResolution=1x1x...>,<splineOrder=3>]` | Atropos.cxx:1240 | cases | 3 cases |
| `-i --initialization Random[numberOfClasses]` | Atropos.cxx:1266 | cases | 3 cases |
| `-i --initialization Otsu[numberOfTissueClasses]` | Atropos.cxx:1266 | cases | 2 cases |
| `-i --initialization KMeans[numberOfTissueClasses,<clusterCenters(in ascending order and for first intensity image only)>]` | Atropos.cxx:1266 | cases | 72 cases |
| `-i --initialization PriorProbabilityImages[numberOfTissueClasses,fileSeriesFormat(index=1 to numberOfClasses) or vectorImage,priorWeighting,<priorProbabilityThreshold>]` | Atropos.cxx:1266 | cases | 22 cases |
| `-i --initialization PriorLabelImage[numberOfTissueClasses,labelImage,priorWeighting]` | Atropos.cxx:1266 | cases | 5 cases |
| `-s --partial-volume-label-set label1xlabel2` | Atropos.cxx:1297 | cases | 15 cases |
| `-s --partial-volume-label-set label1xlabel2xlabel3` | Atropos.cxx:1297 | cases | 15 cases |
| `--use-partial-volume-likelihoods 1` | Atropos.cxx:1314 | cases | 3 cases |
| `--use-partial-volume-likelihoods 0` | Atropos.cxx:1314 | cases | 1 cases |
| `--use-partial-volume-likelihoods true` | Atropos.cxx:1314 | cases | 1 cases |
| `--use-partial-volume-likelihoods false` | Atropos.cxx:1314 | cases | 1 cases |
| `-p --posterior-formulation Socrates[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]` | Atropos.cxx:1344 | cases | 13 cases |
| `-p --posterior-formulation Plato[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]` | Atropos.cxx:1344 | cases | 1 cases |
| `-p --posterior-formulation Aristotle[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]` | Atropos.cxx:1344 | cases | 1 cases |
| `-p --posterior-formulation Sigmoid[<useMixtureModelProportions=1>,<initialAnnealingTemperature=1>,<annealingRate=1>,<minimumTemperature=0.1>]]` | Atropos.cxx:1344 | cases | 1 cases |
| `-x --mask-image maskImageFilename` | Atropos.cxx:1369 | cases | 105 cases |
| `-c --convergence numberOfIterations` | Atropos.cxx:1385 | cases | 1 cases |
| `-c --convergence [<numberOfIterations=5>,<convergenceThreshold=0.001>]` | Atropos.cxx:1385 | cases | 88 cases |
| `-k --likelihood-model Gaussian` | Atropos.cxx:1404 | cases | 11 cases |
| `-k --likelihood-model HistogramParzenWindows[<sigma=1.0>,<numberOfBins=32>]` | Atropos.cxx:1404 | cases | 2 cases |
| `-k --likelihood-model ManifoldParzenWindows[<pointSetSigma=1.0>,<evaluationKNeighborhood=50>,<CovarianceKNeighborhood=0>,<kernelSigma=0>]` | Atropos.cxx:1404 | cases | 3 cases |
| `-k --likelihood-model JointShapeAndOrientationProbability[<shapeSigma=1.0>,<numberOfShapeBins=64>, <orientationSigma=1.0>, <numberOfOrientationBins=32>]` | Atropos.cxx:1404 | cases | 1 cases |
| `-k --likelihood-model LogEuclideanGaussian` | Atropos.cxx:1404 | cases | 2 cases |
| `-m --mrf [<smoothingFactor=0.3>,<radius=1x1x...>]` | Atropos.cxx:1431 | cases | 25 cases |
| `-m --mrf [<mrfCoefficientImage>,<radius=1x1x...>]` | Atropos.cxx:1431 | cases | 25 cases |
| `-g --icm [<useAsynchronousUpdate=1>,<maximumNumberOfICMIterations=1>,<icmCodeImage=''>]` | Atropos.cxx:1451 | cases | 3 cases |
| `-r --use-random-seed 0` | Atropos.cxx:1463 | cases | 78 cases |
| `-r --use-random-seed 1` | Atropos.cxx:1463 | cases | 2 cases |
| `-o --output [classifiedImage,<posteriorProbabilityImageFileNameFormat>]` | Atropos.cxx:1479 | cases | 84 cases |
| `-u --minimize-memory-usage 0` | Atropos.cxx:1495 | cases | 1 cases |
| `-u --minimize-memory-usage 1` | Atropos.cxx:1495 | cases | 1 cases |
| `-w --winsorize-outliers BoxPlot[<lowerPercentile=0.25>,<upperPercentile=0.75>,<whiskerLength=1.5>]` | Atropos.cxx:1510 | cases | 3 cases |
| `-w --winsorize-outliers GrubbsRosner[<significanceLevel=0.05>,<winsorizingLevel=0.10>]` | Atropos.cxx:1510 | cases | 3 cases |
| `-e --use-euclidean-distance 0` | Atropos.cxx:1529 | cases | 6 cases |
| `-e --use-euclidean-distance 1` | Atropos.cxx:1529 | cases | 2 cases |
| `-l --label-propagation whichLabel[lambda=0.0,<boundaryProbability=1.0>]` | Atropos.cxx:1549 | cases | 2 cases |
| `-v --verbose 0` | Atropos.cxx:1560 | cases | 1 cases |
| `-v --verbose 1` | Atropos.cxx:1560 | cases | 26 cases |
| `-h` | Atropos.cxx:1571 | cases | 1 cases |
| `--help` | Atropos.cxx:1580 | cases | 1 cases |

## antsAI

### antsAI: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | antsAI.cxx:1886: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | antsAI.cxx:1886: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | antsAI.cxx:1886: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.mat | same |  |
| 2D vector image | writes o.mat | same |  |
| 2D tensor image | writes o.mat | same |  |
| 3D scalar image | writes o.mat | same |  |
| 3D vector image | writes o.mat | same |  |
| 3D tensor image | writes o.mat | same |  |
| 4D scalar image | exit 1 | dead | antsAI.cxx:1886: its switch has 2, 3 and 4 |
| 4D vector image | exit 1 | dead | antsAI.cxx:1886: its switch has 2, 3 and 4 |
| 4D tensor image | exit 1 | dead | antsAI.cxx:1886: its switch has 2, 3 and 4 |
| 5D scalar image | exit 1 | dead | antsAI.cxx:1886: its switch has 2, 3 and 4 |

### antsAI: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.mat | same |  |
| BioRad `.pic`, 3D | writes o.mat | same |  |
| HDF5 `.hdf`, 3D | writes o.mat | same |  |
| HDF5 `.h4`, 3D | writes o.mat | same |  |
| HDF5 `.hdf4`, 3D | writes o.mat | same |  |
| HDF5 `.h5`, 3D | writes o.mat | same |  |
| HDF5 `.hdf5`, 3D | writes o.mat | same |  |
| HDF5 `.he4`, 3D | writes o.mat | same |  |
| HDF5 `.he5`, 3D | writes o.mat | same |  |
| HDF5 `.hd5`, 3D | writes o.mat | same |  |
| JPEG `.jpg`, 2D | writes o.mat | same |  |
| JPEG `.jpeg`, 2D | writes o.mat | same |  |
| LSM `.lsm`, 3D | writes o.mat | same |  |
| MGH `.mgh`, 3D | writes o.mat | same |  |
| MGH `.mgz`, 3D | writes o.mat | same |  |
| MINC `.mnc`, 3D | writes o.mat | fails | exit 1: larmorx: antsAI: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| MINC `.mnc2`, 3D | writes o.mat | fails | exit 1: larmorx: antsAI: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| MRC `.mrc`, 3D | writes o.mat | same |  |
| MRC `.rec`, 3D | writes o.mat | same |  |
| Meta `.mha`, 3D | writes o.mat | same |  |
| Meta `.mhd`, 3D | writes o.mat | same |  |
| Nifti `.nia`, 3D | signal 6 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.mat | same |  |
| Nifti `.nii.gz`, 3D | writes o.mat | same |  |
| Nifti `.hdr`, 3D | writes o.mat | same |  |
| Nifti `.img`, 3D | writes o.mat | same |  |
| Nifti `.img.gz`, 3D | writes o.mat | same |  |
| Nrrd `.nrrd`, 3D | writes o.mat | same |  |
| Nrrd `.nhdr`, 3D | writes o.mat | same |  |
| PNG `.png`, 2D | writes o.mat | same |  |
| Stimulate `.spr`, 3D | writes o.mat | same |  |
| TIFF `.tif`, 3D | writes o.mat | same | with correctly rounded maths preloaded into the original |
| TIFF `.tiff`, 3D | writes o.mat | same | with correctly rounded maths preloaded into the original |
| VTK `.vtk`, 3D | writes o.mat | same |  |
| JPEG2000 `.jp2`, 2D | writes o.mat | fails | exit 1: larmorx: antsAI: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| JPEG2000 `.j2k`, 2D | writes o.mat | fails | exit 1: larmorx: antsAI: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| GDCM `.dcm`, 2D | writes o.mat | fails | exit 1: larmorx: antsAI: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| GDCM `.dicom`, 2D | writes o.mat | fails | exit 1: larmorx: antsAI: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### antsAI: options and values (26 of 26 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --dimensionality 2` | antsAI.cxx:1564 | cases | 18 cases |
| `-d --dimensionality 3` | antsAI.cxx:1564 | cases | 104 cases |
| `-m --metric Mattes[fixedImage,movingImage,<numberOfBins=32>,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>]` | antsAI.cxx:1577 | cases | 110 cases |
| `-m --metric GC[fixedImage,movingImage,<radius=NA>,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>]` | antsAI.cxx:1577 | cases | 6 cases |
| `-m --metric MI[fixedImage,movingImage,<numberOfBins=32>,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>]` | antsAI.cxx:1577 | cases | 4 cases |
| `-t --transform Rigid[gradientStep]` | antsAI.cxx:1602 | cases | 76 cases |
| `-t --transform Affine[gradientStep]` | antsAI.cxx:1602 | cases | 24 cases |
| `-t --transform Similarity[gradientStep]` | antsAI.cxx:1602 | cases | 6 cases |
| `-t --transform AlignGeometricCenters` | antsAI.cxx:1602 | cases | 10 cases |
| `-t --transform AlignCentersOfMass` | antsAI.cxx:1602 | cases | 5 cases |
| `-p --align-principal-axes` | antsAI.cxx:1618 | cases | 14 cases |
| `-b --align-blobs numberOfBlobsToExtract` | antsAI.cxx:1629 | cases | 30 cases |
| `-b --align-blobs [numberOfBlobsToExtract,<numberOfBlobsToMatch=numberOfBlobsToExtract>]` | antsAI.cxx:1629 | cases | 5 cases |
| `-s --search-factor searchFactor` | antsAI.cxx:1642 | cases | 1 cases |
| `-s --search-factor [searchFactor=20,<arcFraction=1.0>]` | antsAI.cxx:1642 | cases | 58 cases |
| `-g --translation-search-grid [stepSize=25, AxBxC=0x0x0]` | antsAI.cxx:1656 | cases | 12 cases |
| `-c --convergence numberOfIterations` | antsAI.cxx:1667 | cases | 10 cases |
| `-c --convergence [numberOfIterations,<convergenceThreshold=1e-6>,<convergenceWindowSize=10>]` | antsAI.cxx:1667 | cases | 56 cases |
| `-x --masks fixedImageMask` | antsAI.cxx:1678 | cases | 14 cases |
| `-x --masks [fixedImageMask,movingImageMask]` | antsAI.cxx:1678 | cases | 2 cases |
| `-o --output outputFileName` | antsAI.cxx:1690 | cases | 117 cases |
| `--random-seed seedValue` | antsAI.cxx:1705 | cases | 2 cases |
| `-v --verbose 0` | antsAI.cxx:1715 | cases | 1 cases |
| `-v --verbose 1` | antsAI.cxx:1715 | cases | 117 cases |
| `-h` | antsAI.cxx:1726 | cases | 2 cases |
| `--help` | antsAI.cxx:1735 | cases | 2 cases |

### antsAI: names the source compares (11 of 11 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `none` | antsAI.cxx:678 | cases | 7 uses |
| `regular` | antsAI.cxx:682 | cases | 87 uses |
| `random` | antsAI.cxx:686 | cases | 5 uses |
| `affine` | antsAI.cxx:816 | cases | 26 uses |
| `rigid` | antsAI.cxx:821 | cases | 82 uses |
| `similarity` | antsAI.cxx:826 | cases | 6 uses |
| `aligngeometriccenters` | antsAI.cxx:831 | cases | 10 uses |
| `aligncentersofmass` | antsAI.cxx:832 | cases | 5 uses |
| `mattes` | antsAI.cxx:1172 | cases | 110 uses |
| `mi` | antsAI.cxx:1188 | cases | 4 uses |
| `gc` | antsAI.cxx:1205 | cases | 6 uses |

## antsAffineInitializer

### antsAffineInitializer: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | signal 6 | dead | antsAffineInitializer.cxx:616: any other dimension is done as 2: a line of voxels is too thin for its filters |
| 1D vector image | signal 6 | dead | antsAffineInitializer.cxx:616: any other dimension is done as 2: a line of voxels is too thin for its filters |
| 1D tensor image | signal 6 | dead | antsAffineInitializer.cxx:616: any other dimension is done as 2: a line of voxels is too thin for its filters |
| 2D scalar image | writes o.mat | same |  |
| 2D vector image | writes o.mat | same |  |
| 2D tensor image | writes o.mat | same |  |
| 3D scalar image | writes o.mat | same |  |
| 3D vector image | writes o.mat | same |  |
| 3D tensor image | writes o.mat | same |  |
| 4D scalar image | writes o.mat | same |  |
| 4D vector image | writes o.mat | same |  |
| 4D tensor image | writes o.mat | same |  |
| 5D scalar image | writes o.mat | same |  |

### antsAffineInitializer: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.mat | same |  |
| BioRad `.pic`, 3D | writes o.mat | same |  |
| HDF5 `.hdf`, 3D | writes o.mat | same |  |
| HDF5 `.h4`, 3D | writes o.mat | same |  |
| HDF5 `.hdf4`, 3D | writes o.mat | same |  |
| HDF5 `.h5`, 3D | writes o.mat | same |  |
| HDF5 `.hdf5`, 3D | writes o.mat | same |  |
| HDF5 `.he4`, 3D | writes o.mat | same |  |
| HDF5 `.he5`, 3D | writes o.mat | same |  |
| HDF5 `.hd5`, 3D | writes o.mat | same |  |
| JPEG `.jpg`, 2D | writes o.mat | same |  |
| JPEG `.jpeg`, 2D | writes o.mat | same |  |
| LSM `.lsm`, 3D | writes o.mat | same |  |
| MGH `.mgh`, 3D | writes o.mat | same |  |
| MGH `.mgz`, 3D | writes o.mat | same |  |
| MINC `.mnc`, 3D | writes o.mat | fails | exit 1: larmorx: antsAffineInitializer: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| MINC `.mnc2`, 3D | writes o.mat | fails | exit 1: larmorx: antsAffineInitializer: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| MRC `.mrc`, 3D | writes o.mat | same |  |
| MRC `.rec`, 3D | writes o.mat | same |  |
| Meta `.mha`, 3D | writes o.mat | same |  |
| Meta `.mhd`, 3D | writes o.mat | same |  |
| Nifti `.nia`, 3D | signal 6 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.mat | same |  |
| Nifti `.nii.gz`, 3D | writes o.mat | same |  |
| Nifti `.hdr`, 3D | writes o.mat | same |  |
| Nifti `.img`, 3D | writes o.mat | same |  |
| Nifti `.img.gz`, 3D | writes o.mat | same |  |
| Nrrd `.nrrd`, 3D | writes o.mat | same |  |
| Nrrd `.nhdr`, 3D | writes o.mat | same |  |
| PNG `.png`, 2D | writes o.mat | same |  |
| Stimulate `.spr`, 3D | writes o.mat | same |  |
| TIFF `.tif`, 3D | writes o.mat | same |  |
| TIFF `.tiff`, 3D | writes o.mat | same |  |
| VTK `.vtk`, 3D | writes o.mat | same |  |
| JPEG2000 `.jp2`, 2D | writes o.mat | fails | exit 1: larmorx: antsAffineInitializer: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| JPEG2000 `.j2k`, 2D | writes o.mat | fails | exit 1: larmorx: antsAffineInitializer: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| GDCM `.dcm`, 2D | writes o.mat | fails | exit 1: larmorx: antsAffineInitializer: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| GDCM `.dicom`, 2D | writes o.mat | fails | exit 1: larmorx: antsAffineInitializer: ANTs aborts here (an uncaught exception); larmorx stops with exit 1 |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### antsAffineInitializer: options and values (4 of 4 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| argument 1 (stoi) | antsAffineInitializer.cxx:612 | cases | 59 cases |
| argument 1 = 2 | antsAffineInitializer.cxx:614 | cases | 2 cases |
| argument 1 = 3 | antsAffineInitializer.cxx:618 | cases | 50 cases |
| argument 1 = 4 | antsAffineInitializer.cxx:622 | cases | 2 cases |

## antsApplyTransforms

### antsApplyTransforms: dimensions and image kinds (29 of 31 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | antsApplyTransforms.cxx:1609: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | antsApplyTransforms.cxx:1609: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | antsApplyTransforms.cxx:1609: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz | same |  |
| 2D vector image | exit 1 | dead | antsApplyTransforms.cxx:373: without -e an image must be scalar; with its own -e it has a row of its own |
| 2D tensor image | exit 1 | dead | antsApplyTransforms.cxx:373: without -e an image must be scalar; with its own -e it has a row of its own |
| 3D scalar image | writes o.nii.gz | same |  |
| 3D vector image | exit 1 | dead | antsApplyTransforms.cxx:373: without -e an image must be scalar; with its own -e it has a row of its own |
| 3D tensor image | exit 1 | dead | antsApplyTransforms.cxx:373: without -e an image must be scalar; with its own -e it has a row of its own |
| 4D scalar image | writes o.nii.gz | same |  |
| 4D vector image | exit 1 | dead | antsApplyTransforms.cxx:373: without -e an image must be scalar; with its own -e it has a row of its own |
| 4D tensor image | exit 1 | dead | antsApplyTransforms.cxx:373: without -e an image must be scalar; with its own -e it has a row of its own |
| 5D scalar image | exit 1 | dead | antsApplyTransforms.cxx:1609: its switch has 2, 3 and 4 |
| -e 0 (scalar), -d 2 | writes o.nii.gz | same |  |
| -e 0 (scalar), -d 3 | writes o.nii.gz | same |  |
| -e 0 (scalar), -d 4 | writes o.nii.gz | same |  |
| -e 1 (vector), -d 2 | writes o.nii.gz | same |  |
| -e 1 (vector), -d 3 | writes o.nii.gz | same |  |
| -e 1 (vector), -d 4 | writes o.nii.gz | same |  |
| -e 2 (tensor), -d 2 | exit 1 | dead | antsApplyTransforms.cxx:1469: said under -v 1 alone |
| -e 2 (tensor), -d 3 | writes o.nii.gz | same | with correctly rounded maths preloaded into the original |
| -e 2 (tensor), -d 4 | exit 0 | dead | antsApplyTransforms.cxx:1556: said under -v 1 alone |
| -e 3 (time series), -d 2 | writes o.nii.gz | same |  |
| -e 3 (time series), -d 3 | writes o.nii.gz | same |  |
| -e 3 (time series), -d 4 | exit 0 | dead | antsApplyTransforms.cxx:1563: said under -v 1 alone |
| -e 4 (multichannel), -d 2 | writes o.nii.gz | same |  |
| -e 4 (multichannel), -d 3 | writes o.nii.gz | same |  |
| -e 4 (multichannel), -d 4 | writes o.nii.gz | same |  |
| -e 5 (five-dimensional), -d 2 | signal 6 | unproved | the original: signal 6: malloc_consolidate(): invalid chunk size |
| -e 5 (five-dimensional), -d 3 | writes o.nii.gz | same |  |
| -e 5 (five-dimensional), -d 4 | signal 11 | unproved | the original: signal 11: |

### antsApplyTransforms: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz | fails | exit 1: file o.mnc is not recognized as a supported image format . |
| MINC `.mnc2`, 3D | writes o.nii.gz | fails | exit 1: file o.mnc2 is not recognized as a supported image format . |
| MRC `.mrc`, 3D | writes o.nii.gz | same |  |
| MRC `.rec`, 3D | writes o.nii.gz | same |  |
| Meta `.mha`, 3D | writes o.nii.gz | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz | same |  |
| Nifti `.img`, 3D | writes o.nii.gz | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz | same |  |
| PNG `.png`, 2D | writes o.nii.gz | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz | fails | exit 1: file k_a.jp2 is not recognized as a supported image format . |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz | fails | exit 1: file k_a.j2k is not recognized as a supported image format . |
| GDCM `.dcm`, 2D | writes o.nii.gz | fails | exit 1: file d_mr.dcm is not recognized as a supported image format . |
| GDCM `.dicom`, 2D | writes o.nii.gz | fails | exit 1: file d_mr.dicom is not recognized as a supported image format . |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### antsApplyTransforms: options and values (51 of 51 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-d --dimensionality 2` | antsApplyTransforms.cxx:1023 | cases | 70 cases |
| `-d --dimensionality 3` | antsApplyTransforms.cxx:1023 | cases | 596 cases |
| `-d --dimensionality 4` | antsApplyTransforms.cxx:1023 | cases | 45 cases |
| `-e --input-image-type 0` | antsApplyTransforms.cxx:1041 | cases | 1 cases |
| `-e --input-image-type 1` | antsApplyTransforms.cxx:1041 | cases | 11 cases |
| `-e --input-image-type 2` | antsApplyTransforms.cxx:1041 | cases | 8 cases |
| `-e --input-image-type 3` | antsApplyTransforms.cxx:1041 | cases | 20 cases |
| `-e --input-image-type 4` | antsApplyTransforms.cxx:1041 | cases | 9 cases |
| `-e --input-image-type 5` | antsApplyTransforms.cxx:1041 | cases | 3 cases |
| `-e --input-image-type 6` | antsApplyTransforms.cxx:1041 | cases | 8 cases |
| `-e --input-image-type scalar` | antsApplyTransforms.cxx:1041 | cases | 68 cases |
| `-e --input-image-type vector` | antsApplyTransforms.cxx:1041 | cases | 68 cases |
| `-e --input-image-type tensor` | antsApplyTransforms.cxx:1041 | cases | 68 cases |
| `-e --input-image-type time-series` | antsApplyTransforms.cxx:1041 | cases | 68 cases |
| `-e --input-image-type multichannel` | antsApplyTransforms.cxx:1041 | cases | 68 cases |
| `-e --input-image-type five-dimensional` | antsApplyTransforms.cxx:1041 | cases | 68 cases |
| `-e --input-image-type physical-vector` | antsApplyTransforms.cxx:1041 | cases | 68 cases |
| `--time-index <timeIndex>` | antsApplyTransforms.cxx:1056 | cases | 3 cases |
| `-i --input inputFileName` | antsApplyTransforms.cxx:1068 | cases | 854 cases |
| `-r --reference-image imageFileName` | antsApplyTransforms.cxx:1081 | cases | 872 cases |
| `-o --output warpedOutputFileName` | antsApplyTransforms.cxx:1101 | cases | 969 cases |
| `-o --output DisplacementField[compositeDFFileName]` | antsApplyTransforms.cxx:1101 | cases | 15 cases |
| `-o --output CompositeTransform[compositeTransformFileName]` | antsApplyTransforms.cxx:1101 | cases | 57 cases |
| `-o --output Linear[collapsedAffine.mat, invert=0]` | antsApplyTransforms.cxx:1101 | cases | 47 cases |
| `-o --output [collapsedDisplacementField,1]` | antsApplyTransforms.cxx:1101 | cases | 124 cases |
| `-n --interpolation Linear` | antsApplyTransforms.cxx:1121 | cases | 147 cases |
| `-n --interpolation NearestNeighbor` | antsApplyTransforms.cxx:1121 | cases | 89 cases |
| `-n --interpolation MultiLabel[<sigma=imageSpacing>,<alpha=4.0>]` | antsApplyTransforms.cxx:1121 | cases | 5 cases |
| `-n --interpolation Gaussian[<sigma=imageSpacing>,<alpha=1.0>]` | antsApplyTransforms.cxx:1121 | cases | 6 cases |
| `-n --interpolation BSpline[<order=3>]` | antsApplyTransforms.cxx:1121 | cases | 14 cases |
| `-n --interpolation CosineWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 4 cases |
| `-n --interpolation WelchWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 4 cases |
| `-n --interpolation HammingWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 4 cases |
| `-n --interpolation LanczosWindowedSinc` | antsApplyTransforms.cxx:1121 | cases | 130 cases |
| `-n --interpolation GenericLabel[<interpolator=Linear>]` | antsApplyTransforms.cxx:1121 | cases | 1 cases |
| `-u --output-data-type char` | antsApplyTransforms.cxx:1148 | cases | 10 cases |
| `-u --output-data-type uchar` | antsApplyTransforms.cxx:1148 | cases | 35 cases |
| `-u --output-data-type short` | antsApplyTransforms.cxx:1148 | cases | 17 cases |
| `-u --output-data-type int` | antsApplyTransforms.cxx:1148 | cases | 32 cases |
| `-u --output-data-type float` | antsApplyTransforms.cxx:1148 | cases | 3 cases |
| `-u --output-data-type double` | antsApplyTransforms.cxx:1148 | cases | 9 cases |
| `-u --output-data-type default` | antsApplyTransforms.cxx:1148 | cases | 2 cases |
| `-t --transform transformFileName` | antsApplyTransforms.cxx:1180 | cases | 728 cases |
| `-t --transform [transformFileName,useInverse]` | antsApplyTransforms.cxx:1180 | cases | 398 cases |
| `-f --default-value value` | antsApplyTransforms.cxx:1196 | cases | 454 cases |
| `-z --static-cast-for-R value` | antsApplyTransforms.cxx:1206 | cases | 1 cases |
| `--float` | antsApplyTransforms.cxx:1218 | cases | 584 cases |
| `-v --verbose 0` | antsApplyTransforms.cxx:1228 | cases | 1 cases |
| `-v --verbose 1` | antsApplyTransforms.cxx:1228 | cases | 241 cases |
| `-h` | antsApplyTransforms.cxx:1239 | cases | 1 cases |
| `--help` | antsApplyTransforms.cxx:1248 | cases | 1 cases |

### antsApplyTransforms: names the source compares (36 of 36 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `linear` | antsApplyTransforms.cxx:419 | cases | 201 uses |
| `compositetransform` | antsApplyTransforms.cxx:440 | cases | 57 uses |
| `gaussian` | antsApplyTransforms.cxx:581 | cases | 148 uses |
| `multilabel` | antsApplyTransforms.cxx:581 | cases | 144 uses |
| `displacementfield` | antsApplyTransforms.cxx:700 | cases | 15 uses |
| `.h5` | antsApplyTransforms.cxx:721 | cases | 229 uses |
| `.hdf5` | antsApplyTransforms.cxx:722 | cases | 2 uses |
| `.xfm` | antsApplyTransforms.cxx:723 | dead | antsApplyTransforms.cxx:723: it goes to a transform writer, and ITK's build has none for MINC's files |
| `scalar` | antsApplyTransforms.cxx:1414 | cases | 62 uses |
| `0` | antsApplyTransforms.cxx:1414 | cases | 683 uses |
| `vector` | antsApplyTransforms.cxx:1418 | cases | 2 uses |
| `1` | antsApplyTransforms.cxx:1418 | cases | 1148 uses |
| `tensor` | antsApplyTransforms.cxx:1422 | cases | 1 uses |
| `2` | antsApplyTransforms.cxx:1422 | cases | 102 uses |
| `time-series` | antsApplyTransforms.cxx:1426 | cases | 3 uses |
| `3` | antsApplyTransforms.cxx:1426 | cases | 618 uses |
| `multichannel` | antsApplyTransforms.cxx:1430 | cases | 1 uses |
| `4` | antsApplyTransforms.cxx:1430 | cases | 149 uses |
| `five-dimensional` | antsApplyTransforms.cxx:1434 | cases | 1 uses |
| `5` | antsApplyTransforms.cxx:1434 | cases | 7 uses |
| `physical-vector` | antsApplyTransforms.cxx:1438 | cases | 1 uses |
| `6` | antsApplyTransforms.cxx:1438 | cases | 8 uses |
| `char` | antsApplyTransforms.cxx:1477 | cases | 10 uses |
| `uchar` | antsApplyTransforms.cxx:1479 | cases | 35 uses |
| `short` | antsApplyTransforms.cxx:1481 | cases | 17 uses |
| `int` | antsApplyTransforms.cxx:1483 | cases | 32 uses |
| `float` | antsApplyTransforms.cxx:1485 | cases | 591 uses |
| `double` | antsApplyTransforms.cxx:1487 | cases | 9 uses |
| `nearestneighbor` | make_interpolator_snip.tmpl:24 | cases | 89 uses |
| `bspline` | make_interpolator_snip.tmpl:30 | cases | 64 uses |
| `cosinewindowedsinc` | make_interpolator_snip.tmpl:77 | cases | 4 uses |
| `hammingwindowedsinc` | make_interpolator_snip.tmpl:84 | cases | 4 uses |
| `lanczoswindowedsinc` | make_interpolator_snip.tmpl:91 | cases | 130 uses |
| `blackmanwindowedsinc` | make_interpolator_snip.tmpl:98 | cases | 4 uses |
| `welchwindowedsinc` | make_interpolator_snip.tmpl:105 | cases | 4 uses |
| `genericlabel` | make_interpolator_snip.tmpl:112 | cases | 12 uses |

## antsRegistration

### antsRegistration: dimensions and image kinds (13 of 13 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| 1D scalar image | exit 1 | dead | antsRegistration.cxx:764: its switch has 2, 3 and 4 |
| 1D vector image | exit 1 | dead | antsRegistration.cxx:764: its switch has 2, 3 and 4 |
| 1D tensor image | exit 1 | dead | antsRegistration.cxx:764: its switch has 2, 3 and 4 |
| 2D scalar image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 2D vector image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 2D tensor image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 3D scalar image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 3D vector image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 3D tensor image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 4D scalar image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 4D vector image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 4D tensor image | writes o.nii.gz, o0GenericAffine.mat | same |  |
| 5D scalar image | exit 1 | dead | antsRegistration.cxx:764: its switch has 2, 3 and 4 |

### antsRegistration: formats read (32 of 41 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| BMP `.bmp`, 2D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| BioRad `.pic`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.hdf`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.h4`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.hdf4`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.h5`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.hdf5`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.he4`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.he5`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| HDF5 `.hd5`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| JPEG `.jpg`, 2D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| JPEG `.jpeg`, 2D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| LSM `.lsm`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| MGH `.mgh`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| MGH `.mgz`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| MINC `.mnc`, 3D | writes o.nii.gz, o0GenericAffine.mat | fails | exit 1: larmorx: antsRegistration: a metric image could not be read (ANTs crashes here: it uses the missing image) |
| MINC `.mnc2`, 3D | writes o.nii.gz, o0GenericAffine.mat | fails | exit 1: larmorx: antsRegistration: a metric image could not be read (ANTs crashes here: it uses the missing image) |
| MRC `.mrc`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| MRC `.rec`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Meta `.mha`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Meta `.mhd`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.nia`, 3D | signal 11 | dead | nifti1_io.c:3518: is_nifti_file knows no text header |
| Nifti `.nii`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.nii.gz`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.hdr`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.img`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nifti `.img.gz`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nrrd `.nrrd`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Nrrd `.nhdr`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| PNG `.png`, 2D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| Stimulate `.spr`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| TIFF `.tif`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| TIFF `.tiff`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| VTK `.vtk`, 3D | writes o.nii.gz, o0GenericAffine.mat | same |  |
| JPEG2000 `.jp2`, 2D | writes o.nii.gz, o0GenericAffine.mat | fails | exit 1: larmorx: antsRegistration: a metric image could not be read (ANTs crashes here: it uses the missing image) |
| JPEG2000 `.j2k`, 2D | writes o.nii.gz, o0GenericAffine.mat | fails | exit 1: larmorx: antsRegistration: a metric image could not be read (ANTs crashes here: it uses the missing image) |
| GDCM `.dcm`, 2D | writes o.nii.gz, o0GenericAffine.mat | fails | exit 1: larmorx: antsRegistration: a metric image could not be read (ANTs crashes here: it uses the missing image) |
| GDCM `.dicom`, 2D | writes o.nii.gz, o0GenericAffine.mat | fails | exit 1: larmorx: antsRegistration: a metric image could not be read (ANTs crashes here: it uses the missing image) |
| Bruker2dseq: `2dseq` beside its `visu_pars`, by the folder | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE4: GE Signa 4.x slices, by the plane named in the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |
| GE5: GE Signa 5.x slices, by the `IMGF` signature or the header | reads it | missing | larmorx has no reader of it, and no file of it is at hand |

### antsRegistration: options and values (71 of 71 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `--version` | antsRegistration.cxx:36 | cases | 1 cases |
| `-d --dimensionality 2` | antsRegistration.cxx:47 | cases | 64 cases |
| `-d --dimensionality 3` | antsRegistration.cxx:47 | cases | 356 cases |
| `-d --dimensionality 4` | antsRegistration.cxx:47 | cases | 27 cases |
| `-o --output outputTransformPrefix` | antsRegistration.cxx:70 | cases | 303 cases |
| `-o --output [outputTransformPrefix,<outputWarpedImage>,<outputInverseWarpedImage>]` | antsRegistration.cxx:70 | cases | 144 cases |
| `-j --save-state saveStateAsTransform` | antsRegistration.cxx:91 | cases | 2 cases |
| `-k --restore-state restoreStateAsATransform` | antsRegistration.cxx:106 | cases | 4 cases |
| `-a --write-composite-transform 1` | antsRegistration.cxx:119 | cases | 27 cases |
| `-a --write-composite-transform 0` | antsRegistration.cxx:119 | cases | 1 cases |
| `-p --print-similarity-measure-interval <unsignedIntegerValue>` | antsRegistration.cxx:153 | cases | 7 cases |
| `--write-interval-volumes <unsignedIntegerValue>` | antsRegistration.cxx:169 | cases | 7 cases |
| `-z --collapse-output-transforms 1` | antsRegistration.cxx:188 | cases | 1 cases |
| `-z --collapse-output-transforms 0` | antsRegistration.cxx:188 | cases | 39 cases |
| `-i --initialize-transforms-per-stage 1` | antsRegistration.cxx:204 | cases | 9 cases |
| `-i --initialize-transforms-per-stage 0` | antsRegistration.cxx:204 | cases | 1 cases |
| `-n --interpolation Linear` | antsRegistration.cxx:219 | cases | 1 cases |
| `-n --interpolation NearestNeighbor` | antsRegistration.cxx:219 | cases | 3 cases |
| `-n --interpolation MultiLabel[<sigma=imageSpacing>,<alpha=4.0>]` | antsRegistration.cxx:219 | cases | 2 cases |
| `-n --interpolation Gaussian[<sigma=imageSpacing>,<alpha=1.0>]` | antsRegistration.cxx:219 | cases | 2 cases |
| `-n --interpolation BSpline[<order=3>]` | antsRegistration.cxx:219 | cases | 4 cases |
| `-n --interpolation CosineWindowedSinc` | antsRegistration.cxx:219 | cases | 1 cases |
| `-n --interpolation WelchWindowedSinc` | antsRegistration.cxx:219 | cases | 1 cases |
| `-n --interpolation HammingWindowedSinc` | antsRegistration.cxx:219 | cases | 1 cases |
| `-n --interpolation LanczosWindowedSinc` | antsRegistration.cxx:219 | cases | 2 cases |
| `-n --interpolation GenericLabel[<interpolator=Linear>]` | antsRegistration.cxx:219 | cases | 1 cases |
| `-g --restrict-deformation PxQxR` | antsRegistration.cxx:248 | cases | 7 cases |
| `-q --initial-fixed-transform initialTransform` | antsRegistration.cxx:267 | cases | 8 cases |
| `-q --initial-fixed-transform [initialTransform,<useInverse>]` | antsRegistration.cxx:267 | cases | 3 cases |
| `-q --initial-fixed-transform [fixedImage,movingImage,initializationFeature]` | antsRegistration.cxx:267 | cases | 3 cases |
| `-r --initial-moving-transform initialTransform` | antsRegistration.cxx:288 | cases | 27 cases |
| `-r --initial-moving-transform [initialTransform,<useInverse>]` | antsRegistration.cxx:288 | cases | 24 cases |
| `-r --initial-moving-transform [fixedImage,movingImage,initializationFeature]` | antsRegistration.cxx:288 | cases | 24 cases |
| `-m --metric CC[fixedImage,movingImage,metricWeight,radius,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 72 cases |
| `-m --metric MI[fixedImage,movingImage,metricWeight,numberOfBins,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 5 cases |
| `-m --metric Mattes[fixedImage,movingImage,metricWeight,numberOfBins,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 142 cases |
| `-m --metric MeanSquares[fixedImage,movingImage,metricWeight,radius=NA,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 191 cases |
| `-m --metric Demons[fixedImage,movingImage,metricWeight,radius=NA,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 7 cases |
| `-m --metric GC[fixedImage,movingImage,metricWeight,radius=NA,<samplingStrategy={None,Regular,Random}>,<samplingPercentage=[0,1]>,<useGradientFilter=false>]` | antsRegistration.cxx:314 | cases | 12 cases |
| `-m --metric ICP[fixedPointSet,movingPointSet,metricWeight,<samplingPercentage=[0,1]>,<boundaryPointsOnly=0>]` | antsRegistration.cxx:314 | cases | 59 cases |
| `-m --metric PSE[fixedPointSet,movingPointSet,metricWeight,<samplingPercentage=[0,1]>,<boundaryPointsOnly=0>,<pointSetSigma=1>,<kNeighborhood=50>]` | antsRegistration.cxx:314 | cases | 8 cases |
| `-m --metric JHCT[fixedPointSet,movingPointSet,metricWeight,<samplingPercentage=[0,1]>,<boundaryPointsOnly=0>,<pointSetSigma=1>,<kNeighborhood=50>,<alpha=1.1>,<useAnisotropicCovariances=1>]` | antsRegistration.cxx:314 | cases | 20 cases |
| `-m --metric IGDM[fixedImage,movingImage,metricWeight,fixedMask,movingMask,<neighborhoodRadius=0x0>,<intensitySigma=0>,<distanceSigma=0>,<kNeighborhood=1>,<gradientSigma=1>]` | antsRegistration.cxx:314 | cases | 27 cases |
| `-t --transform Rigid[gradientStep]` | antsRegistration.cxx:359 | cases | 164 cases |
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
| `-c --convergence MxNxO` | antsRegistration.cxx:400 | cases | 56 cases |
| `-c --convergence [MxNxO,<convergenceThreshold=1e-6>,<convergenceWindowSize=10>]` | antsRegistration.cxx:400 | cases | 465 cases |
| `-s --smoothing-sigmas MxNxO...` | antsRegistration.cxx:415 | cases | 521 cases |
| `-f --shrink-factors MxNxO...` | antsRegistration.cxx:427 | cases | 521 cases |
| `-u --use-histogram-matching` | antsRegistration.cxx:438 | cases | 6 cases |
| `-w --winsorize-image-intensities [lowerQuantile,upperQuantile]` | antsRegistration.cxx:458 | cases | 3 cases |
| `-x --masks [fixedImageMask,movingImageMask]` | antsRegistration.cxx:475 | cases | 15 cases |
| `--float` | antsRegistration.cxx:486 | cases | 36 cases |
| `--minc` | antsRegistration.cxx:495 | cases | 1 cases |
| `--random-seed seedValue` | antsRegistration.cxx:507 | cases | 1 cases |
| `-v --verbose 0` | antsRegistration.cxx:517 | cases | 1 cases |
| `-v --verbose 1` | antsRegistration.cxx:517 | cases | 443 cases |
| `-h` | antsRegistration.cxx:528 | cases | 1 cases |
| `--help` | antsRegistration.cxx:538 | cases | 1 cases |

### antsRegistration: names the source compares (43 of 43 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `float` | antsRegistration.cxx:729 | cases | 47 uses |
| `random` | antsRegistrationTemplateHeader.h:1043 | cases | 18 uses |
| `regular` | antsRegistrationTemplateHeader.h:1047 | cases | 135 uses |
| `none` | antsRegistrationTemplateHeader.h:1051 | cases | 6 uses |
| `igdm` | antsRegistrationTemplateHeader.h:1081 | cases | 27 uses |
| `gaussian` | antsRegistrationTemplateHeader.h:1253 | cases | 4 uses |
| `multilabel` | antsRegistrationTemplateHeader.h:1253 | cases | 4 uses |
| `identity` | itkantsRegistrationHelper.h:1402 | cases | 4 uses |
| `Identity` | itkantsRegistrationHelper.h:1403 | cases | 4 uses |
| `cc` | itkantsRegistrationHelper.hxx:142 | cases | 72 uses |
| `mi2` | itkantsRegistrationHelper.hxx:146 | cases | 10 uses |
| `mattes` | itkantsRegistrationHelper.hxx:150 | cases | 147 uses |
| `mi` | itkantsRegistrationHelper.hxx:150 | cases | 5 uses |
| `meansquares` | itkantsRegistrationHelper.hxx:154 | cases | 191 uses |
| `msq` | itkantsRegistrationHelper.hxx:154 | cases | 1 uses |
| `ssd` | itkantsRegistrationHelper.hxx:154 | cases | 1 uses |
| `demons` | itkantsRegistrationHelper.hxx:158 | cases | 7 uses |
| `gc` | itkantsRegistrationHelper.hxx:162 | cases | 12 uses |
| `icp` | itkantsRegistrationHelper.hxx:166 | cases | 59 uses |
| `pse` | itkantsRegistrationHelper.hxx:170 | cases | 8 uses |
| `jhct` | itkantsRegistrationHelper.hxx:174 | cases | 20 uses |
| `rigid` | itkantsRegistrationHelper.hxx:189 | cases | 165 uses |
| `affine` | itkantsRegistrationHelper.hxx:193 | cases | 71 uses |
| `compositeaffine` | itkantsRegistrationHelper.hxx:197 | cases | 7 uses |
| `compaff` | itkantsRegistrationHelper.hxx:197 | cases | 1 uses |
| `similarity` | itkantsRegistrationHelper.hxx:201 | cases | 16 uses |
| `translation` | itkantsRegistrationHelper.hxx:205 | cases | 12 uses |
| `bspline` | itkantsRegistrationHelper.hxx:209 | cases | 49 uses |
| `ffd` | itkantsRegistrationHelper.hxx:209 | cases | 1 uses |
| `gaussiandisplacementfield` | itkantsRegistrationHelper.hxx:213 | cases | 24 uses |
| `gdf` | itkantsRegistrationHelper.hxx:213 | cases | 1 uses |
| `bsplinedisplacementfield` | itkantsRegistrationHelper.hxx:217 | cases | 20 uses |
| `dmffd` | itkantsRegistrationHelper.hxx:217 | cases | 1 uses |
| `timevaryingvelocityfield` | itkantsRegistrationHelper.hxx:221 | cases | 24 uses |
| `tvf` | itkantsRegistrationHelper.hxx:221 | cases | 1 uses |
| `timevaryingbsplinevelocityfield` | itkantsRegistrationHelper.hxx:225 | cases | 22 uses |
| `tvdmffd` | itkantsRegistrationHelper.hxx:225 | cases | 1 uses |
| `syn` | itkantsRegistrationHelper.hxx:229 | cases | 89 uses |
| `symmetricnormalization` | itkantsRegistrationHelper.hxx:229 | cases | 1 uses |
| `bsplinesyn` | itkantsRegistrationHelper.hxx:233 | cases | 35 uses |
| `exp` | itkantsRegistrationHelper.hxx:237 | cases | 1 uses |
| `exponential` | itkantsRegistrationHelper.hxx:237 | cases | 38 uses |
| `bsplineexponential` | itkantsRegistrationHelper.hxx:241 | cases | 12 uses |

## Where larmorx's code answers "not supported"

- `crates/larmorx-ants/src/cli/image_math/confounds.rs:135`: larmorx: TimeSeriesToMatrix: MetaImage files (.mha) are not supported yet; name a .csv file
- `crates/larmorx-ants/src/cli/image_math/grids.rs:60`: larmorx: {op}: {kind} spacing is not supported and may result in undefined behavior. (ANTs aborts: ITK throws)
- `crates/larmorx-ants/src/cli/image_math/mod.rs:689`: larmorx: ImageMath operation '{op}' is not supported yet (supported: {})
- `crates/larmorx-ants/src/cli/image_math/morphology.rs:82`: larmorx: {}: a radius of {rad} is not supported ({what})
- `crates/larmorx-ants/src/cli/registration.rs:395`: MINC transform files (--minc 1) are not supported yet
- `crates/larmorx-ants/src/cli/registration.rs:2274`: MINC transform files (--minc 1) are not supported yet
- `crates/larmorx-ants/src/cli/resample_image_by_spacing.rs:113`: larmorx: ResampleImageBySpacing: dimension {dim} is not supported (2, 3 or 4)
- `crates/larmorx-ants/src/cli/transforms.rs:785`: {} transforms among the initial transforms are not supported yet in {D} dimensions
- `crates/larmorx-ants/src/cli/transforms.rs:856`: displacement fields among the initial transforms are not supported yet
- `crates/larmorx-ants/src/registration/helper.rs:2052`: larmorx: antsRegistration: {what} are not supported yet\n
