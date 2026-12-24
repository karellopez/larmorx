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

WORDS

## Results

<!-- tables: made by tables.py -->

### FreeSurfer's registration and larmorx's on 26 new people (52 hemispheres)

|  | only turned (the start) | FreeSurfer 8.2.0 | larmorx, gentle | larmorx |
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

|  | only turned (the start) | FreeSurfer 8.2.0 | larmorx, gentle | larmorx |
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

Each cell: FreeSurfer 8.2.0 / larmorx, gentle / larmorx.

| group | heads | folds' agreement | place in the head (mm) | area changed |
| --- | --- | --- | --- | --- |
| adult, 3 T | 6 | 0.842 / 0.838 / 0.867 | 5.22 / 5.27 / 5.25 | 0.33 / 0.12 / 0.18 |
| adult, 1.5 T | 4 | 0.842 / 0.837 / 0.868 | 5.21 / 5.35 / 5.29 | 0.35 / 0.12 / 0.18 |
| child, 3 T | 4 | 0.823 / 0.810 / 0.855 | 6.32 / 6.31 / 6.22 | 0.36 / 0.14 / 0.21 |
| over 60, 3 T | 5 | 0.856 / 0.851 / 0.878 | 5.20 / 5.32 / 5.30 | 0.34 / 0.12 / 0.18 |
| brain tumour, 3 T | 4 | 0.786 / 0.821 / 0.864 | 6.84 / 5.97 / 5.90 | 0.40 / 0.16 / 0.23 |
| adult, 7 T | 2 | 0.837 / 0.802 / 0.839 | 5.48 / 5.43 / 5.44 | 0.34 / 0.13 / 0.20 |
| teenager, 3 T | 1 | 0.847 / 0.835 / 0.868 | 5.45 / 5.67 / 5.53 | 0.33 / 0.13 / 0.20 |

### Function: 18 people who saw the same film

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer 8.2.0 | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| the film: two people's series at the places it drives | 0.0804 | 0.0856 | **0.0874** | 0.0869 |
| the film: over the whole cortex | 0.0313 | 0.0325 | 0.0333 | **0.0333** |
| one map a head (how closely each place follows the whole cortex) | 0.1216 | **0.1420** | 0.1357 | 0.1378 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx less FreeSurfer 8.2.0 | the film: two people's series at the places it drives | +0.0013 | 0.0007 | 17 of 18 |
| larmorx less FreeSurfer 8.2.0 | the film: over the whole cortex | +0.0007 | 0.0005 | 16 of 18 |
| larmorx less FreeSurfer 8.2.0 | one map a head (how closely each place follows the whole cortex) | -0.0042 | 0.0014 | 2 of 18 |
| larmorx, gentle less FreeSurfer 8.2.0 | the film: two people's series at the places it drives | +0.0018 | 0.0006 | 17 of 18 |
| larmorx, gentle less FreeSurfer 8.2.0 | the film: over the whole cortex | +0.0007 | 0.0003 | 16 of 18 |
| larmorx, gentle less FreeSurfer 8.2.0 | one map a head (how closely each place follows the whole cortex) | -0.0063 | 0.0019 | 0 of 18 |
| larmorx less only turned (the start) | the film: two people's series at the places it drives | +0.0065 | 0.0019 | 18 of 18 |
| larmorx less only turned (the start) | the film: over the whole cortex | +0.0020 | 0.0007 | 18 of 18 |
| larmorx less only turned (the start) | one map a head (how closely each place follows the whole cortex) | +0.0162 | 0.0039 | 18 of 18 |

### Function in the recorded heads (five, each with whatever it did in the scanner)

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer 8.2.0 | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| one map a head (how closely each place follows the whole cortex) | 0.0331 | 0.0363 | 0.0387 | **0.0443** | 0.0440 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx, gentle less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | +0.0057 | 0.0064 | 5 of 5 |
| larmorx less FreeSurfer 8.2.0 | one map a head (how closely each place follows the whole cortex) | +0.0077 | 0.0095 | 4 of 5 |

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
