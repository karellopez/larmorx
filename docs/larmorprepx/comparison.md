# larmorprepx's anatomy against fMRIPrep 25.2.6

What a T1w image goes through in larmorprepx, compared with what fMRIPrep recorded for the same participant
([the runs](../validation/oracle-runs.md); [how the pipeline is made](design.md)).

- **Each step on fMRIPrep's input**: larmorprepx's function is given the file fMRIPrep gave its own step, with the replicas and `--upstream-defects reproduce`. What differs here is that step's alone.
- **The chain**: the whole anatomy from the raw images, each stage on larmorprepx's own results; once as fMRIPrep does it (replicas, `reproduce`), once with larmorprepx's defaults (clean rooms, defects corrected).
- **fMRIPrep against itself**: some participants were recorded twice, with the same images and anatomical options and another number of threads (6 or 8, then 4). That difference is the yardstick: ANTs' results depend on its threads, and its `DenoiseImage` differs from one run to the next.

"exact" is the same value in every voxel. `r` is the correlation of all voxels, Dice the overlap of a mask or of each label (1 grey matter, 2 white matter, 3 fluid; Atropos' `labels`: 2 grey, 3 white), and mm how far a
transform moves points of the brain from where the other transform puts them (mean, 95th percentile). In square brackets: the distance from the participant's second recording. larmorx gives ANTs' one-thread result whatever its own thread count, so it cannot be equal to a run of ANTs on
several threads.

## What the numbers say

- **Everything that is not an ANTs program on several threads is exact**: the reference's grid and the conformed images, the average of several T1w images, the brain mask and Atropos' labels, FAST's
  tissues (the replica) and the outputs in the template's space. So are the derivatives written from fMRIPrep's own results: their names, data and headers (in the template's space `descrip` and four fields
  without a meaning there differ), and the fields of their JSON files (`validation/investigations/larmorprepx/derivatives_check.py`).
- **`mri_robust_template`'s replica gives fMRIPrep's average and matrices bit for bit** from the images fMRIPrep gave it (`average_check.py`, both participants with several T1w images); in the tables the average
  starts one step earlier, at N4.
- **One recorded reference is wrong, and so is ours: ds005454-sub-16.** Its two T1w images are two versions of one MP2RAGE scan and lie on each other as they are (r = 0.92 in the brain). FreeSurfer's
  `mri_robust_template` turns the second by 29 degrees (r = 0.06), and fMRIPrep goes on with the average of the two heads without a word. From the raw images larmorprepx's reference is another
  wrong one (15 degrees), so the two do not agree (r = 0.91 over the image). larmorprepx now warns (`anatomy.astray`); keeping such an image where the scanner put it is next.
- **On fMRIPrep's own input the registrations end next to fMRIPrep's**: the normalisation 0.03 and 0.05 mm away on average. fMRIPrep's two recordings of one participant are 0.06 to 0.18 mm apart.
- **The whole chain is as close to fMRIPrep as fMRIPrep is to itself.** For ds005003-sub-RS001, a head with a large tumour and the only participant here with both a chain and two recordings, each result
  of the `reproduce` chain is at least as near to one of the two recordings as they are to each other. Its normalisation is 0.25 mm from the first and 0.12 mm from the second; they are 0.17 mm apart. Two recordings show
  one distance, not a distribution: more participants, and more recordings of one, will say more.
- **The defaults do not move away**: with the clean rooms and the defects corrected the normalisations end 0.09 and 0.11 mm from fMRIPrep's. The T1w, its bias field and the tissues of ds005003 are a little further from both recordings
  than these are from each other (grey matter r = 0.9973 and 0.9966 against 0.9977): N4 is corrected (ANTS-38 to 40), and FAST's clean room is not bit-exact (alone it changes the labels of 41 and 186 voxels in the
  two heads).
- **The fluid's map has the lowest correlation everywhere**, also between fMRIPrep's two recordings (0.98 to 0.996): it is a thin rim whose voxels are mostly partial.

## How to run it

```
python -m larmorx_validation prep --run ds005003-sub-RS001                    # the quick steps, a table on the screen
python -m larmorx_validation prep --run ds005003-sub-RS001 --steps chain --implementation clean-room --upstream-defects fix --beside
python -m larmorx_validation prep --list                                      # the steps
```

## The tables

<!-- tables -->

larmorx 2a79cdf9b869-dirty, 4fb272464d30, 84a451c585f5, 9346c96772a4; fMRIPrep 25.2.6's recorded runs.

