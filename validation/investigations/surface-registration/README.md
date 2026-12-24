# larmorx's own surface registration beside FreeSurfer's and MSM

What it shows: how well three programs lay a person's cortex on the standard one (fsLR), measured in the same way on
the same mesh. **This page holds the six recorded heads (12 hemispheres), on which the method's two prices were
chosen; the forty people chosen afterwards, function and MSM on some of them are in
[the validation record](../../../docs/validation/surface-register.md)**, whose tables the same `tables.py` writes. The method is `crates/larmorx-surface-registration`; why it
exists: [docs/msm-patents.md](../../../docs/msm-patents.md). Every number below is written by `tables.py` from the
measurements in `results/`; nothing is typed.

## The registrations compared

| Name | What it is | How it gets to fsLR |
|---|---|---|
| only turned | the sphere before any registration, turned by the best rotation | larmorx's search |
| FreeSurfer 8.2.0 | `mris_register`'s `?h.sphere.reg` of the recorded recon-all | it aligns to fsaverage; Workbench's `-surface-sphere-project-unproject` carries it to fsLR, as sMRIPrep does |
| MSM (fMRIPrep's) | `msm` of fMRIPrep 25.2.6's image with sMRIPrep's `MSMSulcStrainFinalconf` | it aligns to fsLR's average sulcal depth; it starts from the rotation of FreeSurfer's registration, as sMRIPrep does |
| larmorx | the crate's default prices | it aligns to the same average sulcal depth; it starts from the sphere before any registration, with its own search for the rotation |
| larmorx, gentle | prices chosen for about MSM's distortion | the same |

FreeSurfer's uses three maps (the inflated surface's curvature, the sulcal depth, the curvature), the others the sulcal
depth alone.

## Reading the numbers

- *Folds* are what every method raises: a higher number alone is no proof of a better alignment, because enough
  distortion lays any fold on any other.
- *Not seen* are maps no method was shown. The thickness and the grey-white contrast are compared after what each
  head's own folding explains of them is taken away: the cortex is thicker on every gyrus, so without that they reward
  wrong folds laid on each other too (measured here: with a very low price on distortion the raw agreement keeps
  rising, the cleaned one falls). *The same point in the head* asks where in the head a point of the standard lies, after
  the best affine transform: no method saw a position.
- *The same person twice*: each head has surfaces from both streams of recon-all, made from one image; a point of the
  standard should lie at the same place in the head whichever was registered. No fold's correlation is in it.
- *Parcels* (`aparc`) were drawn by FreeSurfer with its own registration, so they favour it: they say how near a result is
  to FreeSurfer's, not how right it is.
- *Area* and *shape* are the distortion of each triangle, from the sphere before to the sphere after: the logarithm to
  base 2 of the area ratio and of the longer over the shorter stretch.
- ds005454's surfaces lack much of the cortex (its white surfaces have 65,000 and 55,000 mm2, the others 81,000 to
  120,000): its folds fit several places nearly as well, so the tables are also given without it.
- *Triangles*: a sphere may arrive with some already turned over, most in places squeezed below what single-precision
  files hold (a thin spike of the surface pressed into a point). "Newly" counts those the registration added, "in the
  result" all of them. larmorx's last pass opens every such place (since 2026-12-24).
- The curvature's extreme values are cut (since 2026-12-24): one vertex of a spike in ds002422 has a hundred times the
  others' and decided the correlation of its pairs.

- The standard errors of the pairs' differences are smaller than the truth (30 pairs, but six heads).

## What the tables say

- **At MSM's own distortion** (*larmorx, gentle*) the folds agree better with the standard in every hemisphere, and the
  same points lie nearer to each other in the head in ten of twelve; thickness and contrast agree as well or slightly
  better. MSM takes half an hour a hemisphere, this a few seconds.
