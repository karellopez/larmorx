# Whole runs from the raw images, beside fMRIPrep's

What a user gets: `larmorprepx DATASET OUT participant --output-spaces MNI152NLin2009cAsym:res-2 T1w func --cifti-output 91k`, nothing else said, on the three participants whom fMRIPrep 25.2.6 was recorded on with surfaces and CIFTI files. Every step is larmorprepx's own, from
the raw images to the last file: the brain, the reconstruction of the cortex by larmorx's `recon-all`, the registrations, the functional runs. The defaults: the clean rooms, the originals' errors corrected. No FreeSurfer, no FSL, no package of another licence was there, and nothing was
downloaded (2026-12-30). The step-by-step comparison, each step on fMRIPrep's own input, is another page ([comparison.md](comparison.md)).

| | ds000228-sub-pixar008 | ds002422-sub-02 | ds000005-sub-01 |
|---|---:|---:|---:|
| Functional runs, field maps | 1, none | 3, 2 | 3, none |
| Time on 3 threads, a busy machine (first estimate) | 25 min | 30 min | 32 min |
| of it the reconstruction | 2.6 min | 2.6 min | 2.7 min |
| fMRIPrep's recorded run, 8 threads | 2 h 27 | 3 h 22 | 2 h 34 |
| The most memory a step held | 2.6 GB | 2.6 GB | 2.9 GB |
| fMRIPrep's files in `anat`, `func`, `fmap`; missing here | 93; 2 | 165; 2 | 149; 2 |

**The files.** Two are missing everywhere: the spheres that MSM refined (`desc-msmsulc_sphere`), in whose place larmorprepx's own stand (`desc-larmorxsulc_sphere`). More are here: a JSON file beside each file that has none in fMRIPrep's output. FreeSurfer's folder holds what FreeSurfer 8.2.0 writes. Not written yet: the report with its
figures, and the methods' text (`logs/CITATION.*`), which belongs to it; fMRIPrep also leaves FreeSurfer's `fsaverage` beside the participants, larmorprepx does not.

## How far is near? fMRIPrep's own spread

ANTs' programs give another result with another number of threads, so two runs of fMRIPrep on one participant differ. How much was recorded for the anatomy alone (1, 2 and 8 threads, and an earlier run). What fMRIPrep with surfaces would have written from each of these recordings was made here
([`as_fmriprep.py`](../../validation/investigations/larmorprepx/as_fmriprep.py)): FreeSurfer's reconstruction of that recording's T1w and brain, and all that follows, by the exact replicas and with fMRIPrep's errors kept. The control, the recorded run made again in this way, is fMRIPrep's in every
file of the anatomy to the last bit, and in the functional run's motion and own space; the rest of the functional run moves only by ANTs' registration in the mask.

In the table the first number is the distance of larmorprepx's file from fMRIPrep's record, and the brackets hold the distances of the nearest and the furthest two of fMRIPrep's own. **Bold**: further than those (by more than 5 %). 0 is the same file. For ds000005-sub-01 there is no second recording. On fsLR, where
larmorprepx has its own registration in MSM's place, "the same method" is the distance when fMRIPrep's files are laid there by that registration too.

