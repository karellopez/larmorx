# larmorprepx against fMRIPrep 25.2.6

What a participant's images go through in larmorprepx, compared with what fMRIPrep recorded for the same participant
([the runs](../validation/oracle-runs.md); [how the pipeline is made](design.md)): the anatomy, the functional images from the raw runs to every file (field maps, resampling into each
output space, several echoes, confounds), and the surface part from FreeSurfer's reconstruction on.

- **Each step on fMRIPrep's input**: larmorprepx's function is given the file fMRIPrep gave its own step, with the replicas and `--upstream-defects reproduce`. What differs here is that step's alone.
- **The chain**: the whole anatomy from the raw images (or a functional run's fit from the raw run), each stage on larmorprepx's own results; once as fMRIPrep does it (replicas, `reproduce`), once with larmorprepx's defaults (clean rooms, defects corrected).
- **fMRIPrep against itself**: some participants were recorded twice, with the same images and anatomical options and another number of threads (6 or 8, then 4), and the anatomy of four of them again with 8, 2 and 1
  threads (2026-12-25). That difference is the yardstick: ANTs' results depend on its threads, and its `DenoiseImage` differs from one run to the next.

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
- **On one thread the distance is the last bit of `exp` and `log`, nothing else.** The brain extraction's registration of ds000228-sub-pixar008 as fMRIPrep recorded it with one thread (`one_thread.py`): ANTs' own program,
  as built, gives fMRIPrep's file bit for bit; the same program with exactly rounded maths gives larmorx's, bit for bit; the two are 0.08 mm apart. So a registration moves by that much when the last bit of a mathematical
  function changes, as much as between 1 and 8 threads.
- **How far fMRIPrep's anatomy lies from itself** depends on the head. The same participant recorded four or five times, only the threads changed: the normalisation of ds000228 moves by 0.04 to 0.08 mm,
  ds002422's by 0.08 to 0.17, ds001600's by 0.05 to 0.35 (its first recording lies 0.25 to 0.35 from the three others), ds004884's by 0.19 to 0.42 (the table below has more; `thread_spread.py`).
- **Beside that, larmorprepx's chains:** done as fMRIPrep does it, three of the four lie nearer to the recordings than the recording furthest from the others does; with the defaults two of the four do, ds002422 lies a little further
  (0.19 mm on average against 0.14), and the child ds000228 clearly (0.33 against 0.07; as fMRIPrep does it 0.19). One correction moves the most, the registration's affine start (ITK-21): on the same brain it takes
  ds000228 from 0.19 to 0.27 mm, ds002422 from 0.11 to 0.20, ds001600 from 0.13 to 0.16; the corrected brain (its bias field, its tissues) with the original start gives 0.23, 0.11 and 0.15 (`normalization_spread.py`). The original start is no fixed point
  either: in ds000228's recordings it lies 0.5 to 1.9 mm from one to the next.
- **Neither is the better fit.** Laid on the template by each way, fMRIPrep's own T1w fits it equally well: the registration's own measure (the local correlation squared, 0.59 to 0.81) differs by -0.002 to +0.0025, in both directions
  (`fit_check.py`, five participants). The registration ends elsewhere in a flat valley.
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
- **With the defaults** (FSL's programs from the clean rooms), on fMRIPrep's input, head motion differs by 0.02 to 0.03 mm on a head's outside on average, and the mask is the same from the same image. fMRIPrep's two recordings of a run have masks of Dice 0.982 to 1. (Their ways to the T1w are no yardstick:
  the second recording had a field map.)
- **The field maps** made from the raw images: which one each run gets is fMRIPrep's choice in all 21 recordings with functional images, and of the 17 maps the 14 made from phases, a measured field or images of opposite phase encoding are equal bit for bit, the field in Hz
  and its B-spline coefficients. (Their reference images are integers after N4 and differ by 1 in at most 302 voxels.) The three made from the T1w alone (`--use-syn-sdc`) stand on ANTs' registration on several threads: r = 0.974 to 0.999.
- **From the field map on, every step but one is exact** on fMRIPrep's input, in all 36 recorded runs, second recordings included: the way to the field map (the same text), the reference without its distortion and the final mask; the series in the run's own space, the T1w's and the template's, value by value,
  with their references and masks; and the confounds: the same text in 25 of the 36 runs (fMRIPrep's order of the squared columns changes from one process to the next, PIPE-43), in the other 11 a few values that differ from the 14th decimal on.
- **`mask` and `final mask`** are two masks fMRIPrep makes of a run with a field map: the first serves the field map's registration, the second, made again from the reference without its distortion, is the one it publishes, as larmorprepx does
  ([the finding](../findings/fmriprep-functional.md)). Without a field map they are one.
- **Several echoes**: tedana's `t2smap` in the release larmorx follows (26.0.3), its failed fits capped as fMRIPrep's 25.0.1 capped them. In the four recorded runs 1 in 760 to 1 in 5,700 of the combined values differ, r = 1 - 1.5e-9 or nearer; of the T2* maps 213 to 2,577 voxels, at most 14 by more than
  1 %, besides at most 76 whose fit failed in one of the two. The maps in the output spaces are exact when they start from fMRIPrep's. With the
  defaults, from the raw images, T2* is the same inside the brain (0.004 % apart in the median voxel of both masks, two runs); it differs on the rim, where the two masks do and few echoes have signal.
- **The whole run from the raw images**, on fMRIPrep's anatomy and field map: eleven runs of seven participants (each kind of field map, none, several echoes). As fMRIPrep does it, two of them (ds005040-sub-002, and ds005003-sub-RS001's `task-motor` with a field map from the T1w) come out equal but for the last bit: every volume in
  all three spaces, the masks, the transforms' text and the JSON fields are the same, 467 voxels of ds005040's reference differ by a relative 1e-8, a few of ds005003's confounds from the 14th decimal on. In the others head motion is equal, and what follows ANTs' start of the mask moves: masks overlap at Dice 0.992 to 0.9999, the way to the T1w ends 0.01 to 1.26 mm away on a head's outside,
  the series correlate at 0.997 or more (a T2* map in an output space at 0.90: the interpolation spreads the few failed fits). **With the defaults** head motion differs by 0.01 to 0.03 mm, the masks overlap at Dice 0.978 to 0.995, the way to the T1w ends 0.06 to 0.82 mm away (nearer than the chain above in the two runs whose first step went astray in fMRIPrep, PIPE-101), and the
  series correlate at 0.994 or more. The global signal agrees at r = 0.9994 or more, DVARS at 0.9988, framewise displacement at 0.97 (0.80 in ds005040, who hardly moves: 0.014 mm apart).
- **The way to the field map** moves most, 0.1 to 2 mm, in one run 5.3 (ds005752's `dir-reverse`). In all four runs measured where it ends more than 1.5 mm from fMRIPrep's, larmorprepx's default one is the better fit by the registration's own measure (`fieldmap_fit.py`: mutual information 0.198 against 0.174 in that run,
  0.41 to 0.50 against 0.36 to 0.47 in ds002422's three).
- **PIPE-97, measured**: the reference's bias field fitted on an image shrunk by 2, as niworkflows means it, leaves the white matter evener in all 26 runs, at no cost; the masks are as good, the ways to the T1w as good or better, up to 1.2 mm from fMRIPrep's.
  It is larmorprepx's default since 2026-12-27 ([the finding](../findings/fmriprep-functional.md)).

### The field map from two images of opposite phase encoding

**What a user sees.** In a run whose field map comes from two images taken with opposite phase encoding, larmorprepx's series in the *run's own space* lies up to 2.2 mm along the phase-encoding axis (front to back) from fMRIPrep
25.2.6's, and correlates with it less than anything else on this page: the mean images at 0.92 to 0.99, a voxel's time course at 0.70 to 1.00 (median). The series in the T1w's space and the template's agree as in other runs in four of the five runs recorded (mean images at 0.966 or more, time courses at 0.966 or more). In the fifth, ds006736-sub-004, they do not (0.93 to 0.94, and 0.73): there the registration to the T1w, which starts from the
corrected image, ends 3.5 mm from fMRIPrep's. What stays the same in all five: head motion (0.01 to 0.03 mm apart) and the brain's mask (Dice 0.978 to 0.992).

**Why.** Two such images lie apart along the phase encoding for one of two reasons they cannot tell apart: the head moved between them, or the whole field is off by some Hz. sdcflows 2.15.1, inside fMRIPrep 25.2.6, lays the two on each other first, so all of it counts
as movement. sdcflows 2.17.1, the newest, which larmorprepx follows, lets `topup` estimate the movement in the other directions alone, so it counts as field. The map then differs by a constant (0.8 to 36 Hz) and by 3 to 7 Hz more from place to place, the run's own space is corrected by it, and the
registration to the T1w takes it back. The corrections larmorprepx makes in `topup` and `3dvolreg` have no part in it (0.01 Hz).

**With fMRIPrep's releases** (`--releases fmriprep-25.2.6`, the errors still corrected) the run's own space agrees as well: the field map within 0.03 Hz of fMRIPrep's, the mean images at 0.998 or more, a voxel's time course at 0.999 or more, the way to the T1w 0.1 to 0.5 mm away (the table "The whole run on larmorprepx's own field map").

**Which is nearer to the truth?** Neither the images nor fMRIPrep's record can say. Of three measurements (`opposed_images.py`, `t1w_fit.py`) two speak for the newest and one does not decide:

- *Where the scanner put the head.* A head that lay still between the T1w and the run needs no step from one to the other. The registration's step along the phase encoding is smaller with the newest in all five runs; larmorprepx with fMRIPrep's releases makes fMRIPrep's step (within 0.12 mm), so the release alone is the cause:

  | Run | Newest | fMRIPrep 25.2.6's record | The same step to the side, for comparison |
  |---|---:|---:|---:|
  | ds002603-sub-01 `acq-Mb4Mm3Tr550` | 2.5 mm | 4.7 mm | 2.2, 2.3 mm |
  | ds002603-sub-01 `acq-SeqMm3Tr2000` | 2.1 mm | 3.6 mm | 2.5, 2.5 mm |
  | ds004958-sub-fsm64ps | 1.8 mm | 2.3 mm | 0.8, 0.8 mm |
  | ds005040-sub-002 | 0.7 mm | 2.1 mm | 1.5, 1.5 mm |
  | ds006736-sub-004 | 0.7 mm | 1.0 mm | 0.3, 0.3 mm |

  One number speaks the other way: in ds006736-sub-004 the step upwards is larger with the newest, 1.3 mm against 0.2 (0.3 with fMRIPrep's releases).

- *The shift is no movement where it is large.* In the three pairs from Philips scanners the second image lies one voxel (2.7 to 3.0 mm) to the side of the first, where neither the field acts nor a head moves without turning, and 3.0 to 4.5 mm along the phase encoding: most likely the
  way the scanner writes images of the turned encoding, a voxel along both axes. In the three pairs from Siemens scanners it is 0.05 to 0.15 mm to the side and 0.1 to 1.3 mm along the phase encoding. Taking all of it for movement, as 2.15.1 does, leaves the run where the first image was written.
- *How well the run lies on the T1w* does not decide it. With everything else equal (larmorprepx with the newest against larmorprepx with fMRIPrep's releases) the two images share more information with the newest in three runs (0.209 against 0.198, 0.325 against 0.320, 0.141 against 0.120) and as much in two; the part of the run's
  variance that the T1w explains is larger with the newest in two runs and smaller in three. Both lie better on the T1w than fMRIPrep's record by the first measure, in all five runs: that comes from the other corrections.

A field measured from phases could decide it, but its own zero is not known to better than half a turn (203 Hz) in two of the three participants that have one. In the third, ds001600-sub-1, it lies at +0.1 and +3.3 Hz, the two maps from opposed images at -3.0 (2.15.1) and -6.2 (2.17.1). The nearer one there is 2.15.1's, by 3.2 Hz or 0.7 mm: a small shift from a Siemens scanner, which may well be a movement. So the evidence is strongest for the newest where the shift is large, and thin where it is small.

### The surfaces

Three participants were recorded with FreeSurfer 7.3.2 and `--cifti-output 91k` (ds000005-sub-01, ds000228-sub-pixar008, ds002422-sub-02; seven functional runs). larmorprepx's part begins with the finished reconstruction.

- **On fMRIPrep's input every step is exact**, with the replicas and with the clean rooms: the way between FreeSurfer's head and the T1w (the same text), the refined brain mask, the segmentations on the T1w's grid, every surface and every measure on it, the ribbon, the
  cortex' vertices, the way to fsLR, surfaces and maps there, a run's registration by `bbregister` (the same text), and all 91,282 courses of a run in its CIFTI file.
- **The defaults differ where an error is corrected**: 637 voxels more in the mask of the child whose head reaches the image's border (PIPE-107), and a run's way to the T1w by 0.0004 to 0.08 mm, whose two halves fMRIPrep multiplies in the wrong order (PIPE-108;
  [the findings](../findings/fmriprep-surfaces.md)). The files' metadata name neither the computer nor its user (PIPE-106).
- **What stands beside these numbers:** the way to fsLR is fMRIPrep's `--no-msm`. The recorded runs refine it by the folds with `msm`, which larmorprepx does not have; the steps after it were given fMRIPrep's refined sphere.
- **The whole functional run from the raw images** (fMRIPrep's anatomy, surfaces and field map; seven runs), with the defaults: a run's way to the T1w, by `bbregister` on the cortex, ends 0.09 to 0.40 mm from fMRIPrep's on a head's outside; in the CIFTI file a vertex' or voxel's time course correlates at 0.997 to 0.999 (median of each run; 0.979 to 0.996 for
  the lowest twentieth); masks overlap at Dice 0.979 to 0.994, the confounds' table has the same columns but for one to three components in three runs. @@EXACTCHAIN@@
- **`--project-goodvoxels`**, which no recorded run used, finds the same 42,475 voxels as fMRIPrep's own workflow run in its image on ds002422-sub-02's `task-rest` (`goodvoxels_check.py`).

### Memory and time

The peak memory of each stage in a process of its own, Python included (ds004884-sub-M2079, a head of 192 x 256 x 256 voxels, 3 threads; `stage_memory.py`), beside the same programs of ANTs on the same images:

| Stage | Peak (GB) | ANTs' programs on the same images (GB) |
|---|---:|---|
| the T1w reference | 0.38 | `DenoiseImage` 0.52 |
| the brain extraction | 2.34 | `N4BiasFieldCorrection` 1.05 and 1.18, `Atropos` 0.87 (its registration was not measured) |
| the tissues | 0.58 | |
| the normalisation | 2.39 | `antsRegistration` 2.67 |
| the outputs in one space | 1.24 | |

The functional stages of a long run (ds004958-sub-fsm64ps: 600 volumes of 104 x 104 x 72 voxels, 4 threads, the same tool with `runs`):

| Stage | Peak (GB) | Seconds |
|---|---:|---:|
| the motion reference, head motion | 2.9, 3.8 | 18, 29 |
| the mask, the way to the T1w | 0.2, 0.4 | 92, 15 |
| slice timing, the run's own space | 2.9, 3.9 | 43, 36 |
| the T1w's space, the template's at 2 mm | 3.0, 5.1 | 26, 90 |
| the confounds | 4.4 | 89 |
| writing the series in the template's space | about 7.3 (11 bytes a voxel, measured on 200 volumes: 2.4) | |

**The command on a whole participant** (ds002422-sub-02: a head of 256 x 256 x 176 voxels, three runs of 210, 210 and 200 volumes, two field maps; no replica on the computer): 24 min 45 s on 4 threads, the three runs side by side in the last four and a half of them, on a machine with other work: a first
estimate. All 113 files fMRIPrep wrote are there, and nine JSON files more (`outputs_check.py`).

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

larmorx 08ea2002f7a4, 23676e910fc7, 330c76dc8bfe, 342d60eb1d1b, 4fb272464d30, 807a94af7ca9, 84a451c585f5, 927ac57fbff8, 9346c96772a4, ac858f98d891, beeab2e83308, bfa98f90fd48, c5721e3ca69f, d0d520191a08, d202f9f6c71d, f857ef3b60ee, ffce5e81925e; fMRIPrep 25.2.6's recorded runs.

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

### fMRIPrep's anatomy against itself over its threads, and larmorprepx's chains

Each participant recorded four or five times with the same images and seed (one program on 8, 6 or 4, 2 and 1 threads). *Between any two*: the nearest and the furthest pair. *The furthest one*: the recording that lies furthest from the others, its mean distance to them. *Chain*: larmorprepx's mean distance to all of them; bold when it is larger than the furthest recording's.

| Result | Participant | Between any two | The furthest one | Chain, as fMRIPrep does it | Chain, defaults |
|---|---|---|---:|---:|---:|
| the template's way to the T1w (mm, mean) | ds000228-sub-pixar008 | 0.04 to 0.08 | 0.07 | **0.19** | **0.33** |
|  | ds001600-sub-1 | 0.05 to 0.35 | 0.31 | 0.13 | 0.17 |
|  | ds002422-sub-02 | 0.08 to 0.17 | 0.14 | 0.11 | **0.19** |
|  | ds004884-sub-M2079 | 0.19 to 0.42 | 0.33 | 0.24 | 0.32 |
| the T1w's way to the template (mm, mean) | ds000228-sub-pixar008 | 0.03 to 0.06 | 0.06 | **0.16** | **0.27** |
|  | ds001600-sub-1 | 0.04 to 0.31 | 0.27 | 0.11 | 0.15 |
|  | ds002422-sub-02 | 0.08 to 0.18 | 0.14 | 0.11 | **0.20** |
|  | ds004884-sub-M2079 | 0.18 to 0.39 | 0.30 | 0.23 | 0.30 |
| brain mask (1 - Dice, in 0.001) | ds000228-sub-pixar008 | 0.60 to 0.94 | 0.86 | **0.90** | **0.98** |
|  | ds001600-sub-1 | 0.18 to 0.46 | 0.38 | 0.28 | 0.34 |
|  | ds002422-sub-02 | 0.39 to 0.72 | 0.67 | 0.40 | 0.57 |
|  | ds004884-sub-M2079 | 0.22 to 1.44 | 1.27 | 1.06 | 1.05 |
| tissues, the worst of three (1 - Dice, in 0.001) | ds000228-sub-pixar008 | 6.7 to 10.6 | 10.0 | 8.5 | **10.9** |
|  | ds001600-sub-1 | 1.8 to 6.1 | 5.1 | 3.6 | **6.1** |
|  | ds002422-sub-02 | 4.6 to 7.6 | 7.2 | 4.8 | **10.4** |
|  | ds004884-sub-M2079 | 5.7 to 14.5 | 11.7 | 9.8 | **12.3** |
| tissues in the template's space, the same | ds000228-sub-pixar008 | 14 to 22 | 21 | **31** | **47** |
|  | ds001600-sub-1 | 9 to 58 | 51 | 23 | 31 |
|  | ds002422-sub-02 | 18 to 36 | 31 | 24 | **41** |
|  | ds004884-sub-M2079 | 33 to 69 | 58 | 45 | 58 |
| bias-corrected T1w (1 - r, in 0.00001) | ds000228-sub-pixar008 | 1.9 to 7.3 | 6.7 | 3.6 | 3.7 |
|  | ds001600-sub-1 | 1.1 to 6.7 | 5.2 | 3.4 | 4.9 |
|  | ds002422-sub-02 | 5.4 to 14.5 | 13.8 | 7.9 | **66.6** |
|  | ds004884-sub-M2079 | 4.9 to 20.5 | 14.9 | 12.8 | **16.6** |

### The functional runs, each step on fMRIPrep's input

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| dummy scans | 36 | 36 |  |
| boldref | 36 | 36 |  |
| motion | 36 | 36 |  |
| expected brain | 26 | 0 | r = 0.9309 (ds002422-sub-02 task_arithm_run_01) |
| without bias | 36 | 20 | r = 1 - 9e-07 (ds002422-sub-02 task_arithm_run_01) |
| mask | 53 | 49 | Dice 0.9963 (ds004884-sub-M2079-noreconall-syn auto00000) |
| to T1w | 36 | 36 |  |
| method | 36 | 36 |  |
| slice timing | 42 | 42 |  |
| own space | 45 | 45 |  |
| space-T1w_desc-preproc_bold | 36 | 36 |  |
| space-T1w_boldref | 36 | 36 |  |
| space-T1w_desc-brain_mask | 36 | 36 |  |
| space-MNI152NLin2009cAsym_res-2_desc-preproc_bold | 36 | 36 |  |
| space-MNI152NLin2009cAsym_res-2_boldref | 36 | 36 |  |
| space-MNI152NLin2009cAsym_res-2_desc-brain_mask | 36 | 36 |  |
| confounds | 36 | 25 | framewise displacement r = 1.0000 (ds000005-sub-01 task_mixedgamblestask_run_01) |
| combined | 4 | 0 | r = 1 - 1e-09 (ds000258-sub-21262 task_rest_echo_1) |
| T2* | 4 | 0 | r = 0.9959 (ds000210-sub-02 task_rest_run_01_echo_1) |
| space-T1w_T2starmap | 4 | 4 |  |
| space-MNI152NLin2009cAsym_res-2_T2starmap | 4 | 4 |  |
| to field map | 18 | 18 |  |
| unwarped reference | 18 | 18 |  |
| final mask | 18 | 18 |  |
| desc-coeff_fieldmap | 17 | 14 | r = 0.9786 (ds004884-sub-M2079-noreconall-syn auto00000) |
| desc-magnitude_fieldmap | 11 | 0 | Dice 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9996, 0.9995, 0.9996, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9989, 0.9987, 1.0000, 0.9987, 0.9986, 0.9982, 0.9984, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9981, 0.9981, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9978, 0.9980, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9973, 0.9976, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9972, 0.9973, 1.0000, 1.0000, 1.0000, 0.9970, 0.9975, 0.9969, 0.9942, 0.9971, 1.0000, 1.0000, 0.9968, 0.9972, 1.0000, 1.0000, 1.0000, 0.9904, 0.9912, 0.9971, 0.9917, 0.9943, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9967, 0.9966, 0.9965, 0.9967, 1.0000, 1.0000, 0.9961, 0.9934, 0.9966, 1.0000, 1.0000, 0.9971, 0.9971, 0.9968, 0.9969, 0.9970, 0.9972, 0.9970, 0.9942, 0.9967, 0.9968, 0.9926, 0.9912, 0.9937, 1.0000, 1.0000, 1.0000, 1.0000, 0.9937, 0.9932, 1.0000, 1.0000, 1.0000, 0.9976, 0.9891, 0.9868, 0.9937, 1.0000, 0.9974, 0.9947, 0.9969, 0.9917, 0.9884, 0.9971, 1.0000, 0.9974, 0.9973, 1.0000, 1.0000, 1.0000, 0.9974, 0.9952, 0.9970, 1.0000, 1.0000, 0.9924, 0.9896, 0.9972, 0.9945, 0.9948, 0.9967, 0.9974, 0.9951, 0.9915, 0.9975, 1.0000, 1.0000, 1.0000, 0.9974, 0.9975, 1.0000, 1.0000, 1.0000, 0.9936, 0.9922, 0.9972, 0.9973, 0.9973, 1.0000, 0.9926, 0.9897, 0.9946, 0.9944, 0.9970, 1.0000, 0.9976, 0.9973, 0.9950, 0.9949, 0.9884, 0.9851, 0.9856, 0.9879, 0.9959, 0.9929, 0.9937, 0.9940, 0.9979, 0.9978, 0.9957, 0.9980, 1.0000, 1.0000, 0.9965, 0.9947, 0.9964, 0.9983, 0.9985, 0.9968, 0.9971, 0.9987, 0.9976, 0.9966, 0.9989, 0.9989, 0.9962, 0.9972, 0.9984, 0.9970, 0.9980, 0.9994, 0.9983, 0.9974, 0.9962, 0.9971, 0.9987, 0.9971, 0.9979, 0.9983, 0.9969, 0.9965, 0.9976, 0.9983, 0.9979, 0.9974, 0.9969, 0.9965, 0.9969, 0.9979, 0.9984, 0.9971, 0.9962, 0.9952, 0.9956, 0.9968, 0.9955, 0.9973, 1.0000, 1.0000, 0.9987, 0.9988, 1.0000, 1.0000, 1.0000, 1.0000, 0.9980, 0.9940, 0.9940, 0.9975, 1.0000, 0.9974, 0.9968, 0.9929, 0.9867, 0.9898, 0.9926, 0.9957, 1.0000, 0.9949, 0.9950, 0.9957, 0.9998 (ds005752-sub-ON01016-noreconall-direct auto00000) |
| desc-preproc_fieldmap | 17 | 14 | r = 0.9735 (ds004884-sub-M2079-noreconall-syn auto00001) |
| desc-epi_fieldmap | 6 | 0 | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9991, 0.9989, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9950, 0.9942, 1.0000, 1.0000, 1.0000, 1.0000, 0.9944, 0.9897, 0.9900, 0.9902, 0.9937, 1.0000, 1.0000, 1.0000, 0.9945, 0.9784, 0.9899, 1.0000, 0.9873, 0.9894, 1.0000, 1.0000, 0.9822, 0.9804, 0.9945, 0.9933, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9919, 0.9935, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9970, 0.9973, 1.0000, 0.9867, 0.9803, 0.9932, 0.9947, 0.9959, 0.9961, 0.9918, 0.9902, 0.9949, 0.9967, 0.9934, 0.9926, 0.9907, 0.9943, 0.9922, 0.9837, 0.9855, 0.9944, 0.9953, 0.9955, 0.9946, 0.9957, 0.9942, 0.9866, 0.9884, 0.9899, 0.9908, 0.9928, 0.9922, 0.9908, 0.9953, 0.9983, 0.9984, 0.9955, 0.9937, 0.9934, 0.9906, 0.9933, 0.9943, 0.9935, 0.9948, 0.9944, 0.9966, 0.9949, 0.9927, 0.9932, 0.9940, 0.9942, 0.9938, 0.9936, 0.9956, 1.0000, 1.0000, 1.0000, 0.9990, 0.9990, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9987, 0.9987, 1.0000, 1.0000, 0.9986, 0.9985, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 (ds005040-sub-002 auto00000) |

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
| ds000228-sub-pixar008-noreconall-syn task_pixar | without bias | r = 1 - 5e-09 |
| ds002603-sub-01-noreconall-epi task_wm_acq_Mb4Mm3Tr550 | without bias | r = 1 - 5e-14 |
| ds005752-sub-ON01016-noreconall-direct ses_01_task_rest_dir_forward | without bias | r = 1 - 1e-08 |
| ds005752-sub-ON01016-noreconall-direct ses_01_task_rest_dir_reverse | without bias | r = 1 - 3e-09 |
| ds000228-sub-pixar008-noreconall-syn auto00000 | mask | Dice 0.9990 |
| ds004884-sub-M2079-noreconall-syn auto00000 | mask | Dice 0.9963 |
| ds004884-sub-M2079-noreconall-syn auto00001 | mask | Dice 0.9992 |
| ds005040-sub-002 auto00000 | mask | Dice 1.0000 |
| ds000005-sub-01 task_mixedgamblestask_run_01 | confounds | framewise displacement r = 1.0000 |
| ds000005-sub-01 task_mixedgamblestask_run_03 | confounds | dvars r = 1.0000 |
| ds000256-sub-CTS203 task_restfixationnofeedback | confounds | framewise displacement r = 1.0000 |
| ds000258-sub-21262 task_rest_echo_1 | confounds | framewise displacement r = 1.0000 |
| ds002422-sub-02 task_arithm_run_01 | confounds | global signal r = 1.0000 |
| ds002603-sub-01 task_wm_acq_Mb4Mm3Tr550 | confounds | global signal r = 1.0000 |
| ds002603-sub-01-noreconall-epi task_wm_acq_Mb4Mm3Tr550 | confounds | global signal r = 1.0000 |
| ds004958-sub-fsm64ps task_rest | confounds | dvars r = 1.0000 |
| ds004958-sub-fsm64ps-noreconall-pepolar task_rest | confounds | framewise displacement r = 1.0000 |
| ds005003-sub-RS001 ses_1_task_motor | confounds | framewise displacement r = 1.0000 |
| ds005003-sub-RS001-noreconall-syn ses_1_task_motor | confounds | framewise displacement r = 1.0000 |
| ds000210-sub-02 task_cuedSGT_run_01_echo_1 | combined | r = 1.0000 |
| ds000210-sub-02 task_rest_run_01_echo_1 | combined | r = 1 - 2e-10 |
| ds000258-sub-21262 task_rest_echo_1 | combined | r = 1 - 1e-09 |
| ds003592-sub-280 ses_1_task_rest_echo_1 | combined | r = 1 - 6e-11 |
| ds000210-sub-02 task_cuedSGT_run_01_echo_1 | T2* | r = 1.0000 |
| ds000210-sub-02 task_rest_run_01_echo_1 | T2* | r = 0.9959 |
| ds000258-sub-21262 task_rest_echo_1 | T2* | r = 0.9961 |
| ds003592-sub-280 ses_1_task_rest_echo_1 | T2* | r = 1 - 1e-13 |
| ds000228-sub-pixar008-noreconall-syn auto00000 | desc-coeff_fieldmap | r = 0.9981 |
| ds004884-sub-M2079-noreconall-syn auto00000 | desc-coeff_fieldmap | r = 0.9786 |
| ds004884-sub-M2079-noreconall-syn auto00001 | desc-coeff_fieldmap | r = 0.9843 |
| ds000228-sub-pixar008-noreconall-syn auto00000 | desc-magnitude_fieldmap | r = 1 - 6e-06 |
| ds001600-sub-1 auto00000 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9969, 0.9970, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds001600-sub-1 auto00001 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9975, 0.9975, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9973, 0.9970, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9989, 0.9990, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9985, 0.9972, 0.9985, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9979, 0.9974, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9928, 0.9944, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds001600-sub-1 auto00002 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9971, 0.9973, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9976, 0.9979, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9977, 0.9956, 0.9972, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9981, 0.9981, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9978, 0.9979, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9973, 0.9974, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9966, 0.9965, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9949, 0.9948, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds002422-sub-02 auto00000 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9934, 0.9940, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9985, 0.9986, 1.0000, 1.0000, 1.0000, 1.0000, 0.9987, 0.9985, 1.0000, 1.0000, 1.0000, 0.9980, 0.9978, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9973, 0.9972, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9970, 0.9970, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9974, 0.9972, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9982, 0.9981, 1.0000, 0.9982, 0.9967, 0.9984, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9983, 0.9982, 1.0000, 1.0000, 0.9969, 0.9970, 1.0000, 1.0000, 1.0000, 0.9977, 0.9976, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds002422-sub-02 auto00001 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9985, 0.9983, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9970, 0.9964, 1.0000, 0.9967, 0.9965, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9958, 0.9957, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9965, 0.9964, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9963, 0.9964, 1.0000, 1.0000, 0.9967, 0.9927, 0.9967, 1.0000, 1.0000, 0.9964, 0.9968, 1.0000, 1.0000, 0.9943, 0.9926, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9966, 0.9935, 0.9965, 1.0000, 0.9967, 0.9965, 1.0000, 1.0000, 1.0000, 0.9936, 0.9939, 1.0000, 1.0000, 1.0000, 0.9973, 0.9977, 1.0000, 1.0000, 0.9978, 0.9977, 1.0000, 1.0000, 0.9962, 0.9959, 1.0000, 1.0000, 0.9966, 0.9919, 0.9952, 0.9984, 0.9983, 0.9950, 0.9935, 0.9986, 1.0000, 0.9982, 0.9945, 0.9943, 0.9981, 0.9979, 0.9981, 1.0000, 1.0000, 1.0000, 0.9978, 0.9890, 0.9916, 1.0000, 1.0000, 0.9954, 0.9952, 1.0000, 1.0000, 0.9976, 0.9979, 1.0000, 1.0000, 1.0000, 0.9973, 0.9931, 0.9928, 0.9975, 0.9943, 0.9927, 0.9977, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9902, 0.9913, 0.9975, 0.9979, 0.9930, 0.9928, 1.0000, 1.0000, 1.0000, 0.9930, 0.9868, 0.9930, 1.0000, 0.9958, 0.9958, 0.9980, 0.9979, 1.0000, 0.9955, 0.9953, 1.0000, 1.0000, 0.9979, 0.9960, 0.9979, 1.0000, 0.9954, 0.9905, 0.9916, 0.9979, 1.0000, 0.9935, 0.9901, 0.9919, 0.9959, 0.9981, 0.9917, 0.9922, 0.9959, 0.9962, 0.9961, 0.9965, 0.9944, 0.9964, 0.9948, 0.9929, 0.9984, 1.0000, 0.9966, 0.9907, 0.9899, 0.9951, 0.9970, 0.9984, 0.9939, 0.9907, 0.9971, 1.0000, 1.0000, 0.9987, 0.9986, 0.9987, 0.9949, 0.9928, 0.9966, 0.9966, 0.9882, 0.9887, 0.9936, 0.9971, 0.9970, 0.9951, 0.9941, 0.9935, 0.9976, 0.9972, 0.9945, 0.9964, 0.9939, 0.9929, 0.9920, 0.9886, 0.9897, 0.9923, 0.9963, 0.9947, 0.9969, 0.9932, 0.9926, 0.9964, 0.9953, 0.9948, 0.9926, 0.9900, 0.9917, 0.9973, 0.9954, 0.9874, 0.9897, 0.9982, 0.9965, 0.9910, 0.9874, 0.9920, 0.9999 |
| ds002603-sub-01 auto00000 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9998, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9998, 0.9998, 1.0000, 0.9998, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9998, 0.9998, 0.9998, 0.9995, 0.9997, 1.0000, 1.0000, 0.9998, 0.9998, 1.0000, 0.9998, 0.9998, 0.9998, 0.9997, 0.9998, 1.0000, 0.9998, 0.9998, 1.0000, 0.9997, 0.9995, 0.9998, 0.9998, 0.9998, 1.0000, 1.0000, 0.9998, 0.9996, 0.9998, 1.0000, 0.9998, 0.9998, 1.0000, 1.0000, 1.0000, 0.9998, 0.9993, 0.9995, 1.0000, 0.9995, 0.9995, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 0.9997, 0.9997, 0.9997, 0.9997, 0.9996, 0.9996, 1.0000, 1.0000, 1.0000, 1.0000, 0.9992, 0.9992, 0.9996, 0.9996, 0.9996, 0.9992, 0.9996, 0.9996, 0.9992, 0.9996, 0.9996, 0.9996, 1.0000, 1.0000, 0.9996, 0.9991, 0.9996, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9995, 0.9995, 0.9990, 0.9990, 1.0000, 1.0000, 0.9995, 0.9995, 1.0000, 0.9995, 0.9987, 0.9992, 1.0000, 1.0000, 0.9996, 0.9992, 0.9996, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 0.9997, 0.9995, 0.9997, 0.9997, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 0.9998, 0.9998, 0.9998, 0.9998, 0.9998, 0.9994, 0.9996, 1.0000, 1.0000, 0.9998, 0.9998, 1.0000, 0.9998, 0.9999, 1.0000, 1.0000, 0.9999, 0.9999, 0.9998, 0.9997, 0.9999, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 0.9999, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000 |
| ds004884-sub-M2079-noreconall-syn auto00000 | desc-magnitude_fieldmap | r = 1 - 0.0002 |
| ds004884-sub-M2079-noreconall-syn auto00001 | desc-magnitude_fieldmap | r = 1 - 8e-05 |
| ds005454-sub-16 gre16 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9998, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9996, 0.9996, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9995, 0.9995, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9994, 0.9993, 1.0000, 0.9993, 0.9986, 0.9994, 1.0000, 1.0000, 0.9993, 0.9993, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9993, 0.9992, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9992, 0.9992, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9992, 0.9992, 1.0000, 1.0000, 1.0000, 0.9992, 0.9984, 0.9991, 0.9992, 0.9983, 0.9992, 0.9992, 0.9992, 1.0000, 1.0000, 0.9984, 0.9984, 0.9992, 0.9991, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9992, 0.9992, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9991, 0.9991, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9991, 0.9991, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9992, 0.9992, 1.0000, 1.0000, 1.0000, 0.9991, 0.9991, 1.0000, 0.9992, 0.9992, 1.0000, 0.9992, 0.9986, 0.9992, 0.9986, 0.9986, 0.9994, 0.9994, 1.0000, 1.0000, 1.0000, 1.0000, 0.9995, 0.9996, 1.0000, 1.0000, 1.0000, 0.9993, 0.9991, 0.9997, 1.0000, 1.0000, 0.9998, 0.9998, 1.0000, 1.0000, 1.0000, 0.9998, 0.9995, 0.9994, 0.9995, 0.9999, 0.9997, 0.9997, 1.0000, 1.0000, 0.9999, 0.9995, 0.9993, 0.9997, 0.9999, 0.9997, 0.9997, 0.9998, 1.0000, 0.9998, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 0.9998, 0.9995, 0.9995, 0.9997, 0.9997, 0.9997, 1.0000, 0.9997, 0.9994, 0.9997, 0.9997, 0.9997, 0.9989, 0.9989, 0.9996, 0.9996, 1.0000, 0.9996, 0.9990, 0.9995, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds005752-sub-ON01016-noreconall-direct auto00000 | desc-magnitude_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9996, 0.9995, 0.9996, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9989, 0.9987, 1.0000, 0.9987, 0.9986, 0.9982, 0.9984, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9981, 0.9981, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9978, 0.9980, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9973, 0.9976, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9972, 0.9973, 1.0000, 1.0000, 1.0000, 0.9970, 0.9975, 0.9969, 0.9942, 0.9971, 1.0000, 1.0000, 0.9968, 0.9972, 1.0000, 1.0000, 1.0000, 0.9904, 0.9912, 0.9971, 0.9917, 0.9943, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9967, 0.9966, 0.9965, 0.9967, 1.0000, 1.0000, 0.9961, 0.9934, 0.9966, 1.0000, 1.0000, 0.9971, 0.9971, 0.9968, 0.9969, 0.9970, 0.9972, 0.9970, 0.9942, 0.9967, 0.9968, 0.9926, 0.9912, 0.9937, 1.0000, 1.0000, 1.0000, 1.0000, 0.9937, 0.9932, 1.0000, 1.0000, 1.0000, 0.9976, 0.9891, 0.9868, 0.9937, 1.0000, 0.9974, 0.9947, 0.9969, 0.9917, 0.9884, 0.9971, 1.0000, 0.9974, 0.9973, 1.0000, 1.0000, 1.0000, 0.9974, 0.9952, 0.9970, 1.0000, 1.0000, 0.9924, 0.9896, 0.9972, 0.9945, 0.9948, 0.9967, 0.9974, 0.9951, 0.9915, 0.9975, 1.0000, 1.0000, 1.0000, 0.9974, 0.9975, 1.0000, 1.0000, 1.0000, 0.9936, 0.9922, 0.9972, 0.9973, 0.9973, 1.0000, 0.9926, 0.9897, 0.9946, 0.9944, 0.9970, 1.0000, 0.9976, 0.9973, 0.9950, 0.9949, 0.9884, 0.9851, 0.9856, 0.9879, 0.9959, 0.9929, 0.9937, 0.9940, 0.9979, 0.9978, 0.9957, 0.9980, 1.0000, 1.0000, 0.9965, 0.9947, 0.9964, 0.9983, 0.9985, 0.9968, 0.9971, 0.9987, 0.9976, 0.9966, 0.9989, 0.9989, 0.9962, 0.9972, 0.9984, 0.9970, 0.9980, 0.9994, 0.9983, 0.9974, 0.9962, 0.9971, 0.9987, 0.9971, 0.9979, 0.9983, 0.9969, 0.9965, 0.9976, 0.9983, 0.9979, 0.9974, 0.9969, 0.9965, 0.9969, 0.9979, 0.9984, 0.9971, 0.9962, 0.9952, 0.9956, 0.9968, 0.9955, 0.9973, 1.0000, 1.0000, 0.9987, 0.9988, 1.0000, 1.0000, 1.0000, 1.0000, 0.9980, 0.9940, 0.9940, 0.9975, 1.0000, 0.9974, 0.9968, 0.9929, 0.9867, 0.9898, 0.9926, 0.9957, 1.0000, 0.9949, 0.9950, 0.9957, 0.9998 |
| ds000228-sub-pixar008-noreconall-syn auto00000 | desc-preproc_fieldmap | r = 1 - 0.001 |
| ds004884-sub-M2079-noreconall-syn auto00000 | desc-preproc_fieldmap | r = 0.9951 |
| ds004884-sub-M2079-noreconall-syn auto00001 | desc-preproc_fieldmap | r = 0.9735 |
| ds001600-sub-1 auto00003 | desc-epi_fieldmap | Dice 1.0000, 1.0000, 1.0000, 0.9999, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9979, 0.9975, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9964, 0.9967, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9987, 0.9988, 1.0000, 1.0000, 1.0000, 1.0000, 0.9990, 0.9990, 1.0000, 1.0000, 0.9991, 0.9972, 0.9981, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9981, 0.9980, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9973, 0.9976, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9946, 0.9947, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds002603-sub-01-noreconall-epi auto00001 | desc-epi_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9987, 0.9986, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9994, 0.9993, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds002603-sub-01-noreconall-epi auto00002 | desc-epi_fieldmap | Dice 1.0000, 0.9997, 0.9999, 1.0000, 1.0000, 0.9998, 0.9997, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9994, 0.9995, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9956, 0.9956, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9917, 0.9939, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9903, 0.9924, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9977, 0.9980, 1.0000, 0.9981, 0.9983, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9992, 0.9993, 0.9993, 0.9994, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9995, 0.9994, 1.0000, 1.0000, 0.9994, 0.9994, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9989, 0.9988, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9980, 0.9978, 1.0000, 1.0000, 1.0000 |
| ds005040-sub-002 auto00000 | desc-epi_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9991, 0.9989, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9950, 0.9942, 1.0000, 1.0000, 1.0000, 1.0000, 0.9944, 0.9897, 0.9900, 0.9902, 0.9937, 1.0000, 1.0000, 1.0000, 0.9945, 0.9784, 0.9899, 1.0000, 0.9873, 0.9894, 1.0000, 1.0000, 0.9822, 0.9804, 0.9945, 0.9933, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9919, 0.9935, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9970, 0.9973, 1.0000, 0.9867, 0.9803, 0.9932, 0.9947, 0.9959, 0.9961, 0.9918, 0.9902, 0.9949, 0.9967, 0.9934, 0.9926, 0.9907, 0.9943, 0.9922, 0.9837, 0.9855, 0.9944, 0.9953, 0.9955, 0.9946, 0.9957, 0.9942, 0.9866, 0.9884, 0.9899, 0.9908, 0.9928, 0.9922, 0.9908, 0.9953, 0.9983, 0.9984, 0.9955, 0.9937, 0.9934, 0.9906, 0.9933, 0.9943, 0.9935, 0.9948, 0.9944, 0.9966, 0.9949, 0.9927, 0.9932, 0.9940, 0.9942, 0.9938, 0.9936, 0.9956, 1.0000, 1.0000, 1.0000, 0.9990, 0.9990, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9987, 0.9987, 1.0000, 1.0000, 0.9986, 0.9985, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |
| ds006736-sub-004 auto00000 | desc-epi_fieldmap | Dice 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 1.0000, 1.0000, 1.0000, 0.9996, 0.9996, 1.0000, 0.9996, 0.9996, 1.0000, 1.0000, 0.9996, 0.9991, 0.9972, 0.9945, 0.9927, 0.9939, 0.9965, 0.9961, 0.9945, 0.9944, 0.9975, 1.0000, 1.0000, 1.0000, 0.9995, 0.9995, 1.0000, 0.9995, 0.9989, 0.9984, 0.9989, 0.9989, 0.9989, 1.0000, 1.0000, 1.0000, 0.9994, 0.9994, 0.9988, 0.9980, 0.9994, 0.9994, 0.9988, 0.9994, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9970, 0.9965, 0.9992, 0.9992, 0.9985, 0.9984, 0.9993, 1.0000, 1.0000, 1.0000, 1.0000, 0.9992, 0.9991, 0.9991, 0.9991, 1.0000, 0.9990, 0.9979, 0.9980, 0.9979, 0.9988, 0.9976, 0.9964, 0.9988, 1.0000, 0.9988, 0.9971, 0.9986, 0.9986, 0.9973, 0.9984, 1.0000, 1.0000, 0.9986, 0.9955, 0.9970, 0.9985, 0.9983, 1.0000, 0.9981, 0.9981, 0.9981, 0.9980, 1.0000, 1.0000, 1.0000, 0.9977, 0.9973, 1.0000, 1.0000, 1.0000, 0.9974, 0.9921, 0.9914, 0.9919, 0.9936, 1.0000, 0.9900, 0.9905, 1.0000, 1.0000, 0.9961, 0.9965, 0.9960, 0.9963, 0.9922, 0.9926, 1.0000, 1.0000, 0.9956, 0.9958, 1.0000, 0.9963, 0.9913, 0.9904, 0.9919, 0.9954, 1.0000, 1.0000, 1.0000, 0.9959, 0.9961, 1.0000, 1.0000, 1.0000, 0.9966, 0.9967, 1.0000, 1.0000, 0.9970, 0.9953, 0.9976, 1.0000, 0.9955, 0.9959, 1.0000, 1.0000, 1.0000, 1.0000, 0.9985, 0.9936, 0.9936, 0.9987, 1.0000, 0.9988, 0.9950, 0.9957, 0.9969, 0.9970, 0.9980, 0.9980, 0.9991, 1.0000, 0.9992, 0.9992, 0.9992, 0.9992, 1.0000, 1.0000, 0.9983, 0.9985, 0.9992, 0.9976, 0.9978, 0.9962, 0.9944, 0.9954, 0.9950, 0.9961, 0.9976, 0.9984, 0.9960, 0.9969, 0.9984, 0.9983, 0.9948, 0.9909, 0.9928, 0.9973, 0.9974, 0.9974, 0.9972, 0.9963, 0.9961, 0.9959, 0.9954, 0.9917, 0.9919, 0.9944, 0.9932, 0.9920, 0.9964, 0.9939, 0.9916, 0.9979, 0.9944, 0.9897, 0.9876, 0.9924, 0.9960, 0.9958, 0.9989, 0.9955, 0.9916, 0.9893, 0.9922, 0.9942, 0.9941, 0.9943, 0.9945, 0.9978, 0.9974, 0.9965, 0.9940, 0.9920, 0.9929, 0.9922, 0.9959, 0.9974, 0.9975, 0.9973, 0.9973, 0.9986, 0.9985, 0.9955, 0.9970, 1.0000, 0.9970, 0.9969, 0.9984, 0.9953, 0.9924, 0.9938, 0.9984, 1.0000, 1.0000, 0.9982, 0.9962, 0.9965, 0.9950, 0.9999 |
| ds004958-sub-fsm64ps-noreconall-pepolar auto00001 | desc-epi_fieldmap | Dice 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9996, 0.9996, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9997, 0.9997, 0.9997, 0.9997, 0.9997, 0.9997, 1.0000, 1.0000, 1.0000, 1.0000, 0.9998, 0.9998, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9995, 0.9994, 1.0000, 1.0000, 1.0000, 1.0000, 0.9994, 0.9994, 1.0000, 0.9994, 0.9993, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9993, 0.9992, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9991, 0.9990, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9964, 0.9962, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 0.9960, 0.9962, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000 |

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

### The functional runs, the chain from the raw run to its files

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| desc-brain_mask | 11 | 2 | Dice 0.9923 (ds002422-sub-02 task_arithm_run_02) |
| desc-confounds_timeseries | 11 | 1 | white matter r = 0.8306 (ds002422-sub-02 task_arithm_run_01) |
| desc-coreg_boldref | 11 | 1 | r = 0.9736 (ds002422-sub-02 task_arithm_run_02) |
| desc-hmc_boldref | 11 | 11 |  |
| desc-preproc_bold | 11 | 2 | r = 1 - 0.0001 (ds006736-sub-004 task_freeRecall) |
| from-boldref_to-T1w_mode-image_desc-coreg_xfm | 11 | 2 | 1.26 mm (95 %: 1.26) (ds002422-sub-02 task_arithm_run_02) |
| from-boldref_to-auto00000_mode-image_desc-fmap_xfm | 7 | 2 | 2.24 mm (95 %: 2.24) (ds002422-sub-02 task_arithm_run_01) |
| from-orig_to-boldref_mode-image_desc-hmc_xfm | 11 | 11 |  |
| space-MNI152NLin2009cAsym_res-2_boldref | 11 | 1 | r = 0.9782 (ds002422-sub-02 task_arithm_run_02) |
| space-MNI152NLin2009cAsym_res-2_desc-brain_mask | 11 | 2 | Dice 0.9871 (ds002422-sub-02 task_arithm_run_02) |
| space-MNI152NLin2009cAsym_res-2_desc-preproc_bold | 11 | 2 | r = 0.9973 (ds002422-sub-02 task_arithm_run_02) |
| space-T1w_boldref | 11 | 1 | r = 0.9761 (ds002422-sub-02 task_arithm_run_02) |
| space-T1w_desc-brain_mask | 11 | 2 | Dice 0.9883 (ds002422-sub-02 task_arithm_run_02) |
| space-T1w_desc-preproc_bold | 11 | 2 | r = 0.9973 (ds002422-sub-02 task_arithm_run_02) |
| desc-coreg_boldref.json | 11 | 11 |  |
| from-boldref_to-auto00000_mode-image_desc-fmap_xfm.json | 7 | 7 |  |
| desc-hmc_boldref.json | 11 | 11 |  |
| space-MNI152NLin2009cAsym_res-2_desc-brain_mask.json | 11 | 11 |  |
| space-T1w_desc-brain_mask.json | 11 | 11 |  |
| space-T1w_desc-preproc_bold.json | 11 | 11 |  |
| desc-brain_mask.json | 11 | 11 |  |
| from-orig_to-boldref_mode-image_desc-hmc_xfm.json | 11 | 11 |  |
| space-MNI152NLin2009cAsym_res-2_boldref.json | 11 | 11 |  |
| desc-preproc_bold.json | 11 | 11 |  |
| desc-confounds_timeseries.json | 11 | 2 | 358 fields differ: a_comp_cor_00, a_comp_cor_01, a_comp_cor_02, a_comp_cor_03, a_comp_cor_04, a_comp_cor_05; 1 more: w_comp_cor_34 (ds002422-sub-02 task_arithm_run_01) |
| from-boldref_to-T1w_mode-image_desc-coreg_xfm.json | 11 | 11 |  |
| space-MNI152NLin2009cAsym_res-2_desc-preproc_bold.json | 11 | 11 |  |
| space-T1w_boldref.json | 11 | 11 |  |
| from-boldref_to-auto00001_mode-image_desc-fmap_xfm | 2 | 0 | 1.11 mm (95 %: 1.11) (ds002422-sub-02 task_rest) |
| from-boldref_to-auto00001_mode-image_desc-fmap_xfm.json | 2 | 2 |  |
| space-MNI152NLin2009cAsym_res-2_T2starmap | 1 | 0 | r = 0.9140 (ds000258-sub-21262 task_rest_echo_1) |
| space-T1w_T2starmap | 1 | 0 | r = 0.8988 (ds000258-sub-21262 task_rest_echo_1) |
| space-boldref_T2starmap | 1 | 0 | r = 0.9960 (ds000258-sub-21262 task_rest_echo_1) |
| space-boldref_T2starmap.json | 1 | 1 |  |
| space-MNI152NLin2009cAsym_res-2_T2starmap.json | 1 | 1 |  |
| space-T1w_T2starmap.json | 1 | 1 |  |
| from-boldref_to-gre16_mode-image_desc-fmap_xfm | 1 | 0 | 0.66 mm (95 %: 0.66) (ds005454-sub-16 task_rest) |
| from-boldref_to-gre16_mode-image_desc-fmap_xfm.json | 1 | 1 |  |

### The same chain, larmorprepx's defaults

| Result | Compared | Exact | The furthest |
|---|---:|---:|---|
| desc-brain_mask | 11 | 0 | Dice 0.9781 (ds000258-sub-21262 task_rest_echo_1) |
| desc-confounds_timeseries | 11 | 0 | framewise displacement r = 0.8014 (ds005040-sub-002 task_clip_run_1) |
| desc-coreg_boldref | 11 | 0 | r = 0.9815 (ds005003-sub-RS001-noreconall-syn ses_1_task_motor) |
| desc-hmc_boldref | 11 | 0 | r = 1 - 2e-10 (ds005454-sub-16 task_rest) |
| desc-preproc_bold | 11 | 0 | r = 0.9940 (ds000258-sub-21262 task_rest_echo_1) |
| from-boldref_to-T1w_mode-image_desc-coreg_xfm | 11 | 0 | 0.82 mm (95 %: 0.82) (ds005003-sub-RS001-noreconall-syn ses_1_task_motor) |
| from-boldref_to-auto00000_mode-image_desc-fmap_xfm | 7 | 0 | 5.34 mm (95 %: 5.34) (ds005752-sub-ON01016-noreconall-direct ses_01_task_rest_dir_reverse) |
| from-orig_to-boldref_mode-image_desc-hmc_xfm | 11 | 0 | 0.03 mm (95 %: 0.07) (ds005003-sub-RS001-noreconall-syn ses_1_task_rest) |
| space-MNI152NLin2009cAsym_res-2_boldref | 11 | 0 | r = 0.9831 (ds005003-sub-RS001-noreconall-syn ses_1_task_motor) |
| space-MNI152NLin2009cAsym_res-2_desc-brain_mask | 11 | 0 | Dice 0.9810 (ds000258-sub-21262 task_rest_echo_1) |
| space-MNI152NLin2009cAsym_res-2_desc-preproc_bold | 11 | 0 | r = 0.9948 (ds000258-sub-21262 task_rest_echo_1) |
| space-T1w_boldref | 11 | 0 | r = 0.9759 (ds005003-sub-RS001-noreconall-syn ses_1_task_motor) |
| space-T1w_desc-brain_mask | 11 | 0 | Dice 0.9802 (ds000258-sub-21262 task_rest_echo_1) |
| space-T1w_desc-preproc_bold | 11 | 0 | r = 0.9943 (ds000258-sub-21262 task_rest_echo_1) |
| desc-coreg_boldref.json | 11 | 11 |  |
| from-boldref_to-auto00000_mode-image_desc-fmap_xfm.json | 7 | 7 |  |
| desc-hmc_boldref.json | 11 | 11 |  |
| space-MNI152NLin2009cAsym_res-2_desc-brain_mask.json | 11 | 11 |  |
| space-T1w_desc-brain_mask.json | 11 | 11 |  |
| space-T1w_desc-preproc_bold.json | 11 | 11 |  |
| desc-brain_mask.json | 11 | 11 |  |
| from-orig_to-boldref_mode-image_desc-hmc_xfm.json | 11 | 11 |  |
| space-MNI152NLin2009cAsym_res-2_boldref.json | 11 | 11 |  |
| desc-preproc_bold.json | 11 | 11 |  |
| desc-confounds_timeseries.json | 11 | 0 | 358 fields differ: a_comp_cor_00, a_comp_cor_01, a_comp_cor_02, a_comp_cor_03, a_comp_cor_04, a_comp_cor_05; 6 more: csf, csf_wm, global_signal, tcompcor, w_comp_cor_34, white_matter (ds002422-sub-02 task_arithm_run_01) |
| from-boldref_to-T1w_mode-image_desc-coreg_xfm.json | 11 | 11 |  |
| space-MNI152NLin2009cAsym_res-2_desc-preproc_bold.json | 11 | 11 |  |
| space-T1w_boldref.json | 11 | 11 |  |
| from-boldref_to-auto00001_mode-image_desc-fmap_xfm | 2 | 0 | 1.54 mm (95 %: 1.54) (ds002422-sub-02 task_rest) |
| from-boldref_to-auto00001_mode-image_desc-fmap_xfm.json | 2 | 2 |  |
| space-MNI152NLin2009cAsym_res-2_T2starmap | 1 | 0 | r = 0.7455 (ds000258-sub-21262 task_rest_echo_1) |
| space-T1w_T2starmap | 1 | 0 | r = 0.7138 (ds000258-sub-21262 task_rest_echo_1) |
| space-boldref_T2starmap | 1 | 0 | r = 0.7604 (ds000258-sub-21262 task_rest_echo_1) |
| space-boldref_T2starmap.json | 1 | 1 |  |
| space-MNI152NLin2009cAsym_res-2_T2starmap.json | 1 | 1 |  |
| space-T1w_T2starmap.json | 1 | 1 |  |
| from-boldref_to-gre16_mode-image_desc-fmap_xfm | 1 | 0 | 0.17 mm (95 %: 0.17) (ds005454-sub-16 task_rest) |
| from-boldref_to-gre16_mode-image_desc-fmap_xfm.json | 1 | 1 |  |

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