- **At its default price** larmorx distorts more than MSM and less than FreeSurfer, in every hemisphere, and its folds
  agree better with the standard than those of both. Against MSM thickness, contrast and the place in the head agree better too, the amount of cortex a
  little less. Against
  FreeSurfer it is a draw on five heads: FreeSurfer is a little ahead in thickness and in the place in the head (it
  aligns three maps, not one), larmorx in contrast and in the amount of cortex; on ds005454, whose surfaces lack
  cortex, larmorx is clearly ahead.
- **On the other stream's surfaces** (v8, never used to choose a price; complete in all six heads) the picture is the
  same: more agreement and less distortion than FreeSurfer, FreeSurfer a little ahead in thickness and place.
- **The same person twice**: on five heads larmorx and FreeSurfer put a point of the standard equally near to the same
  place; where one of the two sets of surfaces is damaged (ds005454) larmorx is nearer. On the three hemispheres MSM ran
  too, larmorx is nearest and MSM farthest.
- **An input changed by nothing real** (the last bit of its coordinates, or the sphere turned by one degree) moves MSM's
  answer by about a millimetre and larmorx's by a few hundredths. The differences between the methods above are far
  larger than that.
- **More distortion buys folds, not anatomy**: below a price of about 0.5 the folds keep agreeing better while the place in
  the head gets worse. That is why 0.5 is the default.
- **Not shown here**: the prices were chosen on these same six heads. Whether they hold for other people, and what
  function says, is in [the record](../../../docs/validation/surface-register.md).

## Results

<!-- tables: made by tables.py -->

### The registrations on the six heads (12 hemispheres, 30 pairs)

|  | only turned (the start) | FreeSurfer 8.2.0 | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.613 | 0.806 | 0.757 | 0.791 | **0.841** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.393 | 0.697 | 0.584 | 0.625 | **0.715** |
| folds: the same for the curvature (higher is better) | 0.075 | **0.294** | 0.218 | 0.222 | 0.289 |
| not seen: thickness, between two heads (higher is better) | 0.191 | 0.233 | 0.218 | 0.228 | **0.236** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.098 | 0.119 | 0.117 | 0.121 | **0.133** |
| not seen: distance of the same point in the head (mm) (lower is better) | 7.60 | 6.44 | 6.69 | 6.41 | **6.21** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.432 | 0.470 | 0.400 | **0.394** | 0.417 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.743 | 0.972 | 0.885 | 0.851 | 0.864 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.563 | 0.887 | 0.754 | 0.728 | 0.756 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.364 | **0.134** | 0.138 | 0.219 |
| area changed, 95 % below (lower is better) | 0.000 | 0.910 | 0.309 | **0.285** | 0.537 |
| area changed, 99 % below (lower is better) | 0.000 | 1.250 | 0.377 | **0.341** | 0.740 |
| shape changed, mean (lower is better) | 0.000 | 0.528 | **0.251** | 0.258 | 0.373 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.110 | **0.441** | 0.459 | 0.761 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.499 | **0.515** | 0.554 | 0.999 |
| triangles newly turned over, in all (lower is better) | 0 | 66 | 35 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 175 | 198 | **0** | **0** |

### The same without ds005454, whose surfaces lack much of the cortex

|  | only turned (the start) | FreeSurfer 8.2.0 | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.656 | 0.829 | 0.791 | 0.818 | **0.856** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.447 | 0.738 | 0.634 | 0.674 | **0.741** |
| folds: the same for the curvature (higher is better) | 0.096 | **0.327** | 0.247 | 0.253 | 0.307 |
| not seen: thickness, between two heads (higher is better) | 0.208 | **0.257** | 0.245 | 0.247 | 0.251 |
| not seen: grey-white contrast, between two heads (higher is better) | 0.118 | 0.141 | 0.141 | 0.139 | **0.148** |
| not seen: distance of the same point in the head (mm) (lower is better) | 6.99 | **5.67** | 6.02 | 5.87 | 5.82 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.417 | 0.449 | 0.385 | **0.379** | 0.396 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.784 | 0.973 | 0.907 | 0.916 | 0.926 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.612 | 0.891 | 0.787 | 0.806 | 0.830 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.338 | **0.126** | 0.128 | 0.197 |
| area changed, 95 % below (lower is better) | 0.000 | 0.850 | 0.293 | **0.270** | 0.489 |
| area changed, 99 % below (lower is better) | 0.000 | 1.181 | 0.358 | **0.326** | 0.674 |
| shape changed, mean (lower is better) | 0.000 | 0.502 | **0.243** | 0.250 | 0.355 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.060 | **0.429** | 0.444 | 0.729 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.446 | **0.505** | 0.535 | 0.954 |
| triangles newly turned over, in all (lower is better) | 0 | 64 | 35 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 168 | 191 | **0** | **0** |

