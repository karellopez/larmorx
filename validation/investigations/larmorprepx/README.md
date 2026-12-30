# larmorprepx: checks beside the recorded runs

The comparison with the recorded fMRIPrep runs is `python -m larmorx_validation prep` (docs/larmorprepx/comparison.md). Here is what those
runs cannot show.

- `conform_check.py`: larmorprepx's grid and conform against niworkflows' `TemplateDimensions` and `Conform` on 60 random participants (150
  small images: orientations, oblique axes, voxel sizes a little and much apart, larger matrices, four data types). No recorded participant's T1w is ever resampled.
  2026-12-24: the same data, header and affine for all 140 images that niworkflows conforms, against niworkflows 1.15.3 with nilearn 0.14.1
  (`.venv`) and 1.15.2 with nilearn 0.11.1 (fMRIPrep 25.2.6's image). It stops on the other 10: they lie wholly outside the grid it made for them (PIPE-92).

```
python -P conform_check.py original /tmp/x && python -P conform_check.py compare /tmp/x
apptainer exec --cleanenv --contain --env OPENBLAS_CORETYPE=Haswell -B FOLDER:/export -B .:/code fmriprep-25.2.6.sif python /code/conform_check.py original /export/image
```

- `normalization_spread.py`: which of its inputs moves a participant's normalisation: the registration run again with fMRIPrep's T1w and mask,
  larmorprepx's, or one of each, by larmorx or by ANTs itself at a number of threads.
- `bbr_schedule.py`: larmorprepx's schedule for the boundary-based registration (`data/bbr.sch`) is written from `specs/flirt.md`, whose words leave four
  choices open. The 144 readings on three made-up heads, compared with FSL's own file by `flirt`'s matrix alone (the file is handed to `flirt`, never opened).
  2026-12-25: one reading gives FSL's results to the last bit, and it is the one in use; the next is 0.035 away.
- `stripped_check.py`: the stage for a T1w that comes without its skull against niworkflows' `init_n4_only_wf` in fMRIPrep's image, which no recorded run used.
- `stage_memory.py`: the peak memory of each stage of the anatomy, and of the programs fMRIPrep ran on the same head.
- `astray_check.py`: what becomes of ds005454-sub-16's two T1w images (PIPE-95).
- `expected_brain.py`: how often the template's brain that tells N4 where to look lies beside the functional head in fMRIPrep's recorded runs, and what it costs (PIPE-101:
  3 of 26; docs/findings/fmriprep-functional.md).
- `fit_check.py`: several ways of one participant to the template side by side: how well each fits it, by the registration's own measure.
- `outputs_check.py`: an output folder of the `larmorprepx` command beside fMRIPrep's recorded one: the files, the images, the JSON fields.
- `affine_start.py`: the affine start of a normalisation with ITK's learning rate carried over (ITK-21) and corrected, on fMRIPrep's images and on larmorprepx's. ds000228-sub-pixar008, 2026-12-25: the original moves by 2.63 mm
  between the two, the corrected one by 0.16; they lie 6.43 mm apart.
- `functional_causes.py`: why the bias field and the template's brain of some functional runs differ from fMRIPrep's: ANTs' own programs with fMRIPrep's recorded words, on 1 and 6 threads, and with exactly rounded maths. ds002422-sub-02
  `task_arithm_run_01`, 2026-12-25: N4 as built gives the record, with exactly rounded maths larmorx's result; `antsAI` gives the record on 6 threads and another start on one.
- `thread_spread.py`: how far fMRIPrep's own anatomy lies from itself when only the number of its threads changes (the recordings of 2026-12-25: four participants with 8, 2 and 1 threads), and where larmorprepx's kept chains
  lie beside that.
- `functional_wiring.py`: PIPE-103 and PIPE-104 shown with fMRIPrep's own functions in its image.
- `n4_shrink.py`: PIPE-97 measured: the functional reference's bias field fitted on an image shrunk by 2 (what niworkflows meant) and by 4 (what it does), over every recorded run.
- `one_thread.py`: fMRIPrep's two registrations of the anatomy, recorded with one thread, run again by ANTs as built, by ANTs with exactly rounded maths, and by larmorx. ds000228-sub-pixar008, 2026-12-27, the brain extraction's: ANTs as built gives the
  record's file, ANTs with exact maths larmorx's, bit for bit; 0.084 mm between the two.
- `recorded_starts.py`: the affine part of a participant's normalisation in each recording, and in kept chains.
- `fieldmap_fit.py`: a run's way to its field map, fMRIPrep's and larmorprepx's default one, judged by the registration's own measure.
- `opposed_images.py`: a field map from two images of opposite phase encoding by sdcflows 2.15.1 and 2.17.1: how far the two images lie apart along each axis, and what each release makes of it; with `--positions`, how far
  each way moves a run's brain from where the scanner put it.
- `t1w_fit.py`: how well a functional run lies on the T1w, fMRIPrep's and larmorprepx's kept whole runs, the same voxels for all.
- `goodvoxels_check.py`: `--project-goodvoxels`, which no recorded run used, against fMRIPrep's own workflow in its image. ds002422-sub-02's `task-rest`, 2026-12-27: the same 42,475 voxels of 95,940, with the replicas and with the defaults.
- `surface_series_check.py`: a functional run on surfaces as GIFTI files (`fsnative`, `fsaverage5`, `fsaverage`, `onavg:den-10k`, `fsLR:den-32k`), which no recorded run asked for, against fMRIPrep's own workflows in its image. ds002422-sub-02's `task-rest`, ten volumes, 2026-12-28: the same numbers everywhere, with
  the replicas and with the defaults; `--medial-surface-nan` does nothing there (PIPE-111).
- `fslr_ways.py`, `fslr_ways.json`: the way to fsLR by FreeSurfer's registration alone, by MSM and by larmorx's own registration, on the three recorded participants with surfaces: how near each comes to fMRIPrep's record, how well the three people lie on each other, the distortion; and how far MSM lies
  from itself when the last bit of its input changes. The tables of docs/larmorprepx/comparison.md, "The way to fsLR".
- `acompcor_masks.py`: PIPE-79 measured: the masks aCompCor's components come from, made fMRIPrep's way with FreeSurfer and its way without, on the seven recorded functional runs with surfaces.
- `without_msm.py`: what MSM alone changes on fsLR, and what is left between the `larmorprepx` command's CIFTI files and fMRIPrep's without it. ds002422-sub-02, 2026-12-27: all of the difference is MSM's.
- `whole_run.py`: the whole command from the raw images, its own reconstruction and CIFTI files included, beside fMRIPrep's recorded run with surfaces: which files each has, how far every file lies from fMRIPrep's, and how far fMRIPrep's lie
  from themselves (docs/larmorprepx/comparison.md, "Whole runs from the raw images"). It uses `compare_heads.py` of `../larmorprepx-recon-all` for the reconstruction.
  `whole_run_page.py` gives its table in words, and keeps the numbers in `whole_runs.json`.
- `as_fmriprep.py`: that yardstick. fMRIPrep with surfaces was recorded once a participant, its anatomy alone four times (1, 2 and 8 threads, and an earlier run); what those recordings lack is made as fMRIPrep does it, which is exact wherever no program of ANTs is at work. Its control, the recorded run itself made
  again in this way (ds000228-sub-pixar008, 2026-12-30): every file of the anatomy the same to the last bit; of the functional run head motion and the run's own space, the rest within what ANTs' start of the mask moves (Dice 0.9955, 0.026 mm).
- `whole_run_causes.py`: what moves a functional run's mask, the tissues and the way to MNI152NLin6Asym from fMRIPrep's: one input or one correction after the other.
- `cifti_170k_check.py`: `--cifti-output 170k`, which no recorded run asked for, below the cortex: niworkflows' values bit for bit with `--upstream-defects reproduce` (62,053 voxels, four volumes, in fMRIPrep's image, 2026-12-30), and what the second interpolation that larmorprepx leaves out costs (PIPE-115).
