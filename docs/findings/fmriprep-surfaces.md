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

## Smaller ones

- **PIPE-109**: niworkflows' `GenerateCifti` writes, into the CIFTI file and its JSON file, which surfaces the rows belong to under `CIFTI_STRUCTURE_LEFT_CORTEX` and `CIFTI_STRUCTURE_RIGHT_CORTEX`. The format's names, and those
  of the file's own rows, are `CIFTI_STRUCTURE_CORTEX_LEFT` and `..._RIGHT` (sMRIPrep's maps have them right). Rule A.
- **PIPE-110**: the `Sources` of the cortex mask's JSON file are absolute paths of the computer that ran the pipeline (`/out/sub-02/anat/...`), PIPE-94's cause (`_bids_relative` returns its input). Rule A: BIDS addresses.
- **The maps' `Density`** speaks of 91,282 grayordinates; the files of curvature, depth and thickness hold the 59,412 of the cortex. The text is fMRIPrep's; kept.
- **`desc-cortex_mask.label.gii` is no label file**: a metric of zeros and ones under a label file's name. Workbench and nibabel read it; kept, the name is fMRIPrep's (rule C).

## What TemplateFlow does not have

fMRIPrep goes from fsaverage's sphere to fsLR's by a pair of spheres of the HCP pipelines (`fs_L-to-fs_LR_fsaverage.L_LR.spherical_std.164k_fs_L.surf.gii` and the right one), which sMRIPrep brings with it. TemplateFlow
has the first sphere of the pair (`tpl-fsaverage_hemi-L_den-164k_desc-std_sphere`, the same points), fsLR's sphere and the cortex' vertices (`desc-nomedialwall_dparc`: the same as sMRIPrep's
`atlasroi`), and a pair that leads the other way (`tpl-fsLR_space-fsaverage_...`). *Measured* on the six recorded hemispheres: that pair is another registration; a vertex ends 2.1 to 2.3 mm from where the first puts it (on a
sphere of 100 mm; at most 9.7). So larmorprepx fetches the two files from the HCP pipelines' release 5.0.0 (their licence, of the BSD kind, allows it), checks their SHA-256 and keeps them in larmorx's data cache; with
`--templates FOLDER` it reads them from `FOLDER/atlases/`.
