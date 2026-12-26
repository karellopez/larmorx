# Surface registration (`lx.surface.register`): what was measured

`lx.surface.register` is LARMORX's own method, in MSM's place ([its API page](../api/surface-register.md),
[why it exists](../msm-patents.md)). It copies no program, so there is no original to be equal to. What
can be asked is whether it lays people's cortices on each other as well as the programs in use, and how
much it stretches them to do so. This page compares it with FreeSurfer's registration and with MSM on
people who were never used to choose its two prices.

## How it was measured

- **The people.** The prices were chosen on six heads
  ([the bench](../../validation/investigations/surface-registration/README.md), with that first table).
  Two groups came afterwards, each chosen by a rule and written down before anything of them was downloaded. The default's prices were
  never touched. *Gentle*'s price of shape was raised once, from 0.4 to 0.45 (2026-12-24), because the largest changes of shape
  lay a little above MSM's; again on the six heads alone. Every number here was measured anew.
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
- It changes shape less than MSM on average, and areas as much; the largest changes are level (99 % of the surface below 0.48 in both on the fifty's
  six). In nothing measured is it worse than MSM beyond two standard errors.

**Against FreeSurfer's registration** there is no single winner:

- *FreeSurfer is ahead in the hand-drawn parcels*, on the fifty healthy adults: 85.4 % of the cortex has the same parcel in two people,
  against 84.2 % after larmorx, 83.7 % after *gentle* and 76.9 % when the spheres are only turned. It is so in all but one of fifty people. The largest
  differences are in small parcels (the transverse temporal gyrus, the calcarine cortex) and along the cingulate; in the
  entorhinal cortex larmorx is ahead. All of this lead lies where the rater kept FreeSurfer's automatic parcel: where it was changed by hand, two
  people's parcels differ on 12.5 % of the cortex after larmorx and on 13.1 % after FreeSurfer; where it was kept, on 3.3 % and 1.4 %. The automatic
  parcels come from FreeSurfer's own registration, so this judge cannot say which of the two is ahead
  ([the bench](../../validation/investigations/surface-registration/README.md)).
- *FreeSurfer is ahead in thickness* on these fifty (0.393 against 0.381), which no labelling can favour, and in the curvature, one of the maps it aligns. On
  the forty others thickness is a draw and the grey-white contrast agrees better after larmorx's in all 24 sound people.
- *larmorx is ahead in place*: the same point of the standard lies nearer in two people's heads, by 0.11 mm on the forty (without the two named below) and 0.16 mm
  on the fifty (49 of 50 people); on the bench's six heads, with FreeSurfer 8.2.0, FreeSurfer is nearer by 0.05 mm when the damaged one is left out. Against the standard's average head the order is the other way round on the fifty: larmorx differs from it by an offset that people
  share.
- *larmorx distorts less*: a little over half as much as FreeSurfer 6 and 7, well under half as much as FreeSurfer 5. Its folds agree with the standard's better than FreeSurfer 6's and 7's, and
  as well as FreeSurfer 5's.
- FreeSurfer's registration went wrong on one person with a tumour (`ds001226-PAT02`), larmorx's on none.

FreeSurfer's registration aligns three maps, larmorx's the sulcal depth alone. With the curvature on its finest mesh as a second map
larmorx's lays small folds on each other as well as FreeSurfer's and draws level in thickness, still at little more than half its distortion; the
hand-drawn parcels hardly move, and the same point of two heads lies a little farther apart. That is
[an experiment](../../validation/investigations/surface-registration/README.md), not what `lx.surface.register` does today.

**Function** hardly tells the registrations apart. The evidence is of middling strength: 18 people, one film of
under six minutes, one scanner, no smoothing.

- Registering at all makes the film's signals agree better in every person. The film puts *gentle* first, then larmorx, MSM and FreeSurfer; the differences are
  a fifth to a third of what registering brings. The map of one number a place puts FreeSurfer first, then MSM, then larmorx.
- Between larmorx's two distortions the film speaks for *gentle* (eleven of the twelve adults), the map and the hand-drawn parcels for the default (by 0.5 % of the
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

**A lesion.** Where a stroke, a tumour or a resection took the folds, the maps say something wrong about the place.
`lx.surface.lesion_weight` makes a weight of 0 there from a mask on the person's image; the price on distortion is a fifth there.
Three measurements; in the first two the right answer is known, because the same head was laid without its lesion too.

- *The map alone changed.* On a hundred hemispheres of the fifty people a patch of 20, 30 or 40 mm got no folds, one deep
  sulcus, or wrong folds. The cortex in the first 10 mm around it then lands 2.6 mm from where it lies without the patch, with
  the weight 1.6 mm (*gentle* 2.0 and 1.3 mm). Wrong folds do the most harm: 3.6 mm, with the weight 1.6. A mask 5 mm too wide gives most of the gain
  away: draw it as it is, not wider.
