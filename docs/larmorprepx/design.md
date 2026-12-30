# larmorprepx: how the pipeline is made

For a reader who wants to understand or change a step. larmorprepx takes a BIDS dataset and writes fMRIPrep-compatible derivatives. It does what
fMRIPrep does, step by step, on top of `larmorx`'s tools, and shares no code structure with it: no nipype, no graph, no niworkflows,
sMRIPrep or sdcflows at run time. A step is a Python function; a workflow is a function that calls them in order.

The reference is fMRIPrep 25.2.6 (sMRIPrep 0.19.2, niworkflows 1.15.2), whose runs are on record
([oracle-runs](../validation/oracle-runs.md)). This page covers the volume part (anatomy, functional images, field maps, confounds) and the surface
part, `recon-all` included; the report has a page of its own ([report.md](report.md), a pilot), and larmorprepx's own ways come after it.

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
| `Found` | the files an earlier run left of a participant's anatomy | `precomputed.find` | `fit_anatomy` |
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
[comparison.md](comparison.md); whole runs, from the raw images to the last file, in [whole-runs.md](whole-runs.md).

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

Every participant's cortex is reconstructed, as in fMRIPrep (`--fs-no-reconall` leaves it out, and everything below with it): by larmorx's own `recon-all`, in
`OUTPUT/sourcedata/freesurfer` or in the folder of `--fs-subjects-dir`, where a finished reconstruction, FreeSurfer's or fMRIPrep's, is used as it is ("`recon-all` inside larmorprepx", below). With `--fs-no-resume` none is made: the
finished ones are used, and a participant without one is left out, with the files that are missing named. The brain mask is then refined by FreeSurfer's before the tissues and the normalisation read it, and every functional run is
registered on the cortex' boundary. "Exact" as above; the numbers are in [comparison.md](comparison.md).

| Step (fMRIPrep's node) | Its programs and settings | larmorprepx runs | Against fMRIPrep |
|---|---|---|---|
| The cortex reconstructed (`surface_recon_wf`): nine calls of `recon-all`, its brain mask replaced by the pipeline's after the first | `recon-all` 7.3.2's classic stream | `reconstruct`: `recon-all` 8.2.0's classic stream, larmorx's own | exact: every voxel, vertex, map and parcel, 3 heads of 3 (but `talairach.xfm`, 0.03 mm, and the parcels' `GrayVol`, FreeSurfer 8's own change) |
| The outer surface by the T2w or FLAIR image | `-T2pial`, `-FLAIRpial`, when its voxels are under 1.2 mm | `reconstruct` | on no record of fMRIPrep's; the call exact against FreeSurfer 8.2.0's own |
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
| A run on the cortex and below it (`bold_fsLR_resampling_wf`, `bold_MNI6_wf`, `bold_grayords_wf`) | `-volume-to-surface-mapping -ribbon-constrained`, `-metric-dilate`, `-metric-mask`, `-metric-resample`; `GenerateCifti` | `on_grayordinates`, `series_in_space` | exact; at 1.6 mm (`170k`) the run is interpolated once, not twice (PIPE-115) |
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

A program that has no clean room yet would run its replica and say so once; without its package the pipeline stops before anything starts, and the message names what to install. **None is left**: the volume part's last came on 2026-12-25 (`mri_robust_template`,
`mri_coreg`), the surface part's on 2026-12-28 (`mris_convert`, `mris_expand`), and `recon-all` itself on 2026-12-29. The whole command, reconstruction and CIFTI files included, runs with `pip install "larmorx[prep]"` alone: no other package, no FreeSurfer, no FSL.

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
            [-w WORK] [--derivatives NAME=FOLDER ...] [--config-file fmriprep.toml] [--anat-only] [--output-spaces MNI152NLin2009cAsym:res-2 T1w func] [--level minimal|resampling|full]
            [--ignore fieldmaps slicetiming sbref t2w flair fmap-jacobian] [--force bbr|no-bbr syn-sdc fmap-jacobian] [--use-syn-sdc [warn]]
            [--dummy-scans N] [--slice-time-ref 0.5] [--bold2anat-dof 6|9|12] [--bold2anat-init auto|t1w|t2w|header] [--fallback-total-readout-time 0.05|estimated]
            [--echo-idx N] [--me-t2s-fit-method curvefit|loglin] [--me-output-echos]
            [--return-all-components] [--fd-spike-threshold 0.5] [--dvars-spike-threshold 1.5]
            [--subject-anatomical-reference first-lex|unbiased|sessionwise]
            [--fs-subjects-dir FOLDER] [--fs-no-resume] [--fs-no-reconall] [--no-submm-recon] [--cifti-output 91k|170k] [--project-goodvoxels] [--no-msm] [--fslr-distortion gentle|moderate] [--medial-surface-nan]
            [--skull-strip-t1w force|skip|auto] [--skull-strip-template OASIS30ANTs] [--random-seed N] [--sloppy]
            [--n-threads N] [--mem 16G] [--templates FOLDER] [--stop-on-first-crash] [-v] [--report-pilot] [--reports-only]
            [--implementation clean-room|replica] [--upstream-defects fix|reproduce] [--releases newest|fmriprep-25.2.6]
