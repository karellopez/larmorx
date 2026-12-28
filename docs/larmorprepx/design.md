# larmorprepx: how the pipeline is made

For a reader who wants to understand or change a step. larmorprepx takes a BIDS dataset and writes fMRIPrep-compatible derivatives. It does what
fMRIPrep does, step by step, on top of `larmorx`'s tools, and shares no code structure with it: no nipype, no graph, no niworkflows,
sMRIPrep or sdcflows at run time. A step is a Python function; a workflow is a function that calls them in order.

The reference is fMRIPrep 25.2.6 (sMRIPrep 0.19.2, niworkflows 1.15.2), whose runs are on record
([oracle-runs](../validation/oracle-runs.md)). This page covers the volume part (anatomy, functional images, field maps, confounds) and the surface
part, `recon-all` included; the report and larmorprepx's own ways come after it.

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
| `Reconstruction` | FreeSurfer's folder of a participant and the files read in it | `reconstruct` (`recon-all`), or `reconstruction` for a finished one | the surface part, the functional runs' registration |
| `ToMake` | where FreeSurfer's folder of a participant is to be, when it is not there | the command | `obtain` |
| `SecondContrast` | the participant's T2w image on the T1w's grid | `second_contrast` | the derivatives |
| `HeadWay`, `BrainMask`, `Surfaces` | the way between FreeSurfer's head and the T1w; the mask refined by FreeSurfer's brain; the surfaces in the T1w's space and the measures on them | the stages of `surfaces.py` | what follows |
| `FsLR` | the files of fsLR, the surface both hemispheres share | `Templates.fslr` | the stages on it |
| `FoldsWay` | the participant's sphere on fsLR, laid there by the folds, and the numbers that say how well | `refine_by_folds` | what is resampled to fsLR, the report |
| `Cortex` | all of the surface part: the five above, the segmentations, the ribbon, the cortex' vertices, surfaces and maps on fsLR; `to_fslr`: the sphere in use | `fit_cortex` | the functional part |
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
| `SurfaceSpace`, `OnSurface` | a surface: FreeSurfer's (the participant's own, fsaverage) or another template's (onavg, fsLR); the run on it | `Templates.surface`, `on_surface`, `on_template` | the derivatives |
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

With `--fs-reconall` larmorprepx reconstructs the cortex itself; with `--fs-subjects-dir FOLDER` the participants' finished FreeSurfer reconstructions (`FOLDER/sub-01`, ...) are used; with both, those that are missing there are
made ("`recon-all` inside larmorprepx", below). The brain mask is then refined by FreeSurfer's before the tissues and the normalisation
read it, and every functional run is registered on the cortex' boundary. Without `--fs-reconall` a participant whose reconstruction is missing or not finished is left out, with the files that are missing named. "Exact" as above; the numbers are in
[comparison.md](comparison.md).

