# larmorprepx: how the pipeline is made

For a reader who wants to understand or change a step. larmorprepx takes a BIDS dataset and writes fMRIPrep-compatible derivatives. It does what
fMRIPrep does, step by step, on top of `larmorx`'s tools, and shares no code structure with it: no nipype, no graph, no niworkflows,
sMRIPrep or sdcflows at run time. A step is a Python function; a workflow is a function that calls them in order.

The reference is fMRIPrep 25.2.6 (sMRIPrep 0.19.2, niworkflows 1.15.2), whose runs are on record
([oracle-runs](../validation/oracle-runs.md)). This page covers the volume part (anatomy, functional images, field maps, confounds) and the surface
part from FreeSurfer's finished reconstruction on; `recon-all` itself, the report and larmorprepx's own ways come after it.

## The rules

1. **A stage is a function from files to a typed result.** `extract_brain(t1w, template, *, out_dir, settings) -> Brain`. It writes its files into
   `out_dir` and returns a frozen dataclass of paths and plain values. It reads nothing else: no global configuration, no environment variable.
2. **Inside a stage, images are in memory.** fMRIPrep's brain extraction writes 60 intermediate files; here they are variables with names. A file
   is written where another stage, a derivative or a registration needs it.
3. **A stage changes no input** and depends on nothing but its arguments, so it can be run alone, in a notebook, on fMRIPrep's own files. The
   comparison with fMRIPrep does exactly that.
4. **The thread count never changes a result**, and neither does the computer.
5. **What fMRIPrep does wrong is corrected by default**, with a warning that names the entry of the
   [register](../findings/upstream-defects.md); `--upstream-defects reproduce` gives fMRIPrep's result.

## What goes from stage to stage

| Type | Holds | Made by | Read by |
|---|---|---|---|
| `Settings` | implementation, defects' mode, threads, seed, `sloppy`, the reference versions | the command line | every stage |
| `Reference` | the T1w reference, the images it was made from, each one's transform to it, what was dropped and why | `anatomical_reference` | the brain extraction, the report |
| `Brain` | the bias-corrected T1w, the mask, the brain, the bias field, Atropos' labels | `extract_brain` | tissues, normalisation, coregistration |
| `Tissues` | the segmentation (1 GM, 2 WM, 3 CSF) and the three probability maps | `segment_tissues` | coregistration (WM), confounds |
| `Normalization` | the template's name, the transform to it and back, which settings worked | `normalize` | every output in a standard space |
| `Reconstruction` | FreeSurfer's folder of a participant and the files read in it | `reconstruction` | the surface part, the functional runs' registration |
| `HeadWay`, `BrainMask`, `Surfaces` | the way between FreeSurfer's head and the T1w; the mask refined by FreeSurfer's brain; the surfaces in the T1w's space and the measures on them | the stages of `surfaces.py` | what follows |
| `FsLR` | the files of fsLR, the surface both hemispheres share | `Templates.fslr` | the stages on it |
| `Cortex` | all of the surface part: the four above, the segmentations, the ribbon, the cortex' vertices, the sphere on fsLR, surfaces and maps there | `fit_cortex` | the functional part |
| `Anatomy` | the T1w reference, the brain, the tissues, the normalisations, and the `Cortex` when there is a reconstruction | `fit_anatomy` | the functional part |
| `StandardVolumes` | T1w, mask, segmentation and probability maps in one standard space | `standard_volumes` | the report |
| `Derivatives` | the output folder and how files are named and described in it | the command | the end of each part |
| `Request`, `Group`, `Outcome` | what the command was asked for; the images processed together (a participant's, or one session's); what became of them | the command, `collect`, `run` | `run` |
| `BoldRun`, `Plan` | a functional run's echoes with their metadata and its single-band references; a participant's runs and each one's field map | `functional_runs`, `functional.plan` | `functional.py` |
| `Estimator`, `Fieldmap` | a way to a field map (its images, their metadata); the map: its B-spline coefficients, its reference image and mask | `find_estimators`, `estimate_fieldmap` | every run that uses it |
| `MotionReference`, `HeadMotion`, `BoldBrain`, `Coregistration` | a functional run's reference and dummy scans; its motion; the reference without its bias field and its mask; its way to the T1w | the stages of `bold.py` | the field map's part, resampling, confounds |
| `Unwarped`, `Correction` | the reference without its distortion, its mask and its way to the field map; all of this with the run's phase encoding, for the resampling | `unwarp_reference` | the registration to the T1w; `series.py` |
| `BoldFit` | the five above: all that is needed to resample the run | `fit_bold` | `process_run` |
| `Series`, `Combined`, `SeriesInSpace` | the volumes in the run's own space; several echoes as one series and T2*; the volumes, reference and mask in the T1w's space or a template's | the stages of `series.py` | the derivatives, the confounds, the report |
| `Grayordinates` | the run on fsLR's cortex and in the structures below it: a CIFTI file | `on_grayordinates` | the derivatives |
| `Confounds` | the table, what its columns are, and the voxels the components come from | `series.confounds` | the derivatives, the report |

