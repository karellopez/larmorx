# Surface registration (`lx.surface.register`): what was measured

`lx.surface.register` is LARMORX's own method, in MSM's place ([its API page](../api/surface-register.md),
[why it exists](../msm-patents.md)). It copies no program, so there is no original to be equal to. What
can be asked is whether it lays people's cortices on each other as well as the programs in use, and how
much it stretches them to do so. This page compares it with FreeSurfer's registration and with MSM on
people who were never used to choose its two prices.

## How it was measured

- **The people.** The two prices were chosen on six heads
  ([the bench](../../validation/investigations/surface-registration/README.md), with that first table).
  The forty here were chosen afterwards by a rule, before anything of them was downloaded: of each group
  (children, a teenager, adults, people over 60, 1.5 T and 7 T scanners, brain tumours) the first people
  by number in public datasets of OpenNeuro, with OpenNeuro's own FreeSurfer results. The list, with each
  file's checksum, is `new_heads.json` beside the bench. The prices were not touched.
- **The programs.** *FreeSurfer*: `mris_register`'s result as each dataset's own FreeSurfer (6.0.1 to 7.3.2)
  left it, carried from fsaverage to fsLR as sMRIPrep does. *MSM*: the program of fMRIPrep 25.2.6's image with
  sMRIPrep's call and settings, on people also chosen by number, since it takes half an hour a
  hemisphere. *larmorx* and *larmorx, gentle*: the two values of `distortion`.
- **The numbers** are taken on fsLR's mesh of 32,000 points, the same for all. *Folds* are what every method
  raises, so they alone prove little. *Not seen* are maps no method was shown: thickness and grey-white
  contrast, after what each person's own folding explains is taken away, and where in the head a point of
  the standard comes to lie. *Parcels* were drawn by FreeSurfer with its own registration and favour it.
- **Function.** Everybody in ds000228 saw the same short film in the scanner. Where two people's cortices are
  laid on each other rightly, their signals rise and fall together. No registration saw a signal, and
  no model of the film is needed. *One map a head* is how closely each place follows the mean of the whole
  cortex, whatever the person did.
- **The spread.** The standard errors are over people: how much a mean changes when each person is left out in
  turn with both hemispheres and all their pairs.

## What the numbers say

**Against FreeSurfer's registration**, on people it never saw, the first table's picture holds:

- The folds agree better with the standard in all but one of 26 people, at a little over half the distortion.
- Between two people it is a draw. Where every registration and surface is sound (24 people) the sulcal depth,
  the thickness and the place in the head agree equally well within their errors; the grey-white contrast a little
  better after larmorx's (within two standard errors), the curvature clearly better after FreeSurfer's, which aligns it (larmorx sees the
  sulcal depth alone).
- FreeSurfer's registration went wrong on one person with a tumour (`ds001226-PAT02`), larmorx's on none.

**Against MSM**, on six of them: at MSM's own distortion (*larmorx, gentle*) the folds agree better, and the same
points lie nearer to each other in the head, in all six people. Thickness and contrast agree better in all six too, but
by less than two standard errors. FreeSurfer's parcels agree a little less, also within the error; they
lean to MSM, which starts from the rotation of FreeSurfer's registration. The largest changes of shape are a
little larger than MSM's.

**Function** hardly tells the registrations apart. The evidence is of middling strength: 18 people, one film of
under six minutes, one scanner, no smoothing.

- Registering at all makes the film's signals agree better in every person. Between larmorx's registration and
  FreeSurfer's the difference is a fifth of that gain: in larmorx's favour over all 18 people, absent among the
  twelve adults alone. The map of one number a place agrees a little better after FreeSurfer's, in nearly
  every person.
- By the film the gentle distortion serves function at least as well as the moderate one, and better in all twelve adults;
  by the map the moderate one is a little ahead, within the error. More stretching lays folds on each other, and
  buys no function that can be seen here. That speaks for *gentle* in larmorprepx, without deciding it.
- In the five recorded heads the maps hardly agree after any registration (each person did something else in the
  scanner): that says nothing either way.
- MSM has not been judged by the film yet.

**Triangles.** In every hemisphere whose surface is a sphere (all but one) no triangle of larmorx's result is turned over, also
where the person's sphere arrived with some. FreeSurfer and MSM turn a few over in most people. The one exception is a surface
FreeSurfer left with 146 handles (`ds001226-PAT03`, right): nothing can draw it on a sphere without folds,
and larmorx warns.

**What is not shown.** The parcels are FreeSurfer's own; parcels drawn by hand were not tried. MSM ran on six people
only. Forty people of 21 datasets are not every scanner, age or illness; no infant is among them.

## Results