### Hemisphere by hemisphere

Each cell: FreeSurfer 8.2.0 / MSM (fMRIPrep's) / larmorx, gentle / larmorx.

| head | who | folds' agreement | place in the head (mm) | area changed | shape changed |
| --- | --- | --- | --- | --- | --- |
| ds000005 L | adult, 3 T | 0.86 / 0.85 / 0.87 / 0.89 | 4.79 / 5.14 / 4.99 / 4.96 | 0.25 / 0.10 / 0.10 / 0.16 | 0.39 / 0.23 / 0.23 / 0.31 |
| ds000005 R | adult, 3 T | 0.86 / 0.84 / 0.87 / 0.89 | 5.05 / 5.32 / 5.25 / 5.15 | 0.26 / 0.11 / 0.11 / 0.17 | 0.41 / 0.23 / 0.24 / 0.33 |
| ds000228 L | child of 3.5 years | 0.83 / 0.81 / 0.83 / 0.87 | 5.65 / 5.72 / 5.72 / 5.55 | 0.30 / 0.13 / 0.13 / 0.20 | 0.44 / 0.23 / 0.25 / 0.36 |
| ds000228 R | child of 3.5 years | 0.84 / 0.80 / 0.82 / 0.86 | 6.21 / 6.50 / 6.51 / 6.32 | 0.45 / 0.22 / 0.20 / 0.25 | 0.54 / 0.25 / 0.25 / 0.37 |
| ds002422 L | adult, 1.5 T | 0.81 / 0.75 / 0.79 / 0.83 | 5.85 / 6.20 / 5.93 / 5.96 | 0.33 / 0.08 / 0.10 / 0.18 | 0.53 / 0.26 / 0.27 / 0.38 |
| ds002422 R | adult, 1.5 T | 0.82 / 0.78 / 0.81 / 0.84 | 5.63 / 5.94 / 5.81 / 5.82 | 0.37 / 0.11 / 0.10 / 0.18 | 0.54 / 0.25 / 0.26 / 0.36 |
| ds004173 L | strong motion | 0.82 / 0.78 / 0.80 / 0.85 | 6.35 / 6.89 / 6.54 / 6.64 | 0.43 / 0.14 / 0.14 / 0.22 | 0.59 / 0.26 / 0.26 / 0.38 |
| ds004173 R | strong motion | 0.82 / 0.78 / 0.81 / 0.85 | 5.68 / 6.33 / 6.09 / 5.92 | 0.38 / 0.10 / 0.10 / 0.19 | 0.54 / 0.24 / 0.26 / 0.36 |
| ds005003 L | glioma | 0.79 / 0.73 / 0.77 / 0.82 | 6.16 / 6.19 / 6.05 / 6.06 | 0.31 / 0.12 / 0.13 / 0.21 | 0.55 / 0.24 / 0.25 / 0.37 |
| ds005003 R | glioma | 0.83 / 0.79 / 0.82 / 0.85 | 5.37 / 5.94 / 5.78 / 5.77 | 0.30 / 0.15 / 0.15 / 0.22 | 0.47 / 0.24 / 0.23 / 0.34 |
| ds005454 L | adult, 3 T | 0.74 / 0.64 / 0.70 / 0.79 | 8.66 / 8.83 / 8.67 / 8.10 | 0.45 / 0.16 / 0.16 / 0.28 | 0.63 / 0.29 / 0.31 / 0.44 |
| ds005454 R | adult, 3 T | 0.65 / 0.53 / 0.61 / 0.75 | 11.88 / 11.27 / 9.53 / 8.28 | 0.53 / 0.19 / 0.21 / 0.38 | 0.68 / 0.29 / 0.29 / 0.48 |

### larmorx less FreeSurfer, one by one

|  | mean difference | standard error | better in |
| --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0350 | 0.0065 | 12 of 12 |
| folds: agreement between two heads (sulcal depth) | +0.0178 | 0.0054 | 21 of 30 |
| folds: the same for the curvature | -0.0047 | 0.0058 | 10 of 30 |
| not seen: thickness, between two heads | +0.0029 | 0.0039 | 12 of 30 |
| not seen: grey-white contrast, between two heads | +0.0135 | 0.0029 | 24 of 30 |
| not seen: distance of the same point in the head (mm) | -0.2281 | 0.3148 | 4 of 12 |
| not seen: amount of cortex at each point, from the average's | -0.0535 | 0.0046 | 12 of 12 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.1088 | 0.0178 | 0 of 30 |
| parcels of `aparc.a2009s` (the same) | -0.1312 | 0.0205 | 0 of 30 |
| area changed, mean (1 = doubled or halved) | -0.1451 | 0.0136 | 12 of 12 |
| area changed, 95 % below | -0.3728 | 0.0367 | 12 of 12 |
| area changed, 99 % below | -0.5095 | 0.0547 | 12 of 12 |
| shape changed, mean | -0.1551 | 0.0144 | 12 of 12 |
| shape changed, 95 % below | -0.3498 | 0.0356 | 12 of 12 |
| shape changed, 99 % below | -0.4997 | 0.0572 | 12 of 12 |
| triangles turned over in the result, in all | -14.5833 | 6.5557 | 7 of 12 |

### larmorx, gentle, less MSM, one by one

|  | mean difference | standard error | better in |
| --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0343 | 0.0050 | 12 of 12 |
| folds: agreement between two heads (sulcal depth) | +0.0413 | 0.0040 | 29 of 30 |
| folds: the same for the curvature | +0.0046 | 0.0034 | 18 of 30 |
| not seen: thickness, between two heads | +0.0100 | 0.0041 | 17 of 30 |
| not seen: grey-white contrast, between two heads | +0.0044 | 0.0032 | 17 of 30 |
| not seen: distance of the same point in the head (mm) | -0.2818 | 0.1356 | 10 of 12 |
| not seen: amount of cortex at each point, from the average's | -0.0069 | 0.0026 | 10 of 12 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0333 | 0.0141 | 16 of 30 |
| parcels of `aparc.a2009s` (the same) | -0.0255 | 0.0159 | 19 of 30 |
| area changed, mean (1 = doubled or halved) | +0.0032 | 0.0032 | 4 of 12 |
| area changed, 95 % below | -0.0244 | 0.0149 | 8 of 12 |
| area changed, 99 % below | -0.0365 | 0.0231 | 8 of 12 |
| shape changed, mean | +0.0071 | 0.0025 | 3 of 12 |
| shape changed, 95 % below | +0.0178 | 0.0047 | 2 of 12 |
| shape changed, 99 % below | +0.0381 | 0.0106 | 2 of 12 |
| triangles turned over in the result, in all | -16.5000 | 7.3201 | 9 of 12 |

### larmorx less MSM, one by one

|  | mean difference | standard error | better in |
| --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0846 | 0.0141 | 12 of 12 |
| folds: agreement between two heads (sulcal depth) | +0.1309 | 0.0073 | 30 of 30 |
| folds: the same for the curvature | +0.0713 | 0.0046 | 30 of 30 |
| not seen: thickness, between two heads | +0.0180 | 0.0041 | 24 of 30 |
| not seen: grey-white contrast, between two heads | +0.0157 | 0.0034 | 27 of 30 |
| not seen: distance of the same point in the head (mm) | -0.4775 | 0.2341 | 12 of 12 |
| not seen: amount of cortex at each point, from the average's | +0.0166 | 0.0045 | 0 of 12 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0213 | 0.0123 | 20 of 30 |
| parcels of `aparc.a2009s` (the same) | +0.0023 | 0.0129 | 21 of 30 |
| area changed, mean (1 = doubled or halved) | +0.0845 | 0.0115 | 0 of 12 |
| area changed, 95 % below | +0.2278 | 0.0280 | 0 of 12 |
| area changed, 99 % below | +0.3630 | 0.0402 | 0 of 12 |
| shape changed, mean | +0.1221 | 0.0080 | 0 of 12 |
| shape changed, 95 % below | +0.3195 | 0.0169 | 0 of 12 |
| shape changed, 99 % below | +0.4837 | 0.0285 | 0 of 12 |
| triangles turned over in the result, in all | -16.5000 | 7.3201 | 9 of 12 |

### The same person twice (surfaces of recon-all's classic and v8 streams)

|  | 12 hemispheres: mean (mm) | 95 % below | without ds005454: mean | 95 % below | the 3 that MSM ran: mean | 95 % below |
| --- | --- | --- | --- | --- | --- | --- |
| only turned (the start) | 6.44 | 12.73 | 3.10 | 6.83 | 2.22 | 5.31 |
| FreeSurfer 8.2.0 | 4.50 | 10.91 | 1.70 | 5.43 | 1.35 | 4.39 |
| MSM (fMRIPrep's) |  |  |  |  | 1.69 | 4.14 |
| larmorx, gentle | 4.63 | 10.22 | 1.88 | 5.11 | 1.26 | 3.48 |
| larmorx | 3.95 | 9.71 | 1.77 | 5.33 | 1.16 | 3.37 |

### The first table again, on the v8 stream's surfaces of the six heads

|  | only turned (the start) | FreeSurfer 8.2.0 | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.678 | 0.831 | 0.824 | **0.859** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.496 | 0.745 | 0.692 | **0.753** |
| folds: the same for the curvature (higher is better) | 0.123 | **0.337** | 0.268 | 0.316 |
| not seen: thickness, between two heads (higher is better) | 0.239 | **0.287** | 0.271 | 0.275 |
| not seen: grey-white contrast, between two heads (higher is better) | 0.164 | 0.188 | 0.188 | **0.192** |
| not seen: distance of the same point in the head (mm) (lower is better) | 6.64 | **5.44** | 5.63 | 5.55 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.400 | 0.421 | **0.364** | 0.380 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.827 | 0.973 | 0.924 | 0.929 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.665 | 0.890 | 0.816 | 0.835 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.344 | **0.120** | 0.189 |
| area changed, 95 % below (lower is better) | 0.000 | 0.863 | **0.260** | 0.469 |
| area changed, 99 % below (lower is better) | 0.000 | 1.232 | **0.324** | 0.646 |
| shape changed, mean (lower is better) | 0.000 | 0.514 | **0.251** | 0.354 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.078 | **0.443** | 0.722 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.460 | **0.528** | 0.931 |
| triangles newly turned over, in all (lower is better) | 0 | 18 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 23 | **0** | **0** |

### What more or less distortion buys (larmorx at other prices; without ds005454)

| price | agreement with the standard's folds | folds, two heads | thickness, two heads | contrast, two heads | place in the head (mm) | amount of cortex | area changed | shape changed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0.1 | 0.918 | 0.859 | 0.254 | 0.150 | 6.29 | 0.522 | 0.416 | 0.819 |
| 0.2 | 0.896 | 0.815 | 0.253 | 0.152 | 5.99 | 0.442 | 0.300 | 0.587 |
| 0.3 | 0.878 | 0.780 | 0.252 | 0.150 | 5.89 | 0.415 | 0.249 | 0.472 |
| 0.5 | 0.856 | 0.741 | 0.251 | 0.148 | 5.82 | 0.396 | 0.197 | 0.355 |
| 0.8 | 0.834 | 0.702 | 0.251 | 0.144 | 5.80 | 0.386 | 0.160 | 0.271 |
| 1.5 | 0.807 | 0.654 | 0.248 | 0.141 | 5.85 | 0.382 | 0.123 | 0.186 |
| 3 | 0.779 | 0.608 | 0.243 | 0.135 | 5.99 | 0.385 | 0.093 | 0.120 |
| FreeSurfer 8.2.0 | 0.829 | 0.738 | 0.257 | 0.141 | 5.67 | 0.449 | 0.338 | 0.502 |
| MSM (fMRIPrep's) | 0.791 | 0.634 | 0.245 | 0.141 | 6.02 | 0.385 | 0.126 | 0.243 |
| larmorx, gentle | 0.818 | 0.674 | 0.247 | 0.139 | 5.87 | 0.379 | 0.128 | 0.250 |

### The curvature as a second map (`own_reference.py`), less the sulcal depth alone

On the 26 new people of the record's table; the variant was chosen on the six heads.

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | -0.0089 | 0.0010 | 0 of 26 | worse |
| folds: agreement between two heads (sulcal depth) | -0.0073 | 0.0020 | 0 of 26 | worse |
| folds: the same for the curvature | +0.0610 | 0.0020 | 26 of 26 | better |
| not seen: thickness, between two heads | +0.0032 | 0.0023 | 25 of 26 |  |
| not seen: grey-white contrast, between two heads | +0.0008 | 0.0025 | 25 of 26 |  |
| not seen: distance of the same point in the head (mm) | +0.0323 | 0.0099 | 6 of 26 | worse |
| not seen: amount of cortex at each point, from the average's | -0.0067 | 0.0007 | 26 of 26 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | +0.0006 | 0.0049 | 3 of 26 |  |
| parcels of `aparc.a2009s` (the same) | +0.0017 | 0.0046 | 10 of 26 |  |
| area changed, mean (1 = doubled or halved) | -0.0005 | 0.0011 | 10 of 26 |  |
| area changed, 95 % below | -0.0123 | 0.0035 | 20 of 26 | better |
| area changed, 99 % below | -0.0355 | 0.0057 | 22 of 26 | better |
| shape changed, mean | +0.0035 | 0.0017 | 11 of 26 | worse |
| shape changed, 95 % below | -0.0291 | 0.0041 | 25 of 26 | better |
| shape changed, 99 % below | -0.0756 | 0.0071 | 26 of 26 | better |

By function, 18 people who saw the same film:

| pairs' mean (higher is better) | larmorx | with the curvature as a second map |
| --- | --- | --- |
| the film: two people's series at the places it drives | **0.0873** | **0.0873** |
| the film: over the whole cortex | **0.0333** | 0.0332 |
| one map a head (how closely each place follows the whole cortex) | 0.1378 | **0.1391** |

### How far apart two registrations put the same point

|  | hemispheres | mean (mm) | 95 % below | largest |
| --- | --- | --- | --- | --- |
| msm and msm-bit | 3 | 0.92 | 2.07 | 3.54 |
| msm and msm-turn | 3 | 0.97 | 1.95 | 3.64 |
| ours and ours-bit | 12 | 0.03 | 0.08 | 0.17 |
| ours and ours-turn | 12 | 0.03 | 0.08 | 0.53 |
| freesurfer and msm | 12 | 4.50 | 9.66 | 17.57 |
| freesurfer and ours | 12 | 5.54 | 14.88 | 24.87 |
| msm and gentle | 12 | 4.18 | 9.72 | 13.69 |
| msm and ours | 12 | 5.18 | 12.60 | 19.44 |

### Speed

|  | 1 thread | 4 threads | 8 threads |
| --- | --- | --- | --- |
| FreeSurfer's `mris_register` (its recordings) | 513 | 281 |  |
| MSM (it has one thread) | 1852 |  |  |
| larmorx, the whole program with its files | 2.90 | 1.79 | 1.68 |
| larmorx, the registration alone | 2.27 | 1.17 | 1.07 |

Seconds a hemisphere, means. First estimates: the machine (32 logical processors) had a load of 40 from other jobs.

<!-- end of the tables -->

## Running it

Everything runs from the workspace of the oracles (`oracles/`), one thread a program unless said; the recorded heads are
only read. `PYTHONPATH` needs `python/`, `validation/src` and this folder.

```
cargo build --release -p larmorx-surface-registration --example surface_register
# (heads named <head>-v8, given by name to every step: the same heads' v8 surfaces)
python -P prepare.py                      # inputs from the recordings, sMRIPrep's data from the image
python -P originals.py fs                 # FreeSurfer's registration carried to fsLR
python -P originals.py msm --jobs 3       # MSM: about half an hour a hemisphere (oracle cache)
python -P originals.py spread --jobs 3    # MSM again on inputs changed by nothing real
python -P ours.py rotation -- --levels 3 --steps 0
python -P ours.py ours
python -P ours.py gentle -- --shape 0.4 --area 0.8 --steep 50
python -P ours.py ours-bit --changed bit; python -P ours.py ours-turn --changed turn
for p in 0.1 0.2 0.3 0.5 0.8 1.5 3; do python -P ours.py price-$p -- --shape $p --area $p; done
python -P measure.py rotation freesurfer msm gentle ours price-* --distance msm msm-bit ...
python -P measure.py rotation freesurfer gentle ours --save-as {}-v8 --heads ds000005-v8 ...
python -P again.py rotation freesurfer msm gentle ours    # the same person twice
python -P timing.py                       # seconds at 1, 4 and 8 threads
# the forty new people (new_heads.json holds the choice, made before the download, and the checksums)
python -P new_heads.py fetch              # OpenNeuro's own FreeSurfer results, about 3.3 GB
python -P prepare.py new                  # the bench's inputs; removes what was fetched but the BOLD series
python -P originals.py fs new
python -P originals.py msm msm-table msm-film --jobs 3
python -P ours.py ours --heads new        # and rotation, gentle, as above
python -P measure.py rotation freesurfer gentle ours --heads table --save-as {}-new
python -P measure.py rotation freesurfer msm gentle ours --heads msm-table --save-as {}-six
python -P function.py film rotation freesurfer gentle ours --save-as=-all
python -P function.py follow rotation freesurfer gentle ours --heads film --save-as=-film18
python -P function.py film rotation freesurfer msm gentle ours --heads msm-film --save-as=-msm
python -P function.py follow rotation freesurfer msm gentle ours --heads msm-film --save-as=-msm
python -P function.py follow rotation freesurfer msm gentle ours --save-as=-six     # the recorded heads
# fifty people whose parcels were drawn by hand (Mindboggle-101; drawn_heads.json holds the choice)
python -P drawn_heads.py fetch            # their archives read as streams (15.8 GB), 1.8 GB kept
python -P prepare.py drawn                # and originals.py fs drawn; originals.py msm msm-drawn
python -P ours.py ours --heads drawn      # and rotation, gentle, as above
python -P measure.py rotation freesurfer gentle ours --heads drawn --save-as {}-drawn
python -P measure.py rotation freesurfer msm gentle ours --heads msm-drawn --save-as {}-drawn6
python -P arriving.py turned              # spheres turned at random before the call
python -P arriving.py wrong               # what a wrong end looks like
python -P tables.py                       # results/, this page's and the record's tables; --check compares them
python -P picture.py                      # a picture a hemisphere, outside git
```

`curvature_reference.py` and `own_reference.py` keep an experiment: the curvature as a second map, with FreeSurfer's average
as the reference and with one of our own (their texts say how to run them).