- *Real tumours.* Fifteen patients whose tumours measure 10 cm³ or more (ds001226; each has a mask by the dataset's authors) and eleven healthy
  partners from the same scanner. Nobody knows where a patient's cortex belongs, so the partners are the judge: with the weight the cortex up to 40 mm
  around the tumour lies 0.11 ± 0.04 mm nearer to theirs (in 12 of 17 hemispheres; *gentle* 0.09 ± 0.03 mm), and curvature and thickness agree
  a little better. After FreeSurfer's registration it lies 0.37 mm farther away than after larmorx's without any weight.
- *The surface itself changed.* Eight hemispheres got a lesion in their smoothed white surface, 20 or 40 mm wide, its folds gone, sunk in or bulging out;
  FreeSurfer 8.2.0's own programs then made the sulcal depth and the sphere from it, as in recon-all. The cortex in the first 10 mm around it lands 5.3 mm from its
  place after larmorx and 5.0 mm with the weight (nearer in seven of eight, 0.24 ± 0.22 mm); after *gentle* 5.9 and 5.3 mm (in all eight, 0.60 ± 0.19 mm).
  After MSM as fMRIPrep runs it, it lands 6.4 mm away, and its own weight for the lesion changes nothing (6.5 mm); after FreeSurfer's registration 6.5 mm.
  With the weight larmorx is nearer than MSM in all eight (by 1.4 ± 0.5 mm; *gentle* 1.1 ± 0.3 mm), and nearer than FreeSurfer's in six of eight, but by an uncertain amount (1.4 ± 1.0 mm):
  FreeSurfer's registration is the best on some lesions and far off on others (3.6 to 12.9 mm). Beyond 40 mm from the lesion larmorx and FreeSurfer move the cortex by 0.7 to 0.9 mm, MSM by 1.5 mm.
  Most of the
  error is the sphere's, not the folds': FreeSurfer's sphere is out of shape around a hole. The lesioned head's folds on the
  healthy head's sphere cost 2.5 mm, the healthy folds on the lesioned head's sphere 4.4 mm. One cavity of 40 mm ends 13 to 14 mm off after every one of the three.

So the weight helps, most where the map is wrong and least where the surface itself is. It cannot give back the shape the sphere has lost. The soft hole is a choice between
the two: as stiff as elsewhere it would be better by 0.3 mm where the map alone is wrong and worse by 0.2 mm (*gentle* 0.4 mm) where the surface changed.

**Memory and time.** On the bench's twelve hemispheres (80,000 to 172,000 vertices) larmorx needs 114 to 151 MB at most, whatever the number of
threads, and 307 to 330 MB with the finest mesh of all; MSM, on two hemispheres of 122,000 vertices, 696 and 698 MB. A hemisphere takes larmorx 2.2 to 3.9 s on one thread and 1.3 to 2.4 s on four (a first estimate on a very busy machine, files
read and written), MSM 26 to 43 minutes. `tests/parity/test_surface_register.py` holds the memory on a made surface of 262,000 vertices, and one answer for 1, 2, 4 and 8
threads; a call stays in the threads it was given (`tests/parity/test_thread_pools.py`).

**Random testing.** There is no original to agree with, so a drawn case is judged by what must hold whatever is drawn
(`validation/src/larmorx_validation/difftest/tools/surface_register.py`): a known answer found again, nothing turned over, the numbers reported against
numpy's own, one answer for every thread count, for another order of the vertices, another gain of the map and another position of the sphere; files and
the command line against the Python function; a lesion's weight against numpy's own look into the mask; and thirty-eight kinds of wrong input.
Three trials on 2026-12-25 (`oracles/difftest/2026-12-25-surface-register`, `-2` and `-3`; a little over an hour together) ran 12,059 cases. In 44 a check failed: 21 by the comparison's own mistakes, 23 by larmorx's, all mended the same day and run
again with the final build:

- *A text-encoded GIFTI file read wrongly* (20 cases). Where a piece of the file ends right behind the minus sign at the beginning of a line, gifticlib, whose reader
  larmorx translates, writes that line's number over the one before it, and every later number stands one place too early. The registration reads such a file in one piece now. (Compressed files, as fMRIPrep, Workbench and
  the HCP pipelines write them, were never touched.)
- *A map of noise without a warning* (1 case). Every start of the search had come to one place, and the ambiguity was then given as 0. It is taken against maps that do not agree at all now. On no real head was there only one place (860 runs).
- *An agreement of 1.0000000000000022* (2 cases).

Trying wrong input by hand and testing the threads had found more before the trials, mended too: a map with one value everywhere came back with an agreement of 10¹³⁴ (it is refused now), a
triangle that names a vertex twice kept the last pass busy for minutes, a surface that is no sphere or is mirrored was moved with a misleading warning, a voxel that is
"not a number" counted as lesion, and two small steps ran outside the call's own threads. No real head's result changed by any of this (twenty-eight registrations, six heads and two with lesions, both distortions: the same bits).

