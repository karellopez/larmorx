# Surface registration (`lx.surface.register`): what was measured

`lx.surface.register` is LARMORX's own method, in MSM's place ([its API page](../api/surface-register.md),
[why it exists](../msm-patents.md)). It copies no program, so there is no original to be equal to. What
can be asked is whether it lays people's cortices on each other as well as the programs in use, and how
much it stretches them to do so. This page compares it with FreeSurfer's registration and with MSM on
people who were never used to choose its two prices.

## How it was measured

- **The people.** The two prices were chosen on six heads
  ([the bench](../../validation/investigations/surface-registration/README.md), with that first table).
  Two groups came afterwards, each chosen by a rule and written down before anything of them was downloaded. The prices were
  not touched.
  - *Forty people* of 21 public datasets of OpenNeuro, with OpenNeuro's own FreeSurfer results: of each kind (children, a
    teenager, adults, people over 60, 1.5 T and 7 T scanners, brain tumours) the first by number
    (`new_heads.json` beside the bench, with each file's checksum).
  - *Fifty healthy adults of Mindboggle-101* whose parcels were drawn by hand (Klein and Tourville,
    [Frontiers in Neuroscience 6:171, 2012](https://doi.org/10.3389/fnins.2012.00171); [CC BY 4.0](https://osf.io/nhtur)): the
    first ten by number of its five large groups (`drawn_heads.json`).
- **The programs.** *FreeSurfer*: `mris_register`'s result as each dataset's own FreeSurfer
  left it (6.0.1 to 7.3.2 for the forty, 5.0 and 5.1 for the fifty), carried from fsaverage to fsLR as sMRIPrep does. *MSM*: the program of fMRIPrep
  25.2.6's image with sMRIPrep's call and settings, on people also chosen by number, since it takes half an hour a
  hemisphere. *larmorx* and *larmorx, gentle*: the two values of `distortion`.
- **The numbers** are taken on fsLR's mesh of 32,000 points, the same for all. *Folds* are what every method
  raises, so they alone prove little. *Not seen* are maps no method was shown: thickness and grey-white
  contrast, after what each person's own folding explains is taken away, and where in the head a point of
  the standard comes to lie, once between two people and once against the standard's average head. That average was
  itself made with registrations that began from FreeSurfer's, so an offset all heads share with it counts for FreeSurfer; the
  distance between two people has no standard in it.
- **Parcels.** Those of `aparc` were drawn by FreeSurfer with its own registration and favour it. The parcels drawn by hand follow the
  sulci of each person's own surface, but the rater began from FreeSurfer's automatic ones and moved what was wrong: 87 % of the
  vertices still have the automatic parcel. They lean to FreeSurfer too, by an unknown but smaller amount.
- **Function.** Everybody in ds000228 saw the same short film in the scanner. Where two people's cortices are
  laid on each other rightly, their signals rise and fall together. No registration saw a signal, and
  no model of the film is needed. *One map a head* is how closely each place follows the mean of the whole
  cortex, whatever the person did.
- **The spread.** The standard errors are over people: how much a mean changes when each person is left out in
  turn with both hemispheres and all their pairs.

## What the numbers say

**Against MSM**, at MSM's own distortion (*larmorx, gentle*), on six of the forty, six of the fifty and seven who saw the film:

- The parcels drawn by hand agree better in all six people (84.5 % of the cortex against 83.7 %; every parcel counted alike 0.833 against 0.826),
  the film's signals in all seven.
- The folds agree better and the same points lie nearer to each other in the head, by 0.2 to 0.3 mm, in all twelve people.
- Thickness and contrast agree as well or better, within the error. The map of one number a place agrees a little less, within the error.
- The largest changes of shape are a little larger than MSM's (99 % of the surface below 0.51 instead of 0.48 on the fifty's six), and that
  is the one thing in which it is worse beyond two standard errors.

**Against FreeSurfer's registration** there is no single winner:

- *FreeSurfer is ahead in the hand-drawn parcels*, on the fifty healthy adults: 85.4 % of the cortex has the same parcel in two people,
  against 84.2 % after larmorx, 83.8 % after *gentle* and 76.9 % when the spheres are only turned. It is so in all but one of fifty people. The largest
  differences are in small parcels (the transverse temporal gyrus, the calcarine cortex) and along the cingulate; in the
  entorhinal cortex larmorx is ahead. How much of it is the labels' start from FreeSurfer's own is not known.
- *FreeSurfer is ahead in thickness* on these fifty (0.393 against 0.381), which no labelling can favour, and in the curvature, one of the maps it aligns. On
  the forty others thickness is a draw and the grey-white contrast agrees better after larmorx's in all 24 sound people.
- *larmorx is ahead in place*: the same point of the standard lies nearer in two people's heads, by 0.11 mm on the forty (without the two named below) and 0.16 mm
  on the fifty (49 of 50 people); on the bench's six heads, with FreeSurfer 8.2.0, FreeSurfer is nearer by 0.05 mm when the damaged one is left out. Against the standard's average head the order is the other way round on the fifty: larmorx differs from it by an offset that people
  share.
- *larmorx distorts less*: a little over half as much as FreeSurfer 6 and 7, well under half as much as FreeSurfer 5. Its folds agree with the standard's better than FreeSurfer 6's and 7's, and
  as well as FreeSurfer 5's.
- FreeSurfer's registration went wrong on one person with a tumour (`ds001226-PAT02`), larmorx's on none.

An earlier version of this page called it a draw, on the forty people alone. The fifty show that it is not: FreeSurfer's
registration, which aligns three maps, still lays small folds on each other better. More of the standard than its sulcal depth
(how variable each fold is, the amount of cortex, the curvature) closes a small part of the distance; that is
[an experiment](../../validation/investigations/surface-registration/README.md), not what `lx.surface.register` does today.

**Function** hardly tells the registrations apart. The evidence is of middling strength: 18 people, one film of
under six minutes, one scanner, no smoothing.

- Registering at all makes the film's signals agree better in every person. The film puts *gentle* first, then larmorx, MSM and FreeSurfer; the differences are
  a fifth to a third of what registering brings. The map of one number a place puts FreeSurfer first, then MSM, then larmorx.
- Between larmorx's two distortions the film speaks for *gentle* (eleven of the twelve adults), the map and the hand-drawn parcels for the default (by 0.4 % of the
  cortex, in all fifty people). More stretching lays more folds on each other and buys no function that can be seen here.
- In the five recorded heads the maps hardly agree after any registration (each person did something else in the
  scanner): that says nothing either way.

**A sphere may arrive in any position.** Twelve hemispheres were turned at random fifty times each: all 600 results have the same agreement
within 0.0003, and lie a few hundredths of a millimetre apart. Trying every rotation takes about a tenth of a second. Where the
surface lacks a part or holds a large tumour (`ds001226-PAT02`, `ds005454`) two or three places of some folds fit nearly as well,
and which one is found can depend on the position the sphere arrived in: 74 of 300 results differ in agreement by more than 0.002, most of
them by less than 0.01.

**A wrong end shows.** Laid on the other half's standard, or with a map that means nothing, the folds still end at an agreement of
up to 0.7; what tells it from a right end at either distortion is that no place stands out. The *ambiguity* was 0.70 or less in every hemisphere
laid rightly (92, both distortions) and 0.81 or more in all 480 wrong calls. larmorx warns above 0.75: it warned in every wrong call and, of the right ones, for no
hemisphere but the one with handles, for its handles.

**Triangles.** In every hemisphere whose surface is a sphere (all but one) no triangle of larmorx's result is turned over, also
where the person's sphere arrived with some. FreeSurfer and MSM turn a few over in most people. The one exception is a surface
FreeSurfer left with 146 handles (`ds001226-PAT03`, right): nothing can draw it on a sphere without folds,
and larmorx warns.

**What is not shown.** No hand-drawn parcels exist here that did not begin from FreeSurfer's. MSM ran on seventeen of them
(six of the forty's table, five more who saw the film, six of the fifty). Ninety people are not every scanner, age or illness; no infant is among them.

## Results

<!-- tables: made by tables.py -->

### FreeSurfer's registration and larmorx's on 26 new people (52 hemispheres)

|  | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.634 | 0.833 | 0.831 | **0.865** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.453 | 0.762 | 0.710 | **0.771** |
| folds: the same for the curvature (higher is better) | 0.092 | **0.335** | 0.257 | 0.311 |
| not seen: thickness, between two heads (higher is better) | 0.274 | 0.322 | 0.322 | **0.327** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.281 | 0.313 | 0.324 | **0.328** |
| not seen: distance of the same point in two heads (mm) (lower is better) | 8.14 | 6.99 | 6.72 | **6.65** |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.95 | 5.66 | 5.58 | **5.54** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.400 | 0.416 | **0.354** | 0.370 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.762 | 0.972 | 0.873 | 0.882 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.535 | 0.809 | 0.694 | 0.716 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.350 | **0.131** | 0.194 |
| area changed, 95 % below (lower is better) | 0.000 | 0.890 | **0.276** | 0.475 |
| area changed, 99 % below (lower is better) | 0.000 | 1.267 | **0.329** | 0.638 |
| shape changed, mean (lower is better) | 0.000 | 0.533 | **0.241** | 0.338 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.139 | **0.436** | 0.700 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.576 | **0.519** | 0.902 |
| triangles newly turned over, in all (lower is better) | 4 | 2105 | **132** | 217 |
| triangles turned over in the result, in all (lower is better) | 11484 | **10165** | 11512 | 11521 |

### larmorx less FreeSurfer, by people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0320 | 0.0078 | 25 of 26 | better |
| folds: agreement between two heads (sulcal depth) | +0.0090 | 0.0164 | 11 of 26 |  |
| folds: the same for the curvature | -0.0246 | 0.0102 | 1 of 26 | worse |
| not seen: thickness, between two heads | +0.0052 | 0.0102 | 9 of 26 |  |
| not seen: grey-white contrast, between two heads | +0.0153 | 0.0077 | 26 of 26 |  |
| not seen: distance of the same point in two heads (mm) | -0.3362 | 0.2369 | 26 of 26 |  |
| not seen: the same, from the standard's average head (mm) | -0.1236 | 0.1615 | 9 of 26 |  |
| not seen: amount of cortex at each point, from the average's | -0.0459 | 0.0046 | 26 of 26 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0901 | 0.0399 | 0 of 26 | worse |
| parcels of `aparc.a2009s` (the same) | -0.0933 | 0.0368 | 0 of 26 | worse |
| area changed, mean (1 = doubled or halved) | -0.1565 | 0.0052 | 26 of 26 | better |
| area changed, 95 % below | -0.4151 | 0.0160 | 26 of 26 | better |
| area changed, 99 % below | -0.6290 | 0.0254 | 26 of 26 | better |
| shape changed, mean | -0.1949 | 0.0110 | 26 of 26 | better |
| shape changed, 95 % below | -0.4394 | 0.0248 | 26 of 26 | better |
| shape changed, 99 % below | -0.6734 | 0.0391 | 26 of 26 | better |

### The same without two people (24 people)

Left out: `ds001226-PAT02` (FreeSurfer's registration lays the wrong folds on each other); `ds001226-PAT03` (the right surface has 146 handles: it is no sphere).

|  | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.647 | 0.844 | 0.837 | **0.868** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.477 | **0.783** | 0.719 | 0.776 |
| folds: the same for the curvature (higher is better) | 0.099 | **0.349** | 0.264 | 0.314 |
| not seen: thickness, between two heads (higher is better) | 0.281 | **0.337** | 0.330 | 0.333 |
| not seen: grey-white contrast, between two heads (higher is better) | 0.294 | 0.329 | 0.334 | **0.337** |
| not seen: distance of the same point in two heads (mm) (lower is better) | 7.82 | 6.62 | 6.56 | **6.50** |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.72 | **5.40** | 5.46 | 5.42 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.397 | 0.407 | **0.349** | 0.365 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.793 | 0.972 | 0.909 | 0.918 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.562 | 0.810 | 0.726 | 0.749 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.342 | **0.125** | 0.187 |
| area changed, 95 % below (lower is better) | 0.000 | 0.868 | **0.269** | 0.462 |
| area changed, 99 % below (lower is better) | 0.000 | 1.239 | **0.321** | 0.618 |
| shape changed, mean (lower is better) | 0.000 | 0.523 | **0.240** | 0.335 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.116 | **0.434** | 0.694 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.531 | **0.517** | 0.894 |
| triangles newly turned over, in all (lower is better) | 0 | 127 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 178 | **0** | **0** |

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0241 | 0.0029 | 23 of 24 | better |
| folds: agreement between two heads (sulcal depth) | -0.0074 | 0.0058 | 4 of 24 |  |
| folds: the same for the curvature | -0.0354 | 0.0044 | 0 of 24 | worse |
| not seen: thickness, between two heads | -0.0037 | 0.0067 | 2 of 24 |  |
| not seen: grey-white contrast, between two heads | +0.0086 | 0.0050 | 24 of 24 |  |
| not seen: distance of the same point in two heads (mm) | -0.1126 | 0.0514 | 22 of 24 | better |
| not seen: the same, from the standard's average head (mm) | +0.0283 | 0.0318 | 8 of 24 |  |
| not seen: amount of cortex at each point, from the average's | -0.0421 | 0.0031 | 24 of 24 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0542 | 0.0194 | 0 of 24 | worse |
| parcels of `aparc.a2009s` (the same) | -0.0610 | 0.0188 | 0 of 24 | worse |
| area changed, mean (1 = doubled or halved) | -0.1549 | 0.0055 | 24 of 24 | better |
| area changed, 95 % below | -0.4057 | 0.0153 | 24 of 24 | better |
| area changed, 99 % below | -0.6216 | 0.0269 | 24 of 24 | better |
| shape changed, mean | -0.1873 | 0.0089 | 24 of 24 | better |
| shape changed, 95 % below | -0.4223 | 0.0213 | 24 of 24 | better |
| shape changed, 99 % below | -0.6375 | 0.0322 | 24 of 24 | better |

### By group

Each cell: FreeSurfer (the dataset's own) / larmorx, gentle / larmorx.

| group | heads | folds' agreement | place in the head (mm) | area changed |
| --- | --- | --- | --- | --- |
| adult, 3 T | 6 | 0.842 / 0.838 / 0.867 | 5.22 / 5.27 / 5.25 | 0.33 / 0.12 / 0.18 |
| adult, 1.5 T | 4 | 0.842 / 0.837 / 0.868 | 5.21 / 5.35 / 5.29 | 0.35 / 0.12 / 0.18 |
| child, 3 T | 4 | 0.823 / 0.815 / 0.855 | 6.32 / 6.27 / 6.21 | 0.36 / 0.15 / 0.21 |
| over 60, 3 T | 5 | 0.856 / 0.851 / 0.878 | 5.20 / 5.32 / 5.30 | 0.34 / 0.12 / 0.18 |
| brain tumour, 3 T | 4 | 0.786 / 0.821 / 0.864 | 6.84 / 5.97 / 5.89 | 0.40 / 0.16 / 0.23 |
| adult, 7 T | 2 | 0.837 / 0.802 / 0.839 | 5.48 / 5.43 / 5.44 | 0.34 / 0.13 / 0.20 |
| teenager, 3 T | 1 | 0.847 / 0.835 / 0.868 | 5.45 / 5.67 / 5.53 | 0.33 / 0.13 / 0.20 |

### With MSM on six of them (`ds000108-01`, `ds000228-pixar001`, `ds000228-pixar123`, `ds001226-PAT01`, `ds002366-ER006`, `ds004056-01`)

|  | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.651 | 0.833 | 0.789 | 0.828 | **0.864** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.443 | 0.763 | 0.643 | 0.705 | **0.770** |
| folds: the same for the curvature (higher is better) | 0.092 | **0.331** | 0.249 | 0.253 | 0.307 |
| not seen: thickness, between two heads (higher is better) | 0.251 | 0.288 | 0.284 | 0.303 | **0.307** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.276 | 0.301 | 0.303 | **0.328** | 0.327 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 8.22 | 7.03 | 7.04 | 6.76 | **6.68** |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.78 | 5.61 | 5.80 | 5.57 | **5.52** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.389 | 0.421 | 0.356 | **0.349** | 0.369 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.748 | 0.971 | 0.899 | 0.853 | 0.860 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.523 | 0.807 | 0.702 | 0.669 | 0.690 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.351 | **0.119** | 0.125 | 0.190 |
| area changed, 95 % below (lower is better) | 0.000 | 0.889 | 0.271 | **0.268** | 0.476 |
| area changed, 99 % below (lower is better) | 0.000 | 1.265 | 0.331 | **0.320** | 0.633 |
| shape changed, mean (lower is better) | 0.000 | 0.551 | 0.248 | **0.246** | 0.341 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.182 | **0.438** | 0.443 | 0.705 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.623 | **0.505** | 0.526 | 0.910 |
| triangles newly turned over, in all (lower is better) | 0 | 16 | 18 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 16 | 18 | **0** | **0** |

### larmorx, gentle, less MSM, by people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0391 | 0.0120 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.0620 | 0.0204 | 6 of 6 | better |
| folds: the same for the curvature | +0.0040 | 0.0040 | 5 of 6 |  |
| not seen: thickness, between two heads | +0.0190 | 0.0216 | 6 of 6 |  |
| not seen: grey-white contrast, between two heads | +0.0250 | 0.0230 | 6 of 6 |  |
| not seen: distance of the same point in two heads (mm) | -0.2792 | 0.0403 | 6 of 6 | better |
| not seen: the same, from the standard's average head (mm) | -0.2319 | 0.0432 | 6 of 6 | better |
| not seen: amount of cortex at each point, from the average's | -0.0073 | 0.0040 | 6 of 6 |  |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0456 | 0.0581 | 0 of 6 |  |
| parcels of `aparc.a2009s` (the same) | -0.0334 | 0.0530 | 0 of 6 |  |
| area changed, mean (1 = doubled or halved) | +0.0058 | 0.0042 | 2 of 6 |  |
| area changed, 95 % below | -0.0027 | 0.0112 | 3 of 6 |  |
| area changed, 99 % below | -0.0109 | 0.0153 | 4 of 6 |  |
| shape changed, mean | -0.0020 | 0.0064 | 2 of 6 |  |
| shape changed, 95 % below | +0.0052 | 0.0129 | 2 of 6 |  |
| shape changed, 99 % below | +0.0210 | 0.0179 | 1 of 6 |  |

### larmorx less MSM, by people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0749 | 0.0183 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.1269 | 0.0331 | 6 of 6 | better |
| folds: the same for the curvature | +0.0574 | 0.0119 | 6 of 6 | better |
| not seen: thickness, between two heads | +0.0225 | 0.0226 | 6 of 6 |  |
| not seen: grey-white contrast, between two heads | +0.0238 | 0.0186 | 6 of 6 |  |
| not seen: distance of the same point in two heads (mm) | -0.3618 | 0.0979 | 6 of 6 | better |
| not seen: the same, from the standard's average head (mm) | -0.2846 | 0.0835 | 6 of 6 | better |
| not seen: amount of cortex at each point, from the average's | +0.0128 | 0.0008 | 0 of 6 | worse |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0385 | 0.0619 | 0 of 6 |  |
| parcels of `aparc.a2009s` (the same) | -0.0124 | 0.0539 | 5 of 6 |  |
| area changed, mean (1 = doubled or halved) | +0.0709 | 0.0067 | 0 of 6 | worse |
| area changed, 95 % below | +0.2048 | 0.0209 | 0 of 6 | worse |
| area changed, 99 % below | +0.3013 | 0.0244 | 0 of 6 | worse |
| shape changed, mean | +0.0929 | 0.0068 | 0 of 6 | worse |
| shape changed, 95 % below | +0.2673 | 0.0172 | 0 of 6 | worse |
| shape changed, 99 % below | +0.4046 | 0.0281 | 0 of 6 | worse |

### Parcels drawn by hand: 50 people (100 hemispheres)

|  | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** (higher is better) | 0.769 | 0.854 | 0.838 | 0.842 |
| **the same, every parcel counted alike (Dice)** (higher is better) | 0.750 | 0.845 | 0.826 | 0.831 |
| folds: agreement with the standard's (higher is better) | 0.684 | 0.873 | 0.843 | 0.872 |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.508 | 0.819 | 0.723 | 0.776 |
| folds: the same for the curvature (higher is better) | 0.113 | 0.449 | 0.271 | 0.315 |
| not seen: thickness, between two heads (higher is better) | 0.328 | 0.393 | 0.378 | 0.381 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 7.58 | 6.75 | 6.61 | 6.58 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.49 | 5.24 | 5.48 | 5.46 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.343 | 0.400 | 0.301 | 0.316 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.830 | 0.970 | 0.919 | 0.926 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.392 | 0.110 | 0.169 |
| area changed, 95 % below (lower is better) | 0.000 | 0.972 | 0.243 | 0.422 |
| area changed, 99 % below (lower is better) | 0.000 | 1.388 | 0.296 | 0.571 |
| shape changed, mean (lower is better) | 0.000 | 0.688 | 0.239 | 0.327 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.483 | 0.433 | 0.687 |
| shape changed, 99 % below (lower is better) | 0.000 | 2.014 | 0.516 | 0.889 |
| triangles newly turned over, in all (lower is better) | 0 | 974 | 0 | 0 |
| triangles turned over in the result, in all (lower is better) | 0 | 1696 | 0 | 0 |

### larmorx, gentle, less FreeSurfer, the same people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | -0.0167 | 0.0010 | 0 of 50 | worse |
| **the same, every parcel counted alike (Dice)** | -0.0190 | 0.0010 | 0 of 50 | worse |
| folds: agreement with the standard's | -0.0306 | 0.0013 | 0 of 50 | worse |
| folds: agreement between two heads (sulcal depth) | -0.0962 | 0.0026 | 0 of 50 | worse |
| folds: the same for the curvature | -0.1774 | 0.0024 | 0 of 50 | worse |
| not seen: thickness, between two heads | -0.0157 | 0.0011 | 0 of 50 | worse |
| not seen: distance of the same point in two heads (mm) | -0.1423 | 0.0206 | 49 of 50 | better |
| not seen: the same, from the standard's average head (mm) | +0.2424 | 0.0184 | 2 of 50 | worse |
| not seen: amount of cortex at each point, from the average's | -0.0998 | 0.0017 | 50 of 50 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0514 | 0.0014 | 0 of 50 | worse |
| area changed, mean (1 = doubled or halved) | -0.2816 | 0.0024 | 50 of 50 | better |
| area changed, 95 % below | -0.7296 | 0.0056 | 50 of 50 | better |
| area changed, 99 % below | -1.0921 | 0.0099 | 50 of 50 | better |
| shape changed, mean | -0.4491 | 0.0060 | 50 of 50 | better |
| shape changed, 95 % below | -1.0503 | 0.0136 | 50 of 50 | better |
| shape changed, 99 % below | -1.4976 | 0.0200 | 50 of 50 | better |

### larmorx less FreeSurfer, the same people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | -0.0123 | 0.0010 | 1 of 50 | worse |
| **the same, every parcel counted alike (Dice)** | -0.0143 | 0.0009 | 0 of 50 | worse |
| folds: agreement with the standard's | -0.0015 | 0.0008 | 25 of 50 |  |
| folds: agreement between two heads (sulcal depth) | -0.0439 | 0.0018 | 0 of 50 | worse |
| folds: the same for the curvature | -0.1338 | 0.0024 | 0 of 50 | worse |
| not seen: thickness, between two heads | -0.0126 | 0.0011 | 0 of 50 | worse |
| not seen: distance of the same point in two heads (mm) | -0.1641 | 0.0208 | 49 of 50 | better |
| not seen: the same, from the standard's average head (mm) | +0.2218 | 0.0184 | 2 of 50 | worse |
| not seen: amount of cortex at each point, from the average's | -0.0841 | 0.0015 | 50 of 50 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0448 | 0.0014 | 0 of 50 | worse |
| area changed, mean (1 = doubled or halved) | -0.2228 | 0.0023 | 50 of 50 | better |
| area changed, 95 % below | -0.5499 | 0.0057 | 50 of 50 | better |
| area changed, 99 % below | -0.8173 | 0.0102 | 50 of 50 | better |
| shape changed, mean | -0.3607 | 0.0054 | 50 of 50 | better |
| shape changed, 95 % below | -0.7959 | 0.0126 | 50 of 50 | better |
| shape changed, 99 % below | -1.1247 | 0.0181 | 50 of 50 | better |

### larmorx, gentle, less larmorx, the same people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | -0.0043 | 0.0004 | 0 of 50 | worse |
| **the same, every parcel counted alike (Dice)** | -0.0047 | 0.0004 | 0 of 50 | worse |
| folds: agreement with the standard's | -0.0291 | 0.0007 | 0 of 50 | worse |
| folds: agreement between two heads (sulcal depth) | -0.0523 | 0.0013 | 0 of 50 | worse |
| folds: the same for the curvature | -0.0435 | 0.0007 | 0 of 50 | worse |
| not seen: thickness, between two heads | -0.0031 | 0.0004 | 0 of 50 | worse |
| not seen: distance of the same point in two heads (mm) | +0.0218 | 0.0075 | 7 of 50 | worse |
| not seen: the same, from the standard's average head (mm) | +0.0206 | 0.0063 | 18 of 50 | worse |
| not seen: amount of cortex at each point, from the average's | -0.0157 | 0.0004 | 50 of 50 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0066 | 0.0005 | 0 of 50 | worse |
| area changed, mean (1 = doubled or halved) | -0.0588 | 0.0008 | 50 of 50 | better |
| area changed, 95 % below | -0.1797 | 0.0020 | 50 of 50 | better |
| area changed, 99 % below | -0.2749 | 0.0036 | 50 of 50 | better |
| shape changed, mean | -0.0884 | 0.0012 | 50 of 50 | better |
| shape changed, 95 % below | -0.2545 | 0.0035 | 50 of 50 | better |
| shape changed, 99 % below | -0.3729 | 0.0054 | 50 of 50 | better |

### Parcel by parcel (Dice between two people)

| parcel | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx | larmorx, gentle less FreeSurfer (the dataset's own) | standard error | better for |
| --- | --- | --- | --- | --- | --- | --- | --- |
| transversetemporal | 0.601 | 0.881 | 0.805 | 0.818 | -0.077 | 0.008 | 0 |
| pericalcarine | 0.665 | 0.898 | 0.845 | 0.864 | -0.052 | 0.005 | 0 |
| caudalmiddlefrontal | 0.778 | 0.896 | 0.856 | 0.865 | -0.041 | 0.003 | 0 |
| isthmuscingulate | 0.758 | 0.922 | 0.886 | 0.892 | -0.036 | 0.004 | 0 |
| caudalanteriorcingulate | 0.726 | 0.786 | 0.751 | 0.749 | -0.035 | 0.004 | 0 |
| medialorbitofrontal | 0.770 | 0.869 | 0.841 | 0.844 | -0.028 | 0.003 | 0 |
| parsorbitalis | 0.506 | 0.620 | 0.592 | 0.599 | -0.028 | 0.007 | 4 |
| lingual | 0.846 | 0.936 | 0.912 | 0.915 | -0.024 | 0.003 | 0 |
| parahippocampal | 0.802 | 0.917 | 0.893 | 0.896 | -0.024 | 0.003 | 1 |
| posteriorcingulate | 0.830 | 0.903 | 0.880 | 0.881 | -0.023 | 0.003 | 1 |
| cuneus | 0.701 | 0.823 | 0.800 | 0.802 | -0.023 | 0.004 | 1 |
| rostralanteriorcingulate | 0.644 | 0.757 | 0.735 | 0.743 | -0.022 | 0.006 | 5 |
| precuneus | 0.821 | 0.904 | 0.884 | 0.890 | -0.020 | 0.002 | 0 |
| paracentral | 0.778 | 0.879 | 0.860 | 0.869 | -0.019 | 0.003 | 2 |
| fusiform | 0.763 | 0.828 | 0.810 | 0.813 | -0.018 | 0.003 | 3 |
| inferiortemporal | 0.761 | 0.821 | 0.803 | 0.806 | -0.018 | 0.003 | 3 |
| rostralmiddlefrontal | 0.785 | 0.837 | 0.820 | 0.825 | -0.017 | 0.003 | 1 |
| lateraloccipital | 0.792 | 0.828 | 0.813 | 0.813 | -0.015 | 0.003 | 3 |
| superiortemporal | 0.834 | 0.904 | 0.891 | 0.894 | -0.013 | 0.002 | 3 |
| middletemporal | 0.789 | 0.849 | 0.836 | 0.841 | -0.012 | 0.003 | 5 |
| precentral | 0.785 | 0.902 | 0.890 | 0.892 | -0.012 | 0.003 | 3 |
| lateralorbitofrontal | 0.825 | 0.888 | 0.877 | 0.879 | -0.011 | 0.003 | 3 |
| parsopercularis | 0.658 | 0.760 | 0.749 | 0.754 | -0.010 | 0.005 | 11 |
| superiorparietal | 0.771 | 0.847 | 0.837 | 0.845 | -0.010 | 0.002 | 4 |
| supramarginal | 0.759 | 0.819 | 0.810 | 0.815 | -0.009 | 0.005 | 12 |
| postcentral | 0.776 | 0.892 | 0.884 | 0.887 | -0.008 | 0.004 | 3 |
| parstriangularis | 0.627 | 0.692 | 0.686 | 0.690 | -0.006 | 0.005 | 19 |
| inferiorparietal | 0.783 | 0.824 | 0.819 | 0.822 | -0.005 | 0.004 | 14 |
| superiorfrontal | 0.825 | 0.853 | 0.848 | 0.852 | -0.005 | 0.001 | 6 |
| insula | 0.845 | 0.939 | 0.936 | 0.936 | -0.003 | 0.001 | 10 |
| entorhinal | 0.629 | 0.720 | 0.759 | 0.761 | +0.039 | 0.013 | 46 |

### Parcels drawn by hand, with MSM on six of them (`HLN-12-1`, `HLN-12-2`, `MMRR-21-1`, `NKI-RS-22-1`, `NKI-TRT-20-1`, `OASIS-TRT-20-1`)

|  | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** (higher is better) | 0.776 | 0.862 | 0.837 | 0.845 | 0.850 |
| **the same, every parcel counted alike (Dice)** (higher is better) | 0.764 | 0.849 | 0.826 | 0.833 | 0.837 |
| folds: agreement with the standard's (higher is better) | 0.716 | 0.882 | 0.829 | 0.855 | 0.881 |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.534 | 0.834 | 0.711 | 0.748 | 0.794 |
| folds: the same for the curvature (higher is better) | 0.130 | 0.470 | 0.299 | 0.302 | 0.342 |
| not seen: thickness, between two heads (higher is better) | 0.344 | 0.411 | 0.395 | 0.394 | 0.397 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 7.29 | 6.38 | 6.44 | 6.24 | 6.19 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.08 | 5.02 | 5.39 | 5.25 | 5.24 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.338 | 0.393 | 0.303 | 0.298 | 0.313 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.837 | 0.970 | 0.911 | 0.925 | 0.932 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.390 | 0.099 | 0.102 | 0.160 |
| area changed, 95 % below (lower is better) | 0.000 | 0.957 | 0.232 | 0.235 | 0.408 |
| area changed, 99 % below (lower is better) | 0.000 | 1.374 | 0.290 | 0.291 | 0.556 |
| shape changed, mean (lower is better) | 0.000 | 0.667 | 0.231 | 0.234 | 0.316 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.433 | 0.410 | 0.426 | 0.661 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.942 | 0.476 | 0.514 | 0.861 |
| triangles newly turned over, in all (lower is better) | 0 | 33 | 39 | 0 | 0 |
| triangles turned over in the result, in all (lower is better) | 0 | 35 | 41 | 0 | 0 |

### larmorx, gentle, less MSM, the same six

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | +0.0088 | 0.0017 | 6 of 6 | better |
| **the same, every parcel counted alike (Dice)** | +0.0079 | 0.0017 | 6 of 6 | better |
| folds: agreement with the standard's | +0.0259 | 0.0013 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.0375 | 0.0009 | 6 of 6 | better |
| folds: the same for the curvature | +0.0028 | 0.0035 | 4 of 6 |  |
| not seen: thickness, between two heads | -0.0009 | 0.0021 | 2 of 6 |  |
| not seen: distance of the same point in two heads (mm) | -0.1934 | 0.0346 | 6 of 6 | better |
| not seen: the same, from the standard's average head (mm) | -0.1421 | 0.0370 | 6 of 6 | better |
| not seen: amount of cortex at each point, from the average's | -0.0053 | 0.0007 | 6 of 6 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | +0.0136 | 0.0019 | 6 of 6 | better |
| area changed, mean (1 = doubled or halved) | +0.0030 | 0.0022 | 1 of 6 |  |
| area changed, 95 % below | +0.0032 | 0.0067 | 2 of 6 |  |
| area changed, 99 % below | +0.0014 | 0.0111 | 4 of 6 |  |
| shape changed, mean | +0.0027 | 0.0020 | 2 of 6 |  |
| shape changed, 95 % below | +0.0167 | 0.0054 | 1 of 6 | worse |
| shape changed, 99 % below | +0.0376 | 0.0084 | 0 of 6 | worse |

### larmorx less MSM, the same six

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | +0.0138 | 0.0017 | 6 of 6 | better |
| **the same, every parcel counted alike (Dice)** | +0.0117 | 0.0017 | 6 of 6 | better |
| folds: agreement with the standard's | +0.0522 | 0.0026 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.0836 | 0.0020 | 6 of 6 | better |
| folds: the same for the curvature | +0.0428 | 0.0040 | 6 of 6 | better |
| not seen: thickness, between two heads | +0.0018 | 0.0032 | 4 of 6 |  |
| not seen: distance of the same point in two heads (mm) | -0.2429 | 0.0516 | 6 of 6 | better |
| not seen: the same, from the standard's average head (mm) | -0.1594 | 0.0512 | 5 of 6 | better |
| not seen: amount of cortex at each point, from the average's | +0.0096 | 0.0018 | 0 of 6 | worse |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | +0.0205 | 0.0015 | 6 of 6 | better |
| area changed, mean (1 = doubled or halved) | +0.0609 | 0.0043 | 0 of 6 | worse |
| area changed, 95 % below | +0.1755 | 0.0136 | 0 of 6 | worse |
| area changed, 99 % below | +0.2666 | 0.0192 | 0 of 6 | worse |
| shape changed, mean | +0.0849 | 0.0047 | 0 of 6 | worse |
| shape changed, 95 % below | +0.2515 | 0.0113 | 0 of 6 | worse |
| shape changed, 99 % below | +0.3846 | 0.0231 | 0 of 6 | worse |

### Function: 18 people who saw the same film

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| the film: two people's series at the places it drives | 0.0808 | 0.0855 | **0.0877** | 0.0869 |
| the film: over the whole cortex | 0.0313 | 0.0325 | **0.0335** | 0.0333 |
| one map a head (how closely each place follows the whole cortex) | 0.1208 | **0.1420** | 0.1360 | 0.1378 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0014 | 0.0007 | 17 of 18 |
| larmorx less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0007 | 0.0005 | 16 of 18 |
| larmorx less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0042 | 0.0014 | 2 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0022 | 0.0006 | 17 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0010 | 0.0005 | 18 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0060 | 0.0016 | 0 of 18 |
| larmorx less only turned (the start) | the film: two people's series at the places it drives | +0.0061 | 0.0019 | 18 of 18 |
| larmorx less only turned (the start) | the film: over the whole cortex | +0.0020 | 0.0007 | 18 of 18 |
| larmorx less only turned (the start) | one map a head (how closely each place follows the whole cortex) | +0.0170 | 0.0040 | 18 of 18 |

The same among the twelve adults alone:

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0004 | 0.0008 | 8 of 12 |
| larmorx less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0000 | 0.0002 | 7 of 12 |
| larmorx less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0035 | 0.0018 | 1 of 12 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0013 | 0.0010 | 10 of 12 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0003 | 0.0004 | 8 of 12 |
| larmorx, gentle less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0050 | 0.0017 | 0 of 12 |
| larmorx less larmorx, gentle | the film: two people's series at the places it drives | -0.0009 | 0.0004 | 1 of 12 |
| larmorx less larmorx, gentle | the film: over the whole cortex | -0.0003 | 0.0002 | 1 of 12 |
| larmorx less larmorx, gentle | one map a head (how closely each place follows the whole cortex) | +0.0014 | 0.0011 | 9 of 12 |

### Function, with MSM: 7 of them

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| the film: two people's series at the places it drives | 0.0910 | 0.0977 | 0.0996 | **0.1031** | 0.1020 |
| the film: over the whole cortex | 0.0347 | 0.0360 | 0.0364 | **0.0379** | 0.0375 |
| one map a head (how closely each place follows the whole cortex) | 0.1299 | **0.1621** | 0.1556 | 0.1503 | 0.1518 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx, gentle less MSM (fMRIPrep's) | the film: two people's series at the places it drives | +0.0035 | 0.0019 | 7 of 7 |
| larmorx, gentle less MSM (fMRIPrep's) | the film: over the whole cortex | +0.0015 | 0.0013 | 7 of 7 |
| larmorx, gentle less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | -0.0053 | 0.0059 | 0 of 7 |
| larmorx less MSM (fMRIPrep's) | the film: two people's series at the places it drives | +0.0024 | 0.0025 | 7 of 7 |
| larmorx less MSM (fMRIPrep's) | the film: over the whole cortex | +0.0011 | 0.0015 | 6 of 7 |
| larmorx less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | -0.0039 | 0.0054 | 2 of 7 |
| FreeSurfer (the dataset's own) less MSM (fMRIPrep's) | the film: two people's series at the places it drives | -0.0019 | 0.0017 | 1 of 7 |
| FreeSurfer (the dataset's own) less MSM (fMRIPrep's) | the film: over the whole cortex | -0.0003 | 0.0007 | 2 of 7 |
| FreeSurfer (the dataset's own) less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | +0.0065 | 0.0020 | 7 of 7 |

### Function in five of the six recorded heads (each with whatever it did in the scanner; their FreeSurfer is 8.2.0)

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| one map a head (how closely each place follows the whole cortex) | 0.0333 | 0.0363 | 0.0387 | 0.0443 | **0.0459** |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx, gentle less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | +0.0056 | 0.0063 | 5 of 5 |
| larmorx less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | +0.0096 | 0.0108 | 5 of 5 |

### Spheres that arrive in any position

| hemisphere | folds' agreement as it arrives | after a random turn | within 0.002 of it | distance of the results (mm), middle | largest |
| --- | --- | --- | --- | --- | --- |
| ds000108-01 L | 0.8724 | 0.8723 to 0.8725 | 50 of 50 | 0.02 | 0.03 |
| ds000108-01 R | 0.8822 | 0.8821 to 0.8822 | 50 of 50 | 0.01 | 0.02 |
| ds000228-pixar001 L | 0.8363 | 0.8362 to 0.8364 | 50 of 50 | 0.06 | 0.17 |
| ds000228-pixar001 R | 0.8336 | 0.8333 to 0.8337 | 50 of 50 | 0.04 | 0.13 |
| ds000228-pixar123 L | 0.8722 | 0.8722 to 0.8722 | 50 of 50 | 0.03 | 0.06 |
| ds000228-pixar123 R | 0.8683 | 0.8683 to 0.8684 | 50 of 50 | 0.04 | 0.08 |
| ds001226-PAT01 L | 0.9074 | 0.9074 to 0.9075 | 50 of 50 | 0.01 | 0.02 |
| ds001226-PAT01 R | 0.9152 | 0.9151 to 0.9152 | 50 of 50 | 0.02 | 0.03 |
| ds001226-PAT02 L | 0.8689 | 0.8686 to 0.8690 | 50 of 50 | 0.11 | 0.25 |
| ds001226-PAT02 R | 0.8379 | 0.8378 to 0.8474 | 13 of 50 | 2.75 | 3.05 |
| ds001226-PAT03 L | 0.8811 | 0.8810 to 0.8812 | 50 of 50 | 0.03 | 0.06 |
| ds001226-PAT03 R | 0.8229 | 0.8203 to 0.8232 | 40 of 50 | 0.22 | 0.47 |
| ds002366-ER006 L | 0.8801 | 0.8801 to 0.8801 | 50 of 50 | 0.01 | 0.02 |
| ds002366-ER006 R | 0.8761 | 0.8761 to 0.8762 | 50 of 50 | 0.02 | 0.03 |
| ds004056-01 L | 0.8300 | 0.8298 to 0.8300 | 50 of 50 | 0.05 | 0.10 |
| ds004056-01 R | 0.8267 | 0.8264 to 0.8267 | 50 of 50 | 0.04 | 0.10 |
| ds005454 L | 0.8621 | 0.8327 to 0.8622 | 45 of 50 | 0.11 | 13.03 |
| ds005454 R | 0.7943 | 0.7897 to 0.8062 | 28 of 50 | 0.49 | 6.54 |

### What a wrong end looks like: forty new people, both halves

|  |  | folds' agreement: lowest / middle / highest | ambiguity: the same | warned of |
| --- | --- | --- | --- | --- |
| larmorx | laid rightly | 0.82 / 0.87 / 0.92 | 0.18 / 0.30 / 0.49 | 1 of 80 |
| larmorx | from the best place elsewhere | 0.54 / 0.60 / 0.67 |  |  |
| larmorx | from the second one | 0.54 / 0.59 / 0.66 |  |  |
| larmorx | the other half of the brain | 0.55 / 0.62 / 0.72 | 0.81 / 0.96 / 1.00 | 80 of 80 |
| larmorx | the map's sign turned | 0.50 / 0.56 / 0.63 | 0.90 / 0.98 / 1.00 | 80 of 80 |
| larmorx | smooth noise for a map | 0.33 / 0.48 / 0.55 | 0.84 / 0.97 / 1.00 | 80 of 80 |
| larmorx, gentle | laid rightly | 0.73 / 0.84 / 0.90 | 0.17 / 0.29 / 0.70 | 1 of 80 |
| larmorx, gentle | from the best place elsewhere | 0.37 / 0.45 / 0.52 |  |  |
| larmorx, gentle | from the second one | 0.36 / 0.46 / 0.51 |  |  |
| larmorx, gentle | the other half of the brain | 0.40 / 0.48 / 0.59 | 0.82 / 0.96 / 1.00 | 80 of 80 |
| larmorx, gentle | the map's sign turned | 0.34 / 0.41 / 0.50 | 0.92 / 0.98 / 1.00 | 80 of 80 |
| larmorx, gentle | smooth noise for a map | 0.23 / 0.34 / 0.41 | 0.88 / 0.97 / 1.00 | 80 of 80 |

### The people

| dataset | person | age | group | FreeSurfer | used for |
| --- | --- | --- | --- | --- | --- |
| ds000102 | sub-01 | 22 | adult, 3 T | 6.0.1 | the table |
| ds000108 | sub-01 | 29 | adult, 1.5 T | 6.0.1 | the table, MSM |
| ds000120 | sub-01 | 9 | child, 3 T | 6.0.1 | the table |
| ds000203 | sub-01 | 35 | adult, 1.5 T | 7.2.0 | the table |
| ds000228 | sub-pixar001 | 5 | child, 3 T | 6.0.1 | the table, the film, MSM |
| ds000228 | sub-pixar002 | 5 | child, 3 T | 6.0.1 | the table, the film |
| ds000228 | sub-pixar003 | 4 | child, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar004 | 4 | child, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar005 | 5 | child, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar006 | 4 | child, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar123 | 27 | adult, 3 T | 6.0.1 | the table, the film, MSM |
| ds000228 | sub-pixar124 | 33 | adult, 3 T | 6.0.1 | the table, the film, MSM |
| ds000228 | sub-pixar125 | 31 | adult, 3 T | 6.0.1 | the film, MSM |
| ds000228 | sub-pixar126 | 19 | adult, 3 T | 6.0.1 | the film, MSM |
| ds000228 | sub-pixar127 | 23 | adult, 3 T | 6.0.1 | the film, MSM |
| ds000228 | sub-pixar128 | 27 | adult, 3 T | 6.0.1 | the film, MSM |
| ds000228 | sub-pixar129 | 23 | adult, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar130 | 21 | adult, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar131 | 39 | adult, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar132 | 22 | adult, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar133 | 21 | adult, 3 T | 6.0.1 | the film |
| ds000228 | sub-pixar134 | 25 | adult, 3 T | 6.0.1 | the film |
| ds000243 | sub-001 | 25 | adult, 3 T | 6.0.1 | the table |
| ds000245 | sub-CTL01 | 62 | over 60, 3 T | 6.0.1 | the table |
| ds001226 | sub-PAT01 | 67 | brain tumour, 3 T | 6.0.1 | the table, MSM |
| ds001226 | sub-PAT02 | 49 | brain tumour, 3 T | 6.0.1 | the table |
| ds001226 | sub-PAT03 | 60 | brain tumour, 3 T | 6.0.1 | the table |
| ds001734 | sub-001 | 24 | adult, 3 T | 6.0.1 | the table |
| ds002366 | sub-ER006 | 81 | over 60, 3 T | 7.3.2 | the table, MSM |
| ds002422 | sub-01 | 59 | adult, 1.5 T | 6.0.1 | the table |
| ds002776 | sub-01 | 23 | adult, 7 T | 7.3.2 | the table |
| ds002872 | sub-04 | 71 | over 60, 3 T | 7.3.2 | the table |
| ds003500 | sub-213 | 21 | adult, 1.5 T | 7.2.0 | the table |
| ds004056 | sub-01 | 20 | adult, 7 T | 7.3.2 | the table, MSM |
| ds004219 | sub-01 | 17 | teenager, 3 T | 7.3.2 | the table |
| ds004496 | sub-01 | 22 | adult, 3 T | 7.3.2 | the table |
| ds004697 | sub-001 | 9 | child, 3 T | 7.3.2 | the table |
| ds004725 | sub-21002 | 72 | over 60, 3 T | 7.3.2 | the table |
| ds005374 | sub-0n9ge8 | 71 | over 60, 3 T | 7.3.2 | the table |
| ds005597 | sub-RS008 | not given | brain tumour, 3 T | 7.3.2 | the table |

<!-- end of the tables -->

## Running it again

The bench's page says how; the tables are written by its `tables.py`, and `tables.py --check` compares them with
the measurements kept beside it (`validation/investigations/surface-registration/results/`).