<!-- tables: made by tables.py -->

### FreeSurfer's registration and larmorx's on 26 new people (52 hemispheres)

|  | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.652 | 0.833 | 0.831 | **0.865** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.475 | 0.762 | 0.708 | **0.771** |
| folds: the same for the curvature (higher is better) | 0.102 | **0.335** | 0.257 | 0.311 |
| not seen: thickness, between two heads (higher is better) | 0.280 | 0.322 | 0.320 | **0.327** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.286 | 0.313 | 0.321 | **0.328** |
| not seen: distance of the same point in the head (mm) (lower is better) | 6.84 | 5.66 | 5.59 | **5.54** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.395 | 0.416 | **0.353** | 0.370 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.770 | 0.972 | 0.878 | 0.882 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.548 | 0.809 | 0.699 | 0.716 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.350 | **0.129** | 0.194 |
| area changed, 95 % below (lower is better) | 0.000 | 0.890 | **0.275** | 0.475 |
| area changed, 99 % below (lower is better) | 0.000 | 1.267 | **0.327** | 0.638 |
| shape changed, mean (lower is better) | 0.000 | 0.533 | **0.242** | 0.338 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.139 | **0.437** | 0.700 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.576 | **0.521** | 0.902 |
| triangles newly turned over, in all (lower is better) | 9 | 2105 | **129** | 216 |
| triangles turned over in the result, in all (lower is better) | 11489 | **10165** | 11509 | 11515 |

### larmorx less FreeSurfer, by people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0319 | 0.0078 | 25 of 26 | better |
| folds: agreement between two heads (sulcal depth) | +0.0090 | 0.0164 | 11 of 26 |  |
| folds: the same for the curvature | -0.0246 | 0.0102 | 1 of 26 | worse |
| not seen: thickness, between two heads | +0.0052 | 0.0102 | 9 of 26 |  |
| not seen: grey-white contrast, between two heads | +0.0154 | 0.0078 | 26 of 26 |  |
| not seen: distance of the same point in the head (mm) | -0.1225 | 0.1609 | 9 of 26 |  |
| not seen: amount of cortex at each point, from the average's | -0.0458 | 0.0046 | 26 of 26 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0900 | 0.0398 | 0 of 26 | worse |
| parcels of `aparc.a2009s` (the same) | -0.0933 | 0.0367 | 0 of 26 | worse |
| area changed, mean (1 = doubled or halved) | -0.1565 | 0.0052 | 26 of 26 | better |
| area changed, 95 % below | -0.4149 | 0.0159 | 26 of 26 | better |
| area changed, 99 % below | -0.6287 | 0.0254 | 26 of 26 | better |
| shape changed, mean | -0.1950 | 0.0110 | 26 of 26 | better |
| shape changed, 95 % below | -0.4397 | 0.0249 | 26 of 26 | better |
| shape changed, 99 % below | -0.6738 | 0.0392 | 26 of 26 | better |

### The same without two people (24 people)