```

As in fMRIPrep, `recon-all` runs unless it is told not to; with `--fs-no-reconall` everything is processed in the volume alone. `--cifti-output` needs the surfaces, and those among
`--output-spaces` (`fsnative`, `fsaverage`, `fsaverage6`, `fsaverage5`, `fsaverage4`, `onavg:den-10k`, `fsLR:den-32k`) are left out without them, with a message. `--nprocs`, `--nthreads` and `--n-cpus` are `--n-threads`; `--omp-nthreads` is the most one tool may take.
Options of fMRIPrep's that make no sense here (`--notrack`, `--fs-license-file`, `--use-plugin`) are accepted and named in one line, so an
existing command line runs. What does not exist here (`--debug`, `--boilerplate-only`, `--aggregate-session-reports`) is refused.

**The anatomy of an earlier run** (`--derivatives NAME=FOLDER ...`, [`precomputed.py`](../../python/larmorx/pipelines/larmorprepx/precomputed.py)): what `FOLDER/sub-01/anat` holds under fMRIPrep's names, whoever made it, is taken in the place of the stages that would make it, each file by itself, as sMRIPrep does: the T1w without its
bias field, the brain mask (then final: FreeSurfer's brain does not refine it), the tissues' segmentation, their three maps, the ways to a template and back, those between FreeSurfer's head and the T1w. Of several folders a later one goes before an earlier. The files taken are not written again; the JSON files name them as
`bids:NAME:sub-01/...`. A mask drawn by hand is given in the same way. Two things are done otherwise than in sMRIPrep: the surfaces are always read from the reconstruction (some seconds, the same values), and the sphere on fsLR is taken whether MSM refined it (`desc-msmsulc`) or larmorx (`desc-larmorxsulc`): with fMRIPrep's
output and its FreeSurfer folder (`--derivatives fmriprep=OUT --fs-subjects-dir OUT/sourcedata/freesurfer`) a vertex of the CIFTI files is the same vertex as in fMRIPrep's. The raw T1w has to be there all the same. The functional images are processed anew (fMRIPrep takes their references and transforms too).

**The choices of a run of fMRIPrep's** (`--config-file fmriprep.toml`, which it leaves in `sub-01/log/<run>/`): its fields that have an option here are this command's; what the command line says as well goes before them. Folders, processors and memory are not taken from it: they are that computer's.

The functional images are written in the templates of `--output-spaces`, with `T1w` in the T1w's space and with `func` in their own, as in fMRIPrep. fsaverage's spheres come from TemplateFlow, where they are FreeSurfer's own to the
last bit, so no FreeSurfer has to be there ([the findings](../findings/fmriprep-surfaces.md)).

**Before any work** the command looks at everything that can stop it: the folders, the participants, their images, the runs' metadata and field maps, the
programs, the templates (fetched now if they are not there). A run of two echoes is an error that says what to choose (PIPE-104), a run of five volumes or fewer is left out. It refuses an output folder that holds another program's results, fMRIPrep's for instance: the files have the same names.
**While it works** participants and runs go side by side (above), and what fails, a participant or one of its functional runs, is said and does not stop the others. A run that is started again reads
the stages that are complete. The exit status is 0, 1 when a participant failed, 2 when the command cannot run as it is, 127 when a program is missing.

**What it writes beside the derivatives**: `dataset_description.json`, `.bidsignore`, and for each participant `log/<run>/` with
`larmorprepx.log` (the messages, every corrected defect among them), `larmorprepx.json` (the command, the settings, the images, how each run was acquired and what was chosen for it, every template file with its SHA-256, each
stage's folder, seconds and peak memory) and, after a failure, `crash.txt`. These files are published with the derivatives, so the computer's folders are
replaced by words (`<dataset>/sub-01/...`).

Four things differ from fMRIPrep on purpose. A field map without a name of its own is numbered within its participant (`auto_00000`), so its files' names do not depend on
who else is processed. The random seed is 0 unless given, so two runs of one command are equal (fMRIPrep draws one).
Atropos always uses its fixed seed (fMRIPrep's `--skull-strip-fixed-seed`). `--templates FOLDER` reads a folder laid out as TemplateFlow's, for
machines without a network, its files as they are. Without it the templates come in the one version that larmorx's table names, that of the runs of
fMRIPrep it is compared with, from TemplateFlow's folder when that has it, else fetched by larmorx before the first stage starts ([the files from outside](../api/fetch.md)); a
template that the table does not have comes through TemplateFlow's client, in its newest version.

## The output's names

fMRIPrep's, letter for letter, by the same rules (`niworkflows.derivatives_data_sink`, the `nipreps.json` patterns): `sub-01_desc-preproc_T1w.nii.gz`,
`sub-01_from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5`, ... The JSON beside each file has fMRIPrep's fields and one more, `GeneratedBy`: larmorprepx's
version, the stage that made the file (as `larmorprepx.json` names it) and, for each tool, which port ran, its package and version. A functional file's `Sources` are BIDS addresses (`bids::sub-01/...`,
`bids:raw:sub-01/...`); `DatasetLinks.raw` says where the raw dataset is when it lies beside the output or around it, and is left out, with a message, when it would tell this computer's
folders. So files that have no JSON in fMRIPrep have one here. `dataset_description.json` names larmorprepx, so nobody takes the output for
fMRIPrep's.

## Decided by the user

2026-12-24: the clean rooms run by default (above). The clean rooms of `mri_coreg` and `mri_robust_template` came with the next batch (2026-12-25), so the volume part
needs no other package; the default seed is 0; OASIS30ANTs is the skull-strip template for every age, and the children of the recorded runs are
measured before another is offered.

2026-12-27: the classic stream of `recon-all` first, version 8's after fMRIPrep is matched; FreeSurfer's atlases are fetched from FreeSurfer's own server at the first use, by larmorx itself, so that `recon-all` alone has them too.

## `recon-all` inside larmorprepx

fMRIPrep's surfaces come from FreeSurfer's `recon-all`, some three hours of one participant's work on 4 threads, with the brain mask of the pipeline in the place of FreeSurfer's own. larmorprepx does the same with larmorx's
([`reconall.py`](../../python/larmorx/pipelines/larmorprepx/reconall.py)), by default since 2026-12-30: a head takes two to three minutes on 3 threads, and no FreeSurfer has to be there. The clean room of `recon-all` runs, the replica with `--implementation replica`. What the replica makes is, voxel by voxel and
vertex by vertex, what FreeSurfer makes of the same images, 7.3.2 and 8.2.0 alike, in three heads of three; the clean room's lies as near to it as two of FreeSurfer's own lie to each other ([comparison.md](comparison.md), "The reconstruction itself").

**One `recon-all`, the library's.** A person who wants the reconstruction alone runs `larmorx freesurfer recon-all` (or [`lx.freesurfer.recon_all`](../api/freesurfer-recon-all.md)); larmorprepx runs the same program. What the pipeline adds is small: the T1w reference as input, its brain mask,
the place of the folder, the threads, going on after a stop.

**What larmorprepx asks of it**, after sMRIPrep 0.19.2 (`init_surface_recon_wf`, `init_autorecon_resume_wf`):

1. The first half, `-autorecon1 -noskullstrip`, on the T1w reference (the average of the participant's T1w images, before its bias field is taken out), with `-hires` when every voxel is smaller than 0.95 mm (`--no-submm-recon` leaves that out) and
   `-cw256` when the image is larger than 256 mm.
2. The brain: `T1.mgz` where the pipeline's brain is, laid on its grid by the nearest voxel, as `brainmask.auto.mgz` and `brainmask.mgz` (niworkflows' `inject_skullstripped`).
3. The second half, `-gcareg -autorecon2 -autorecon3`, with `-T2pial` or `-FLAIRpial` when the participant has such an image with voxels under 1.2 mm.
4. The middle surface, `surf/?h.midthickness`, which fMRIPrep adds to the folder.

Afterwards the pipeline goes on: its mask refined by FreeSurfer's, the tissues, the normalisation, and the T2w image laid on the T1w by the cortex' surface.

**The second half is two calls for the clean room**, cut after the atlas' fit, which takes a third of the time and beside which nothing else runs: `recon-all`'s clean room lets the steps of a call run side by side wherever they do not wait for each other, so another cut would cost time, and what a stop loses is
two minutes at most. **For the replica it is 16**, as what is kept after a stop is a call, and the whole takes three quarters of an hour. Both name every step of `-gcareg -autorecon2 -autorecon3` once, in its order, so `recon-all` runs the same commands (its own lists compared: `recon-all -dontrun`, 182 commands). fMRIPrep's cut makes
eight calls of it, for its scheduler, and loses something at the seams ([the findings](../findings/fmriprep-surfaces.md): tables without the head's numbers, `-hires` forgotten).

**What it takes.** FreeSurfer 8.2.0's own `recon-all -no-v8` on ds000005-sub-01, on a quiet machine: 9,304, 5,307 and 4,710 s on 1, 4 and 8 threads; the same steps by larmorx's clean rooms 263, 100 and 77 s ([every step's figures](../../validation/investigations/freesurfer-recon-all-times/README.md)).
By the replicas the whole takes 44 minutes on 2 threads (a first estimate, on a busy machine), 32 of them `mri_ca_register`'s.

**The files it needs**: FreeSurfer's atlases and tables and the labels of `fsaverage`, 114 files, 470 MB. They come by the library's service ([the files from outside](../api/fetch.md)): from FreeSurfer's server at the first use, once, into larmorx's data cache, before any work of the run (`larmorx fetch freesurfer` brings them ahead).
A FreeSurfer that is installed (`FREESURFER_HOME`) serves instead when every one of these files is there in 8.2.0's version, which is looked at by checksum: so every computer gives the same answer, whatever is installed on it. None of its programs is run.

**Threads and memory.** The clean room shares the threads among the steps that can go side by side; the replica lets the two hemispheres do so in seven of its calls (`-parallel`). Nothing in the result depends on it. All programs of the clean room together hold 0.9 to 1.6 GB; the replica 4.4 at its peak, in the last
calls, as it keeps what its programs used until a call ends. While one participant's reconstruction runs, its normalisation waits, as it needs the refined mask.

**Stopping and starting again.** The reconstruction is a stage like the others, `<work>/reconall-<key>/sub-01/...`, whose key is made of the T1w's and the brain's contents, the options and the settings. The others begin anew when they were stopped; this one goes on (`@stage(..., goes_on=True)`, `work.Steps`):

- it works in its folder itself, which nothing takes for finished before `result.json` is there;
- `steps.json` holds, for every finished call, the files it wrote with their sizes, times and SHA-256. When the work is taken up again, what the unfinished call had begun is removed, and it is run again from there. If a file of a finished call is not what the record says, or the images, the options or the programs' version are others, the whole work begins again;
- this is safe because no call changes a file that an earlier call made (seen in the recorded stream's 193 steps: every file that is written twice is written twice within one call);
- the mark `running` is held by the system for the process that works there, so a second larmorprepx refuses instead of writing beside it, and one that was killed leaves none; a `recon-all` that outlived its larmorprepx is found by the number in FreeSurfer's own mark (`scripts/IsRunning.lh+rh`).

FreeSurfer's own ways are left alone: `-make` goes by the files' times, which do not survive a copy, and a file cut off by a crash has a time too.

**What it leaves.** FreeSurfer's folder of the participant, every file under FreeSurfer's name, in `sourcedata/freesurfer/sub-01` of the output, as fMRIPrep's: Freeview, `mri_glmfit`, a later `recon-all` and fMRIPrep itself (`--fs-subjects-dir`) can go on from it. It is written there in one move when it is complete. In `scripts/larmorprepx.json`
stands what it was made of. With that folder, or with `--fs-subjects-dir FOLDER`:

| What is there for a participant | What happens |
|---|---|
| nothing | it is made there |
| a finished reconstruction by another program | it is used as it is |
| one that another program began | the participant is left out, with a message: finish it, or take it away (or `--fs-no-reconall`) |
| one of larmorprepx's, of the same T1w, brain and options | it is used, with whatever somebody has edited in it since; no working folder is needed |
| one of larmorprepx's, of others | it is set aside under a name with the time, never removed, and a new one is made |

Like FreeSurfer's, its logs and the tags of its volumes and surfaces name the account, the computer and the folders; the files of the derivatives do not (PIPE-106). Who publishes `sourcedata/` should know it.

With `--upstream-defects reproduce` FreeSurfer's programs end where a file's name is long (215 bytes, FS-1571), as FreeSurfer's do: the command says so before any work when the working folder is too deep.

**What is missing.** Version 8's stream behind the same function, after fMRIPrep is matched; a whole head with `-hires` (one of 0.8 mm was begun by the replica, and its first surfaces remeshed as the option asks; its topology was not finished on 2026-12-28). On Windows, where not every account may make the link to `fsaverage` that `recon-all` lays,
the files that are read there are copied beside the participant while it works.

**Which port runs**: the clean rooms by default, the replicas with `--implementation replica`, as everywhere (the user, 2026-12-24).
