<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/bbregister.toml: edit that. -->
# bbregister (a volume registered to a subject by its white surface)

`lx.freesurfer.bbregister` (command line `larmorx freesurfer bbregister`) is FreeSurfer 8.2.0's `bbregister`. Registers a volume of a subject, such as a functional one, to the subject's anatomy by the boundary between white and gray matter.

A rigid transform (or one of up to 12 parameters) is searched for that makes the volume's intensities differ most, and in the
right direction, across the subject's white surface: brighter inside on a T1-weighted image, brighter outside on a T2-weighted or
functional one. It starts from a registration given to it, or one it makes first (`mri_coreg`'s without a choice), and runs two passes of
`mri_segreg`. The contrast must be said: `t1` or `t2`.

fMRIPrep registers every functional series with it, sMRIPrep a T2-weighted image.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-bbregister.md).

It has **a clean room** too (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/bbregister.md`](../../specs/bbregister.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-bbr.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The script's steps are functions here: no shell, no other program is started. The files, the log and every line are FreeSurfer's, on real
heads as fMRIPrep and sMRIPrep call it (`--init-coreg`, `--init-header`, a registration given; 6, 9 and 12 parameters); by default it differs only where
a defect of the script or of one of its programs is corrected. The files are the same for any number of threads. Without `n_threads`, `--threads` or
`FS_OMP_NUM_THREADS` it takes `OMP_NUM_THREADS`, which FreeSurfer's script sets to 1.

**Speed.** Whole runs on real heads, a first estimate on a busy machine: a functional reference image begun with `mri_coreg` 2.9 s on one thread, 1.5 on
four, 1.3 on eight (FreeSurfer's script on one thread: 87 s); begun with the scanner's coordinates or a registration given 2 s and less (40 and 33 s); a
T2-weighted image of 224 x 256 x 256 voxels 7.8, 3.2 and 2.1 s (153 s). FreeSurfer's script with `--threads 4`: 60 and 87 s, with 8: 55 and 77 s.
It holds 170 to 190 MiB (FreeSurfer: 600).

`--init-rr` begins with larmorx's own `mri_robust_register`. `--init-fsl` runs FreeSurfer's script `fslregister`, by larmorx's own FLIRT and BET and without an FSL
installation; the registration that `bbregister` ends with lies 0.06 mm and less from FreeSurfer's on real heads. With `reproduce` it is FreeSurfer's own copy of FLIRT, found on the
`PATH`, and every file and line is the same. `--feat` ends with `mni152reg`, FSL's standard brain registered in the same way. `--init-spm` says that larmorx has no program of SPM's.

## Python

`lx.freesurfer.bbregister(moving, subject=None, output=None, *, register_dat=None, fsl_matrix=False, t1=False, t2=False, abs=False, init_reg=None, s_from_reg=None, init_coreg=False, init_header=False, init_rr=False, init_best=None, init_best_header=False, init_best_rr=False, init_best_coreg=False, init_reg_out=None, intermediate=None, coreg_dof=None, coreg_ref_mask=None, fsvol=None, dof6=False, dof9=False, dof12=False, frame=None, mid_frame=False, template_out=False, fwhm=None, gm_proj_frac=None, gm_proj_abs=None, wm_proj_abs=None, proj_abs=None, surf=None, lh_only=False, rh_only=False, label=None, mask=None, epi_mask=None, no_cortex_label=False, voxel_shift_map=None, vsm_pedir=None, vsm_reg=None, vsm_mul=None, include_zero_voxels=None, target_volume=None, nearest=False, trilinear=False, slope1=None, slope2=None, offset2=None, brute1max=None, brute1delta=None, subsamp1=None, no_brute2=False, no_pass1=False, nsub=None, nmax=None, tol=None, tol1d=None, rand_init=None, no_save_cur_reg=False, initcost=False, rms=False, rms0=False, init_surf_cost=None, init_surf_cost_only=False, surf_cost=None, surf_con=None, resampled=False, cost_fail=None, tmp=None, keep_temporary=False, nolog=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

start = lx.freesurfer.mri_coreg("boldref.nii.gz", subject="sub-01", subjects_dir="derivatives/freesurfer", output="init.lta")
r = lx.freesurfer.bbregister("boldref.nii.gz", "sub-01", init_reg="init.lta", t2=True, dof6=True,
                             subjects_dir="derivatives/freesurfer")
r.output.matrix                                                        # 4 x 4, from boldref to the subject's T1
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `BbregisterResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `LinearTransform` or `Path` | The registration. |
| `fsl_matrix` | `str` or `Path` or `None` | The registration as FSL's matrix. |
| `template_out` | `Image` or `Path` or `None` | That frame. |
| `initcost` | `str` or `Path` or `None` | The cost of the registration it started with, as text. |
| `rms` | `str` or `Path` or `None` | How far the registration moves the surface from its start, in mm, as text. |
| `rms0` | `str` or `Path` or `None` | The same distance as the second pass measures it, from its own start, as text. |
| `resampled` | `Image` or `Path` or `None` | The moving volume on the subject's grid. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`bbregister [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `bbregister` | Python | Meaning |
|---|---|---|
| `--mov` | `moving` | The volume that is registered. |
| `--s`, `--subject` | `subject` | The subject, by the name of its folder; the registration given as `init_reg` names one too. |
| `--lta` | `output` | The registration. Without a name it comes back in memory. |
| `--reg` | `register_dat` | The registration as `register.dat` too; the command writes one beside `output` in any case. |
| `--fslmat` | `fsl_matrix` | The registration as FSL's matrix. `True`: in memory. |
| `--t1`, `--T1` | `t1=True` | The white matter is brighter than the cortex. |
| `--t2`, `--T2`, `--bold`, `--dti` | `t2=True` | The cortex is brighter than the white matter. |
| `--abs` | `abs=True` | The cortex is brighter; the second pass takes the size of the difference alone. |
| `--init-reg` | `init_reg` | The registration it starts from. |
| `--s-from-reg` | `s_from_reg` | Takes the subject from this registration. |
| `--init-coreg` | `init_coreg=True` | Starts with `mri_coreg` (it does when nothing is said). |
| `--init-header`, `--regheader`, `--reg-header` | `init_header=True` | Starts with the scanner coordinates of the two. |
| `--init-rr` | `init_rr=True` | Starts with `mri_robust_register`. |
| `--init-best`; `--no-init-best` | `init_best=True`; `False` | Tries the ways to start and goes on with the best. |
| `--init-best-header` | `init_best_header=True` | One of the ways `init_best` tries: the scanner coordinates. |
| `--init-best-rr` | `init_best_rr=True` | The same: `mri_robust_register`. |
| `--init-best-coreg` | `init_best_coreg=True` | The same: `mri_coreg`. |
| `--init-reg-out` | `init_reg_out` | A copy of the registration it started with. |
| `--int` | `intermediate` | A volume between the two, registered first: of the same place as the moving one, with more of the head. |
| `--coreg-dof` | `coreg_dof` | The parameters of the first registration by `mri_coreg` (6). |
| `--coreg-ref-mask`; `--no-coreg-ref-mask` | `coreg_ref_mask=True`; `False` | That registration looks at the brain alone (it does where the subject has `aparc+aseg.mgz`). |
| `--fsvol` | `fsvol` | The subject's volume that `init_rr` registers to (`brainmask`). |
| `--6` | `dof6=True` | Six parameters, a rigid transform (it is). |
| `--9` | `dof9=True` | Nine parameters: with three scales. |
| `--12` | `dof12=True` | Twelve parameters: with three shears too. |
| `--frame` | `frame` | The frame of the moving volume that is registered (0). |
| `--mid-frame` | `mid_frame=True` | The frame in the middle. |
| `--template-out` | `template_out` | That frame. `True`: in memory. |
| `--fwhm` | `fwhm` | That frame is smoothed first, by so many mm (the program `mri_fwhm` must be found). |
| `--gm-proj-frac` | `gm_proj_frac` | Reads the gray matter at this part of the thickness outside the white surface (0.5). |
| `--gm-proj-abs` | `gm_proj_abs` | Reads it at this distance in mm instead. |
| `--wm-proj-abs` | `wm_proj_abs` | Reads the white matter so many mm inside (2). |
| `--proj-abs` | `proj_abs` | The same distance for both. |
| `--surf` | `surf` | The name of the surface (`white`). |
| `--lh-only` | `lh_only=True` | The left hemisphere alone. |
| `--rh-only` | `rh_only=True` | The right hemisphere alone. |
| `--label` | `label` | Only the vertices of this label. |
| `--mask` | `mask` | The left and the right hemisphere's masks: the vertices that count. |
| `--epi-mask`; `--no-epi-mask` | `epi_mask=True`; `False` | Leaves out the regions where a functional image loses its signal. |
| `--no-cortex-label` | `no_cortex_label=True` | The vertices outside the cortex count too. |
| `--vsm` | `voxel_shift_map` | A voxel-shift map: the volume's distortion is corrected while it is read. |
| `--vsm-pedir` | `vsm_pedir` | The axis of that map: 1, 2 (it is) or 3, negative for the other direction. |
| `--vsm-reg` | `vsm_reg` | The registration of that map to the volume. |
| `--vsm-mul` | `vsm_mul` | The map times this number. |
| `--include-zero-voxels`; `--no-include-zero-voxels` | `include_zero_voxels=True`; `False` | Voxels of 0 count too. |
| `--target-volume` | `target_volume` | The volume the registration is to, instead of the subject's own. |
| `--nearest` | `nearest=True` | The nearest voxel's value. |
| `--trilinear`, `--trilin` | `trilinear=True` | Between the voxels (it is). |
| `--slope1` | `slope1` | How sharply the first pass takes the difference (0.5). |
| `--slope2` | `slope2` | The same for the second pass (0.5). |
| `--offset2` | `offset2` | The difference, in percent, that costs nothing in the second pass (0). |
| `--brute1max` | `brute1max` | The first pass tries shifts and rotations up to this, in mm and degrees (4). |
| `--brute1delta` | `brute1delta` | In steps of this (4). |
| `--subsamp1` | `subsamp1` | The first pass reads one vertex of so many (100). |
| `--no-brute2` | `no_brute2=True` | The second pass tries nothing around its start. |
| `--no-pass1` | `no_pass1=True` | No first pass. |
| `--nsub`, `--subsamp` | `nsub` | The second pass reads one vertex of so many (1). |
| `--nmax` | `nmax` | The second pass's rounds at most (36). |
| `--tol`, `--tolf` | `tol` | The second pass ends when the cost changes by less than this part of it (1e-8). |
| `--tol1d` | `tol1d` | The same for the search along one line (0.001). |
| `--rand-init` | `rand_init` | Starts from a random shift and rotation up to this. |
| `--no-save-cur-reg` | `no_save_cur_reg=True` | The second pass does not keep its registration on the way. |
| `--initcost` | `initcost` | The cost of the registration it started with, as text. `True`: in memory. |
| `--rms` | `rms` | How far the registration moves the surface from its start, in mm, as text. `True`: in memory. |
| `--rms0` | `rms0` | The same distance as the second pass measures it, from its own start, as text. `True`: in memory. |
| `--init-surf-cost` | `init_surf_cost` | The name's beginning of files that hold each vertex's cost at the start. |
| `--init-surf-cost-only` | `init_surf_cost_only=True` | Ends after those. |
| `--surf-cost` | `surf_cost` | The name's beginning of files that hold each vertex's cost at the end. |
| `--surf-con` | `surf_con` | The same for each vertex's contrast. |
| `--o` | `resampled` | The moving volume on the subject's grid. `True`: in memory. |
| `--cost-fail` | `cost_fail` | Ends as a failure when the final cost is above this. |
| `--tmp`, `--tmpdir` | `tmp` | The folder for what it writes on the way, which it keeps. |
| `--no-cleanup`, `--nocleanup` | `keep_temporary=True` | Keeps that folder. |
| `--nolog` | `nolog=True` | No log beside the registration. |
| `--sd` | `subjects_dir` | |
| `--threads`, `--nthreads` | `n_threads` | |
| `--init-fsl`, `--init-best-fsl`, `--fsl-dof`, `--fsl-bet-mov`, `--no-fsl-bet-mov`, `--fsl-swap-trans` | | Start with FLIRT, by larmorx's own FLIRT and BET: use the command line. |
| `--init-spm`, `--init-best-spm`, `--spm-nii` | | Start with a program of SPM's, which larmorx does not have. |
| `--feat` | | Names the inputs and outputs by FSL's folder: use the command line. |
| `--cleanup`, `--clean-up` | | What it does without a word. |
| `--debug` | | The shell's trace. |
| `-h`, `-u`, `-help`, `--help`, `-usage`, `--usage`, `-version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `bbregister`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1829**: recon-all's error file names another command than the one that failed: mri_watershed for the mri_em_register before it (-skullstrip), the command before for bbregister, mri_convert, mri_normalize and mri_mask on a second image (-T2pial, -FLAIRpial); corrected: the command that failed.
- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).
- **FS-1926**: mri_segreg --penalty-abs, --ignore-neg and --init-surf-cost-only take no value, but FreeSurfer leaves out the word after them (bbregister's --mask or --no-cortex-label, for instance); larmorx reads it by default when it is an option (rule A), noted; reproduce: FreeSurfer's reading.
- **FS-1931**: mri_segreg --interp with --brute or --brute_trans: after the search FreeSurfer goes on with the trilinear interpolation whatever was asked (bbregister's --nearest among them); larmorx keeps the one asked by default (rule A), noted; reproduce: the trilinear one.
- **FS-2054**: bbregister --no-include-zero-voxels includes them (the same setting as --include-zero-voxels); larmorx leaves them out by default (rule A), noted; reproduce: FreeSurfer's setting.
- **FS-2055**: bbregister --cost-fail with --init-best: FreeSurfer says 'MinCostFile: Undefined variable.' and never fails, whatever the cost; larmorx compares the cost of the registration kept by default (rule A), noted; reproduce: FreeSurfer's messages, status 0.
- **FS-2056**: bbregister --cost-fail with a threshold bc does not read (1e-3, +1): FreeSurfer prints bc's syntax error and never fails, whatever the cost; larmorx reads the number by default (rule A), noted; reproduce: FreeSurfer's end.
- **FS-2352**: bbregister --feat asks for FSL's first registration but leaves the default way on: FreeSurfer runs fslregister (which needs FSL) and then the default's program, whose registration replaces the other; larmorx leaves fslregister out in both modes, noted: the same registration, without fslregister's lines.
- **FS-2353**: bbregister --target-volume with --fslmat: FreeSurfer makes FSL's matrix for the subject's orig.mgz, not for the volume the registration is to (another matrix wherever the two grids differ, and an error where the subject has none); larmorx makes it for the volume given by default (rule A), noted; reproduce: FreeSurfer's matrix.
- **FS-2354**: tkregister2_cmdl --fslregout and --fsl (and bbregister --fslmat, after all its work) end with an error where FSLOUTPUTTYPE is not set, that is without FSL; larmorx takes FSL's own default, NIFTI_GZ, noted; reproduce: FreeSurfer's error, status 1.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
