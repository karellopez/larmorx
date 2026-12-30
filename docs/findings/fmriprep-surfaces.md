# fMRIPrep 25.2.6's surface part: what the port found

Found while the steps after `recon-all` were written as plain functions for larmorprepx (2026-12-27; fMRIPrep 25.2.6, sMRIPrep 0.19.2, niworkflows 1.15.2), and compared
with three recorded runs with surfaces (`oracles/fmriprep-25.2.6-yardstick/*-surfaces`, FreeSurfer 7.3.2, `--cifti-output 91k`). The defects have their rows in the
[register](upstream-defects.md); the numbers are in [larmorprepx's comparison](../larmorprepx/comparison.md).

## The way to the T1w, multiplied in the wrong order (PIPE-108)

With FreeSurfer, `init_bbreg_wf` registers a functional run to FreeSurfer's own head (`bbregister`, or `mri_coreg` when that went astray). The way to the T1w is made of two: from a point of the T1w
to FreeSurfer's space (`fsnative2t1w_xfm`), from there to the run. `merge_ltas` lists the second first, and `ConcatenateXFMs` applies transforms in the order of the list, so a point of the T1w goes through the run's transform
first and through the head's afterwards.

*Verified* on the seven recorded functional runs with surfaces: the product in the wrong order, from the recorded files of the two, gives the recorded `out_fwd.tfm` digit for digit; the right one does not.

| Participant | How far the two products lie apart |
|---|---:|
| ds002422-sub-02, three runs | 0.0003 to 0.0007 mm |
| ds000005-sub-01, three runs | 0.07 mm |
| ds000228-sub-pixar008 | 0.0005 mm |

So small because `recon-all` was given this very T1w, whose position it keeps: the second way is nearly nothing. With `--fs-subjects-dir` and a reconstruction made from another image of the participant (another
session's, one with another header) it is the distance between two heads in the scanner, and the error is of its size, without a message. The same in 25.2.7 and the development version (*read*).
Rule A: larmorprepx multiplies them in order; `reproduce` as fMRIPrep, both with the notice when the two differ.

## The computer's names in the surfaces' files (PIPE-106)

FreeSurfer and Workbench write into a GIFTI file's metadata who ran them and where. sMRIPrep's `normalize_surfs` takes out the volume's axes and leaves the rest. *Verified* in the recorded derivatives: `UserName`, `Date`, and
`Name` with the whole path of the FreeSurfer folder; of Workbench's, `WorkingDirectory`, `ProgramProvenance` and `ParentProvenance` with every path of the command line. FreeSurfer 8.2.0 adds an entry for every program the
surface went through (`TAG_CMDLINE#0`, ...), each with the account's name, the computer's name and the command line. In fMRIPrep's container the account is `fmriprep`; outside one it is the user's, in files that
are made to be shared. Rule A: larmorprepx's files hold what they are and no computer's names (`Name` becomes `surf/lh.white`); `reproduce` leaves them.

## A rim that is never looked at (PIPE-107)

`grow_mask` judges each voxel around FreeSurfer's brain by the grey matter in a box of 14 voxels around it, `gm[i - 7 : i + 7, ...]`. Within seven voxels of the image's first planes the start is negative, which Python counts
from the other end: the box is empty and the voxel is never taken into the brain. *Verified*: the child ds000228-sub-pixar008, whose head reaches the image's border, has 637 voxels fewer in its mask (Dice 0.9997); the two others have none.
At the last planes the box ends at the border, as meant. Rule A: larmorprepx's box ends at the border on both sides.

## aCompCor's masks with FreeSurfer (PIPE-79), measured

`init_bold_confs_wf` tells `acompcor_masks` that the tissue maps come from FreeSurfer (`is_aseg=True`) whenever FreeSurfer ran. They never do: they are FAST's fractions. The function then smooths them as if they were labels, and takes for grey matter
only the voxels whose fraction is exactly 1, instead of all above 5 %. *Measured* on the seven recorded functional runs with surfaces, both ways on the same series (`validation/investigations/larmorprepx/acompcor_masks.py`):

| | As without FreeSurfer | fMRIPrep's way with FreeSurfer |
|---|---|---|
| Grey matter in the masks (FAST's fraction, the mean) | 0.0 % | 0.0 to 0.3 % |
| Voxels of the fluid's mask | 259 to 4,575 | 177 to 3,038: 7 to 45 % fewer |
| Voxels of the white matter's mask | 149 to 445 | 502 to 1,039: 1.6 to 3.5 times as many |
| Of the mean grey-matter signal, the first five components explain: the fluid's | 12 to 85 % | 12 to 79 %, the same or less in every run |
| the white matter's | 16 to 42 % | 22 to 57 %, more in every run |

The masks are clean either way, larger in the white matter with fMRIPrep's way; the fluid's components take a little less of the grey matter's signal, the white matter's more. Rule C: no gain in changing it; larmorprepx does as fMRIPrep in both modes.

## The middle wall that is never emptied (PIPE-111)

fMRIPrep writes the functional images on FreeSurfer's surfaces with `--output-spaces fsnative fsaverage5 ...`; with `--medial-surface-nan` the vertices of the middle wall, which is no cortex, should hold "not a number".
niworkflows' `medial_wall_to_nan` finds out which surface a file lies on from its path: `in_file.split('.')[1]` must begin with `fs`. That was so when fMRIPrep named the file after the surface (`lh.fsaverage5.gii`). In 25.2.6 it is named after
the run (`lh.sub-02_task-rest_..._bold.gii`), so the function returns the file as it is, for every surface; for `fsnative` it never did anything else, as the word there is the participant's name. No message says so.

*Verified* with fMRIPrep's own workflow in its image (`validation/investigations/larmorprepx/surface_series_check.py`: ds002422-sub-02's `task-rest`, ten volumes, `fsnative`, `fsaverage5`, `fsaverage`): no vertex is "not a number" with the
option, and the values are those without it. Rule A: larmorprepx empties the middle wall when it is asked to (of the participant's surface by `?h.cortex.label`, of fsaverage by the same vertices); `reproduce` leaves it, with a notice.

On the same volumes larmorprepx's values are fMRIPrep's bit for bit on the three surfaces, with `mri_vol2surf`'s replica and with its clean room.

## Surfaces of other templates, left out in silence (PIPE-112)

`--output-spaces onavg:den-10k` or `fsLR:den-32k` asks for the functional images on that template's surface, by way of fsLR's sphere and Workbench. In 25.2.6 the steps for them stand inside the branch of `--cifti-output` (`init_bold_wf`), so without that option nothing is written and nothing is said, though
the branch of the "goodvoxels" mask, a few lines above, reckons with them alone (`cifti_output or surf_std`). *Read*, in 25.2.6 and the development version. Rule A: larmorprepx writes them whenever they are asked for; `reproduce` leaves them out with a notice.
With `--cifti-output` fMRIPrep's three workflows for them, run in its image, give larmorprepx's values bit for bit on `onavg:den-10k` and `fsLR:den-32k` (the same check as above).

## CIFTI files of 170,494 values: twice interpolated, and an address without a file (PIPE-115, PIPE-116)

Below the cortex a CIFTI file holds voxels of MNI152NLin6Asym: of 2 mm in the file of 91,282 values, of 1.6 mm in that of 170,494 (`--cifti-output 170k`). TemplateFlow has the structures at both sizes, but at 1.6 mm no head and no brain mask. fMRIPrep needs one of these for
its resampling, and takes the 1 mm ones (`init_bold_wf`: `res = 2 if 91k else 1`). So the run is laid on voxels of 1 mm, and `GenerateCifti` finds another grid than its labels' and interpolates once more, with nilearn's cubic splines and a warning ("Resampling bold volume to match label dimensions").

**PIPE-115.** What the second interpolation costs is little: of waves whose true values are known everywhere it keeps 99.4 % of the amplitude at a length of 6 mm, 99.8 % at 8 mm, all of it from 12 mm on (`validation/investigations/larmorprepx/cifti_170k_check.py`). The way over 1 mm also needs four times the memory: 7.2 million voxels a volume instead of
1.7. larmorprepx lays the run on the file's own grid at once, taken from the image of the structures; with `--upstream-defects reproduce` it goes fMRIPrep's way, and the 62,053 voxels below the cortex get niworkflows' values bit for bit (the same check, in fMRIPrep's image, four volumes). No recorded run used the option.

**PIPE-116.** The JSON file and the CIFTI file's own metadata name the volume space by an address in TemplateFlow, `tpl-MNI152NLin6Asym_res-06_T1w.nii.gz`. There never was such a file. larmorprepx names the image of the structures, `tpl-MNI152NLin6Asym_res-06_atlas-HCP_dseg.nii.gz`, which defines the grid.

## Smaller ones

- **PIPE-109**: niworkflows' `GenerateCifti` writes, into the CIFTI file and its JSON file, which surfaces the rows belong to under `CIFTI_STRUCTURE_LEFT_CORTEX` and `CIFTI_STRUCTURE_RIGHT_CORTEX`. The format's names, and those
  of the file's own rows, are `CIFTI_STRUCTURE_CORTEX_LEFT` and `..._RIGHT` (sMRIPrep's maps have them right). Rule A.
- **PIPE-110**: the `Sources` of the cortex mask's JSON file are absolute paths of the computer that ran the pipeline (`/out/sub-02/anat/...`), PIPE-94's cause (`_bids_relative` returns its input). Rule A: BIDS addresses.
- **The maps' `Density`** speaks of 91,282 grayordinates; the files of curvature, depth and thickness hold the 59,412 of the cortex. The text is fMRIPrep's; kept.
- **`desc-cortex_mask.label.gii` is no label file**: a metric of zeros and ones under a label file's name. Workbench and nibabel read it; kept, the name is fMRIPrep's (rule C).

- **The files of a run on FreeSurfer's surfaces say `TimeStep` 0**, whatever the repetition time (`mri_vol2surf` does not hand it on); the JSON file beside them has the right one. Kept: which unit the word has differs between programs.

## fsaverage without FreeSurfer

fMRIPrep takes fsaverage's sphere (`?h.sphere.reg`) and cortex (`?h.cortex.label`) from the installed FreeSurfer. *Measured* against FreeSurfer 6.0.0's and 7.3.2's folders: TemplateFlow's `tpl-fsaverage_hemi-?_den-{164k,41k,10k,3k}_sphere.surf.gii` hold
the same numbers as the `?h.sphere.reg` of `fsaverage`, `fsaverage6`, `fsaverage5` and `fsaverage4`, and the vertices without a parcel in its `atlas-Destrieux2009` are exactly those outside `?h.cortex.label`, at every density. So larmorprepx needs no
FreeSurfer for them. `fsaverage3` (642 vertices) is not in TemplateFlow and is refused. (`desc-std_sphere` is another file: the same places on a rounder sphere, up to 0.006 mm away.)

## What TemplateFlow does not have

fMRIPrep goes from fsaverage's sphere to fsLR's by a pair of spheres of the HCP pipelines (`fs_L-to-fs_LR_fsaverage.L_LR.spherical_std.164k_fs_L.surf.gii` and the right one), which sMRIPrep brings with it. TemplateFlow
has the first sphere of the pair (`tpl-fsaverage_hemi-L_den-164k_desc-std_sphere`, the same points), fsLR's sphere and the cortex' vertices (`desc-nomedialwall_dparc`: the same as sMRIPrep's
`atlasroi`), and a pair that leads the other way (`tpl-fsLR_space-fsaverage_...`). *Measured* on the six recorded hemispheres: that pair is another registration; a vertex ends 2.1 to 2.3 mm from where the first puts it (on a
sphere of 100 mm; at most 9.7). So larmorprepx fetches the two files from the HCP pipelines' release 5.0.0 (their licence, of the BSD kind, allows it), checks their SHA-256 and keeps them in larmorx's data cache; with
`--templates FOLDER` it reads them from `FOLDER/atlases/`.

## `recon-all` inside fMRIPrep: nine calls, and what they lose

*Read in sMRIPrep 0.19.2 and in the recorded `scripts/recon-all*.log` of the three runs with surfaces; the lists of commands made with `recon-all -dontrun` (FreeSurfer 8.2.0's, and 7.3.2's in fMRIPrep's image), 2026-12-28.*

fMRIPrep calls `recon-all` nine times: `-autorecon1 -noskullstrip`; then, with its own brain mask in the place of FreeSurfer's, `-gcareg`, `-autorecon2-volonly`, `-autorecon-hemi` for each hemisphere, `-cortribbon`, `-autorecon-hemi` once more for each, `-autorecon3`.
nipype adds a `-no<step>` for what it finds done. Against one call `-gcareg -autorecon2 -autorecon3`:

- **The same commands**, 183 different ones, in both. The later calls name some of them again (a hemisphere's white surface, its curvature, its thickness), and `recon-all` finds them up to date and runs none twice (`Update not needed` in the recorded logs).
- **The parcels' tables have no whole-head numbers.** With one hemisphere asked for, `recon-all` gives `mris_anatomical_stats` the word `-noglobal`: `lh.aparc.stats` and its like lack `BrainSegVol`, `eTIV` and the others in all of fMRIPrep's reconstructions. larmorprepx makes one second half, and has them.
- **`?h.curv.stats` holds its table twice**: `-autorecon3` runs `-curvstats` again, which adds to the file.
- **PIPE-113: `-hires` reaches the first call alone.** A head whose voxels are under 0.95 mm is given `-hires`, which conforms it at its own size. The option also asks something of the second half: the first surfaces, whose triangles are as small as the voxels, are remeshed to triangles of 0.5 mm² (`mris_remesh
  --desired-face-area 0.5`). sMRIPrep's comment says that `recon-all` keeps the expert options for later calls; it keeps those (`mris_inflate -n 50`), but not `-hires`: after `recon-all -autorecon1 -hires`, `-autorecon2-perhemi` prints no remeshing (seen in fMRIPrep 25.2.6's image). So the surfaces of such a head have many
  more vertices than FreeSurfer means them to have, and every step on them takes longer. How much the results differ has not been measured (no recorded run has such a head). larmorprepx says `-hires` to every call.

The brain that is put in FreeSurfer's place (`inject_skullstripped`) is the T1w where the *masked T1w* is above zero, not where the mask is: voxels inside the mask whose T1w is zero are holes in `brainmask.mgz`. On FreeSurfer's grid they are 0.10, 0.17 and 0.41 % of the mask in the three recorded heads, with a median brightness in `T1.mgz`
of 8, 5 and 0 (cortex: 60 to 80; none of them reaches 60), so vessels and fluid at the brain's rim. *Kept* (rule C): the holes hold nothing that the steps after it look for.

## The T2w image on the T1w (PIPE-114)

*Read in sMRIPrep 0.19.2 (`init_anat_fit_wf`, stage 7); no recorded run has a T2w image and surfaces.* The T2w's way to the T1w is made of `bbregister`'s, to FreeSurfer's space, and the head's, from there to the T1w: `merge_xfms` lists them in this order, and `ConcatenateXFMs` applies a list's transforms to a point of the target in the list's order.
It is the fault of PIPE-108 in a second place, as small as there when `recon-all` was given this very T1w.