| Result | ds000228-sub-pixar008 (3.5 years) | ds002422-sub-02 (large ventricles) | ds000005-sub-01 |
|---|---|---|---|
| **The anatomy** | | | |
| T1w without its bias field, 1 - r | 4.2e-05 (3.3e-05 to 7.2e-05) | **0.00071 (3.5e-05 to 0.00015)** | 0.0002 |
| brain mask, 1 - Dice | 0.0019 (0.0014 to 0.0019) | 0.0045 (0.0029 to 0.0067) | 0.0031 |
| tissues, 1 - Dice of the worst | **0.022 (0.013 to 0.019)** | 0.016 (0.0099 to 0.023) | 0.03 |
| grey matter's map, 1 - r | **0.0022 (0.0013 to 0.0018)** | 0.0097 (0.0052 to 0.011) | 0.0071 |
| white matter's map, 1 - r | **0.0011 (0.00044 to 0.00076)** | **0.0021 (0.00092 to 0.0017)** | 0.0025 |
| fluid's map, 1 - r | 0.017 (0.012 to 0.016) | 0.012 (0.0077 to 0.018) | 0.021 |
| structures on the T1w's grid, 1 - Dice (mean) | 0.083 (0.05 to 0.1) | 0.18 (0.13 to 0.21) | 0.056 |
| structures and parcels, the same | 0.075 (0.059 to 0.082) | 0.15 (0.12 to 0.19) | 0.066 |
| the cortex' ribbon, 1 - Dice | 0.03 (0.024 to 0.031) | 0.072 (0.055 to 0.11) | 0.038 |
| between the T1w and FreeSurfer's head, mm | 0.011 (0.0016 to 0.022) | 0.018 (0.0084 to 0.029) | 0.026 |
| T1w to MNI152NLin2009cAsym, mm | 0.07 (0.046 to 0.07) | **0.38 (0.078 to 0.15)** | 0.087 |
| and back, mm | **0.1 (0.055 to 0.064)** | **0.38 (0.074 to 0.14)** | 0.098 |
| T1w to MNI152NLin6Asym, mm (recorded once) | 0.27 | 0.26 | 0.093 |
| and back, mm (recorded once) | 0.24 | 0.24 | 0.12 |
| in the template's space: T1w, 1 - r | 0.00092 (0.0011 to 0.0013) | 0.0035 (0.0022 to 0.0041) | 0.00077 |
| the same: mask, 1 - Dice | 0.00098 (0.0019 to 0.002) | 0.0024 (0.0037 to 0.0072) | 0.0011 |
| the same: tissues, 1 - Dice of the worst | **0.03 (0.021 to 0.024)** | **0.091 (0.041 to 0.06)** | 0.038 |
| the same: grey matter's map, 1 - r | **0.0013 (0.00083 to 0.0011)** | **0.015 (0.0039 to 0.0072)** | 0.0024 |
| the same: white matter's map, 1 - r | **0.0013 (0.00064 to 0.00081)** | **0.0077 (0.0011 to 0.002)** | 0.0011 |
| the same: fluid's map, 1 - r | **0.0052 (0.0041 to 0.0045)** | **0.023 (0.0081 to 0.015)** | 0.0048 |
| **The reconstruction** (FreeSurfer's folder) | | | |
| white surface, mm | 0.098 (0.072 to 0.099) | 0.26 (0.21 to 0.38) | 0.089 |
| outer surface, mm | 0.13 (0.1 to 0.13) | 0.22 (0.16 to 0.23) | 0.098 |
| thickness, mm on average | 0.21 (0.2 to 0.22) | 0.28 (0.26 to 0.38) | 0.19 |
| thickness on fsaverage, 1 - r | 0.083 (0.072 to 0.088) | 0.13 (0.12 to 0.2) | 0.072 |
| depth on fsaverage, 1 - r | **0.018 (0.011 to 0.015)** | 0.028 (0.015 to 0.03) | 0.0068 |
| curvature on fsaverage, 1 - r | 0.055 (0.048 to 0.063) | 0.09 (0.081 to 0.18) | 0.038 |
| structures, 1 - Dice (mean) | 0.07 (0.047 to 0.079) | 0.16 (0.11 to 0.17) | 0.046 |
| vertices with another Desikan parcel | 0.022 (0.023 to 0.024) | 0.026 (0.025 to 0.03) | 0.022 |
| with another Destrieux parcel | 0.056 (0.055 to 0.058) | 0.057 (0.056 to 0.063) | 0.056 |
| the structures' volumes, relative (median) | 0.019 (0.012 to 0.022) | 0.046 (0.025 to 0.064) | 0.014 |
| the parcels' thickness, relative (median) | 0.01 (0.0071 to 0.01) | 0.027 (0.018 to 0.1) | 0.011 |
| the parcels' area, relative (median) | 0.013 (0.013 to 0.02) | 0.026 (0.018 to 0.05) | 0.015 |
| **On fsLR** (MSM's place: another method) | | | |
| middle surface on fsLR, left, mm | 1.6; the same method 0.51 (0.48 to 1.2) | 3.1; the same method 1.8 (1 to 1.9) | 1.3 |
| middle surface on fsLR, right, mm | **2.5; the same method 1.5 (0.94 to 1.3)** | 2.2; the same method 1.2 (0.7 to 1.6) | 1.8 |
| curvature on fsLR, 1 - r | 0.17; the same method 0.065 (0.045 to 0.074) | 0.2; the same method 0.065 (0.062 to 0.11) | 0.1 |
| depth on fsLR, 1 - r | **0.06; the same method 0.03 (0.013 to 0.022)** | 0.051; the same method 0.015 (0.012 to 0.026) | 0.021 |
| thickness on fsLR, 1 - r | **0.13; the same method 0.072 (0.05 to 0.066)** | 0.19; the same method 0.1 (0.091 to 0.16) | 0.093 |
| **The functional runs** | | | |
| head motion, mm | pixar: **0.029 (0 to 0)** | arithm_run-01: **0.031 (0 to 0)**<br>arithm_run-02: **0.029 (0 to 0)**<br>rest: **0.022 (0 to 0)** | run-01: 0.022<br>run-02: 0.025<br>run-03: 0.027 |
| reference without its bias field, 1 - r | pixar: **0.0045 (0 to 9.8e-05)** | arithm_run-01: **0.0076 (0 to 0.0011)**<br>arithm_run-02: 0.0085 (0 to 0.026)<br>rest: 0.0031 (0 to 0.0039) | run-01: 0.0036<br>run-02: 0.0032<br>run-03: 0.0035 |
| mask, 1 - Dice | pixar: **0.018 (0 to 0.0045)** | arithm_run-01: **0.0064 (0 to 0.0026)**<br>arithm_run-02: 0.0057 (0 to 0.0077)<br>rest: 0.0061 (0 to 0.0069) | run-01: 0.021<br>run-02: 0.018<br>run-03: 0.02 |
| to the T1w, mm | pixar: **0.13 (0.026 to 0.096)** | arithm_run-01: 0.3 (0.075 to 0.39)<br>arithm_run-02: **0.89 (0.11 to 0.81)**<br>rest: 0.21 (0.06 to 0.5) | run-01: 0.13<br>run-02: 0.2<br>run-03: 0.19 |
| to the field map, mm |  | arithm_run-01: **2.4 (0 to 2.1)**<br>arithm_run-02: **1.8 (0 to 1.3)**<br>rest: **1.7 (0 to 0.83)** |  |
| the run's own space, 1 - r | pixar: **8.6e-07 (0 to 0)** | arithm_run-01: **6.2e-05 (0 to 1.8e-05)**<br>arithm_run-02: **4.5e-05 (0 to 6.5e-06)**<br>rest: **3e-05 (0 to 5.8e-06)** | run-01: 5e-07<br>run-02: 5.7e-07<br>run-03: 6.9e-07 |
| the T1w's space, 1 - r | pixar: 1.8e-05 (2.4e-06 to 5.1e-05) | arithm_run-01: 0.00021 (5.9e-05 to 0.00048)<br>arithm_run-02: **0.0015 (3e-05 to 0.0014)**<br>rest: 0.00022 (9e-06 to 0.00054) | run-01: 3.5e-05<br>run-02: 0.00012<br>run-03: 9.9e-05 |
| the template's space, 1 - r | pixar: **0.00022 (2.1e-06 to 7.8e-05)** | arithm_run-01: **0.0025 (5.4e-05 to 0.00064)**<br>arithm_run-02: **0.0039 (2.9e-05 to 0.0017)**<br>rest: **0.0023 (6.7e-05 to 0.00057)** | run-01: 0.00018<br>run-02: 0.00024<br>run-03: 0.00022 |
| the CIFTI file, 1 - r | pixar: **0.03; the same method 0.017 (0.01 to 0.013)** | arithm_run-01: 0.017; the same method 0.0072 (0.0065 to 0.015)<br>arithm_run-02: 0.017; the same method 0.0083 (0.0065 to 0.016)<br>rest: 0.086; the same method 0.04 (0.035 to 0.063) | run-01: 0.018<br>run-02: 0.018<br>run-03: 0.019 |
| confounds, 1 - r of the worst main column | pixar: **0.0039 (0.00062 to 0.0021)** | arithm_run-01: **0.021 (0.0017 to 0.0076)**<br>arithm_run-02: **0.0045 (0.00086 to 0.0019)**<br>rest: 0.0097 (0.0027 to 0.016) | run-01: 0.13<br>run-02: 0.074<br>run-03: 0.08 |
| field map, 1 - r |  | run-01: **0.0035 (0 to 0)**<br>run-02: **0.0005 (0 to 0)** |  |
| its mask, 1 - Dice |  | run-01: **0.011 (0 to 0)**<br>run-02: **0.0035 (0 to 0)** |  |

(The numbers: [`whole_runs.json`](../../validation/investigations/larmorprepx/whole_runs.json); how they are made: [`whole_run.py`](../../validation/investigations/larmorprepx/whole_run.py).)

- **The reconstruction lies where another run of fMRIPrep's would lie.** In ds002422-sub-02 every number is inside fMRIPrep's own spread, in the child all but the folds' depth and the parcels' thickness, which are a little outside. This is larmorx's clean room of `recon-all` with FreeSurfer's errors corrected, from larmorprepx's own T1w and brain.
- **The mask, the structures and the ribbon** are inside it. The tissues are inside it or up to a fifth beyond, the child's map of the white matter up to half.
- **What lies clearly outside** has a handful of causes. They are in the next table; each was found by going from fMRIPrep's way to larmorprepx's one step at a time ([`whole_run_causes.py`](../../validation/investigations/larmorprepx/whole_run_causes.py)).

## Every difference outside the spread, and its cause

| What | How far, beside fMRIPrep's own | Cause | Verdict |
|---|---|---|---|
| The files on fsLR: surfaces, maps, CIFTI | 1.3 to 3.1 mm on the sphere's surfaces, a row's time course r = 0.92 to 0.97 (median) | MSM's place is taken by another registration ([why](../msm-patents.md)). By the same method on both sides the files are inside the spread in ds002422 and near its edge in the child | another method, by design; `--derivatives` with fMRIPrep's output takes MSM's own spheres: then the surfaces and maps on fsLR are fMRIPrep's to the last bit, and a row's time course agrees at r = 0.997 to 0.999 |
| Head motion | 0.02 to 0.03 mm (fMRIPrep's never changes); framewise displacement r = 0.996 in the child, 0.87 to 0.93 in ds000005, who hardly moves (0.012 mm apart) | MCFLIRT's clean room ([`lx.mri.hmc`](../api/mri-hmc.md)), and FSL-01, the last volume | another program with the same method; `--implementation replica` gives MCFLIRT's text |
| The functional reference without its bias field, and the mask made on it | mask 1 - Dice 0.006 to 0.021, fMRIPrep's own up to 0.008 | **PIPE-97**: niworkflows means N4 to fit the bias field on an image shrunk by 2 and hands it 4. Correcting that alone moves the child's mask from 0.0045 to 0.0189 and ds000005's from 0.0003 to 0.02; N4's, the registration's, AFNI's and BET's own corrections and BET's clean room together move it by at most 0.002 | ours is right (the register's entry): the white matter is evener in all 26 recorded runs, the masks as good |
| A run's way to the T1w (0.13 to 0.89 mm on a head's outside), and through it the series there and the confounds | at the edge of fMRIPrep's own, or a little beyond | follows from the reference above; PIPE-108 (two halves multiplied in the wrong order) | ours is right |
| ds002422's T1w without its bias field | 1 - r = 0.0007, fMRIPrep's own up to 0.00015 | N4's corrections (**ANTS-40**, ANTS-38), nothing else: with ANTs' N4 and the same reference it is 0.00015. Four of the 24,088 voxels that the last N4 fits are zero; ITK takes them for an intensity of 1 among some 250, and the field bends towards them; here they are left out. Atropos' corrections and the registration's change nothing | ours is right |
| ds002422's way to the template, and everything in the template's space | 0.38 mm, fMRIPrep's own up to 0.15 | follows from that T1w: from fMRIPrep's own T1w and mask larmorprepx's registration ends 0.10 mm away (to MNI152NLin6Asym; 0.07 without the corrections) | follows |
| The child's tissues, and its way back from the template | the tissues up to a fifth beyond the spread, the white matter's map up to half; 0.10 mm against 0.06 | the tissues: the mask (the rim at the image's border that niworkflows never looks at, PIPE-107: 637 voxels) and the T1w; the way: the affine start, as below. FAST's clean room has no part in it: on fMRIPrep's brain it gives FAST's own tissues (Dice 0.9999 or more in all three heads) | ours is right |
| The child's way to MNI152NLin6Asym | 0.27 mm (recorded once: no spread) | from fMRIPrep's own T1w and mask: 0.14 mm by ANTs' threads alone, 0.28 with the corrections. It is the affine start (ITK-21), whose original moves by 2.6 mm between two of this child's images where the corrected one moves by 0.16 | ours is right; neither fits the template better ([comparison.md](comparison.md)) |
| ds002422's field maps | r = 0.9965 and 0.9995; the way to them 1.7 to 2.4 mm | N4's corrections in the magnitude images' masks (Dice 0.989, 0.997): over a third of the voxels it uses there are zero, which ITK takes for an intensity of 1 (ANTS-40, with ANTS-38 the only entries met there). The clean rooms of BET and PRELUDE have no part in it: with the errors kept they give fMRIPrep's field maps bit for bit | ours is right; the way there is the better fit by the registration's own measure in all three runs ([comparison.md](comparison.md)) |
| ds002422's `task-rest` in the T1w's space has 44 columns, not 45 | one column at the head's edge | that grid is cut two voxels around the brain mask, and the head lies obliquely: a few voxels of the mask's edge decide it | no error on either side; compared on fMRIPrep's grid |
| JSON files: `RawSources`, `Sources`, the surfaces' names, five more columns described | metadata | PIPE-94, PIPE-110, PIPE-109, PIPE-41 | ours is right |
| Not written: the report, its figures, the methods' text | | | open: with the report |

Nothing in the table is left without a cause. **With `--upstream-defects reproduce --implementation replica`** the corrections and the clean rooms' differences go; what then remains is ANTs' threads (the control above).

**What is open.** The three participants are two adults and a child, at 1.5 and 3 T; the panel's other heads (a stroke, a glioma, strong motion, 0.8 mm with a T2w image) have no recorded run with surfaces.

## fMRIPrep's own anatomy, larmorprepx's functional part

`--derivatives fmriprep=OUT --fs-subjects-dir OUT/sourcedata/freesurfer` takes the anatomy that fMRIPrep left: 3 to 7 minutes for a participant's functional runs. What differs then is the functional part alone: a row of the CIFTI file agrees with fMRIPrep's at r = 0.997 to 0.999 (median of each of the seven runs; the lowest twentieth 0.980 to
0.996), the series in the template's space at 1 - r = 0.00002 to 0.0003, ten times nearer than in the whole runs; head motion, reference and mask as above. This is the way to add runs to a study that fMRIPrep began.
