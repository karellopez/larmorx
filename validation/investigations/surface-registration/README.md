# larmorx's own surface registration beside FreeSurfer's and MSM

What it shows: how well three programs lay a person's cortex on the standard one (fsLR), measured in the same way on
the same mesh. **This page holds the six recorded heads (12 hemispheres), on which the method's two prices were
chosen; the ninety people chosen afterwards (fifty with parcels drawn by hand), function, and spheres that arrive in any position are in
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
  answer by about a millimetre and larmorx's by two hundredths or less (0.45 mm in one hemisphere, the right one of ds005454, whose
  folds fit several places). The differences between the methods above are far larger than that.
- **More distortion buys folds, not anatomy**: below a price of about 0.5 the folds keep agreeing better while the place in
  the head gets worse. That is why 0.5 is the default.
- **A finer mesh changes nothing, the curvature on the finest one does** (experiment `fine`). With the sulcal depth alone 163,842
  points instead of 40,962 leave every number as it was, at more than twice the time. With the curvature as a second map, only on the mesh of 40,962 points, the
  folds of two people agree as after FreeSurfer's registration (0.81 against 0.82; the curvature 0.44 against 0.45), and so
  does the thickness (0.391 against 0.393; on the 26 new people 0.335 against 0.322), at 55 % of its change of area and 63 % of its
  change of shape. The place in the head gets 0.07 mm worse and the film sees no difference, so it is not the default.
- **FreeSurfer's lead in the hand-drawn parcels does not come from the folds** (`lead.py`). With the folds level it stays (85.4 % against 84.3 %). It
  lies where the rater left FreeSurfer's automatic parcel as it was: there two people's parcels differ on 1.4 % of the cortex after
  FreeSurfer's registration and on 3.3 % after larmorx; where the rater changed it, on 13.1 % and 12.5 %. The automatic parcels come from
  FreeSurfer's own registration, so where they were kept they agree after it by their making. (It cuts both ways: where its automatic parcel
  had to be changed, its registration was more often wrong.) These parcels cannot say which of the two is ahead.
- **More of the standard helps a little** (`own_standard.py`; sixty people in the public domain, none of them ever measured). HCP's average sulcal
  depth stays the first map, and three of larmorx's own come beside it: how alike people's folds are at each place (a weight), the amount
  of cortex, the curvature. At less distortion than without them the thickness agrees better in all fifty people with hand-drawn parcels
  (by 0.007), every hand-drawn parcel counted alike in 47 (by 0.003), and the place in the head is 0.03 mm nearer in 37; on the 26 others
  thickness and contrast agree better too. An average sulcal depth of our own in HCP's place is no gain: sharper folds, worse places.
- **The cortex's own measure.** The price on distortion begins from the sphere FreeSurfer drew, which shows some places three times as large as others.
  Begun half from the person's own cortex instead, set against the average person's (the experiment `own`), the same point of two heads lies 0.07 to
  0.11 mm nearer (49 of 50 people; 26 of 26) and thickness gains as much, but the hand-drawn parcels lose 0.4 % of the
  cortex and the folds agree less. Around the eight lesions of `lesions.py`, where FreeSurfer's sphere is out of shape, begun wholly from the cortex it takes 0.6 ± 0.6 mm
  off the error in the first 10 mm (5.3 to 4.6 mm): up to 3 mm better in five, up to 2 mm worse in three. Worth pursuing, not ready.
- **What another standard does to comparability.** One person's map on fsLR moves by 1.4 to 1.5 mm on average when the sphere was laid on
  the richer standard, by 0.4 to 0.5 mm in what all people share: less than between larmorx's own two distortions (0.6 mm).
- **Not shown here**: the prices were chosen on these same six heads. Whether they hold for other people, and what
  function says, is in [the record](../../../docs/validation/surface-register.md).

## Results

<!-- tables: made by tables.py -->

### The registrations on the six heads (12 hemispheres, 30 pairs)

|  | only turned (the start) | FreeSurfer 8.2.0 | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.577 | 0.806 | 0.757 | 0.787 | **0.845** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.359 | 0.697 | 0.584 | 0.618 | **0.720** |
| folds: the same for the curvature (higher is better) | 0.067 | **0.294** | 0.218 | 0.217 | 0.293 |
| not seen: thickness, between two heads (higher is better) | 0.190 | 0.233 | 0.218 | 0.228 | **0.245** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.100 | 0.119 | 0.117 | 0.121 | **0.140** |
| not seen: distance of the same point in two heads (mm) (lower is better) | 9.28 | 8.11 | 8.33 | 7.96 | **7.47** |
| not seen: the same, from the standard's average head (mm) (lower is better) | 7.78 | 6.44 | 6.69 | 6.40 | **6.06** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.438 | 0.470 | 0.400 | **0.394** | 0.423 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.742 | 0.972 | 0.885 | 0.850 | 0.831 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.551 | 0.887 | 0.754 | 0.726 | 0.722 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.364 | **0.134** | 0.136 | 0.230 |
| area changed, 95 % below (lower is better) | 0.000 | 0.910 | 0.309 | **0.282** | 0.556 |
| area changed, 99 % below (lower is better) | 0.000 | 1.250 | 0.377 | **0.338** | 0.750 |
| shape changed, mean (lower is better) | 0.000 | 0.528 | 0.251 | **0.243** | 0.365 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.110 | 0.441 | **0.430** | 0.745 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.499 | **0.515** | 0.517 | 0.974 |
| triangles newly turned over, in all (lower is better) | 0 | 66 | 35 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 175 | 198 | **0** | **0** |