### Every recorded run, each step on fMRIPrep's input

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| voxel size | 23 | 23 |  |
| matrix | 23 | 23 |  |
| images | 23 | 23 |  |
| conformed | 26 | 26 |  |
| T1w reference | 23 | 0 | r = 0.9128 (ds005454-sub-16) |
| first bias field | 23 | 0 | r = 1 - 8e-10 (ds002603-sub-01-noreconall-epi) |
| head to OASIS30ANTs | 2 | 0 | 0.15 mm (95 %: 0.44) (ds005003-sub-RS001) |
| t1w | 23 | 0 | r = 1 - 6e-11 (ds005752-sub-ON01016) |
| mask | 23 | 23 |  |
| brain | 23 | 0 | r = 1 - 1e-11 (ds005752-sub-ON01016) |
| bias | 23 | 0 | r = 1 - 0.0002 (ds005454-sub-16) |
| labels | 23 | 23 |  |
| segmentation | 23 | 23 |  |
| gm | 23 | 23 |  |
| wm | 23 | 23 |  |
| csf | 23 | 23 |  |
| to_template | 2 | 0 | 0.04 mm (95 %: 0.12) (ds005003-sub-RS001) |
| from_template | 2 | 0 | 0.05 mm (95 %: 0.13) (ds005003-sub-RS001) |
| standard t1w | 23 | 23 |  |
| standard mask | 23 | 23 |  |
| standard segmentation | 23 | 23 |  |
| standard gm | 23 | 23 |  |
| standard wm | 23 | 23 |  |
| standard csf | 23 | 23 |  |
| average | 2 | 0 | r = 1 - 1e-06 (ds005454-sub-16) |
| to_reference | 5 | 2 | 0.01 mm (95 %: 0.01) (ds005454-sub-16) |

### ds000005-sub-01

| Result | Each step on fMRIPrep's input | The same, larmorprepx's defaults | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults |
|---|---|---|---|---|
| voxel size | exact |  |  |  |
| matrix | exact |  |  |  |
| images | exact |  |  |  |
| conformed | exact |  |  |  |
| T1w reference | r = 1 - 0.0001 |  | r = 1 - 0.0001 | r = 1 - 0.0001 |
| first bias field | r = 1 - 2e-11 |  |  |  |
| head to OASIS30ANTs | 0.01 mm (95 %: 0.03) |  |  |  |
| t1w | r = 1 - 1e-11 |  | r = 1 - 0.0002 | r = 1 - 0.0002 |
| mask | exact |  | Dice 0.9990 | Dice 0.9991 |
| brain | r = 1 - 5e-12 |  | r = 1 - 0.0006 | r = 1 - 0.0006 |
| bias | r = 1 - 1e-11 |  | r = 1 - 0.0001 | r = 1 - 0.0002 |
| labels | exact |  | Dice 0.9961, 0.9978 | Dice 0.9959, 0.9973 |
| segmentation | exact | Dice 0.9999, 1.0000, 0.9999 | Dice 0.9888, 0.9943, 0.9852 | Dice 0.9869, 0.9934, 0.9837 |
| gm | exact | r = 1 - 3e-05 | r = 0.9951 | r = 0.9945 |
| wm | exact | r = 1 - 1e-05 | r = 0.9978 | r = 0.9974 |
| csf | exact | r = 1 - 2e-05 | r = 0.9908 | r = 0.9909 |
| to_template | 0.03 mm (95 %: 0.08) |  | 0.09 mm (95 %: 0.25) | 0.09 mm (95 %: 0.23) |
| from_template | 0.03 mm (95 %: 0.09) |  | 0.10 mm (95 %: 0.27) | 0.10 mm (95 %: 0.27) |
| standard t1w | exact |  | r = 1 - 0.0004 | r = 1 - 0.0004 |
| standard mask | exact |  | Dice 0.9992 | Dice 0.9993 |
| standard segmentation | exact |  | Dice 0.9834, 0.9909, 0.9747 | Dice 0.9820, 0.9904, 0.9725 |
| standard gm | exact |  | r = 0.9980 | r = 0.9980 |
| standard wm | exact |  | r = 0.9988 | r = 0.9988 |
| standard csf | exact |  | r = 0.9964 | r = 0.9965 |

### ds000228-sub-pixar008

