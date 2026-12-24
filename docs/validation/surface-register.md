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
<!-- end of the tables -->

## Running it again

The bench's page says how; the tables are written by its `tables.py`, and `tables.py --check` compares them with
the measurements kept beside it (`validation/investigations/surface-registration/results/`).
