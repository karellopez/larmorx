# fMRIPrep 25.2.6's anatomy: what the port found

Found while its anatomical steps were written as plain functions for larmorprepx (2026-12-24; sMRIPrep 0.19.2, niworkflows 1.15.2). The defects have their rows in the [register](upstream-defects.md); the
numbers are in [larmorprepx's comparison](../larmorprepx/comparison.md).

## An average of two heads that do not lie on each other (ds005454-sub-16)

With several T1w images sMRIPrep registers and averages them with FreeSurfer's `mri_robust_template` and uses the result unseen. The recorded run of ds005454-sub-16 has two: `acq-denoised` and `acq-mp2rage`, two versions of
one MP2RAGE scan on one grid. *Verified* on the run's files (correlation in the brain, after fMRIPrep's N4):

| The second image against the first | r |
|---|---:|
| where the scanner put it | 0.92 |
| moved by fMRIPrep's transform (29.4 degrees) | 0.06 |
| moved by the transform larmorprepx finds from the raw images (15 degrees) | 0.19 |

Everything after it in that run (brain, tissues, normalisation, the BOLD series' coregistration) stands on a T1w reference that is the average of a head and the same head turned by 29 degrees. larmorx's replica of the
program gives fMRIPrep's matrices and average bit for bit from the same images, so the program itself goes astray, not its build. Probably because of the MP2RAGE's background, which is noise as bright as the head in one of the images and
none in the other: *not examined*. In the other recorded participant with several images (ds004173-sub-603309: three, with strong head motion) the registration helps: 0.68 to 0.92 and 0.76 to 0.98.

- *larmorprepx* compares each image with the first before and after (`anatomy.astray`) and warns. To keep such an image where the scanner put it is the correction (rule A), to do with its register row.
- *Whoever compares with this run* should know that its anatomy is wrong.

## Smaller ones

- **PIPE-91**: `create_cfm` subtracts the lesion mask in its own type; `1 - 255` is 2 in uint8, so a lesion painted with 255 is used by the registration, not left out.
- **PIPE-92**: `Conform` moves a smaller image by whole millimetres of scanner space, in proportion to its origin's coordinates: needless interpolation, lost slices, or an image outside its own grid.
- **PIPE-93**: the brain of an image that comes without its skull is every voxel above 2, in any unit.
- **PIPE-94**: `RawSources` publishes the paths of the computer that ran the pipeline.
- *No defect, but not what the options say:* nipype asks `antsAffineInitializer` for 10 iterations and ANTs always runs 20 (ANTS-54); larmorprepx asks for the 20 fMRIPrep gets.
- *ANTs rewrites the denoised image's orientation* from its own rounded copy (about 5e-6 mm); larmorprepx keeps the raw image's header, and ANTs' with `reproduce`.