### The same without ds005454, whose surfaces lack much of the cortex

|  | only turned (the start) | FreeSurfer 8.2.0 | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.623 | 0.829 | 0.791 | 0.815 | **0.856** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.408 | 0.738 | 0.634 | 0.668 | **0.742** |
| folds: the same for the curvature (higher is better) | 0.085 | **0.327** | 0.247 | 0.249 | 0.307 |
| not seen: thickness, between two heads (higher is better) | 0.209 | **0.257** | 0.245 | 0.247 | 0.251 |
| not seen: grey-white contrast, between two heads (higher is better) | 0.124 | 0.141 | 0.141 | 0.140 | **0.148** |
| not seen: distance of the same point in two heads (mm) (lower is better) | 8.59 | **7.14** | 7.51 | 7.32 | 7.19 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 7.11 | **5.67** | 6.02 | 5.87 | 5.78 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.423 | 0.449 | 0.385 | **0.380** | 0.395 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.774 | 0.973 | 0.907 | 0.915 | 0.925 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.593 | 0.891 | 0.787 | 0.804 | 0.829 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.338 | **0.126** | 0.127 | 0.196 |
| area changed, 95 % below (lower is better) | 0.000 | 0.850 | 0.293 | **0.268** | 0.487 |
| area changed, 99 % below (lower is better) | 0.000 | 1.181 | 0.358 | **0.324** | 0.670 |
| shape changed, mean (lower is better) | 0.000 | 0.502 | 0.243 | **0.235** | 0.356 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.060 | 0.429 | **0.416** | 0.730 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.446 | 0.505 | **0.500** | 0.955 |
| triangles newly turned over, in all (lower is better) | 0 | 64 | 35 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 168 | 191 | **0** | **0** |

### Hemisphere by hemisphere