| Step (fMRIPrep's node) | Its programs and settings | larmorprepx runs | Against fMRIPrep |
|---|---|---|---|
| The cortex reconstructed (`surface_recon_wf`): nine calls of `recon-all`, its brain mask replaced by the pipeline's after the first | `recon-all` 7.3.2's classic stream | `reconstruct`: `recon-all` 8.2.0's classic stream, larmorx's own | the first half and the brain given to the second: every voxel the same; the rest: see there |
| The outer surface by the T2w or FLAIR image | `-T2pial`, `-FLAIRpial`, when its voxels are under 1.2 mm | `reconstruct` | on no record |
| FreeSurfer's head and the T1w (`fsnative2t1w_xfm`) | `mri_robust_register --satit --iscale` | `register_reconstruction` | exact |
| The refined brain mask (`refinement_wf`, `applyrefined`) | `mri_vol2vol --interp nearest`, niworkflows' `grow_mask`, `fslmaths -mas` | `refine_brain_mask` | exact |
| The segmentations on the T1w's grid (`segs_to_native_wf`) | `mri_vol2vol --interp nearest` | `segmentation_on_t1w` | exact |
| The middle surface (`midthickness`), when the reconstruction has none | `mris_expand -thickness`, 0.5 | `native_surfaces` | see there |
| Surfaces and measures as GIFTI (`gifti_*_wf`) | `mris_convert --to-scanner`, sMRIPrep's `normalize_surfs` | `native_surfaces` | exact |
| The cortical ribbon (`anat_ribbon_wf`) | `wb_command -create-signed-distance-volume` | `cortical_ribbon` | exact |
| The cortex' vertices (`cortex_masks_wf`) | `-metric-fill-holes`, `-metric-remove-islands` | `cortex_masks` | exact |
| The way to fsLR (`fsLR_reg_wf`) | `-surface-sphere-project-unproject` through the HCP's atlas | `register_to_fslr` | exact |
| The same refined by the folds (`msm_sulc_wf`; left out with `--no-msm`) | `msm` | `refine_by_folds`: larmorx's own registration, [`lx.surface.register`](../api/surface-register.md), at its *gentle* distortion | another method: a vertex lies about half as far from MSM's place as without it ([comparison.md](comparison.md), "The way to fsLR") |
| Surfaces on fsLR (`resample_surfaces_wf`) | `-surface-resample ... BARYCENTRIC` | `surfaces_on_fslr` | exact |
| Curvature, depth and thickness there (`hcp_morphometrics_wf`, `morph_grayords_wf`) | `-metric-dilate 10 -nearest`, `-metric-resample ... ADAP_BARY_AREA` | `maps_on_fslr` | exact |
| The T2w on the T1w (stage 7: `t2w_template_wf`, `bbreg`, `t2w_resample`) | as the T1w's reference; `bbregister --t2 --init-coreg --gm-proj-abs 2 --wm-proj-abs 1`; Lanczos | `anatomical_reference`, `second_contrast` | on no record; the two ways multiplied in the right order (PIPE-114) |
| A functional run's way to the T1w (`bbreg_wf`, in place of `flirt`) | `mri_coreg` (on FreeSurfer's T2 when it has one: `--bold2anat-init`), `bbregister --t2`; the first kept when the second goes astray | `register_to_cortex` | exact |
| A run on the cortex and below it (`bold_fsLR_resampling_wf`, `bold_MNI6_wf`, `bold_grayords_wf`) | `-volume-to-surface-mapping -ribbon-constrained`, `-metric-dilate`, `-metric-mask`, `-metric-resample`; `GenerateCifti` | `on_grayordinates`, `series_in_space` | exact |
| A run on the participant's own surface and on fsaverage (`bold_surf_wf`: `--output-spaces fsnative fsaverage5`) | `mri_vol2surf --projfrac-avg 0 1 0.2 --interp trilinear --trgsubject` | `on_surface` | exact (on no record: against fMRIPrep's own workflow in its image); `--medial-surface-nan` works (PIPE-111) |
| A run on another template's surface (`init_wb_vol_surf_wf`, `init_wb_surf_surf_wf`: `--output-spaces onavg:den-10k fsLR:den-32k`) | as for the CIFTI file, without the cortex' mask | `on_template` | exact (on no record: against fMRIPrep's own workflows in its image); written without `--cifti-output` too (PIPE-112) |
| Voxels with an unsteady signal left out of it (`--project-goodvoxels`, `goodvoxels_bold_mask_wf`) | `fslmaths`, `fslstats` | `good_voxels` | exact (on no record: against fMRIPrep's own workflow in its image) |

**The way to fsLR.** Curvature, depth, thickness and every run reach fsLR by one sphere, the participant's, laid on fsLR's. fMRIPrep takes FreeSurfer's registration to fsaverage, carries it on to fsLR, and starts MSM from there, which lays the folds
anew on the average person's. larmorprepx has the first two steps and larmorx's own registration in MSM's place. It starts from the sphere before any registration, finds the best rotation itself, and then moves the cortex until its folds
agree with the average's, at a price on every change of area and shape. Both spheres are written: FreeSurfer's as fMRIPrep's `desc-reg`, the refined one as `desc-larmorxsulc` (fMRIPrep's is `desc-msmsulc`: a program that looks for that name finds
`desc-reg` in its place, and should be told of the other). Its JSON file has what tells a good registration from a bad one: the folds' agreement with the average's, the distortion, how far the vertices lie from FreeSurfer's place, and how clearly
the place stands out; where it does not, FreeSurfer's registration stands for that hemisphere, with a message. A lesion's mask (`*_label-lesion_roi`), which fMRIPrep uses for the normalisation alone, takes the lesion's folds out here too.

## Which port runs

The clean rooms, on every computer, whatever is installed (the user, 2026-12-24): the same command gives the same result everywhere, and
`pip install "larmorx[prep]"` is enough. `--implementation replica` runs the exact replicas of the packages with their own licences
(`larmorx-nc`, `larmorx-freesurfer`, `larmorx-gpl`). ANTs' tools, AFNI's and fMRIPrep's own steps have one port, in the main package.

A program that has no clean room yet runs its replica and says so once. Without its package the pipeline stops before anything starts, and the
message names what to install and which images ask for it. **The volume part has none left** since 2026-12-25: `mri_robust_template` (a
participant with several T1w images) and `mri_coreg` (every BOLD run) have their clean rooms. **Neither has the surface part from a finished reconstruction on**, since 2026-12-28 (`mris_convert`, `mris_expand`): the whole command runs, CIFTI files included, with no other package
installed. `recon-all` itself still runs as its replica (`larmorx-freesurfer`), until its clean room is there.

`--releases` is another choice: where fMRIPrep's own steps changed between releases, the newest is followed, and with `--upstream-defects reproduce` those inside fMRIPrep 25.2.6. `--releases fmriprep-25.2.6` follows
these with the errors corrected. The one difference that is seen in the results is the field map from images of opposite phase encoding (sdcflows 2.17.1 and 2.15.1: [comparison.md](comparison.md)).

## The cache, and starting again

`Work.run(stage, ...)` runs a stage in the working folder, which holds one folder per result, `<work>/<stage>-<key>/`; called directly, a stage simply
runs in the folder it is given. The key is a hash of the stage's name and version, the contents of
every input file, every parameter and the settings that can change a result (never the threads, never a path). So:

- a run that stopped goes on where it was: a stage whose folder is complete is read, not run;
- changing `--output-spaces` runs only the new normalisation;
- two participants, or two runs with other options, never meet in one folder.

A stage works in a folder with a temporary name and renames it when it is complete, so an interrupted stage leaves nothing that looks finished. (One stage takes too long to begin anew, `recon-all`: it goes on where it stopped, see there.) The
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
            [--ignore fieldmaps slicetiming sbref t2w flair fmap-jacobian] [--force bbr|no-bbr syn-sdc fmap-jacobian] [--use-syn-sdc [warn]]
            [--dummy-scans N] [--slice-time-ref 0.5] [--bold2anat-dof 6|9|12] [--bold2anat-init auto|t1w|t2w|header] [--fallback-total-readout-time 0.05|estimated]
            [--echo-idx N] [--me-t2s-fit-method curvefit|loglin] [--me-output-echos]
            [--return-all-components] [--fd-spike-threshold 0.5] [--dvars-spike-threshold 1.5]
            [--subject-anatomical-reference first-lex|unbiased|sessionwise]
            [--fs-reconall] [--fs-subjects-dir FOLDER] [--fs-no-reconall] [--no-submm-recon] [--cifti-output 91k|170k] [--project-goodvoxels] [--no-msm] [--fslr-distortion gentle|moderate] [--medial-surface-nan]
            [--skull-strip-t1w force|skip|auto] [--skull-strip-template OASIS30ANTs] [--random-seed N] [--sloppy]
            [--n-threads N] [--mem 16G] [--templates FOLDER] [--stop-on-first-crash] [-v]
            [--implementation clean-room|replica] [--upstream-defects fix|reproduce] [--releases newest|fmriprep-25.2.6]
```

Without `--fs-reconall` and `--fs-subjects-dir` every run is what fMRIPrep's is with `--fs-no-reconall`, the volume alone. (fMRIPrep runs `recon-all` unless it is told not to; larmorprepx will too, once `recon-all` runs without a package of another licence and without a
FreeSurfer folder for its atlases.) `--cifti-output` needs the surfaces, and those among
`--output-spaces` (`fsnative`, `fsaverage`, `fsaverage6`, `fsaverage5`, `fsaverage4`, `onavg:den-10k`, `fsLR:den-32k`) are left out without it, with a message. `--nprocs`, `--nthreads` and `--n-cpus` are `--n-threads`; `--omp-nthreads` is the most one tool may take.
Options of fMRIPrep's that make no sense here (`--notrack`, `--fs-license-file`, `--use-plugin`) are accepted and named in one line, so an
existing command line runs. What does not exist yet (`--derivatives`, `--reports-only`, `--config-file`) is refused.

The functional images are written in the templates of `--output-spaces`, with `T1w` in the T1w's space and with `func` in their own, as in fMRIPrep. fsaverage's spheres come from TemplateFlow, where they are FreeSurfer's own to the
last bit, so no FreeSurfer has to be there ([the findings](../findings/fmriprep-surfaces.md)).

**Before any work** the command looks at everything that can stop it: the folders, the participants, their images, the runs' metadata and field maps, the
programs, the templates (fetched now if they are not there). A run of two echoes is an error that says what to choose (PIPE-104), a run of five volumes or fewer is left out. It refuses an output folder that holds another program's results, fMRIPrep's for instance: the files have the same names.
**While it works** participants and runs go side by side (above), and what fails, a participant or one of its functional runs, is said and does not stop the others. A run that is started again reads
the stages that are complete. The exit status is 0, 1 when a participant failed, 2 when the command cannot run as it is, 127 when a program is missing.

**What it writes beside the derivatives**: `dataset_description.json`, `.bidsignore`, and for each participant `log/<run>/` with
`larmorprepx.log` (the messages, every corrected defect among them), `larmorprepx.json` (the command, the settings, the images, every template file with its SHA-256, each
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

2026-12-27: the classic stream of `recon-all` first, version 8's after fMRIPrep is matched; FreeSurfer's atlases are fetched from FreeSurfer's own server at the first use, by larmorx itself, so that `recon-all` alone has them too.

## `recon-all` inside larmorprepx: the design (2026-12-28, on paper)

fMRIPrep's surfaces come from FreeSurfer's `recon-all`, about three hours of one participant's work on 4 threads, with the brain mask of the pipeline in the place of FreeSurfer's own. This is how larmorprepx will do the same with larmorx's programs.

**One `recon-all`, the library's.** A person who wants the reconstruction alone runs `larmorx freesurfer recon-all` (or `lx.freesurfer.recon_all`); larmorprepx calls the same function. What the pipeline adds is small: the T1w reference as input, its brain mask,
the place of the folder, the budget of threads and memory. The program is there as a replica (its script, with every option); its clean room comes when its last steps have theirs.

**What larmorprepx asks of it**, after sMRIPrep 0.19.2 (`init_surface_recon_wf`, `init_autorecon_resume_wf`):

1. `-autorecon1 -noskullstrip` on the T1w reference (the average of the participant's T1w images, before its bias field is taken out), with `-hires` when every voxel is smaller than 0.95 mm (fMRIPrep's `--no-submm-recon` leaves that out) and
   `-cw256` when the image is larger than 256 mm.
2. The brain mask: `T1.mgz` inside the pipeline's mask, laid on its grid by the nearest voxel, as `brainmask.auto.mgz` and `brainmask.mgz` (niworkflows' `inject_skullstripped`).
3. Everything else: `-gcareg -autorecon2 -autorecon3`. fMRIPrep cuts this into five calls so that its scheduler can run the hemispheres side by side; here the function does that itself, so it is one call.

Afterwards the pipeline goes on as today: its mask refined by FreeSurfer's, the tissues, the normalisation. `-T2pial` and `-FLAIRpial` come with the pipeline's own T2w and FLAIR images.

**The steps, who has them, what they take.** FreeSurfer's seconds and peak memory are those of its own recorded run of the classic stream on ds000005-sub-01 (FreeSurfer 8.2.0, `-no-v8`, 4 threads, 10,181 s in all); larmorx's are its clean rooms' on the same inputs, on a quiet
machine at 4 threads (2026-12-26), where every program of the row was timed. A step is a line of recon-all's log.

| Steps | What | FreeSurfer, s | larmorx, s | Peak of FreeSurfer's, GB | Without a clean room (batch 179) |
|---|---|---:|---:|---:|---|
| 1 to 10 | conform, bias field, Talairach, intensities | 364 | N4 not timed | 1.2 | `talairach_afd` (a check) |
| (11, 12) | the skull taken off: not run, the mask is the pipeline's | 168 | | 0.8 | `mri_watershed`: not needed here, needed by `recon-all` alone |
| 13 to 16 | the atlas: affine, intensities, the warp, the labels | 4,954 | 42 | 2.1 | none |
| 17 | the corpus callosum | 19 | | 0.4 | `seg2cc` |
| 18 to 24 | intensities again, the white matter, each hemisphere filled | 186 | 4 | 1.2 | none |
| 25 to 36 | first surfaces, smoothed, inflated, a rough sphere | 144 | | 0.3 | `mri_tessellate`, `mris_extract_main_component` |
| 37 to 43 | handles and holes taken out | 471 | | 0.7 | `defect2seg`, `mris_remesh`, `mris_remove_intersection` |
| 44 to 51 | the white surface, the cortex' vertices | 462 | | 1.5 | none |
| 52 to 59 | smoothed, inflated, their curvature | 106 | 4 | 0.3 | none |
| 60 to 62 | the sphere, laid on fsaverage's folds | 1,717 | 18 | 0.3 | none |
| 63 to 68 | areas, average curvature, the first parcels | 28 | | 1.6 | none |
| 69 to 86 | the final white and pial surfaces and what is measured on them | 741 | | 1.5 | `vertexvol` |
| 87 | the ribbon | 181 | 0.2 | 1.5 | none |
| 88 to 93 | the other parcels, grey against white | 45 | | 1.6 | `pctsurfcon` |
| 94 to 110 | labels in the volume, tables of statistics | 360 | | 0.8 | `mri_relabel_hypointensities` |
| 111 to 192 | the labels of known areas, carried from fsaverage | 235 | | 0.5 | none |

(18 s for the sphere: 7 timed, and 11 of `rca-surfreg` on a busy machine.) So the steps timed so far take 80 s in place of 7,938. Each of the eleven programs in the last column has its clean room written or being written (2026-12-28); most come with the next version of the main branch. Until the last is there
`recon-all` needs `larmorx-freesurfer`, and the command says so before it starts.

**The files it needs**: the atlases and labels named on recon-all's command lines, and `fsaverage`. They come by *the library's service* (a folder the user names, an installed FreeSurfer, larmorx's cache, FreeSurfer's server at the first use), never by a downloader of the pipeline's. The command asks
it for all of them before any work, with the templates, so a computer without a network fails at once and says what to do (`larmorx fetch`). Tested by the orchestrator on 2026-12-27: 109 files, all right, and 173 of 190 recorded steps equal with these files alone; the others differ for reasons of their own programs.

**Threads and memory.** The volume steps (1 to 24) follow one another and take all of the task's threads. From 25 on the hemispheres go side by side, each with half of them, but for the sphere's registration, whose one step does both. After the ribbon the parcels go by hemisphere again; the volume's labels and the
tables follow. With FreeSurfer's own numbers that is 2.1 GB in the volume and twice 1.6 GB for two hemispheres: about 3.5 GB, less than the 5 GB fMRIPrep reserves, and near the anatomy's own peak (`anatomy.memory`), so one task of the scheduler stays one task. With one thread, or less memory, the hemispheres follow each other;
nothing in the result depends on it. While one participant's reconstruction runs, its field maps can be made, and the normalisation too *if* it did not need the refined mask; it does, so it waits.

**Stopping and starting again.** The reconstruction is a stage like the others, `<work>/reconall-<key>/sub-01/...`, whose key is made of the T1w's and the mask's contents, the options and the programs' version. A stage that takes minutes may start anew; this one is made of 190 steps, and takes hours in the exact mode.
So a stage may say that it goes on where it stopped: its temporary folder then has the key's name without the random part and a file `running` with the process' number, so that a second process waits or refuses instead of writing beside it. In the folder `steps.json` holds, for every finished step, its name and the SHA-256 of what it read and wrote; the first step whose
inputs are not those begins the work again, and everything after it that reads its results. FreeSurfer's own way (`-make`, the files' times) is left to the program's option of that name: times do not survive a copy, and a file cut off by a crash has a time too.

**What it leaves.** FreeSurfer's folder of the participant, every file under FreeSurfer's name, in `sourcedata/freesurfer/sub-01` of the output, as fMRIPrep's: Freeview, `mri_glmfit`, a later `recon-all -T2pial` and fMRIPrep itself (`--fs-subjects-dir`) can go on from it. With `--fs-subjects-dir FOLDER`: a participant whose folder is
complete is used as it is, one without a folder is made there, one half made by another program is refused unless told otherwise (fMRIPrep's `--fs-no-resume` takes it as it is). The logs name no folder of the computer in the published part (PIPE-106's rule); `recon-all.log` stays what FreeSurfer's programs read in it.

**How it will be judged.** In this order:

1. Each half on the recorded inputs of fMRIPrep's three runs with surfaces, whose FreeSurfer is 7.3.2, against their folders: the surfaces' distance, thickness, labels' Dice, the tables.
2. That mixes two things, our programs and FreeSurfer's own step from 7.3.2 to 8.2.0. So FreeSurfer 8.2.0's own `recon-all -no-v8`, cut the same way and given the same T1w and mask, has to be recorded on the three participants (about three hours each at 4 threads; **the one recording this design asks for**). It gives the step between the two versions, which is the measure
   for everything: larmorx' distance from 8.2.0 beside 8.2.0's from 7.3.2.
3. The whole command on them, from the raw images, without any FreeSurfer: the CIFTI files' maps and time courses beside today's, which start from fMRIPrep's reconstruction.
4. Time and memory on a quiet machine.

**The order of the work**: the stage that goes on where it stopped (`work.py`) and the injected mask, with the replica of `recon-all` in the two calls: everything of the pipeline's part can be compared then. Then the clean room of `recon-all` as the library's, a table of steps with their inputs and outputs, which the two hemispheres and the starting again need anyway.
Then version 8's stream behind the same function.

**Which port runs**: the clean rooms by default, the replicas with `--implementation replica`, as everywhere (the user, 2026-12-24). The comparison above is made for both.