**What is not shown.** No hand-drawn parcels exist here that did not begin from FreeSurfer's. MSM ran on seventeen of the ninety people
(six of the forty's table, five more who saw the film, six of the fifty) and on the eight lesions. Ninety people are not every scanner, age or illness; no infant is among them.

## Results

<!-- tables: made by tables.py -->

### FreeSurfer's registration and larmorx's on 26 new people (52 hemispheres)

|  | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.634 | 0.833 | 0.828 | **0.865** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.453 | 0.762 | 0.704 | **0.771** |
| folds: the same for the curvature (higher is better) | 0.092 | **0.335** | 0.253 | 0.311 |
| not seen: thickness, between two heads (higher is better) | 0.274 | 0.322 | 0.322 | **0.327** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.281 | 0.313 | 0.324 | **0.328** |
| not seen: distance of the same point in two heads (mm) (lower is better) | 8.14 | 6.99 | 6.72 | **6.65** |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.95 | 5.66 | 5.58 | **5.54** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.400 | 0.416 | **0.354** | 0.370 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.762 | 0.972 | 0.873 | 0.882 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.535 | 0.809 | 0.693 | 0.716 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.350 | **0.130** | 0.194 |
| area changed, 95 % below (lower is better) | 0.000 | 0.890 | **0.274** | 0.475 |
| area changed, 99 % below (lower is better) | 0.000 | 1.267 | **0.327** | 0.638 |
| shape changed, mean (lower is better) | 0.000 | 0.533 | **0.227** | 0.338 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.139 | **0.408** | 0.700 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.576 | **0.485** | 0.902 |
| triangles newly turned over, in all (lower is better) | 4 | 2105 | **114** | 217 |
| triangles turned over in the result, in all (lower is better) | 11484 | **10165** | 11477 | 11521 |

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
| folds: agreement with the standard's (higher is better) | 0.647 | 0.844 | 0.834 | **0.868** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.477 | **0.783** | 0.713 | 0.776 |
| folds: the same for the curvature (higher is better) | 0.099 | **0.349** | 0.260 | 0.314 |
| not seen: thickness, between two heads (higher is better) | 0.281 | **0.337** | 0.330 | 0.333 |
| not seen: grey-white contrast, between two heads (higher is better) | 0.294 | 0.329 | 0.334 | **0.337** |
| not seen: distance of the same point in two heads (mm) (lower is better) | 7.82 | 6.62 | 6.56 | **6.50** |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.72 | **5.40** | 5.46 | 5.42 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.397 | 0.407 | **0.350** | 0.365 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.793 | 0.972 | 0.908 | 0.918 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.562 | 0.810 | 0.724 | 0.749 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.342 | **0.124** | 0.187 |
| area changed, 95 % below (lower is better) | 0.000 | 0.868 | **0.267** | 0.462 |
| area changed, 99 % below (lower is better) | 0.000 | 1.239 | **0.318** | 0.618 |
| shape changed, mean (lower is better) | 0.000 | 0.523 | **0.226** | 0.335 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.116 | **0.407** | 0.694 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.531 | **0.484** | 0.894 |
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
| adult, 3 T | 6 | 0.842 / 0.835 / 0.867 | 5.22 / 5.28 / 5.25 | 0.33 / 0.12 / 0.18 |
| adult, 1.5 T | 4 | 0.842 / 0.834 / 0.868 | 5.21 / 5.35 / 5.29 | 0.35 / 0.12 / 0.18 |
| child, 3 T | 4 | 0.823 / 0.811 / 0.855 | 6.32 / 6.26 / 6.21 | 0.36 / 0.15 / 0.21 |
| over 60, 3 T | 5 | 0.856 / 0.848 / 0.878 | 5.20 / 5.32 / 5.30 | 0.34 / 0.12 / 0.18 |
| brain tumour, 3 T | 4 | 0.786 / 0.818 / 0.864 | 6.84 / 5.97 / 5.89 | 0.40 / 0.16 / 0.23 |
| adult, 7 T | 2 | 0.837 / 0.799 / 0.839 | 5.48 / 5.43 / 5.44 | 0.34 / 0.13 / 0.20 |
| teenager, 3 T | 1 | 0.847 / 0.832 / 0.868 | 5.45 / 5.67 / 5.53 | 0.33 / 0.13 / 0.20 |

### With MSM on six of them (`ds000108-01`, `ds000228-pixar001`, `ds000228-pixar123`, `ds001226-PAT01`, `ds002366-ER006`, `ds004056-01`)

|  | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| folds: agreement with the standard's (higher is better) | 0.651 | 0.833 | 0.789 | 0.825 | **0.864** |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.443 | 0.763 | 0.643 | 0.699 | **0.770** |
| folds: the same for the curvature (higher is better) | 0.092 | **0.331** | 0.249 | 0.249 | 0.307 |
| not seen: thickness, between two heads (higher is better) | 0.251 | 0.288 | 0.284 | 0.303 | **0.307** |
| not seen: grey-white contrast, between two heads (higher is better) | 0.276 | 0.301 | 0.303 | **0.328** | 0.327 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 8.22 | 7.03 | 7.04 | 6.75 | **6.68** |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.78 | 5.61 | 5.80 | 5.56 | **5.52** |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.389 | 0.421 | 0.356 | **0.349** | 0.369 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.748 | 0.971 | 0.899 | 0.852 | 0.860 |
| parcels of `aparc.a2009s` (the same) (higher is better) | 0.523 | 0.807 | 0.702 | 0.667 | 0.690 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.351 | **0.119** | 0.124 | 0.190 |
| area changed, 95 % below (lower is better) | 0.000 | 0.889 | 0.271 | **0.266** | 0.476 |
| area changed, 99 % below (lower is better) | 0.000 | 1.265 | 0.331 | **0.318** | 0.633 |
| shape changed, mean (lower is better) | 0.000 | 0.551 | 0.248 | **0.232** | 0.341 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.182 | 0.438 | **0.415** | 0.705 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.623 | 0.505 | **0.492** | 0.910 |
| triangles newly turned over, in all (lower is better) | 0 | 16 | 18 | **0** | **0** |
| triangles turned over in the result, in all (lower is better) | 0 | 16 | 18 | **0** | **0** |

### larmorx, gentle, less MSM, by people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| folds: agreement with the standard's | +0.0359 | 0.0118 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.0559 | 0.0199 | 6 of 6 | better |
| folds: the same for the curvature | -0.0004 | 0.0037 | 3 of 6 |  |
| not seen: thickness, between two heads | +0.0189 | 0.0217 | 6 of 6 |  |
| not seen: grey-white contrast, between two heads | +0.0250 | 0.0231 | 6 of 6 |  |
| not seen: distance of the same point in two heads (mm) | -0.2879 | 0.0435 | 6 of 6 | better |
| not seen: the same, from the standard's average head (mm) | -0.2365 | 0.0457 | 6 of 6 | better |
| not seen: amount of cortex at each point, from the average's | -0.0067 | 0.0039 | 6 of 6 |  |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0461 | 0.0581 | 0 of 6 |  |
| parcels of `aparc.a2009s` (the same) | -0.0353 | 0.0529 | 0 of 6 |  |
| area changed, mean (1 = doubled or halved) | +0.0047 | 0.0044 | 2 of 6 |  |
| area changed, 95 % below | -0.0048 | 0.0108 | 3 of 6 |  |
| area changed, 99 % below | -0.0134 | 0.0152 | 4 of 6 |  |
| shape changed, mean | -0.0158 | 0.0064 | 5 of 6 | better |
| shape changed, 95 % below | -0.0224 | 0.0128 | 4 of 6 |  |
| shape changed, 99 % below | -0.0132 | 0.0175 | 4 of 6 |  |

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
| **parcels drawn by hand: cortex with the same one in both** (higher is better) | 0.769 | 0.854 | 0.837 | 0.842 |
| **the same, every parcel counted alike (Dice)** (higher is better) | 0.750 | 0.845 | 0.825 | 0.831 |
| folds: agreement with the standard's (higher is better) | 0.684 | 0.873 | 0.840 | 0.872 |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.508 | 0.819 | 0.718 | 0.776 |
| folds: the same for the curvature (higher is better) | 0.113 | 0.449 | 0.267 | 0.315 |
| not seen: thickness, between two heads (higher is better) | 0.328 | 0.393 | 0.378 | 0.381 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 7.58 | 6.75 | 6.60 | 6.58 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.49 | 5.24 | 5.48 | 5.46 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.343 | 0.400 | 0.301 | 0.316 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.830 | 0.970 | 0.918 | 0.926 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.392 | 0.109 | 0.169 |
| area changed, 95 % below (lower is better) | 0.000 | 0.972 | 0.241 | 0.422 |
| area changed, 99 % below (lower is better) | 0.000 | 1.388 | 0.294 | 0.571 |
| shape changed, mean (lower is better) | 0.000 | 0.688 | 0.225 | 0.327 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.483 | 0.405 | 0.687 |
| shape changed, 99 % below (lower is better) | 0.000 | 2.014 | 0.482 | 0.889 |
| triangles newly turned over, in all (lower is better) | 0 | 974 | 0 | 0 |
| triangles turned over in the result, in all (lower is better) | 0 | 1696 | 0 | 0 |

### larmorx, gentle, less FreeSurfer, the same people

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | -0.0172 | 0.0010 | 0 of 50 | worse |
| **the same, every parcel counted alike (Dice)** | -0.0196 | 0.0010 | 0 of 50 | worse |
| folds: agreement with the standard's | -0.0336 | 0.0014 | 0 of 50 | worse |
| folds: agreement between two heads (sulcal depth) | -0.1016 | 0.0027 | 0 of 50 | worse |
| folds: the same for the curvature | -0.1816 | 0.0025 | 0 of 50 | worse |
| not seen: thickness, between two heads | -0.0159 | 0.0011 | 0 of 50 | worse |
| not seen: distance of the same point in two heads (mm) | -0.1458 | 0.0207 | 49 of 50 | better |
| not seen: the same, from the standard's average head (mm) | +0.2420 | 0.0184 | 3 of 50 | worse |
| not seen: amount of cortex at each point, from the average's | -0.0993 | 0.0017 | 50 of 50 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0524 | 0.0015 | 0 of 50 | worse |
| area changed, mean (1 = doubled or halved) | -0.2829 | 0.0024 | 50 of 50 | better |
| area changed, 95 % below | -0.7317 | 0.0057 | 50 of 50 | better |
| area changed, 99 % below | -1.0946 | 0.0099 | 50 of 50 | better |
| shape changed, mean | -0.4630 | 0.0060 | 50 of 50 | better |
| shape changed, 95 % below | -1.0778 | 0.0137 | 50 of 50 | better |
| shape changed, 99 % below | -1.5315 | 0.0202 | 50 of 50 | better |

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
| **parcels drawn by hand: cortex with the same one in both** | -0.0049 | 0.0004 | 0 of 50 | worse |
| **the same, every parcel counted alike (Dice)** | -0.0053 | 0.0004 | 0 of 50 | worse |
| folds: agreement with the standard's | -0.0321 | 0.0008 | 0 of 50 | worse |
| folds: agreement between two heads (sulcal depth) | -0.0576 | 0.0014 | 0 of 50 | worse |
| folds: the same for the curvature | -0.0477 | 0.0008 | 0 of 50 | worse |
| not seen: thickness, between two heads | -0.0033 | 0.0004 | 0 of 50 | worse |
| not seen: distance of the same point in two heads (mm) | +0.0183 | 0.0079 | 12 of 50 | worse |
| not seen: the same, from the standard's average head (mm) | +0.0202 | 0.0067 | 18 of 50 | worse |
| not seen: amount of cortex at each point, from the average's | -0.0152 | 0.0005 | 50 of 50 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | -0.0075 | 0.0006 | 0 of 50 | worse |
| area changed, mean (1 = doubled or halved) | -0.0600 | 0.0009 | 50 of 50 | better |
| area changed, 95 % below | -0.1818 | 0.0020 | 50 of 50 | better |
| area changed, 99 % below | -0.2773 | 0.0036 | 50 of 50 | better |
| shape changed, mean | -0.1023 | 0.0013 | 50 of 50 | better |
| shape changed, 95 % below | -0.2820 | 0.0037 | 50 of 50 | better |
| shape changed, 99 % below | -0.4068 | 0.0057 | 50 of 50 | better |

### Parcel by parcel (Dice between two people)

| parcel | only turned (the start) | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx | larmorx, gentle less FreeSurfer (the dataset's own) | standard error | better for |
| --- | --- | --- | --- | --- | --- | --- | --- |
| transversetemporal | 0.601 | 0.881 | 0.804 | 0.818 | -0.078 | 0.008 | 0 |
| pericalcarine | 0.665 | 0.898 | 0.842 | 0.864 | -0.055 | 0.005 | 0 |
| caudalmiddlefrontal | 0.778 | 0.896 | 0.855 | 0.865 | -0.041 | 0.003 | 0 |
| isthmuscingulate | 0.758 | 0.922 | 0.886 | 0.892 | -0.037 | 0.004 | 0 |
| caudalanteriorcingulate | 0.726 | 0.786 | 0.752 | 0.749 | -0.034 | 0.004 | 0 |
| medialorbitofrontal | 0.770 | 0.869 | 0.840 | 0.844 | -0.029 | 0.003 | 0 |
| parsorbitalis | 0.506 | 0.620 | 0.591 | 0.599 | -0.029 | 0.007 | 4 |
| lingual | 0.846 | 0.936 | 0.911 | 0.915 | -0.025 | 0.003 | 0 |
| cuneus | 0.701 | 0.823 | 0.799 | 0.802 | -0.024 | 0.004 | 0 |
| rostralanteriorcingulate | 0.644 | 0.757 | 0.733 | 0.743 | -0.024 | 0.006 | 6 |
| parahippocampal | 0.802 | 0.917 | 0.893 | 0.896 | -0.024 | 0.003 | 1 |
| posteriorcingulate | 0.830 | 0.903 | 0.879 | 0.881 | -0.024 | 0.003 | 1 |
| precuneus | 0.821 | 0.904 | 0.883 | 0.890 | -0.021 | 0.002 | 0 |
| paracentral | 0.778 | 0.879 | 0.859 | 0.869 | -0.020 | 0.003 | 2 |
| fusiform | 0.763 | 0.828 | 0.809 | 0.813 | -0.019 | 0.003 | 4 |
| inferiortemporal | 0.761 | 0.821 | 0.802 | 0.806 | -0.019 | 0.003 | 2 |
| rostralmiddlefrontal | 0.785 | 0.837 | 0.820 | 0.825 | -0.017 | 0.003 | 1 |
| lateraloccipital | 0.792 | 0.828 | 0.813 | 0.813 | -0.015 | 0.003 | 3 |
| superiortemporal | 0.834 | 0.904 | 0.891 | 0.894 | -0.013 | 0.002 | 3 |
| middletemporal | 0.789 | 0.849 | 0.836 | 0.841 | -0.013 | 0.003 | 5 |
| precentral | 0.785 | 0.902 | 0.890 | 0.892 | -0.012 | 0.003 | 2 |
| lateralorbitofrontal | 0.825 | 0.888 | 0.877 | 0.879 | -0.012 | 0.003 | 3 |
| superiorparietal | 0.771 | 0.847 | 0.836 | 0.845 | -0.011 | 0.002 | 3 |
| parsopercularis | 0.658 | 0.760 | 0.749 | 0.754 | -0.011 | 0.005 | 11 |
| supramarginal | 0.759 | 0.819 | 0.809 | 0.815 | -0.010 | 0.005 | 11 |
| postcentral | 0.776 | 0.892 | 0.884 | 0.887 | -0.009 | 0.004 | 3 |
| parstriangularis | 0.627 | 0.692 | 0.686 | 0.690 | -0.006 | 0.005 | 18 |
| inferiorparietal | 0.783 | 0.824 | 0.818 | 0.822 | -0.006 | 0.004 | 14 |
| superiorfrontal | 0.825 | 0.853 | 0.848 | 0.852 | -0.005 | 0.001 | 7 |
| insula | 0.845 | 0.939 | 0.936 | 0.936 | -0.003 | 0.001 | 8 |
| entorhinal | 0.629 | 0.720 | 0.759 | 0.761 | +0.039 | 0.013 | 47 |

### Parcels drawn by hand, with MSM on six of them (`HLN-12-1`, `HLN-12-2`, `MMRR-21-1`, `NKI-RS-22-1`, `NKI-TRT-20-1`, `OASIS-TRT-20-1`)

|  | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** (higher is better) | 0.776 | 0.862 | 0.837 | 0.845 | 0.850 |
| **the same, every parcel counted alike (Dice)** (higher is better) | 0.764 | 0.849 | 0.826 | 0.833 | 0.837 |
| folds: agreement with the standard's (higher is better) | 0.716 | 0.882 | 0.829 | 0.852 | 0.881 |
| folds: agreement between two heads (sulcal depth) (higher is better) | 0.534 | 0.834 | 0.711 | 0.743 | 0.794 |
| folds: the same for the curvature (higher is better) | 0.130 | 0.470 | 0.299 | 0.298 | 0.342 |
| not seen: thickness, between two heads (higher is better) | 0.344 | 0.411 | 0.395 | 0.394 | 0.397 |
| not seen: distance of the same point in two heads (mm) (lower is better) | 7.29 | 6.38 | 6.44 | 6.24 | 6.19 |
| not seen: the same, from the standard's average head (mm) (lower is better) | 6.08 | 5.02 | 5.39 | 5.25 | 5.24 |
| not seen: amount of cortex at each point, from the average's (lower is better) | 0.338 | 0.393 | 0.303 | 0.298 | 0.313 |
| parcels of `aparc` that agree (drawn with FreeSurfer's) (higher is better) | 0.837 | 0.970 | 0.911 | 0.924 | 0.932 |
| area changed, mean (1 = doubled or halved) (lower is better) | 0.000 | 0.390 | 0.099 | 0.101 | 0.160 |
| area changed, 95 % below (lower is better) | 0.000 | 0.957 | 0.232 | 0.233 | 0.408 |
| area changed, 99 % below (lower is better) | 0.000 | 1.374 | 0.290 | 0.289 | 0.556 |
| shape changed, mean (lower is better) | 0.000 | 0.667 | 0.231 | 0.220 | 0.316 |
| shape changed, 95 % below (lower is better) | 0.000 | 1.433 | 0.410 | 0.400 | 0.661 |
| shape changed, 99 % below (lower is better) | 0.000 | 1.942 | 0.476 | 0.481 | 0.861 |
| triangles newly turned over, in all (lower is better) | 0 | 33 | 39 | 0 | 0 |
| triangles turned over in the result, in all (lower is better) | 0 | 35 | 41 | 0 | 0 |

### larmorx, gentle, less MSM, the same six

|  | mean difference | standard error | better for | beyond two standard errors |
| --- | --- | --- | --- | --- |
| **parcels drawn by hand: cortex with the same one in both** | +0.0082 | 0.0017 | 6 of 6 | better |
| **the same, every parcel counted alike (Dice)** | +0.0073 | 0.0016 | 6 of 6 | better |
| folds: agreement with the standard's | +0.0232 | 0.0013 | 6 of 6 | better |
| folds: agreement between two heads (sulcal depth) | +0.0326 | 0.0010 | 6 of 6 | better |
| folds: the same for the curvature | -0.0011 | 0.0034 | 3 of 6 |  |
| not seen: thickness, between two heads | -0.0011 | 0.0020 | 2 of 6 |  |
| not seen: distance of the same point in two heads (mm) | -0.1956 | 0.0320 | 6 of 6 | better |
| not seen: the same, from the standard's average head (mm) | -0.1452 | 0.0353 | 6 of 6 | better |
| not seen: amount of cortex at each point, from the average's | -0.0049 | 0.0007 | 6 of 6 | better |
| parcels of `aparc` that agree (drawn with FreeSurfer's) | +0.0127 | 0.0018 | 6 of 6 | better |
| area changed, mean (1 = doubled or halved) | +0.0015 | 0.0021 | 1 of 6 |  |
| area changed, 95 % below | +0.0010 | 0.0066 | 2 of 6 |  |
| area changed, 99 % below | -0.0010 | 0.0112 | 4 of 6 |  |
| shape changed, mean | -0.0107 | 0.0018 | 6 of 6 | better |
| shape changed, 95 % below | -0.0099 | 0.0049 | 6 of 6 | better |
| shape changed, 99 % below | +0.0046 | 0.0079 | 2 of 6 |  |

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
| one map a head (how closely each place follows the whole cortex) | 0.1208 | **0.1420** | 0.1359 | 0.1378 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0014 | 0.0007 | 17 of 18 |
| larmorx less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0007 | 0.0005 | 16 of 18 |
| larmorx less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0042 | 0.0014 | 2 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: two people's series at the places it drives | +0.0022 | 0.0007 | 17 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | the film: over the whole cortex | +0.0010 | 0.0005 | 18 of 18 |
| larmorx, gentle less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0061 | 0.0016 | 0 of 18 |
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
| larmorx, gentle less FreeSurfer (the dataset's own) | one map a head (how closely each place follows the whole cortex) | -0.0052 | 0.0017 | 0 of 12 |
| larmorx less larmorx, gentle | the film: two people's series at the places it drives | -0.0009 | 0.0004 | 1 of 12 |
| larmorx less larmorx, gentle | the film: over the whole cortex | -0.0003 | 0.0002 | 1 of 12 |
| larmorx less larmorx, gentle | one map a head (how closely each place follows the whole cortex) | +0.0016 | 0.0012 | 10 of 12 |

### Function, with MSM: 7 of them

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| the film: two people's series at the places it drives | 0.0911 | 0.0977 | 0.0996 | **0.1031** | 0.1019 |
| the film: over the whole cortex | 0.0347 | 0.0360 | 0.0364 | **0.0379** | 0.0375 |
| one map a head (how closely each place follows the whole cortex) | 0.1299 | **0.1621** | 0.1556 | 0.1502 | 0.1518 |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx, gentle less MSM (fMRIPrep's) | the film: two people's series at the places it drives | +0.0036 | 0.0019 | 7 of 7 |
| larmorx, gentle less MSM (fMRIPrep's) | the film: over the whole cortex | +0.0015 | 0.0013 | 7 of 7 |
| larmorx, gentle less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | -0.0055 | 0.0058 | 0 of 7 |
| larmorx less MSM (fMRIPrep's) | the film: two people's series at the places it drives | +0.0024 | 0.0025 | 7 of 7 |
| larmorx less MSM (fMRIPrep's) | the film: over the whole cortex | +0.0011 | 0.0015 | 6 of 7 |
| larmorx less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | -0.0039 | 0.0054 | 2 of 7 |
| FreeSurfer (the dataset's own) less MSM (fMRIPrep's) | the film: two people's series at the places it drives | -0.0019 | 0.0017 | 1 of 7 |
| FreeSurfer (the dataset's own) less MSM (fMRIPrep's) | the film: over the whole cortex | -0.0003 | 0.0007 | 2 of 7 |
| FreeSurfer (the dataset's own) less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | +0.0065 | 0.0020 | 7 of 7 |

### Function in five of the six recorded heads (each with whatever it did in the scanner; their FreeSurfer is 8.2.0)

| pairs' mean (higher is better) | only turned (the start) | FreeSurfer (the dataset's own) | MSM (fMRIPrep's) | larmorx, gentle | larmorx |
| --- | --- | --- | --- | --- | --- |
| one map a head (how closely each place follows the whole cortex) | 0.0333 | 0.0363 | 0.0387 | 0.0439 | **0.0459** |

|  |  | mean difference | standard error | better for |
| --- | --- | --- | --- | --- |
| larmorx, gentle less MSM (fMRIPrep's) | one map a head (how closely each place follows the whole cortex) | +0.0052 | 0.0058 | 5 of 5 |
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
| larmorx, gentle | from the best place elsewhere | 0.36 / 0.44 / 0.51 |  |  |
| larmorx, gentle | from the second one | 0.35 / 0.45 / 0.50 |  |  |
| larmorx, gentle | the other half of the brain | 0.39 / 0.47 / 0.59 | 0.82 / 0.96 / 1.00 | 80 of 80 |
| larmorx, gentle | the map's sign turned | 0.33 / 0.40 / 0.49 | 0.92 / 0.98 / 1.00 | 80 of 80 |
| larmorx, gentle | smooth noise for a map | 0.22 / 0.33 / 0.40 | 0.88 / 0.97 / 1.00 | 80 of 80 |

### A lesion: the map alone changed, on a hundred hemispheres

How far the cortex around the patch lands from where the same program lays it without the patch.

| mm on the sphere | the patch | hemispheres | 0 to 10 mm from it | 10 to 20 mm | 20 to 40 mm | farther | 95 % of the first 20 mm below |
| --- | --- | --- | --- | --- | --- | --- | --- |
| larmorx, gentle | folds gone | 34 | 1.13 | 0.69 | 0.37 | 0.07 | 1.94 |
| larmorx, gentle | one deep sulcus | 33 | 1.86 | 1.22 | 0.71 | 0.14 | 3.08 |
| larmorx, gentle | wrong folds | 33 | 3.01 | 2.03 | 1.20 | 0.24 | 4.81 |
| larmorx, gentle | 20 mm | 34 | 1.42 | 0.87 | 0.45 | 0.07 | 2.31 |
| larmorx, gentle | 30 mm | 33 | 1.92 | 1.24 | 0.71 | 0.13 | 3.28 |
| larmorx, gentle | 40 mm | 33 | 2.64 | 1.83 | 1.11 | 0.25 | 4.24 |
| larmorx, gentle, with the lesion's weight | folds gone | 34 | 1.20 | 0.76 | 0.42 | 0.07 | 2.18 |
| larmorx, gentle, with the lesion's weight | one deep sulcus | 33 | 1.38 | 0.91 | 0.53 | 0.10 | 2.54 |
| larmorx, gentle, with the lesion's weight | wrong folds | 33 | 1.24 | 0.83 | 0.48 | 0.09 | 2.42 |
| larmorx, gentle, with the lesion's weight | 20 mm | 34 | 1.07 | 0.67 | 0.36 | 0.05 | 1.89 |
| larmorx, gentle, with the lesion's weight | 30 mm | 33 | 1.22 | 0.79 | 0.45 | 0.08 | 2.37 |
| larmorx, gentle, with the lesion's weight | 40 mm | 33 | 1.54 | 1.04 | 0.62 | 0.14 | 2.89 |
| larmorx | folds gone | 34 | 1.48 | 0.81 | 0.40 | 0.09 | 2.62 |
| larmorx | one deep sulcus | 33 | 2.60 | 1.51 | 0.76 | 0.16 | 4.46 |
| larmorx | wrong folds | 33 | 3.60 | 2.16 | 1.18 | 0.19 | 6.16 |
| larmorx | 20 mm | 34 | 1.85 | 1.01 | 0.50 | 0.07 | 3.13 |
| larmorx | 30 mm | 33 | 2.42 | 1.40 | 0.73 | 0.13 | 4.24 |
| larmorx | 40 mm | 33 | 3.39 | 2.07 | 1.11 | 0.23 | 5.85 |
| larmorx with the lesion's weight | folds gone | 34 | 1.49 | 0.85 | 0.42 | 0.07 | 2.75 |
| larmorx with the lesion's weight | one deep sulcus | 33 | 1.77 | 1.06 | 0.54 | 0.10 | 3.33 |
| larmorx with the lesion's weight | wrong folds | 33 | 1.63 | 0.99 | 0.51 | 0.10 | 3.48 |
| larmorx with the lesion's weight | 20 mm | 34 | 1.37 | 0.78 | 0.37 | 0.05 | 2.54 |
| larmorx with the lesion's weight | 30 mm | 33 | 1.70 | 1.02 | 0.52 | 0.10 | 3.41 |
| larmorx with the lesion's weight | 40 mm | 33 | 1.82 | 1.11 | 0.58 | 0.13 | 3.61 |
| the same, the hole as stiff as elsewhere | folds gone | 34 | 1.21 | 0.68 | 0.33 | 0.07 | 2.03 |
| the same, the hole as stiff as elsewhere | one deep sulcus | 33 | 1.47 | 0.89 | 0.46 | 0.09 | 2.59 |
| the same, the hole as stiff as elsewhere | wrong folds | 33 | 1.23 | 0.75 | 0.41 | 0.09 | 2.41 |
| larmorx, the mask 5 mm too wide | folds gone | 34 | 2.03 | 1.15 | 0.57 | 0.10 | 3.59 |
| larmorx, the mask 5 mm too wide | one deep sulcus | 33 | 2.54 | 1.55 | 0.77 | 0.14 | 4.67 |
| larmorx, the mask 5 mm too wide | wrong folds | 33 | 2.43 | 1.53 | 0.81 | 0.14 | 5.20 |
| larmorx, the mask 5 mm too narrow | folds gone | 34 | 1.28 | 0.72 | 0.35 | 0.06 | 2.31 |
| larmorx, the mask 5 mm too narrow | one deep sulcus | 33 | 1.50 | 0.87 | 0.45 | 0.08 | 2.76 |
| larmorx, the mask 5 mm too narrow | wrong folds | 33 | 1.58 | 0.94 | 0.49 | 0.09 | 3.15 |

### A lesion: the surface changed, and FreeSurfer 8.2.0's own programs run on it

| mm on the sphere | lesions | 0 to 10 mm from it | 10 to 20 mm | 20 to 40 mm | farther | 95 % of the first 20 mm below |
| --- | --- | --- | --- | --- | --- | --- |
| FreeSurfer 8.2.0 | 8 | 6.47 | 4.11 | 2.15 | 0.74 | 13.46 |
| MSM (fMRIPrep's) | 8 | 6.40 | 4.23 | 2.92 | 1.49 | 11.00 |
| MSM with the lesion's weight | 8 | 6.52 | 4.35 | 2.97 | 1.47 | 11.19 |
| larmorx, gentle | 8 | 5.92 | 3.77 | 2.45 | 0.73 | 10.78 |
| larmorx, gentle, with the lesion's weight | 8 | 5.31 | 3.35 | 2.21 | 0.71 | 9.35 |
| larmorx | 8 | 5.26 | 3.35 | 2.40 | 0.85 | 11.08 |
| larmorx with the lesion's weight | 8 | 5.02 | 3.31 | 2.43 | 0.85 | 10.54 |
| the same, the hole as stiff as elsewhere | 8 | 5.22 | 3.34 | 2.40 | 0.84 | 11.03 |
| an experiment: the price from the cortex's own measure, with the weight | 8 | 4.62 | 3.64 | 2.60 | 0.59 | 9.05 |

Lesion by lesion, the first 10 mm around it:

| head | lesion | FreeSurfer 8.2.0 | MSM (fMRIPrep's) | MSM with the lesion's weight | larmorx, gentle | larmorx, gentle, with the lesion's weight | larmorx | larmorx with the lesion's weight | the same, the hole as stiff as elsewhere | an experiment: the price from the cortex's own measure, with the weight |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ds000005 L | cavity, 40 mm | 5.07 | 6.76 | 6.92 | 6.41 | 6.32 | 5.18 | 6.17 | 6.84 | 4.86 |
| ds000005 R | swelling, 20 mm | 3.64 | 3.83 | 4.15 | 3.98 | 3.64 | 3.72 | 3.46 | 3.57 | 1.96 |
| ds000228 L | swelling, 40 mm | 3.91 | 6.95 | 7.27 | 5.92 | 4.37 | 3.29 | 2.55 | 3.43 | 0.96 |
| ds000228 R | cavity, 20 mm | 5.10 | 3.80 | 3.77 | 3.44 | 3.36 | 3.34 | 3.25 | 3.23 | 5.54 |
| ds002422 L | cavity, 20 mm | 9.98 | 3.66 | 3.91 | 2.47 | 2.38 | 2.47 | 2.46 | 2.28 | 1.78 |
| ds002422 R | swelling, 40 mm | 6.92 | 8.17 | 8.11 | 7.40 | 6.43 | 6.22 | 5.73 | 6.21 | 3.06 |
| ds004173 L | swelling, 20 mm | 4.29 | 3.84 | 4.20 | 4.06 | 3.19 | 3.75 | 2.58 | 2.73 | 4.42 |
| ds004173 R | cavity, 40 mm | 12.87 | 14.19 | 13.79 | 13.65 | 12.81 | 14.11 | 13.95 | 13.43 | 14.34 |

Which of the two does the harm:

| mm on the sphere |  | lesions | 0 to 10 mm from it | 10 to 20 mm | 20 to 40 mm | farther | 95 % of the first 20 mm below |
| --- | --- | --- | --- | --- | --- | --- | --- |
| the healthy head's sphere, the lesioned one's folds | larmorx | 8 | 2.50 | 1.60 | 0.84 | 0.13 | 4.13 |
| the healthy head's sphere, the lesioned one's folds | larmorx with the lesion's weight | 8 | 2.38 | 1.38 | 0.69 | 0.13 | 4.17 |
| the lesioned head's sphere, the healthy one's folds | larmorx | 8 | 4.35 | 2.46 | 1.59 | 0.74 | 8.00 |
| the lesioned head's sphere, the healthy one's folds | larmorx with the lesion's weight | 8 | 4.16 | 2.35 | 1.61 | 0.74 | 7.64 |
| both of the lesioned head | larmorx | 8 | 5.26 | 3.35 | 2.40 | 0.85 | 11.08 |
| both of the lesioned head | larmorx with the lesion's weight | 8 | 5.02 | 3.31 | 2.43 | 0.85 | 10.54 |

### Real tumours: 15 patients, 17 hemispheres, on 11 partners

|  | FreeSurfer (the dataset's own) | larmorx, gentle | larmorx, gentle, with the lesion's weight | larmorx | larmorx with the lesion's weight | the weight's gain, gentle | the weight's gain |
| --- | --- | --- | --- | --- | --- | --- | --- |
| curvature, agreement with a partner's (higher is better) | 0.3239 | 0.2473 | 0.2526 | 0.3062 | 0.3138 | +0.0053 ± 0.0020, better in 14 of 17 | +0.0075 ± 0.0023, better in 13 of 17 |
| thickness, the same (higher is better) | 0.2230 | 0.2287 | 0.2301 | 0.2327 | 0.2364 | +0.0014 ± 0.0020, better in 8 of 17 | +0.0038 ± 0.0020, better in 13 of 17 |
| distance of the same point in the two heads (mm; lower is better) | 7.365 | 7.073 | 6.984 | 6.998 | 6.892 | -0.0893 ± 0.0303, better in 12 of 17 | -0.1064 ± 0.0444, better in 12 of 17 |
| the same, farther than 40 mm from the tumour | 7.167 | 6.778 | 6.769 | 6.716 | 6.721 | -0.0085 ± 0.0071, better in 11 of 17 | +0.0048 ± 0.0142, better in 10 of 17 |
| area changed, mean | 0.372 | 0.125 | 0.126 | 0.193 | 0.195 | +0.0014 ± 0.0010, better in 6 of 17 | +0.0018 ± 0.0028, better in 7 of 17 |
| shape changed, mean | 0.560 | 0.233 | 0.235 | 0.350 | 0.352 | +0.0019 ± 0.0016, better in 4 of 17 | +0.0017 ± 0.0024, better in 5 of 17 |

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