| Result | Each step on fMRIPrep's input | fMRIPrep against itself |
|---|---|---|
| voxel size | exact |  |
| matrix | exact |  |
| images | exact |  |
| conformed | exact |  |
| T1w reference | r = 1 - 2e-05 |  |
| first bias field | r = 1 - 3e-12 | r = 1 - 2e-05 |
| t1w | r = 1 - 9e-12 | r = 1 - 5e-05 |
| mask | exact | Dice 0.9991 |
| brain | r = 1 - 1e-13 | r = 1 - 0.0004 |
| bias | r = 1 - 2e-10 | r = 1 - 0.0005 |
| labels | exact | Dice 0.9980, 0.9986 |
| segmentation | exact | Dice 0.9981, 0.9978, 0.9901 |
| gm | exact | r = 1 - 0.0009 |
| wm | exact | r = 1 - 0.0008 |
| csf | exact | r = 0.9918 |
| standard t1w | exact | r = 1 - 0.0002 |
| standard mask | exact | Dice 0.9993 |
| standard segmentation | exact | Dice 0.9953, 0.9936, 0.9795 |
| standard gm | exact | r = 1 - 0.0007 |
| standard wm | exact | r = 1 - 0.0008 |
| standard csf | exact | r = 0.9970 |
| denoised |  | r = 1 - 2e-05 |
| head to OASIS30ANTs |  | 0.14 mm (95 %: 0.34) |
| to_template |  | 0.06 mm (95 %: 0.19) |
| from_template |  | 0.07 mm (95 %: 0.23) |

### ds004884-sub-M2079

| Result | Each step on fMRIPrep's input | fMRIPrep against itself |
|---|---|---|
| voxel size | exact |  |
| matrix | exact |  |
| images | exact |  |
| conformed | exact |  |
| T1w reference | r = 1 - 2e-05 |  |
| first bias field | r = 1 - 1e-13 | r = 1 - 4e-05 |
| t1w | r = 1 - 1e-12 | r = 1 - 0.0001 |
| mask | exact | Dice 0.9994 |
| brain | r = 1 - 3e-13 | r = 1 - 0.0002 |
| bias | r = 1 - 1e-11 | r = 1 - 0.0002 |
| labels | exact | Dice 0.9938, 0.9973 |
| segmentation | exact | Dice 0.9924, 0.9954, 0.9938 |
| gm | exact | r = 0.9968 |
| wm | exact | r = 0.9983 |
| csf | exact | r = 0.9956 |
| standard t1w | exact | r = 1 - 0.0006 |
| standard mask | exact | Dice 0.9985 |
| standard segmentation | exact | Dice 0.9669, 0.9828, 0.9709 |
| standard gm | exact | r = 0.9954 |
| standard wm | exact | r = 0.9975 |
| standard csf | exact | r = 0.9959 |
| denoised |  | r = 1 - 4e-05 |
| head to OASIS30ANTs |  | 0.03 mm (95 %: 0.07) |
| to_template |  | 0.18 mm (95 %: 0.39) |
| from_template |  | 0.19 mm (95 %: 0.42) |

### ds005003-sub-RS001