Left out: `ds001226-PAT02` (FreeSurfer's registration lays the wrong folds on each other); `ds001226-PAT03` (the right surface has 146 handles: it is no sphere).

|  | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.665 | 0.844 | 0.836 | **0.868** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.497 | **0.783** | 0.717 | 0.776 |
| folds: the same for the curvature (higher is better) | 0.108 | **0.349** | 0.264 | 0.314 |
| not seen: thickness, between two heads (higher is better) | 0.287 | **0.337** | 0.328 | 0.333 |
| not seen: grey-white contrast, between two heads (higher is better) | 0.299 | 0.329 | 0.331 | **0.337** |
| not seen: distance of the same point in the head (mm) (lower is better) | 6.61 | **5.40** | 5.47 | 5.43 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.392 | 0.407 | **0.349** | 0.365 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.806 | 0.972 | 0.914 | 0.918 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.580 | 0.810 | 0.731 | 0.749 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.342 | **0.123** | 0.187 |
| area changed, 95 % below (lower is better) | 0.000 | 0.868 | **0.267** | 0.462 |
| area changed, 99 % below (lower is better) | 0.000 | 1.239 | **0.319** | 0.618 |
| shape changed, mean (lower is better) | 0.000 | 0.523 | **0.241** | 0.335 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.116 | **0.436** | 0.694 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.531 | **0.519** | 0.893 |
| triangles newly turned over, in all (lower is better) | 0 | 127 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 178 | **0** | **0** |

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0241 | 0.0029 | 23 of 24 | better |
| folds: agreement between two heads (sulcal depth) | -0.0075 | 0.0058 | 4 of 24 |  |
| folds: the same for the curvature | -0.0354 | 0.0044 | 0 of 24 | worse |
| not seen: thickness, between two heads | -0.0037 | 0.0067 | 2 of 24 |  |
| not seen: grey-white contrast, between two heads | +0.0086 | 0.0050 | 24 of 24 |  |
| not seen: distance of the same point in the head (mm) | +0.0287 | 0.0319 | 8 of 24 |  |
| not seen: amount of cortex at each point, from the average's | -0.0421 | 0.0031 | 24 of 24 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0542 | 0.0195 | 0 of 24 | worse |
| parcels of `aparc.a2009s` (the same) | -0.0610 | 0.0189 | 0 of 24 | worse |
| area changed, mean (1 = doubled or halved) | -0.1549 | 0.0055 | 24 of 24 | better |
| area changed, 95 % below | -0.4057 | 0.0153 | 24 of 24 | better |
| area changed, 99 % below | -0.6215 | 0.0269 | 24 of 24 | better |
| shape changed, mean | -0.1874 | 0.0089 | 24 of 24 | better |
| shape changed, 95 % below | -0.4225 | 0.0213 | 24 of 24 | better |
| shape changed, 99 % below | -0.6377 | 0.0323 | 24 of 24 | better |

### By group

Each cell: FreeSurfer (the dataset's own) / larmorx, gentle / larmorx.

| group | heads | folds' agreement | place in the head (mm) | area changed |
| --- | --- | --- | --- | --- |
| adult, 3 T | 6 | 0.842 / 0.838 / 0.867 | 5.22 / 5.27 / 5.25 | 0.33 / 0.12 / 0.18 |
| adult, 1.5 T | 4 | 0.842 / 0.837 / 0.868 | 5.21 / 5.35 / 5.29 | 0.35 / 0.12 / 0.18 |
| child, 3 T | 4 | 0.823 / 0.810 / 0.855 | 6.32 / 6.31 / 6.22 | 0.36 / 0.14 / 0.21 |
| over 60, 3 T | 5 | 0.856 / 0.851 / 0.878 | 5.20 / 5.32 / 5.30 | 0.34 / 0.12 / 0.18 |
| brain tumour, 3 T | 4 | 0.786 / 0.821 / 0.864 | 6.84 / 5.97 / 5.90 | 0.40 / 0.16 / 0.23 |
| adult, 7 T | 2 | 0.837 / 0.802 / 0.839 | 5.48 / 5.43 / 5.44 | 0.34 / 0.13 / 0.20 |
| teenager, 3 T | 1 | 0.847 / 0.835 / 0.868 | 5.45 / 5.67 / 5.53 | 0.33 / 0.13 / 0.20 |

### With MSM on six of them (`ds000108-01`, `ds000228-pixar001`, `ds000228-pixar123`, `ds001226-PAT01`, `ds002366-ER006`, `ds004056-01`)

|  | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.671 | 0.833 | 0.789 | 0.825 | **0.864** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.472 | 0.763 | 0.643 | 0.698 | **0.770** |
| folds: the same for the curvature (higher is better) | 0.105 | **0.331** | 0.249 | 0.253 | 0.307 |
| not seen: thickness, between two heads (higher is better) | 0.260 | 0.288 | 0.284 | 0.295 | **0.307** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.286 | 0.301 | 0.303 | 0.315 | **0.327** |
| not seen: distance of the same point in the head (mm) (lower is better) | 6.60 | 5.61 | 5.80 | 5.60 | **5.52** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.383 | 0.421 | 0.356 | **0.348** | 0.369 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.774 | 0.971 | 0.899 | 0.873 | 0.860 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.551 | 0.807 | 0.702 | 0.688 | 0.690 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.351 | **0.119** | **0.119** | 0.190 |
| area changed, 95 % below (lower is better) | 0.000 | 0.889 | 0.271 | **0.261** | 0.475 |
| area changed, 99 % below (lower is better) | 0.000 | 1.265 | 0.331 | **0.314** | 0.633 |
| shape changed, mean (lower is better) | 0.000 | 0.551 | **0.248** | 0.251 | 0.340 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.182 | **0.438** | 0.450 | 0.705 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.623 | **0.505** | 0.532 | 0.910 |
| triangles newly turned over, in all (lower is better) | 0 | 16 | 18 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 16 | 18 | **0** | **0** |

### larmorx, gentle, less MSM, by people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0359 | 0.0089 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.0554 | 0.0144 | 6 of 6 | better |
| folds: the same for the curvature | +0.0035 | 0.0038 | 5 of 6 |  |
| not seen: thickness, between two heads | +0.0106 | 0.0134 | 6 of 6 |  |
| not seen: grey-white contrast, between two heads | +0.0121 | 0.0104 | 6 of 6 |  |
| not seen: distance of the same point in the head (mm) | -0.2049 | 0.0330 | 6 of 6 | better |
| not seen: amount of cortex at each point, from the average's | -0.0075 | 0.0043 | 6 of 6 |  |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0255 | 0.0380 | 0 of 6 |  |
| parcels of `aparc.a2009s` (the same) | -0.0148 | 0.0344 | 2 of 6 |  |
| area changed, mean (1 = doubled or halved) | -0.0008 | 0.0044 | 3 of 6 |  |
| area changed, 95 % below | -0.0097 | 0.0157 | 3 of 6 |  |
| area changed, 99 % below | -0.0171 | 0.0200 | 4 of 6 |  |
| shape changed, mean | +0.0031 | 0.0033 | 1 of 6 |  |
| shape changed, 95 % below | +0.0123 | 0.0076 | 2 of 6 |  |
| shape changed, 99 % below | +0.0268 | 0.0134 | 1 of 6 | worse |

### larmorx less MSM, by people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0749 | 0.0183 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.1267 | 0.0330 | 6 of 6 | better |
| folds: the same for the curvature | +0.0573 | 0.0118 | 6 of 6 | better |
| not seen: thickness, between two heads | +0.0225 | 0.0226 | 6 of 6 |  |
| not seen: grey-white contrast, between two heads | +0.0238 | 0.0186 | 6 of 6 |  |
| not seen: distance of the same point in the head (mm) | -0.2845 | 0.0837 | 6 of 6 | better |
| not seen: amount of cortex at each point, from the average's | +0.0127 | 0.0008 | 0 of 6 | worse |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0387 | 0.0621 | 0 of 6 |  |
| parcels of `aparc.a2009s` (the same) | -0.0126 | 0.0540 | 4 of 6 |  |
| area changed, mean (1 = doubled or halved) | +0.0708 | 0.0067 | 0 of 6 | worse |
| area changed, 95 % below | +0.2047 | 0.0209 | 0 of 6 | worse |
| area changed, 99 % below | +0.3013 | 0.0245 | 0 of 6 | worse |
| shape changed, mean | +0.0928 | 0.0068 | 0 of 6 | worse |
| shape changed, 95 % below | +0.2670 | 0.0171 | 0 of 6 | worse |
| shape changed, 99 % below | +0.4044 | 0.0282 | 0 of 6 | worse |

### Function: 18 people who saw the same film

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| the film: two people's series at the places it drives | 0.0804 | 0.0856 | **0.0874** | 0.0869 |
| the film: over the whole cortex | 0.0313 | 0.0325 | **0.0333** | **0.0333** |
| one map a head (how closely each place follows the whole cortex) | 0.1216 | **0.1420** | 0.1357 | 0.1378 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0013 | 0.0007 | 17 of 18 |
| larmorx less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0007 | 0.0005 | 16 of 18 |
| larmorx less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0042 | 0.0014 | 2 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0018 | 0.0006 | 17 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0007 | 0.0003 | 16 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0063 | 0.0019 | 0 of 18 |
| larmorx less only turned (the start) | the film: two people's series at the places it drives | +0.0065 | 0.0019 | 18 of 18 |
| larmorx less only turned (the start) | the film: over the whole cortex | +0.0020 | 0.0007 | 18 of 18 |
| larmorx less only turned (the start) | one map a head (how closely each place follows the whole cortex) | +0.0162 | 0.0039 | 18 of 18 |

The same among the twelve adults alone:

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0003 | 0.0008 | 8 of 12 |
| larmorx less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0000 | 0.0002 | 7 of 12 |
| larmorx less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0035 | 0.0017 | 1 of 12 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0012 | 0.0009 | 10 of 12 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0003 | 0.0004 | 8 of 12 |
| larmorx, gentle less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0050 | 0.0017 | 0 of 12 |
| larmorx less larmorx, gentle | the film: two people's series at the places it drives | -0.0009 | 0.0004 | 0 of 12 |
| larmorx less larmorx, gentle | the film: over the whole cortex | -0.0003 | 0.0002 | 1 of 12 |
| larmorx less larmorx, gentle | one map a head (how closely each place follows the whole cortex) | +0.0014 | 0.0011 | 10 of 12 |

### Function in five of the six recorded heads (each with whatever it did in the scanner; their FreeSurfer is 8.2.0)

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| one map a head (how closely each place follows the whole cortex) | 0.0331 | 0.0363 | 0.0387 | **0.0443** | 0.0440 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx, gentle less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | +0.0057 | 0.0064 | 5 of 5 |
| larmorx less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | +0.0077 | 0.0095 | 4 of 5 |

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
