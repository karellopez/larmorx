# larmorprepx against fMRIPrep 25.2.6

What a participant's images go through in larmorprepx, compared with what fMRIPrep recorded for the same participant
([the runs](../validation/oracle-runs.md); [how the pipeline is made](design.md)): the anatomy without surfaces, and the first half of the
functional images (the motion reference, head motion, slice timing, the mask, the way to the T1w).

- **Each step on fMRIPrep's input**: larmorprepx's function is given the file fMRIPrep gave its own step, with the replicas and `--upstream-defects reproduce`. What differs here is that step's alone.
- **The chain**: the whole anatomy from the raw images (or a functional run's fit from the raw run), each stage on larmorprepx's own results; once as fMRIPrep does it (replicas, `reproduce`), once with larmorprepx's defaults (clean rooms, defects corrected).
- **fMRIPrep against itself**: some participants were recorded twice, with the same images and anatomical options and another number of threads (6 or 8, then 4). That difference is the yardstick: ANTs' results depend on its threads, and its `DenoiseImage` differs from one run to the next.

"exact" is the same value in every voxel, or the same text of a transform file. `r` is the correlation of all voxels, Dice the overlap of a mask or of each label (1 grey matter, 2 white matter, 3 fluid; Atropos' `labels`: 2 grey, 3 white), and mm how far a
transform moves points of the brain (of a rigid transform: six points on the outside of a head) from where the other transform puts them (mean, 95th percentile). In square brackets: the distance from the participant's second recording. larmorx gives ANTs' one-thread result whatever its own thread count, so it cannot be equal to a run of ANTs on
several threads.

## What the numbers say

### The anatomy

- **Everything that is not an ANTs program on several threads is exact**: the reference's grid and the conformed images, the average of several T1w images, the brain mask and Atropos' labels, FAST's
  tissues (the replica) and the outputs in the template's space. So are the derivatives written from fMRIPrep's own results: their names, data and headers (in the template's space `descrip` and four fields
  without a meaning there differ), and the fields of their JSON files (`validation/investigations/larmorprepx/derivatives_check.py`).
- **`mri_robust_template`'s replica gives fMRIPrep's average and matrices bit for bit** from the images fMRIPrep gave it (`average_check.py`, both participants with several T1w images), and so does the clean room, the default (2026-12-25: every value; in one participant 20,392 zeros carry the other sign); in the tables the average
  starts one step earlier, at N4.
- **On fMRIPrep's own input the registrations end next to fMRIPrep's**: the normalisation 0.01 to 0.14 mm away on average. ANTs is no nearer to itself: given the same images of ds004884-sub-M2079 and 3 threads instead of 6, its own `antsRegistration` ends 0.20 mm from fMRIPrep's record, larmorx 0.14
  (`normalization_spread.py`). fMRIPrep's two recordings of one participant are 0.07 to 0.19 mm apart.
- **How far the whole chain ends from fMRIPrep depends first on the head, then on what larmorprepx corrects.** The table below has the normalisation of eight participants. With everything reproduced, so that each ANTs program gives ANTs' own one-thread result, it ends 0.10 to 0.36 mm from
  fMRIPrep's: fMRIPrep on one thread would itself be that far from its recording. The corrections and the clean rooms add 0.03 to 0.13 mm in five of the seven participants that have both, nothing in one, and take 0.15 away in one. With the defaults four of the eight (two children, a stroke,
  ds001600: 0.30 to 0.44 mm) are further away than the 0.07 to 0.19 mm between fMRIPrep's two recordings of a participant, on 4 and on 6 or 8 threads, which show a part of its spread only.
- **Neither is the better fit.** Laid on the template by each way, fMRIPrep's own T1w fits it equally well: the registration's own measure (the local correlation squared, 0.59 to 0.81) differs by -0.002 to +0.0025, in both directions
  (`fit_check.py`, five participants). The registration ends elsewhere in a flat valley.
- **No single step brings the distance.** ds000228 (a child of 3.5 years on an adults' template), taken apart (`normalization_spread.py`): fMRIPrep's own images with `reproduce` 0.08 mm, with the affine start corrected (ITK-21) 0.14; larmorprepx's T1w with fMRIPrep's mask
  0.15, its mask with fMRIPrep's T1w 0.19; the whole chain 0.30. The corrected start is the steadier one: between fMRIPrep's images and larmorprepx's it moves by 0.16 mm, the original by 2.6.
- **One recorded reference is wrong: ds005454-sub-16's.** Its two T1w images are two versions of one MP2RAGE scan and lie on each other as they are. FreeSurfer's
  `mri_robust_template` turns the second by 29 degrees, and fMRIPrep goes on with the average of the two heads without a word: the images agree with it at r = 0.90 and 0.27. larmorprepx leaves such an image where the scanner put it (PIPE-95): 0.93 and 0.63. The three images of
  ds004173-sub-603309 (strong motion) are registered as fMRIPrep's are (`astray_check.py`).
- **Images that come without their skull** (`--skull-strip-t1w skip`), which no recorded run holds: against niworkflows' own workflow in fMRIPrep's image, on one thread, the mask is exact, the labels differ in 7 voxels, the T1w by 3.5e-5 (`stripped_check.py`).
- **The fluid's map has the lowest correlation everywhere**, also between fMRIPrep's two recordings (0.98 to 0.996): it is a thin rim whose voxels are mostly partial.

### The functional images

- **On fMRIPrep's input every step but two is exact**: the dummy scans, the motion reference, every volume's motion (the same text, digit for digit), slice timing, the mask made from fMRIPrep's corrected image, and the
  registration to the T1w (the same text). The registration runs larmorprepx's own schedule for `flirt`, written from larmorx's specification (`bbr_schedule.py`), so no file of FSL's is needed.
- **The two others are ANTs'.** The bias field differs in N4's last bit where glibc's logarithm is not exactly rounded; larmorx equals ANTs run with exactly rounded maths. The template's brain on the reference comes from a registration on several threads: in the run furthest away (r = 0.93)
  ANTs itself on 6 threads gives fMRIPrep's record, and on one thread another start.
- **In 3 of the 26 functional runs on record the template's brain lies beside the head**, and fMRIPrep does not notice (PIPE-101, [the finding](../findings/fmriprep-functional.md)): N4 fits the bias field in the wrong place. The final mask hardly suffers. larmorprepx asks the image itself and uses its own crude mask then.
- **With the defaults** (FSL's programs from the clean rooms) head motion differs by 0.02 to 0.03 mm on a head's outside on average, and the mask is the same from the same image. The chain from the raw run, on fMRIPrep's anatomy (six runs of three participants): with everything
  reproduced the motion is exact, the masks overlap at Dice 0.988 to 1.000, and the way to the T1w differs by 0.05 to 0.23 mm on a head's outside; with the defaults 0.979 to 0.997 and 0.16 to 0.45 mm, the furthest where fMRIPrep's own first step went astray. fMRIPrep's two recordings of a run have masks of
  Dice 0.982 to 1. (Their ways to the T1w are no yardstick: the second recording had a field map.)
- *Not compared yet*: runs with a field map as a chain (the field map's part has its own record), several echoes combined, resampling.

### Memory and time

The peak memory of each stage in a process of its own, Python included (ds004884-sub-M2079, a head of 192 x 256 x 256 voxels, 3 threads; `stage_memory.py`), beside the same programs of ANTs on the same images:

| Stage | Peak (GB) | ANTs' programs on the same images (GB) |
|---|---:|---|
| the T1w reference | 0.38 | `DenoiseImage` 0.52 |
| the brain extraction | 2.34 | `N4BiasFieldCorrection` 1.05 and 1.18, `Atropos` 0.87 (its registration was not measured) |
| the tissues | 0.58 | |
| the normalisation | 2.39 | `antsRegistration` 2.67 |
| the outputs in one space | 1.24 | |

The command `larmorprepx ... --anat-only` on ds000256-sub-CTS203 (224 x 256 x 256 voxels): 2.7 GB at most and 21.6 minutes on 3 threads, a first estimate on a busy machine; started again, 12 seconds. fMRIPrep's nodes were recorded without their memory.

## How to run it

```
python -m larmorx_validation prep --run ds005003-sub-RS001                    # the anatomy's quick steps, a table on the screen
python -m larmorx_validation prep --run ds005003-sub-RS001 --steps functional # the functional steps, for every run of the participant
python -m larmorx_validation prep --run ds005003-sub-RS001 --steps chain --implementation clean-room --upstream-defects fix --beside
python -m larmorx_validation prep --list                                      # the steps
```

## The tables

<!-- tables -->

larmorx 08ea2002f7a4, 23676e910fc7, 330c76dc8bfe, 342d60eb1d1b, 4fb272464d30, 807a94af7ca9, 84a451c585f5, 9346c96772a4, ac858f98d891, c5721e3ca69f, d0d520191a08, d202f9f6c71d; fMRIPrep 25.2.6's recorded runs.

### Every recorded run, each step of the anatomy on fMRIPrep's input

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
| to_template | 4 | 0 | 0.13 mm (95 %: 0.28) [0.23 mm (95 %: 0.48)] (ds004884-sub-M2079) |
| from_template | 4 | 0 | 0.14 mm (95 %: 0.30) [0.25 mm (95 %: 0.52)] (ds004884-sub-M2079) |
| standard t1w | 23 | 23 |  |
| standard mask | 23 | 23 |  |
| standard segmentation | 23 | 23 |  |
| standard gm | 23 | 23 |  |
| standard wm | 23 | 23 |  |
| standard csf | 23 | 23 |  |
| average | 2 | 0 | r = 1 - 1e-06 (ds005454-sub-16) |
| to_reference | 5 | 2 | 0.01 mm (95 %: 0.01) (ds005454-sub-16) |

### The normalisation of every participant, mm from fMRIPrep's

| Participant | fMRIPrep against itself | Each step on fMRIPrep's input | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults |
|---|---:|---:|---:|---:|
| ds000005-sub-01 |  | 0.03 | 0.10 | 0.10 |
| ds000228-sub-pixar008 | 0.07 |  | 0.17 [0.22] | 0.30 [0.36] |
| ds000256-sub-CTS203 |  |  | 0.36 | 0.44 |
| ds000258-sub-21262 |  |  |  | 0.03 |
| ds001600-sub-1 |  |  | 0.28 | 0.39 |
| ds002422-sub-02 |  | 0.01 | 0.10 | 0.13 |
| ds004884-sub-M2079 | 0.19 | 0.14 | 0.23 [0.30] | 0.35 [0.44] |
| ds005003-sub-RS001 | 0.18 | 0.05 | 0.27 [0.12] | 0.12 [0.10] |

### The functional runs, each step on fMRIPrep's input

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| dummy scans | 26 | 26 |  |
| boldref | 26 | 26 |  |
| motion | 26 | 26 |  |
| expected brain | 26 | 0 | r = 0.9309 (ds002422-sub-02 task_arithm_run_01) |
| without bias | 26 | 14 | r = 1 - 9e-07 (ds002422-sub-02 task_arithm_run_01) |
| mask | 26 | 26 |  |
| to T1w | 26 | 26 |  |
| method | 26 | 26 |  |
| slice timing | 32 | 32 |  |

Not exact:

| Run | Result | How far |
|---|---|---|
| ds000005-sub-01 task_mixedgamblestask_run_01 | expected brain | r = 1 - 1e-16 |
| ds000005-sub-01 task_mixedgamblestask_run_02 | expected brain | r = 1 - 1e-16 |
| ds000005-sub-01 task_mixedgamblestask_run_03 | expected brain | r = 1 - 7e-15 |
| ds000210-sub-02 task_cuedSGT_run_01_echo_1 | expected brain | r = 1 - 6e-13 |
| ds000210-sub-02 task_rest_run_01_echo_1 | expected brain | r = 1.0000 |
| ds000228-sub-pixar008 task_pixar | expected brain | r = 0.9976 |
| ds000256-sub-CTS203 task_restbaseline | expected brain | r = 1.0000 |
| ds000256-sub-CTS203 task_restfixationfixed | expected brain | r = 1.0000 |
| ds000256-sub-CTS203 task_restfixationnofeedback | expected brain | r = 1.0000 |
| ds000258-sub-21262 task_rest_echo_1 | expected brain | r = 1.0000 |
| ds002422-sub-02 task_arithm_run_01 | expected brain | r = 0.9309 |
| ds002422-sub-02 task_arithm_run_02 | expected brain | r = 1 - 6e-16 |
| ds002422-sub-02 task_rest | expected brain | r = 1.0000 |
| ds002603-sub-01 task_wm_acq_Mb4Mm3Tr550 | expected brain | r = 1 - 0.0003 |
| ds002603-sub-01 task_wm_acq_SeqMm3Tr2000 | expected brain | r = 1.0000 |
| ds003592-sub-280 ses_1_task_rest_echo_1 | expected brain | r = 1.0000 |
| ds004884-sub-M2079 ses_217_task_naming40_acq_epfid2_dir_AP_run_2 | expected brain | r = 1 - 1e-16 |
| ds004884-sub-M2079 ses_217_task_rest_acq_epfidp2p2_dir_AP_run_9 | expected brain | r = 0.9988 |
| ds005003-sub-RS001 ses_1_task_motor | expected brain | r = 1.0000 |
| ds005003-sub-RS001 ses_1_task_rest | expected brain | r = 1 - 1e-15 |
| ds005040-sub-002 task_clip_run_1 | expected brain | r = 1 - 7e-16 |
| ds005454-sub-16 task_rest | expected brain | r = 1 - 2e-11 |
| ds005752-sub-ON01016 ses_01_task_rest_dir_forward | expected brain | r = 1.0000 |
| ds005752-sub-ON01016 ses_01_task_rest_dir_reverse | expected brain | r = 1 - 0.0006 |
| ds006736-sub-004 task_freeRecall | expected brain | r = 1 - 0.0009 |
| ds004958-sub-fsm64ps task_rest | expected brain | r = 0.9941 |
| ds000005-sub-01 task_mixedgamblestask_run_01 | without bias | r = 1 - 2e-12 |
| ds000005-sub-01 task_mixedgamblestask_run_02 | without bias | r = 1 - 2e-09 |
| ds000005-sub-01 task_mixedgamblestask_run_03 | without bias | r = 1 - 6e-08 |
| ds000256-sub-CTS203 task_restfixationfixed | without bias | r = 1 - 8e-12 |
| ds000256-sub-CTS203 task_restfixationnofeedback | without bias | r = 1 - 4e-07 |
| ds000258-sub-21262 task_rest_echo_1 | without bias | r = 1 - 7e-08 |
| ds002422-sub-02 task_arithm_run_01 | without bias | r = 1 - 9e-07 |
| ds002603-sub-01 task_wm_acq_Mb4Mm3Tr550 | without bias | r = 1 - 6e-14 |
| ds005003-sub-RS001 ses_1_task_rest | without bias | r = 1 - 1e-09 |
| ds005454-sub-16 task_rest | without bias | r = 1 - 9e-15 |
| ds005752-sub-ON01016 ses_01_task_rest_dir_forward | without bias | r = 1 - 5e-09 |
| ds005752-sub-ON01016 ses_01_task_rest_dir_reverse | without bias | r = 1 - 4e-09 |

### The same, larmorprepx's defaults

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| dummy scans | 9 | 9 |  |
| boldref | 9 | 0 | r = 1 - 9e-12 (ds002422-sub-02 task_arithm_run_02) |
| motion | 9 | 0 | 0.03 mm (95 %: 0.07) (ds002422-sub-02 task_arithm_run_01) |
| expected brain | 9 | 0 | r = -0.0065 (ds005003-sub-RS001 ses_1_task_motor) |
| without bias | 9 | 4 | r = 1 - 0.0004 (ds000005-sub-01 task_mixedgamblestask_run_01) |
| mask | 9 | 9 |  |
| to T1w | 9 | 0 | 0.54 mm (95 %: 0.54) (ds002422-sub-02 task_arithm_run_01) |
| method | 9 | 9 |  |
| slice timing | 6 | 6 |  |

### The functional runs without a field map, the chain from the raw run

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| dummy scans | 6 | 6 |  |
| boldref | 6 | 6 |  |
| motion | 6 | 6 |  |
| without bias | 6 | 0 | r = 0.9988 (ds000005-sub-01 task_mixedgamblestask_run_03) |
| mask | 6 | 0 | Dice 0.9883 (ds000005-sub-01 task_mixedgamblestask_run_03) |
| to T1w | 6 | 0 | 0.23 mm (95 %: 0.23) (ds000005-sub-01 task_mixedgamblestask_run_01) |
| method | 6 | 6 |  |

### The same chain, larmorprepx's defaults

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| dummy scans | 6 | 6 |  |
| boldref | 6 | 0 | r = 1 - 6e-12 (ds000228-sub-pixar008 task_pixar) |
| motion | 6 | 0 | 0.03 mm (95 %: 0.07) (ds005003-sub-RS001 ses_1_task_rest) |
| without bias | 6 | 0 | r = 0.9818 (ds005003-sub-RS001 ses_1_task_motor) |
| mask | 6 | 0 | Dice 0.9787 (ds005003-sub-RS001 ses_1_task_motor) |
| to T1w | 6 | 0 | 0.45 mm (95 %: 0.45) (ds005003-sub-RS001 ses_1_task_motor) |
| method | 6 | 6 |  |

### The functional runs, fMRIPrep against itself (its second recordings)

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| dummy scans | 10 | 10 |  |
| boldref | 10 | 10 |  |
| motion | 10 | 10 |  |
| without bias | 10 | 1 | r = 1 - 0.0003 (ds004958-sub-fsm64ps task_rest) |
| mask | 10 | 1 | Dice 0.9816 (ds004958-sub-fsm64ps task_rest) |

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

| Result | Each step on fMRIPrep's input | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults | fMRIPrep against itself |
|---|---|---|---|---|
| voxel size | exact |  |  |  |
| matrix | exact |  |  |  |
| images | exact |  |  |  |
| conformed | exact |  |  |  |
| T1w reference | r = 1 - 2e-05 | r = 1 - 2e-05 [r = 1 - 1e-05] | r = 1 - 2e-05 [r = 1 - 1e-05] |  |
| first bias field | r = 1 - 3e-12 |  |  | r = 1 - 2e-05 |
| t1w | r = 1 - 9e-12 | r = 1 - 5e-05 [r = 1 - 1e-05] | r = 1 - 5e-05 [r = 1 - 1e-05] | r = 1 - 5e-05 |
| mask | exact | Dice 0.9989 [Dice 0.9993] | Dice 0.9989 [Dice 0.9993] | Dice 0.9991 |
| brain | r = 1 - 1e-13 | r = 1 - 0.0005 [r = 1 - 0.0004] | r = 1 - 0.0005 [r = 1 - 0.0003] | r = 1 - 0.0004 |
| bias | r = 1 - 2e-10 | r = 1 - 0.0005 [r = 1 - 0.0002] | r = 1 - 0.0005 [r = 1 - 9e-05] | r = 1 - 0.0005 |
| labels | exact | Dice 0.9975, 0.9980 [Dice 0.9981, 0.9983] | Dice 0.9969, 0.9975 [Dice 0.9978, 0.9977] | Dice 0.9980, 0.9986 |
| segmentation | exact | Dice 0.9979, 0.9977, 0.9891 [Dice 0.9988, 0.9988, 0.9928] | Dice 0.9971, 0.9962, 0.9874 [Dice 0.9981, 0.9975, 0.9914] | Dice 0.9981, 0.9978, 0.9901 |
| gm | exact | r = 0.9989 [r = 1 - 0.0007] | r = 0.9987 [r = 1 - 0.0008] | r = 1 - 0.0009 |
| wm | exact | r = 1 - 0.0008 [r = 1 - 0.0004] | r = 0.9988 [r = 1 - 0.0008] | r = 1 - 0.0008 |
| csf | exact | r = 0.9909 [r = 0.9938] | r = 0.9898 [r = 0.9929] | r = 0.9918 |
| standard t1w | exact | r = 1 - 0.0005 [r = 1 - 0.0006] | r = 1 - 0.0009 [r = 1 - 0.001] | r = 1 - 0.0002 |
| standard mask | exact | Dice 0.9989 [Dice 0.9989] | Dice 0.9985 [Dice 0.9985] | Dice 0.9993 |
| standard segmentation | exact | Dice 0.9917, 0.9879, 0.9688 [Dice 0.9901, 0.9854, 0.9666] | Dice 0.9862, 0.9791, 0.9553 [Dice 0.9846, 0.9766, 0.9511] | Dice 0.9953, 0.9936, 0.9795 |
| standard gm | exact | r = 0.9983 [r = 0.9977] | r = 0.9966 [r = 0.9959] | r = 1 - 0.0007 |
| standard wm | exact | r = 0.9979 [r = 0.9972] | r = 0.9956 [r = 0.9946] | r = 1 - 0.0008 |
| standard csf | exact | r = 0.9942 [r = 0.9935] | r = 0.9909 [r = 0.9900] | r = 0.9970 |
| denoised |  |  |  | r = 1 - 2e-05 |
| head to OASIS30ANTs |  |  |  | 0.14 mm (95 %: 0.34) |
| to_template |  | 0.14 mm (95 %: 0.40) [0.18 mm (95 %: 0.54)] | 0.25 mm (95 %: 0.71) [0.29 mm (95 %: 0.86)] | 0.06 mm (95 %: 0.19) |
| from_template |  | 0.17 mm (95 %: 0.48) [0.22 mm (95 %: 0.64)] | 0.30 mm (95 %: 0.85) [0.36 mm (95 %: 1.03)] | 0.07 mm (95 %: 0.23) |

### ds000256-sub-CTS203

| Result | Each step on fMRIPrep's input | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults |
|---|---|---|---|
| voxel size | exact |  |  |
| matrix | exact |  |  |
| images | exact |  |  |
| conformed | exact |  |  |
| T1w reference | r = 1 - 5e-06 | r = 1 - 5e-06 | r = 1 - 7e-06 |
| first bias field | r = 1 - 8e-12 |  |  |
| t1w | r = 1 - 2e-11 | r = 1 - 0.0002 | r = 1 - 0.0002 |
| mask | exact | Dice 0.9976 | Dice 0.9977 |
| brain | r = 1 - 3e-14 | r = 0.9979 | r = 0.9979 |
| bias | r = 1 - 2e-11 | r = 1 - 0.0003 | r = 1 - 0.0003 |
| labels | exact | Dice 0.9938, 0.9970 | Dice 0.9927, 0.9951 |
| segmentation | exact | Dice 0.9896, 0.9921, 0.9735 | Dice 0.9875, 0.9903, 0.9723 |
| gm | exact | r = 0.9940 | r = 0.9933 |
| wm | exact | r = 0.9952 | r = 0.9946 |
| csf | exact | r = 0.9778 | r = 0.9772 |
| standard t1w | exact | r = 0.9976 | r = 0.9971 |
| standard mask | exact | Dice 0.9980 | Dice 0.9978 |
| standard segmentation | exact | Dice 0.9499, 0.9638, 0.9169 | Dice 0.9386, 0.9556, 0.9008 |
| standard gm | exact | r = 0.9878 | r = 0.9838 |
| standard wm | exact | r = 0.9903 | r = 0.9872 |
| standard csf | exact | r = 0.9789 | r = 0.9733 |
| to_template |  | 0.33 mm (95 %: 0.88) | 0.41 mm (95 %: 1.16) |
| from_template |  | 0.36 mm (95 %: 0.95) | 0.44 mm (95 %: 1.22) |

### ds000258-sub-21262

| Result | Each step on fMRIPrep's input | The chain, larmorprepx's defaults |
|---|---|---|
| voxel size | exact |  |
| matrix | exact |  |
| images | exact |  |
| conformed | exact |  |
| T1w reference | r = 1 - 5e-05 | r = 1 - 5e-05 |
| first bias field | r = 1 - 3e-13 |  |
| t1w | r = 1 - 1e-11 | r = 1 - 8e-05 |
| mask | exact | Dice 0.9998 |
| brain | r = 1 - 1e-12 | r = 1 - 5e-05 |
| bias | r = 1 - 2e-11 | r = 1 - 4e-05 |
| labels | exact | Dice 0.9973, 0.9977 |
| segmentation | exact | Dice 0.9970, 0.9977, 0.9962 |
| gm | exact | r = 0.9990 |
| wm | exact | r = 1 - 0.0006 |
| csf | exact | r = 0.9974 |
| standard t1w | exact | r = 1 - 4e-05 |
| standard mask | exact | Dice 0.9998 |
| standard segmentation | exact | Dice 0.9952, 0.9967, 0.9923 |
| standard gm | exact | r = 1 - 0.0004 |
| standard wm | exact | r = 1 - 0.0002 |
| standard csf | exact | r = 1 - 0.0008 |
| to_template |  | 0.02 mm (95 %: 0.05) |
| from_template |  | 0.03 mm (95 %: 0.06) |

### ds001600-sub-1

| Result | Each step on fMRIPrep's input | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults |
|---|---|---|---|
| voxel size | exact |  |  |
| matrix | exact |  |  |
| images | exact |  |  |
| conformed | exact |  |  |
| T1w reference | r = 1 - 2e-05 | r = 1 - 2e-05 | r = 1 - 2e-05 |
| first bias field | r = 1 - 5e-13 |  |  |
| t1w | r = 1 - 2e-13 | r = 1 - 5e-05 | r = 1 - 6e-05 |
| mask | exact | Dice 0.9996 | Dice 0.9996 |
| brain | r = 1 - 3e-14 | r = 1 - 0.0002 | r = 1 - 0.0002 |
| bias | r = 1 - 1e-12 | r = 1 - 2e-05 | r = 1 - 2e-05 |
| labels | exact | Dice 0.9976, 0.9984 | Dice 0.9971, 0.9981 |
| segmentation | exact | Dice 0.9972, 0.9981, 0.9943 | Dice 0.9948, 0.9959, 0.9929 |
| gm | exact | r = 0.9989 | r = 0.9982 |
| wm | exact | r = 1 - 0.0007 | r = 0.9987 |
| csf | exact | r = 0.9959 | r = 0.9954 |
| standard t1w | exact | r = 1 - 0.0009 | r = 0.9985 |
| standard mask | exact | Dice 0.9989 | Dice 0.9986 |
| standard segmentation | exact | Dice 0.9719, 0.9816, 0.9516 | Dice 0.9622, 0.9746, 0.9369 |
| standard gm | exact | r = 0.9934 | r = 0.9901 |
| standard wm | exact | r = 0.9951 | r = 0.9923 |
| standard csf | exact | r = 0.9890 | r = 0.9838 |
| to_template |  | 0.25 mm (95 %: 0.78) | 0.34 mm (95 %: 1.06) |
| from_template |  | 0.28 mm (95 %: 0.87) | 0.39 mm (95 %: 1.17) |

### ds002422-sub-02

| Result | Each step on fMRIPrep's input | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults |
|---|---|---|---|
| voxel size | exact |  |  |
| matrix | exact |  |  |
| images | exact |  |  |
| conformed | exact |  |  |
| T1w reference | r = 1 - 7e-05 | r = 1 - 7e-05 | r = 1 - 8e-05 |
| first bias field | r = 1 - 7e-13 |  |  |
| t1w | r = 1 - 2e-11 | r = 1 - 0.0001 | r = 1 - 0.0007 |
| mask | exact | Dice 0.9994 | Dice 0.9992 |
| brain | r = 1 - 1e-12 | r = 1 - 0.0005 | r = 1 - 0.0006 |
| bias | r = 1 - 2e-11 | r = 1 - 9e-05 | r = 1 - 0.0005 |
| labels | exact | Dice 0.9934, 0.9979 | Dice 0.9912, 0.9968 |
| segmentation | exact | Dice 0.9931, 0.9973, 0.9959 | Dice 0.9886, 0.9954, 0.9941 |
| gm | exact | r = 0.9966 | r = 0.9947 |
| wm | exact | r = 0.9989 | r = 0.9982 |
| csf | exact | r = 0.9972 | r = 0.9963 |
| standard t1w | exact | r = 1 - 0.0005 | r = 1 - 0.0007 |
| standard mask | exact | Dice 0.9994 | Dice 0.9992 |
| standard segmentation | exact | Dice 0.9769, 0.9922, 0.9796 | Dice 0.9675, 0.9885, 0.9738 |
| standard gm | exact | r = 0.9975 | r = 0.9960 |
| standard wm | exact | r = 0.9989 | r = 0.9982 |
| standard csf | exact | r = 0.9973 | r = 0.9963 |
| to_template | 0.01 mm (95 %: 0.02) | 0.10 mm (95 %: 0.26) | 0.14 mm (95 %: 0.35) |
| from_template | 0.01 mm (95 %: 0.02) | 0.10 mm (95 %: 0.26) | 0.13 mm (95 %: 0.36) |

### ds004884-sub-M2079

| Result | Each step on fMRIPrep's input | The chain, as fMRIPrep does it | The chain, larmorprepx's defaults | fMRIPrep against itself |
|---|---|---|---|---|
| voxel size | exact |  |  |  |
| matrix | exact |  |  |  |
| images | exact |  |  |  |
| conformed | exact |  |  |  |
| T1w reference | r = 1 - 2e-05 | r = 1 - 2e-05 [r = 1 - 2e-05] | r = 1 - 2e-05 [r = 1 - 2e-05] |  |
| first bias field | r = 1 - 1e-13 |  |  | r = 1 - 4e-05 |
| t1w | r = 1 - 1e-12 | r = 1 - 0.0002 [r = 1 - 0.0001] | r = 1 - 0.0002 [r = 1 - 0.0002] | r = 1 - 0.0001 |
| mask | exact | Dice 0.9986 [Dice 0.9987] | Dice 0.9987 [Dice 0.9987] | Dice 0.9994 |
| brain | r = 1 - 3e-13 | r = 1 - 0.0006 [r = 1 - 0.0005] | r = 1 - 0.0005 [r = 1 - 0.0005] | r = 1 - 0.0002 |
| bias | r = 1 - 1e-11 | r = 1 - 0.0005 [r = 1 - 0.0003] | r = 1 - 0.0008 [r = 1 - 0.0007] | r = 1 - 0.0002 |
| labels | exact | Dice 0.9955, 0.9978 [Dice 0.9945, 0.9981] | Dice 0.9942, 0.9964 [Dice 0.9930, 0.9967] | Dice 0.9938, 0.9973 |
| segmentation | exact | Dice 0.9852, 0.9917, 0.9877 [Dice 0.9894, 0.9945, 0.9893] | Dice 0.9868, 0.9923, 0.9891 [Dice 0.9878, 0.9930, 0.9894] | Dice 0.9924, 0.9954, 0.9938 |
| gm | exact | r = 0.9935 [r = 0.9955] | r = 0.9944 [r = 0.9950] | r = 0.9968 |
| wm | exact | r = 0.9966 [r = 0.9979] | r = 0.9970 [r = 0.9975] | r = 0.9983 |
| csf | exact | r = 0.9917 [r = 0.9924] | r = 0.9924 [r = 0.9926] | r = 0.9956 |
| standard t1w | exact | r = 0.9988 [r = 0.9986] | r = 0.9981 [r = 0.9976] | r = 1 - 0.0006 |
| standard mask | exact | Dice 0.9982 [Dice 0.9980] | Dice 0.9980 [Dice 0.9979] | Dice 0.9985 |
| standard segmentation | exact | Dice 0.9498, 0.9735, 0.9589 [Dice 0.9466, 0.9725, 0.9546] | Dice 0.9354, 0.9647, 0.9504 [Dice 0.9287, 0.9615, 0.9447] | Dice 0.9669, 0.9828, 0.9709 |
| standard gm | exact | r = 0.9913 [r = 0.9906] | r = 0.9860 [r = 0.9837] | r = 0.9954 |
| standard wm | exact | r = 0.9951 [r = 0.9948] | r = 0.9915 [r = 0.9902] | r = 0.9975 |
| standard csf | exact | r = 0.9932 [r = 0.9917] | r = 0.9896 [r = 0.9874] | r = 0.9959 |
| denoised |  |  |  | r = 1 - 4e-05 |
| head to OASIS30ANTs |  |  |  | 0.03 mm (95 %: 0.07) |
| to_template | 0.13 mm (95 %: 0.28) [0.23 mm (95 %: 0.48)] | 0.21 mm (95 %: 0.47) [0.28 mm (95 %: 0.60)] | 0.32 mm (95 %: 0.80) [0.41 mm (95 %: 0.97)] | 0.18 mm (95 %: 0.39) |
| from_template | 0.14 mm (95 %: 0.30) [0.25 mm (95 %: 0.52)] | 0.23 mm (95 %: 0.51) [0.30 mm (95 %: 0.65)] | 0.35 mm (95 %: 0.88) [0.44 mm (95 %: 1.05)] | 0.19 mm (95 %: 0.42) |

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