| Result | Each step on fMRIPrep's input | The same, larmorprepx's defaults | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults | fMRIPrep against itself |
|---|---|---|---|---|---|
| voxel size | exact |  |  |  |  |
| matrix | exact |  |  |  |  |
| images | exact |  |  |  |  |
| conformed | exact |  |  |  |  |
| T1w reference | r = 1 - 2e-05 |  | r = 1 - 2e-05 [r = 1 - 8e-06] | r = 1 - 2e-05 [r = 1 - 1e-05] |  |
| first bias field | r = 1 - 2e-12 |  |  |  | r = 1 - 3e-05 |
| head to OASIS30ANTs | 0.15 mm (95 %: 0.44) |  |  |  | 0.14 mm (95 %: 0.42) |
| t1w | r = 1 - 3e-13 |  | r = 1 - 8e-05 [r = 1 - 6e-05] | r = 1 - 0.0002 [r = 1 - 0.0003] | r = 1 - 0.0001 |
| mask | exact |  | Dice 0.9995 [Dice 0.9996] | Dice 0.9995 [Dice 0.9994] | Dice 0.9995 |
| brain | r = 1 - 3e-14 |  | r = 1 - 0.0003 [r = 1 - 0.0003] | r = 1 - 0.0003 [r = 1 - 0.0004] | r = 1 - 0.0003 |
| bias | r = 1 - 2e-12 |  | r = 1 - 3e-05 [r = 1 - 3e-05] | r = 1 - 0.0001 [r = 1 - 0.0002] | r = 1 - 5e-05 |
| labels | exact |  | Dice 0.9970, 0.9982 [Dice 0.9976, 0.9987] | Dice 0.9958, 0.9972 [Dice 0.9958, 0.9977] | Dice 0.9966, 0.9982 |
| segmentation | exact | Dice 0.9999, 0.9999, 0.9998 | Dice 0.9960, 0.9979, 0.9932 [Dice 0.9961, 0.9979, 0.9941] | Dice 0.9933, 0.9961, 0.9911 [Dice 0.9918, 0.9953, 0.9897] | Dice 0.9950, 0.9973, 0.9921 |
| gm | exact | r = 1 - 6e-05 | r = 0.9982 [r = 0.9983] | r = 0.9973 [r = 0.9966] | r = 0.9977 |
| wm | exact | r = 1 - 6e-05 | r = 1 - 0.0009 [r = 1 - 0.0008] | r = 0.9985 [r = 0.9981] | r = 0.9989 |
| csf | exact | r = 1 - 0.0002 | r = 0.9949 [r = 0.9958] | r = 0.9939 [r = 0.9931] | r = 0.9941 |
| to_template | 0.04 mm (95 %: 0.12) |  | 0.25 mm (95 %: 0.78) [0.12 mm (95 %: 0.37)] | 0.11 mm (95 %: 0.33) [0.09 mm (95 %: 0.25)] | 0.17 mm (95 %: 0.50) |
| from_template | 0.05 mm (95 %: 0.13) |  | 0.27 mm (95 %: 0.79) [0.12 mm (95 %: 0.38)] | 0.12 mm (95 %: 0.34) [0.10 mm (95 %: 0.27)] | 0.18 mm (95 %: 0.53) |
| standard t1w | exact |  | r = 1 - 0.0009 [r = 1 - 0.0004] | r = 1 - 0.0003 [r = 1 - 0.0003] | r = 1 - 0.0005 |
| standard mask | exact |  | Dice 0.9987 [Dice 0.9993] | Dice 0.9992 [Dice 0.9993] | Dice 0.9990 |
| standard segmentation | exact |  | Dice 0.9671, 0.9829, 0.9572 [Dice 0.9825, 0.9913, 0.9749] | Dice 0.9811, 0.9904, 0.9728 [Dice 0.9828, 0.9913, 0.9750] | Dice 0.9764, 0.9880, 0.9674 |
| standard gm | exact |  | r = 0.9929 [r = 0.9972] | r = 0.9972 [r = 0.9978] | r = 0.9959 |
| standard wm | exact |  | r = 0.9961 [r = 0.9985] | r = 0.9985 [r = 0.9989] | r = 0.9978 |
| standard csf | exact |  | r = 0.9911 [r = 0.9958] | r = 0.9955 [r = 0.9964] | r = 0.9939 |
| denoised |  |  |  |  | r = 1 - 2e-05 |

### ds005752-sub-ON01016

| Result | Each step on fMRIPrep's input | fMRIPrep against itself |
|---|---|---|
| voxel size | exact |  |
| matrix | exact |  |
| images | exact |  |
| conformed | exact |  |
| T1w reference | r = 1 - 4e-05 |  |
| first bias field | r = 1 - 1e-12 | r = 1 - 2e-05 |
| t1w | r = 1 - 6e-11 | r = 1 - 0.0002 |
| mask | exact | Dice 0.9952 |
| brain | r = 1 - 1e-11 | r = 0.9970 |
| bias | r = 1 - 4e-11 | r = 1 - 0.0003 |
| labels | exact | Dice 0.9975, 0.9310 |
| segmentation | exact | Dice 0.9871, 0.9941, 0.9755 |
| gm | exact | r = 0.9918 |
| wm | exact | r = 0.9975 |
| csf | exact | r = 0.9807 |
| standard t1w | exact | r = 0.9983 |
| standard mask | exact | Dice 0.9985 |
| standard segmentation | exact | Dice 0.9783, 0.9868, 0.9599 |
| standard gm | exact | r = 0.9962 |
| standard wm | exact | r = 0.9974 |
| standard csf | exact | r = 0.9916 |
| denoised |  | r = 1 - 2e-05 |
| head to OASIS30ANTs |  | 0.97 mm (95 %: 3.20) |
| to_template |  | 0.13 mm (95 %: 0.45) |
| from_template |  | 0.14 mm (95 %: 0.50) |