Each cell: FreeSurfer 8.2.0 / MSM (fMRIPrep's) / larmorx, gentle / larmorx.

| head | who | folds' agreement | place in the head (mm) | area changed | shape changed |
| --- | --- | --- | --- | --- | --- |
| ds000005 L | adult, 3 T | 0.86 / 0.85 / 0.86 / 0.89 | 4.79 / 5.14 / 4.99 / 4.96 | 0.25 / 0.10 / 0.10 / 0.16 | 0.39 / 0.23 / 0.21 / 0.31 |
| ds000005 R | adult, 3 T | 0.86 / 0.84 / 0.86 / 0.89 | 5.05 / 5.32 / 5.25 / 5.15 | 0.26 / 0.11 / 0.11 / 0.17 | 0.41 / 0.23 / 0.23 / 0.33 |
| ds000228 L | child of 3.5 years | 0.83 / 0.81 / 0.83 / 0.87 | 5.65 / 5.72 / 5.73 / 5.55 | 0.30 / 0.13 / 0.13 / 0.20 | 0.44 / 0.23 / 0.24 / 0.36 |
| ds000228 R | child of 3.5 years | 0.84 / 0.80 / 0.81 / 0.86 | 6.21 / 6.50 / 6.51 / 6.32 | 0.45 / 0.22 / 0.20 / 0.25 | 0.54 / 0.25 / 0.24 / 0.37 |
| ds002422 L | adult, 1.5 T | 0.81 / 0.75 / 0.78 / 0.83 | 5.85 / 6.20 / 5.92 / 5.96 | 0.33 / 0.08 / 0.09 / 0.18 | 0.53 / 0.26 / 0.25 / 0.38 |
| ds002422 R | adult, 1.5 T | 0.82 / 0.78 / 0.81 / 0.84 | 5.63 / 5.94 / 5.81 / 5.82 | 0.37 / 0.11 / 0.10 / 0.18 | 0.54 / 0.25 / 0.25 / 0.36 |
| ds004173 L | strong motion | 0.82 / 0.78 / 0.80 / 0.85 | 6.35 / 6.89 / 6.54 / 6.33 | 0.43 / 0.14 / 0.14 / 0.22 | 0.59 / 0.26 / 0.25 / 0.39 |
| ds004173 R | strong motion | 0.82 / 0.78 / 0.81 / 0.85 | 5.68 / 6.33 / 6.10 / 5.92 | 0.38 / 0.10 / 0.10 / 0.19 | 0.54 / 0.24 / 0.24 / 0.36 |
| ds005003 L | glioma | 0.79 / 0.73 / 0.77 / 0.82 | 6.16 / 6.19 / 6.05 / 6.06 | 0.31 / 0.12 / 0.13 / 0.21 | 0.55 / 0.24 / 0.23 / 0.37 |
| ds005003 R | glioma | 0.83 / 0.79 / 0.81 / 0.85 | 5.37 / 5.94 / 5.78 / 5.77 | 0.30 / 0.15 / 0.15 / 0.22 | 0.47 / 0.24 / 0.22 / 0.34 |
| ds005454 L | adult, 3 T | 0.74 / 0.64 / 0.70 / 0.83 | 8.66 / 8.83 / 8.62 / 6.56 | 0.45 / 0.16 / 0.16 / 0.42 | 0.63 / 0.29 / 0.29 / 0.34 |
| ds005454 R | adult, 3 T | 0.65 / 0.53 / 0.60 / 0.75 | 11.88 / 11.27 / 9.54 / 8.30 | 0.53 / 0.19 / 0.21 / 0.38 | 0.68 / 0.29 / 0.27 / 0.48 |

### larmorx less FreeSurfer, one by one

|  | mean difference | standard error | better in |
| --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0386 | 0.0081 | 12 of 12 |
| folds: agreement between two heads (sulcal depth) | +0.0229 | 0.0067 | 22 of 30 |
| folds: the same for the curvature | -0.0007 | 0.0068 | 12 of 30 |
| not seen: thickness, between two heads | +0.0117 | 0.0052 | 15 of 30 |
| not seen: grey-white contrast, between two heads | +0.0203 | 0.0052 | 25 of 30 |
| not seen: distance of the same point in two heads (mm) | -0.6401 | 0.1878 | 18 of 30 |
| not seen: the same, from the standard's average head (mm) | -0.3806 | 0.3460 | 5 of 12 |
| not seen: amount of cortex at each point, from the average's | -0.0475 | 0.0062 | 11 of 12 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.1415 | 0.0247 | 0 of 30 |
| parcels of `aparc.a2009s` (the same) | -0.1655 | 0.0275 | 0 of 30 |
| area changed, mean (1 = doubled or halved) | -0.1339 | 0.0166 | 12 of 12 |
| area changed, 95 % below | -0.3532 | 0.0383 | 12 of 12 |
| area changed, 99 % below | -0.4991 | 0.0573 | 12 of 12 |
| shape changed, mean | -0.1632 | 0.0182 | 12 of 12 |
| shape changed, 95 % below | -0.3650 | 0.0406 | 12 of 12 |
| shape changed, 99 % below | -0.5253 | 0.0611 | 12 of 12 |
| triangles turned over in the result, in all | -14.5833 | 6.5557 | 7 of 12 |

### larmorx, gentle, less MSM, one by one

|  | mean difference | standard error | better in |
| --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0301 | 0.0045 | 12 of 12 |
| folds: agreement between two heads (sulcal depth) | +0.0343 | 0.0040 | 29 of 30 |
| folds: the same for the curvature | -0.0002 | 0.0034 | 14 of 30 |
| not seen: thickness, between two heads | +0.0100 | 0.0041 | 17 of 30 |
| not seen: grey-white contrast, between two heads | +0.0045 | 0.0031 | 17 of 30 |
| not seen: distance of the same point in two heads (mm) | -0.3686 | 0.0746 | 26 of 30 |
| not seen: the same, from the standard's average head (mm) | -0.2852 | 0.1348 | 10 of 12 |
| not seen: amount of cortex at each point, from the average's | -0.0062 | 0.0025 | 10 of 12 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0343 | 0.0143 | 16 of 30 |
| parcels of `aparc.a2009s` (the same) | -0.0280 | 0.0161 | 18 of 30 |
| area changed, mean (1 = doubled or halved) | +0.0019 | 0.0031 | 5 of 12 |
| area changed, 95 % below | -0.0267 | 0.0146 | 8 of 12 |
| area changed, 99 % below | -0.0393 | 0.0230 | 8 of 12 |
| shape changed, mean | -0.0079 | 0.0024 | 9 of 12 |
| shape changed, 95 % below | -0.0115 | 0.0042 | 9 of 12 |
| shape changed, 99 % below | +0.0015 | 0.0098 | 6 of 12 |
| triangles turned over in the result, in all | -16.5000 | 7.3201 | 9 of 12 |

### larmorx less MSM, one by one

|  | mean difference | standard error | better in |
| --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0882 | 0.0158 | 12 of 12 |
| folds: agreement between two heads (sulcal depth) | +0.1360 | 0.0085 | 30 of 30 |
| folds: the same for the curvature | +0.0753 | 0.0060 | 30 of 30 |
| not seen: thickness, between two heads | +0.0268 | 0.0059 | 23 of 30 |
| not seen: grey-white contrast, between two heads | +0.0225 | 0.0055 | 26 of 30 |
| not seen: distance of the same point in two heads (mm) | -0.8568 | 0.1478 | 29 of 30 |
| not seen: the same, from the standard's average head (mm) | -0.6300 | 0.2745 | 12 of 12 |
| not seen: amount of cortex at each point, from the average's | +0.0225 | 0.0087 | 0 of 12 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0540 | 0.0194 | 20 of 30 |
| parcels of `aparc.a2009s` (the same) | -0.0320 | 0.0198 | 20 of 30 |
| area changed, mean (1 = doubled or halved) | +0.0957 | 0.0185 | 0 of 12 |
| area changed, 95 % below | +0.2473 | 0.0394 | 0 of 12 |
| area changed, 99 % below | +0.3735 | 0.0497 | 0 of 12 |
| shape changed, mean | +0.1140 | 0.0097 | 0 of 12 |
| shape changed, 95 % below | +0.3042 | 0.0181 | 0 of 12 |
| shape changed, 99 % below | +0.4581 | 0.0284 | 0 of 12 |
| triangles turned over in the result, in all | -16.5000 | 7.3201 | 9 of 12 |

### The same person twice (surfaces of recon-all's classic and v8 streams)

|  | 12 hemispheres: mean (mm) | 95 % below | without ds005454: mean | 95 % below | the 3 that MSM ran: mean | 95 % below |
| --- | --- | --- | --- | --- | --- | --- |
| only turned (the start) | 6.30 | 12.53 | 3.17 | 6.65 | 2.37 | 5.71 |
| FreeSurfer 8.2.0 | 4.50 | 10.91 | 1.70 | 5.43 | 1.35 | 4.39 |
| MSM (fMRIPrep's) |  |  |  |  | 1.69 | 4.14 |
| larmorx, gentle | 4.63 | 10.19 | 1.88 | 5.10 | 1.26 | 3.50 |
| larmorx | 3.42 | 8.66 | 1.69 | 5.00 | 1.15 | 3.36 |

### The first table again, on the v8 stream's surfaces of the six heads

|  | only turned (the start) | FreeSurfer 8.2.0 | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.661 | 0.831 | 0.821 | **0.859** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.472 | 0.745 | 0.686 | **0.753** |
| folds: the same for the curvature (higher is better) | 0.114 | **0.337** | 0.264 | 0.316 |
| not seen: thickness, between two heads (higher is better) | 0.234 | **0.287** | 0.271 | 0.275 |
| not seen: grey-white contrast, between two heads (higher is better) | 0.162 | 0.188 | 0.188 | **0.192** |
| not seen: distance of the same point in two heads (mm) (lower is better) | 7.89 | **6.79** | 6.95 | 6.88 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.72 | **5.44** | 5.63 | 5.55 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.405 | 0.421 | **0.365** | 0.380 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.820 | 0.973 | 0.923 | 0.929 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.652 | 0.890 | 0.814 | 0.835 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.344 | **0.118** | 0.189 |
| area changed, 95 % below (lower is better) | 0.000 | 0.863 | **0.257** | 0.469 |
| area changed, 99 % below (lower is better) | 0.000 | 1.232 | **0.320** | 0.646 |
| shape changed, mean (lower is better) | 0.000 | 0.514 | **0.236** | 0.354 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.078 | **0.415** | 0.722 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.460 | **0.494** | 0.931 |
| triangles newly turned over, in all (lower is better) | 0 | 18 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 23 | **0** | **0** |

### What more or less distortion buys (larmorx at other prices; without ds005454)

| price | agreement with the standard's folds | folds, two heads | thickness, two heads | contrast, two heads | place in the head (mm) | amount of cortex | area changed | shape changed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0.1 | 0.923 | 0.866 | 0.252 | 0.151 | 6.28 | 0.522 | 0.413 | 0.811 |
| 0.2 | 0.898 | 0.819 | 0.253 | 0.153 | 5.96 | 0.442 | 0.299 | 0.587 |
| 0.3 | 0.879 | 0.784 | 0.252 | 0.150 | 5.86 | 0.415 | 0.249 | 0.473 |
| 0.5 | 0.856 | 0.742 | 0.251 | 0.148 | 5.78 | 0.395 | 0.196 | 0.356 |
| 0.8 | 0.834 | 0.702 | 0.251 | 0.144 | 5.80 | 0.386 | 0.160 | 0.271 |
| 1.5 | 0.807 | 0.654 | 0.248 | 0.141 | 5.85 | 0.382 | 0.123 | 0.186 |
| 3 | 0.779 | 0.608 | 0.243 | 0.135 | 5.99 | 0.385 | 0.093 | 0.120 |
| FreeSurfer 8.2.0 | 0.829 | 0.738 | 0.257 | 0.141 | 5.67 | 0.449 | 0.338 | 0.502 |
| MSM (fMRIPrep's) | 0.791 | 0.634 | 0.245 | 0.141 | 6.02 | 0.385 | 0.126 | 0.243 |
| larmorx, gentle | 0.815 | 0.668 | 0.247 | 0.140 | 5.87 | 0.380 | 0.127 | 0.235 |

### The curvature as a second map (`own_reference.py`), less the sulcal depth alone

On the 26 new people of the record's table; the variant was chosen on the six heads.

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | -0.0082 | 0.0006 | 0 of 26 | worse |
| folds: agreement between two heads (sulcal depth) | -0.0060 | 0.0012 | 0 of 26 | worse |
| folds: the same for the curvature | +0.0616 | 0.0019 | 26 of 26 | better |
| not seen: thickness, between two heads | +0.0054 | 0.0004 | 26 of 26 | better |
| not seen: grey-white contrast, between two heads | +0.0033 | 0.0006 | 26 of 26 | better |
| not seen: distance of the same point in two heads (mm) | +0.0313 | 0.0148 | 5 of 26 | worse |
| not seen: the same, from the standard's average head (mm) | +0.0285 | 0.0106 | 7 of 26 | worse |
| not seen: amount of cortex at each point, from the average's | -0.0068 | 0.0007 | 26 of 26 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0046 | 0.0012 | 1 of 26 | worse |
| parcels of `aparc.a2009s` (the same) | -0.0032 | 0.0011 | 2 of 26 | worse |
| area changed, mean (1 = doubled or halved) | +0.0002 | 0.0011 | 9 of 26 |  |
| area changed, 95 % below | -0.0107 | 0.0032 | 20 of 26 | better |
| area changed, 99 % below | -0.0340 | 0.0054 | 22 of 26 | better |
| shape changed, mean | +0.0023 | 0.0020 | 11 of 26 |  |
| shape changed, 95 % below | -0.0318 | 0.0045 | 25 of 26 | better |
| shape changed, 99 % below | -0.0789 | 0.0074 | 26 of 26 | better |

By function, 18 people who saw the same film:

| pairs' mean (higher is better) | larmorx | with the curvature as a second map |
| --- | --- | --- |
| the film: two people's series at the places it drives | 0.0875 | **0.0879** |
| the film: over the whole cortex | 0.0333 | **0.0334** |
| one map a head (how closely each place follows the whole cortex) | 0.1378 | **0.1394** |

### A finer mesh, and the curvature on the finest one (an experiment)

On the 50 people with hand-drawn parcels. The curvature's average comes from the sixty people of `standard_heads.py`; it counts half as much as the sulcal depth, and only on the mesh of 40,962 points.

|  | FreeSurfer (the dataset's own) | larmorx | larmorx to 163,842 points | with the curvature on the finest of 40,962 |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** (higher is better) | 0.854 | 0.842 | 0.842 | 0.843 |
| **the same, every parcel counted alike (Dice)** (higher is better) | 0.845 | 0.831 | 0.831 | 0.833 |
| folds: agreement with the standard's (higher is better) | 0.873 | 0.872 | 0.872 | 0.884 |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.819 | 0.776 | 0.777 | 0.809 |
| folds: the same for the curvature (higher is better) | 0.449 | 0.315 | 0.317 | 0.435 |
| not seen: thickness, between two heads (higher is better) | 0.393 | 0.381 | 0.381 | 0.391 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 6.75 | 6.58 | 6.58 | 6.66 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 5.24 | 5.46 | 5.46 | 5.51 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.400 | 0.316 | 0.316 | 0.325 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.970 | 0.926 | 0.926 | 0.924 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.392 | 0.169 | 0.170 | 0.215 |
| area changed, 95 % below (lower is better) | 0.972 | 0.422 | 0.425 | 0.530 |
| area changed, 99 % below (lower is better) | 1.388 | 0.571 | 0.574 | 0.700 |
| shape changed, mean (lower is better) | 0.688 | 0.327 | 0.329 | 0.435 |
| shape changed, 95 % below (lower is better) | 1.483 | 0.687 | 0.691 | 0.876 |
| shape changed, 99 % below (lower is better) | 2.014 | 0.889 | 0.892 | 1.088 |
| triangles newly turned over, in all (lower is better) | 974 | 0 | 0 | 0 |
| triangles turned over in the result, in all (lower is better) | 1696 | 0 | 0 | 0 |

With the curvature less without, by people:

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | +0.0010 | 0.0004 | 39 of 50 | better |
| **the same, every parcel counted alike (Dice)** | +0.0022 | 0.0007 | 43 of 50 | better |
| folds: agreement with the standard's | +0.0123 | 0.0002 | 50 of 50 | better |
| folds: agreement between two heads (sulcal depth) | +0.0333 | 0.0005 | 50 of 50 | better |
| folds: the same for the curvature | +0.1203 | 0.0014 | 50 of 50 | better |
| not seen: thickness, between two heads | +0.0102 | 0.0004 | 50 of 50 | better |
| not seen: distance of the same point in two heads (mm) | +0.0739 | 0.0084 | 0 of 50 | worse |
| not seen: the same, from the standard's average head (mm) | +0.0545 | 0.0063 | 3 of 50 | worse |
| not seen: amount of cortex at each point, from the average's | +0.0089 | 0.0004 | 0 of 50 | worse |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0018 | 0.0005 | 7 of 50 | worse |
| area changed, mean (1 = doubled or halved) | +0.0459 | 0.0006 | 0 of 50 | worse |
| area changed, 95 % below | +0.1079 | 0.0017 | 0 of 50 | worse |
| area changed, 99 % below | +0.1285 | 0.0031 | 0 of 50 | worse |
| shape changed, mean | +0.1080 | 0.0007 | 0 of 50 | worse |
| shape changed, 95 % below | +0.1884 | 0.0023 | 0 of 50 | worse |
| shape changed, 99 % below | +0.1985 | 0.0040 | 0 of 50 | worse |

The same on the 26 new people of the record's table:

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0128 | 0.0003 | 26 of 26 | better |
| folds: agreement between two heads (sulcal depth) | +0.0351 | 0.0010 | 26 of 26 | better |
| folds: the same for the curvature | +0.1161 | 0.0018 | 26 of 26 | better |
| not seen: thickness, between two heads | +0.0080 | 0.0008 | 26 of 26 | better |
| not seen: grey-white contrast, between two heads | +0.0043 | 0.0007 | 26 of 26 | better |
| not seen: distance of the same point in two heads (mm) | +0.0728 | 0.0111 | 0 of 26 | worse |
| not seen: the same, from the standard's average head (mm) | +0.0590 | 0.0083 | 1 of 26 | worse |
| not seen: amount of cortex at each point, from the average's | +0.0045 | 0.0010 | 2 of 26 | worse |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0064 | 0.0008 | 0 of 26 | worse |
| parcels of `aparc.a2009s` (the same) | +0.0035 | 0.0009 | 26 of 26 | better |
| area changed, mean (1 = doubled or halved) | +0.0404 | 0.0011 | 0 of 26 | worse |
| area changed, 95 % below | +0.0952 | 0.0024 | 0 of 26 | worse |
| area changed, 99 % below | +0.1140 | 0.0044 | 0 of 26 | worse |
| shape changed, mean | +0.1033 | 0.0014 | 0 of 26 | worse |
| shape changed, 95 % below | +0.1827 | 0.0035 | 0 of 26 | worse |
| shape changed, 99 % below | +0.1921 | 0.0055 | 0 of 26 | worse |

By function, 18 people:

| pairs' mean (higher is better) | FreeSurfer (the dataset's own) | larmorx | with the curvature on the finest of 40,962 |
| --- | --- | --- | --- |
| the film: two people's series at the places it drives | 0.0855 | **0.0870** | 0.0864 |
| the film: over the whole cortex | 0.0325 | **0.0333** | 0.0331 |
| one map a head (how closely each place follows the whole cortex) | **0.1420** | 0.1378 | 0.1399 |

### Where FreeSurfer's lead in the hand-drawn parcels lies (`lead.py`)

| per cent of the cortex | different parcels in two people | where the rater had changed the automatic parcel | where it was kept | at a border in a sulcus | at one across open cortex |
| --- | --- | --- | --- | --- | --- |
| only turned | 23.12 | 13.04 | 10.08 | 11.62 | 11.50 |
| FreeSurfer (5.0 and 5.1) | 14.56 | 13.11 | 1.44 | 6.70 | 7.85 |
| larmorx, gentle | 16.28 | 12.49 | 3.79 | 7.56 | 8.72 |
| larmorx | 15.79 | 12.49 | 3.30 | 7.20 | 8.59 |
| with the curvature on the finest of 40,962 | 15.69 | 12.40 | 3.29 | 7.12 | 8.57 |

### A standard of larmorx's own for fsLR (`own_standard.py`; an experiment)

On the 50 people with hand-drawn parcels.

|  | FreeSurfer (the dataset's own) | larmorx (HCP's sulcal depth) | with the folds' weight, the amount of cortex and the curvature | with the folds' weight, the curvature and the cortex's own measure |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** (higher is better) | 0.854 | 0.842 | 0.843 | 0.838 |
| **the same, every parcel counted alike (Dice)** (higher is better) | 0.845 | 0.831 | 0.834 | 0.830 |
| folds: agreement with the standard's (higher is better) | 0.873 | 0.872 | 0.860 | 0.854 |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.819 | 0.776 | 0.757 | 0.742 |
| folds: the same for the curvature (higher is better) | 0.449 | 0.315 | 0.360 | 0.336 |
| not seen: thickness, between two heads (higher is better) | 0.393 | 0.381 | 0.388 | 0.388 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 6.75 | 6.58 | 6.56 | 6.51 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 5.24 | 5.46 | 5.43 | 5.42 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.400 | 0.316 | 0.309 | 0.272 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.970 | 0.926 | 0.924 | 0.919 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.392 | 0.169 | 0.165 | 0.185 |
| area changed, 95 % below (lower is better) | 0.972 | 0.422 | 0.402 | 0.461 |
| area changed, 99 % below (lower is better) | 1.388 | 0.571 | 0.544 | 0.621 |
| shape changed, mean (lower is better) | 0.688 | 0.327 | 0.314 | 0.314 |
| shape changed, 95 % below (lower is better) | 1.483 | 0.687 | 0.630 | 0.638 |
| shape changed, 99 % below (lower is better) | 2.014 | 0.889 | 0.802 | 0.824 |
| triangles newly turned over, in all (lower is better) | 974 | 0 | 0 | 0 |
| triangles turned over in the result, in all (lower is better) | 1696 | 0 | 0 | 0 |

With all of it less without, by people:

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | -0.0037 | 0.0004 | 0 of 50 | worse |
| **the same, every parcel counted alike (Dice)** | -0.0009 | 0.0005 | 16 of 50 |  |
| folds: agreement with the standard's | -0.0180 | 0.0004 | 0 of 50 | worse |
| folds: agreement between two heads (sulcal depth) | -0.0339 | 0.0008 | 0 of 50 | worse |
| folds: the same for the curvature | +0.0210 | 0.0010 | 50 of 50 | better |
| not seen: thickness, between two heads | +0.0071 | 0.0005 | 50 of 50 | better |
| not seen: distance of the same point in two heads (mm) | -0.0714 | 0.0102 | 49 of 50 | better |
| not seen: the same, from the standard's average head (mm) | -0.0351 | 0.0079 | 39 of 50 | better |
| not seen: amount of cortex at each point, from the average's | -0.0443 | 0.0006 | 50 of 50 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0066 | 0.0006 | 0 of 50 | worse |
| area changed, mean (1 = doubled or halved) | +0.0165 | 0.0007 | 0 of 50 | worse |
| area changed, 95 % below | +0.0392 | 0.0020 | 0 of 50 | worse |
| area changed, 99 % below | +0.0496 | 0.0040 | 3 of 50 | worse |
| shape changed, mean | -0.0127 | 0.0010 | 49 of 50 | better |
| shape changed, 95 % below | -0.0491 | 0.0039 | 49 of 50 | better |
| shape changed, 99 % below | -0.0649 | 0.0061 | 46 of 50 | better |

The same on the 26 new people of the record's table:

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | -0.0175 | 0.0007 | 0 of 26 | worse |
| folds: agreement between two heads (sulcal depth) | -0.0346 | 0.0014 | 0 of 26 | worse |
| folds: the same for the curvature | +0.0190 | 0.0014 | 26 of 26 | better |
| not seen: thickness, between two heads | +0.0065 | 0.0005 | 26 of 26 | better |
| not seen: grey-white contrast, between two heads | +0.0015 | 0.0008 | 22 of 26 |  |
| not seen: distance of the same point in two heads (mm) | -0.1055 | 0.0249 | 26 of 26 | better |
| not seen: the same, from the standard's average head (mm) | -0.0727 | 0.0176 | 22 of 26 | better |
| not seen: amount of cortex at each point, from the average's | -0.0517 | 0.0014 | 26 of 26 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0047 | 0.0010 | 1 of 26 | worse |
| parcels of `aparc.a2009s` (the same) | -0.0055 | 0.0009 | 0 of 26 | worse |
| area changed, mean (1 = doubled or halved) | +0.0177 | 0.0011 | 0 of 26 | worse |
| area changed, 95 % below | +0.0447 | 0.0038 | 0 of 26 | worse |
| area changed, 99 % below | +0.0628 | 0.0065 | 2 of 26 | worse |
| shape changed, mean | -0.0124 | 0.0021 | 24 of 26 | better |
| shape changed, 95 % below | -0.0345 | 0.0068 | 24 of 26 | better |
| shape changed, 99 % below | -0.0420 | 0.0110 | 23 of 26 | better |

By function, 18 people:

| pairs' mean (higher is better) | FreeSurfer (the dataset's own) | larmorx (HCP's sulcal depth) | with the folds' weight, the curvature and the cortex's own measure |
| --- | --- | --- | --- |
| the film: two people's series at the places it drives | 0.0854 | 0.0870 | **0.0877** |
| the film: over the whole cortex | 0.0325 | 0.0333 | **0.0336** |
| one map a head (how closely each place follows the whole cortex) | **0.1420** | 0.1378 | 0.1376 |

How far a map on fsLR moves when the sphere it came by was laid on this standard and not on HCP's, on the 50 people:

| mm on the sphere | one person's map: mean | 95 % below | what all people's maps share: mean | 95 % below | largest |
| --- | --- | --- | --- | --- | --- |
| with the folds' weight, the amount of cortex and the curvature | 1.41 | 3.53 | 0.47 | 1.12 | 2.28 |
| with the folds' weight, the curvature and the cortex's own measure | 1.51 | 3.90 | 0.40 | 0.92 | 3.32 |
| for comparison: larmorx, gentle, on HCP's | 1.31 | 3.36 | 0.59 | 1.36 | 2.74 |

### How far apart two registrations put the same point

|  | hemispheres | mean (mm) | 95 % below | largest |
| --- | --- | --- | --- | --- |
| msm and msm-bit | 3 | 0.92 | 2.07 | 3.54 |
| msm and msm-turn | 3 | 0.97 | 1.95 | 3.64 |
| ours and ours-bit | 12 | 0.00 | 0.00 | 0.02 |
| ours and ours-turn | 12 | 0.05 | 0.13 | 0.65 |
| freesurfer and msm | 12 | 4.50 | 9.66 | 17.57 |
| freesurfer and ours | 12 | 6.39 | 16.68 | 26.45 |
| msm and gentle | 12 | 4.13 | 9.51 | 13.35 |
| msm and ours | 12 | 6.09 | 14.32 | 21.42 |

### Speed

|  | 1 thread | 4 threads | 8 threads |
| --- | --- | --- | --- |
| FreeSurfer's `mris_register` (its recordings) | 513 | 281 |  |
| MSM (it has one thread) | 1852 |  |  |
| larmorx, the whole program with its files | 2.67 | 1.66 | 1.76 |
| larmorx, the registration alone | 1.79 | 0.90 | 0.82 |

Seconds a hemisphere, means. First estimates: the machine (32 logical processors) had a load of 46 from other jobs.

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
python -P ours.py gentle -- --shape 0.45 --area 0.8 --steep 50
python -P ours.py ours-bit --changed bit; python -P ours.py ours-turn --changed turn
for p in 0.1 0.2 0.3 0.5 0.8 1.5 3; do python -P ours.py price-$p -- --shape $p --area $p; done
python -P measure.py rotation freesurfer msm gentle ours price-* --distance msm msm-bit ...
python -P measure.py rotation freesurfer gentle ours --save-as {}-v8 --heads ds000005-v8 ...
python -P again.py rotation freesurfer msm gentle ours    # the same person twice
python -P timing.py                       # seconds at 1, 4 and 8 threads
python -P memory.py                       # the most memory; --msm beside a running originals.py msm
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
python -P lead.py rotation freesurfer gentle ours fine                        # where the parcels differ
# a standard of our own (standard_heads.json holds the choice of its sixty people; the calls: own_standard.py's text)
python -P standard_heads.py fetch; python -P prepare.py standard; python -P ours.py ours --heads standard
python -P own_standard.py make s1 --by ours; python -P own_standard.py heads standard table drawn new
python -P measure.py --shift ours own --heads drawn
# lesions of our own making, and real tumours with their masks (tumour_heads.json)
python -P lesions.py patches; python -P ours.py ours --heads drawn-patch; python -P ours.py ours-w --heads drawn-patch --weight outside
python -P lesions.py measure ours ours-w ... --heads drawn
python -P lesions.py make; python -P lesions.py surfaces                      # FreeSurfer 8.2.0's programs, an hour and more each
python -P originals.py fs ds000005-lesion ...; python -P originals.py msm ...; python -P originals.py weighted ...
python -P lesions.py measure freesurfer msm msm-weighted ours ours-w ...
python -P tumours.py fetch; python -P tumours.py weights; python -P prepare.py tumours; python -P originals.py fs tumours
python -P ours.py ours --heads tumours; python -P ours.py ours-w --heads patients --weight outside
python -P tumours.py measure freesurfer gentle gentle-w ours ours-w
python -P arriving.py turned              # spheres turned at random before the call
python -P arriving.py wrong               # what a wrong end looks like
python -P tables.py                       # results/, this page's and the record's tables; --check compares them
python -P picture.py                      # a picture a hemisphere, outside git
python -m larmorx_validation evidence surface-register --site <site>    # the documentation site's page, on a surface to turn
python -m larmorx_validation difftest --tools surface-register --budget 0.5   # random testing: what must hold for any input
```

`results/combined-drawn.json` is an earlier form of the standard of our own, from thirty-eight of the forty new people.
`curvature_reference.py` and `own_reference.py` keep an experiment: the curvature as a second map, with FreeSurfer's average
as the reference and with one of our own (their texts say how to run them).