## The volume part, step by step

"Exact" means: given fMRIPrep's own input of the step, with `--upstream-defects reproduce`, the same voxels. "ANTs' threads" means: larmorx gives ANTs'
one-thread result; fMRIPrep ran ANTs on 4 to 8 threads, where ANTs' own result changes with the thread count. The measured numbers are in
[comparison.md](comparison.md).

| Step (fMRIPrep's node) | Its settings | larmorprepx runs | Against fMRIPrep |
|---|---|---|---|
| **Anatomy** | | | |
| Grid of the reference (`anat_ref_dimensions`) | smallest voxels, largest matrix; an image needing more than 3 x is dropped | `template_dimensions` | exact |
| Denoise each T1w (`denoise`) | `DenoiseImage -n Rician` | `ants.denoise_image` | ANTs' threads (not reproducible run to run) |
| Conform (`anat_conform`) | RAS, the reference's grid, cubic spline | `conform` | exact |
| Average several T1w (`n4_correct`, `anat_merge`) | N4; `mri_robust_template --satit --iscale --fixtp --noit --inittp 1 --subsample 200` | `ants.n4_bias_field_correction`; FreeSurfer's clean room or replica | N4: ANTs' threads; the replica exact, the clean room as well with `reproduce`. An image it turns away from the first stays where the scanner put it (PIPE-95) |
| Check the header (`anat_validate`) | niworkflows' `ValidateImage` | `niworkflows.validate_image` | exact |
| Already without its skull? (`_is_skull_stripped`) | the image's six faces sum below 10 | `is_skull_stripped` | exact |
| Brain extraction (`brain_extraction_wf`) | OASIS30ANTs: truncate, N4, antsAI, SyN on T1w and Laplacian, template mask, Atropos, morphology, N4 weighted by white matter | `extract_brain` | mask and labels exact from fMRIPrep's first N4 and registration; ANTs' threads in the two N4 and the SyN |
| The same for an image without its skull (`n4_only_wf`) | mask above 2, N4, Atropos, N4 | `mask_stripped_brain` | on no record: to compare with fMRIPrep's own workflow |
| Tissues (`fast`, `lut_t1w_dseg`, `fast2bids`) | `fast -I 0 -N -p -g -S 1` | `fsl.fast` | replica exact; clean room measured |
| Normalisation (`register_template_wf`) | truncate, mask both images, `antsAffineInitializer`, `t1w-mni_registration_precise_000.json` (then 001, 002) | `normalize` | ANTs' threads |
| T1w outputs in a standard space (`ds_std_volumes_wf`) | Lanczos, MultiLabel, Gaussian | `standard_volumes` | exact |
| Derivatives (`ds_*`) | niworkflows' data sink | `Derivatives` | names, data and headers exact |
| **Field maps** | | | |
| Which field map each run gets (`map_fieldmap_estimation`) | `B0FieldSource`, else `IntendedFor` | `find_estimators` | exact |
| The field map (`fmap_preproc_wf`): two phases, a phase difference, a measured field, images of opposite phase encoding, or the T1w (`--use-syn-sdc`) | sdcflows' | `estimate_fieldmap` | see [comparison.md](comparison.md) |
| **Functional images** | | | |
| Motion reference (`raw_boldref_wf`) | dummy scans, `3dvolreg`, median | `motion_reference` | see [comparison.md](comparison.md) |
| Head motion (`bold_hmc_wf`) | `mcflirt -mats` | `head_motion`: `mri.hmc` or mcflirt's replica | see there |
| Slice timing (`bold_stc_wf`) | `3dTshift -ignore <dummies> -tzero <middle>` | `correct_slice_timing` | see there |
| Coregistration reference and mask (`enhance_and_skullstrip_bold_wf`) | antsAI, affine, N4, `bet -f 0.2`, `3dUnifize`, `3dAutomask` | `coregistration_reference` | see there |
| Field map on the run (`fmapreg_wf`, `unwarp_boldref`), and the final mask (`skullstrip_bold_wf`) | sdcflows' | `unwarp_reference` | exact |
| BOLD to T1w (`bold_reg_wf`) | `mri_coreg`, then `flirt` with `bbr.sch`; the first kept when the second goes astray | `register_to_t1w` | see there; `mri_coreg`: clean room or replica |
| The run's own space (`bold_native_wf`) | one interpolation of each volume, cubic spline | `native_series` | exact |
| Several echoes (`bold_t2s_wf`) | `t2smap --fittype curvefit` in the mask grown by 2 | `combine_echoes` | tedana 26.0.3's; fMRIPrep 25.2.6 has 25.0.1 |
| The T1w's space and the templates' (`bold_anat_wf`, `bold_std_wf`, `ds_volumes_wf`) | one interpolation from the slice-timed volumes; Lanczos for the reference, MultiLabel for the mask | `series_in_space` | exact |
| Confounds (`bold_confounds_wf`) | fMRIPrep's | `series.confounds` | exact |

## The surface part, step by step

With `--fs-subjects-dir FOLDER` the participants' finished FreeSurfer reconstructions (`FOLDER/sub-01`, ...) are used. The brain mask is then refined by FreeSurfer's before the tissues and the normalisation
read it, and every functional run is registered on the cortex' boundary. A participant whose reconstruction is missing or not finished is left out, with the files that are missing named. "Exact" as above; the numbers are in
[comparison.md](comparison.md).

| Step (fMRIPrep's node) | Its programs and settings | larmorprepx runs | Against fMRIPrep |
|---|---|---|---|
| The cortex reconstructed (`surface_recon_wf`): five calls of `recon-all`, its brain mask replaced by the pipeline's between them | `recon-all` 7.3.2's classic stream | not yet: a finished reconstruction is read | |
| FreeSurfer's head and the T1w (`fsnative2t1w_xfm`) | `mri_robust_register --satit --iscale` | `register_reconstruction` | exact |
| The refined brain mask (`refinement_wf`, `applyrefined`) | `mri_vol2vol --interp nearest`, niworkflows' `grow_mask`, `fslmaths -mas` | `refine_brain_mask` | exact |
| The segmentations on the T1w's grid (`segs_to_native_wf`) | `mri_vol2vol --interp nearest` | `segmentation_on_t1w` | exact |
| The middle surface (`midthickness`), when the reconstruction has none | `mris_expand -thickness`, 0.5 | `native_surfaces` | see there |
| Surfaces and measures as GIFTI (`gifti_*_wf`) | `mris_convert --to-scanner`, sMRIPrep's `normalize_surfs` | `native_surfaces` | exact |
| The cortical ribbon (`anat_ribbon_wf`) | `wb_command -create-signed-distance-volume` | `cortical_ribbon` | exact |
| The cortex' vertices (`cortex_masks_wf`) | `-metric-fill-holes`, `-metric-remove-islands` | `cortex_masks` | exact |
| The way to fsLR (`fsLR_reg_wf`) | `-surface-sphere-project-unproject` through the HCP's atlas | `register_to_fslr` | exact |
| The same refined by the folds (`msm_sulc_wf`) | `msm` | not run: fMRIPrep's `--no-msm`, until larmorx's own registration is as good; what it means for a CIFTI file: [comparison.md](comparison.md), "The surfaces" | |
| Surfaces on fsLR (`resample_surfaces_wf`) | `-surface-resample ... BARYCENTRIC` | `surfaces_on_fslr` | exact |
| Curvature, depth and thickness there (`hcp_morphometrics_wf`, `morph_grayords_wf`) | `-metric-dilate 10 -nearest`, `-metric-resample ... ADAP_BARY_AREA` | `maps_on_fslr` | exact |
| A functional run's way to the T1w (`bbreg_wf`, in place of `flirt`) | `mri_coreg`, `bbregister --t2`; the first kept when the second goes astray | `register_to_cortex` | exact |
| A run on the cortex and below it (`bold_fsLR_resampling_wf`, `bold_MNI6_wf`, `bold_grayords_wf`) | `-volume-to-surface-mapping -ribbon-constrained`, `-metric-dilate`, `-metric-mask`, `-metric-resample`; `GenerateCifti` | `on_grayordinates`, `series_in_space` | exact |
| Voxels with an unsteady signal left out of it (`--project-goodvoxels`, `goodvoxels_bold_mask_wf`) | `fslmaths`, `fslstats` | `good_voxels` | exact (on no record: against fMRIPrep's own workflow in its image) |

Not there yet: `recon-all` itself (its atlases are FreeSurfer's: where a computer without FreeSurfer gets them is to be decided), a T2w or FLAIR image for the outer surface, the functional images on fsaverage or on the participant's own surface
(`--output-spaces fsaverage`, `fsnative`; `--medial-surface-nan`), and the tables of names of the two segmentations (`desc-aseg_dseg.tsv`).

## Which port runs

The clean rooms, on every computer, whatever is installed (the user, 2026-12-24): the same command gives the same result everywhere, and
`pip install "larmorx[prep]"` is enough. `--implementation replica` runs the exact replicas of the packages with their own licences
(`larmorx-nc`, `larmorx-freesurfer`, `larmorx-gpl`). ANTs' tools, AFNI's and fMRIPrep's own steps have one port, in the main package.

A program that has no clean room yet runs its replica and says so once. Without its package the pipeline stops before anything starts, and the
message names what to install and which images ask for it. **The volume part has none left** since 2026-12-25: `mri_robust_template` (a
participant with several T1w images) and `mri_coreg` (every BOLD run) have their clean rooms. The surface part has two (2026-12-27): `mris_convert`, and `mris_expand` for a reconstruction without a middle surface.

`--releases` is another choice: where fMRIPrep's own steps changed between releases, the newest is followed, and with `--upstream-defects reproduce` those inside fMRIPrep 25.2.6. `--releases fmriprep-25.2.6` follows
these with the errors corrected. The one difference that is seen in the results is the field map from images of opposite phase encoding (sdcflows 2.17.1 and 2.15.1: [comparison.md](comparison.md)).

## The cache, and starting again

`Work.run(stage, ...)` runs a stage in the working folder, which holds one folder per result, `<work>/<stage>-<key>/`; called directly, a stage simply
runs in the folder it is given. The key is a hash of the stage's name and version, the contents of
every input file, every parameter and the settings that can change a result (never the threads, never a path). So:

- a run that stopped goes on where it was: a stage whose folder is complete is read, not run;
- changing `--output-spaces` runs only the new normalisation;
- two participants, or two runs with other options, never meet in one folder.

A stage works in a folder with a temporary name and renames it when it is complete, so an interrupted stage leaves nothing that looks finished. The
result is `result.json` beside the files: no pickles. A stage's version is a number in its code, raised when its result changes. Names are
short, for Windows' limit on paths.

## Threads and memory

`--n-threads` is the number of processors for everything together, `--mem` the memory. The work is cut into tasks (`parallel.py`): a participant's anatomy with its field maps, and each of its functional
runs, which begin when that anatomy is done. As many tasks go side by side as the processors and the memory allow, each in a process of its own with its share of the processors: an anatomy gets at least four (its registrations
gain by them), a run one (most of its steps keep one busy). Within a task the stages follow each other and each takes the task's threads. One participant with one run, or one processor: everything in one process, one after the other. What is
written does not depend on it, and each participant's messages go to its own log. `anatomy.memory` and `functional.memory` say
what an image needs (2.4 GB for a head of 12.6 million voxels), and the command warns when `--mem` gives less; without `--mem` the budget is what the computer has free.

## The command

fMRIPrep's words where the meaning is the same:

```
larmorprepx BIDS_DIR OUTPUT_DIR participant [--participant-label 01 02] [--session-label ...] [--bids-filter-file F] [--task-id rest]
            [-w WORK] [--anat-only] [--output-spaces MNI152NLin2009cAsym:res-2 T1w func] [--level minimal|resampling|full]
            [--ignore fieldmaps slicetiming sbref fmap-jacobian] [--force bbr|no-bbr syn-sdc fmap-jacobian] [--use-syn-sdc [warn]]
            [--dummy-scans N] [--slice-time-ref 0.5] [--bold2anat-dof 6|9|12] [--fallback-total-readout-time 0.05|estimated]
            [--echo-idx N] [--me-t2s-fit-method curvefit|loglin] [--me-output-echos]
            [--return-all-components] [--fd-spike-threshold 0.5] [--dvars-spike-threshold 1.5]
            [--subject-anatomical-reference first-lex|unbiased|sessionwise]
            [--fs-subjects-dir FOLDER] [--fs-no-reconall] [--cifti-output 91k|170k] [--project-goodvoxels]
            [--skull-strip-t1w force|skip|auto] [--skull-strip-template OASIS30ANTs] [--random-seed N] [--sloppy]
            [--n-threads N] [--mem 16G] [--templates FOLDER] [--stop-on-first-crash] [-v]
            [--implementation clean-room|replica] [--upstream-defects fix|reproduce] [--releases newest|fmriprep-25.2.6]
```

Without `--fs-subjects-dir` every run is what fMRIPrep's is with `--fs-no-reconall`, the volume alone, as larmorprepx does not run `recon-all` yet; `--cifti-output` needs the folder. Its other options about surfaces
(`--msm`, `--medial-surface-nan`) are refused. `--nprocs`, `--nthreads` and `--n-cpus` are `--n-threads`; `--omp-nthreads` is the most one tool may take.
Options of fMRIPrep's that make no sense here (`--notrack`, `--fs-license-file`, `--use-plugin`) are accepted and named in one line, so an
existing command line runs. What does not exist yet (`--derivatives`, `--reports-only`, `--config-file`) is refused.

The functional images are written in the templates of `--output-spaces`, with `T1w` in the T1w's space and with `func` in their own, as in fMRIPrep.

**Before any work** the command looks at everything that can stop it: the folders, the participants, their images, the runs' metadata and field maps, the
programs, the templates (fetched now if they are not there). A run of two echoes is an error that says what to choose (PIPE-104), a run of five volumes or fewer is left out. It refuses an output folder that holds another program's results, fMRIPrep's for instance: the files have the same names.
**While it works** participants and runs go side by side (above), and what fails, a participant or one of its functional runs, is said and does not stop the others. A run that is started again reads
the stages that are complete. The exit status is 0, 1 when a participant failed, 2 when the command cannot run as it is, 127 when a program is missing.

**What it writes beside the derivatives**: `dataset_description.json`, `.bidsignore`, and for each participant `log/<run>/` with
`larmorprepx.log` (the messages, every corrected defect among them), `larmorprepx.json` (the command, the settings, the images, each
stage's folder and seconds) and, after a failure, `crash.txt`. These files are published with the derivatives, so the computer's folders are
replaced by words (`<dataset>/sub-01/...`).

Four things differ from fMRIPrep on purpose. A field map without a name of its own is numbered within its participant (`auto_00000`), so its files' names do not depend on
who else is processed. The random seed is 0 unless given, so two runs of one command are equal (fMRIPrep draws one).
Atropos always uses its fixed seed (fMRIPrep's `--skull-strip-fixed-seed`). `--templates FOLDER` reads a folder laid out as TemplateFlow's, for
machines without a network; else TemplateFlow's client fetches what a run needs before the first stage starts.

## The output's names

fMRIPrep's, letter for letter, by the same rules (`niworkflows.derivatives_data_sink`, the `nipreps.json` patterns): `sub-01_desc-preproc_T1w.nii.gz`,
`sub-01_from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5`, ... The JSON beside each file has fMRIPrep's fields and one more, `GeneratedBy`: larmorprepx's
version and, for each tool that made the file, which port ran, its package and version. A functional file's `Sources` are BIDS addresses (`bids::sub-01/...`,
`bids:raw:sub-01/...`); `DatasetLinks.raw` says where the raw dataset is when it lies beside the output or around it, and is left out, with a message, when it would tell this computer's
folders. So files that have no JSON in fMRIPrep have one here. `dataset_description.json` names larmorprepx, so nobody takes the output for
fMRIPrep's.

## Decided by the user

2026-12-24: the clean rooms run by default (above). The clean rooms of `mri_coreg` and `mri_robust_template` came with the next batch (2026-12-25), so the volume part
needs no other package; the default seed is 0; OASIS30ANTs is the skull-strip template for every age, and the children of the recorded runs are
measured before another is offered.

Open (2026-12-27): `recon-all` inside the pipeline. All of its programs of the classic stream have their replicas, but FreeSurfer's atlases (its `average` folder) are read from an installed FreeSurfer. Without one they would be fetched once, as the
Talairach step's atlas is, or the step needs the user's own FreeSurfer; and which stream runs, the classic one fMRIPrep's results come from or version 8's.
