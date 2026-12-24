<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_segreg.toml: edit that. -->
# mri_segreg (a volume registered to a subject by the white surface, from a start close by)

`lx.freesurfer.mri_segreg` (command line `larmorx freesurfer mri_segreg`) is FreeSurfer 8.2.0's `mri_segreg`. Registers a volume to a subject by its white surface: along it the image must change from white to gray matter.

The step of `bbregister` that does its work: it begins from a registration that is already close, and finds the shift and turn at which the image is brightest
on one side of the surface and darker on the other, vertex by vertex. `bbregister` finds the start itself, and is what fMRIPrep runs.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own. Without that package the function raises
`larmorx.ReplicaNotFoundError` and the command ends with status 127; both say how to install it. A clean room is to be written from
[`specs/mri_segreg.md`](../../specs/mri_segreg.md). How the replica was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-segreg.md).

## Python

`lx.freesurfer.mri_segreg(moving, output=None, *, init_reg=None, regheader=None, subject=None, contrast_t1=False, contrast_t2=False, dof=None, surf=None, lh_only=False, rh_only=False, label=None, no_cortex_label=False, mask=None, lh_mask=None, rh_mask=None, gm_proj_frac=None, gm_proj_abs=None, wm_proj_frac=None, wm_proj_abs=None, interp=None, exclude_zero_voxels=None, frame=None, mid_frame=False, abs=None, fwhm=None, vsm=None, vsm_pedir=None, vsm_scale=None, vsm_reg=None, target_volume=None, rot=None, trans=None, scale=None, shear=None, rot_rand=None, trans_rand=None, noise=None, seed=None, brute=None, brute_trans=None, subsamp_brute=None, preopt=None, preopt_dim=None, preopt_only=False, nsub=None, nmax=None, tol=None, tol1d=None, slope=None, offset=None, gm_gt_wm=None, wm_gt_gm=None, penalty_abs=False, ignore_neg=False, targ_con=None, resampled=False, summary=False, cur_reg=False, mincost=False, initcost=False, param=False, rms=False, relcost=False, cost_eval=False, preopt_file=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_segreg("sub-01_task-rest_boldref.nii.gz", init_reg="start.lta", contrast_t2=True,
                             subjects_dir="derivatives/freesurfer")
r.output.matrix                                  # from the volume's scanner coordinates to the anatomy's
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriSegregResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `LinearTransform` or `Path` | The registration. |
| `resampled` | `Image` or `Path` or `None` | The volume on the anatomical volume's grid. |
| `summary` | `str` or `Path` or `None` | What was done and found; beside the registration's file without a name. |
| `cur_reg` | `LinearTransform` or `Path` or `None` | The best registration so far, while it runs. |
| `mincost` | `str` or `Path` or `None` | The least cost, and the mean intensities and the contrast there. |
| `initcost` | `str` or `Path` or `None` | The same at the start. |
| `param` | `str` or `Path` or `None` | The parameters found. |
| `rms` | `str` or `Path` or `None` | How far the vertices moved (mm). |
| `relcost` | `str` or `Path` or `None` | The cost at the end by the costs around it. |
| `cost_eval` | `str` or `Path` or `None` | The cost at every step of the search. |
| `preopt_file` | `str` or `Path` or `None` | The costs of the first search. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_segreg [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_segreg` | Python | Meaning |
|---|---|---|
| `--mov` | `moving` | The volume. |
| `--out-reg` | `output` | The registration. Without a name it comes back in memory. |
| `--init-reg`, `--reg` | `init_reg` | The registration it begins from, a file that names the subject (`register.dat`, `.lta`). |
| `--regheader` | `regheader` | Begins from the scanner coordinates of the volume and of this subject instead. |
| `--s` | `subject` | The subject, instead of the one `init_reg` names. |
| `--T1` | `contrast_t1=True` | White matter is brighter than gray matter, as in a T1-weighted image. |
| `--T2`, `--bold` | `contrast_t2=True` | White matter is darker, as in a T2-weighted or a BOLD image (it is). |
| `--dof` | `dof` | What may change: 6 (shift and turn), 9 (sizes too), 12 (angles too), 3 (the shift alone). |
| `--surf` | `surf` | The surface, by its name in the subject's folder (`white`). |
| `--lh-only` | `lh_only=True` | The left hemisphere alone. |
| `--rh-only` | `rh_only=True` | The right hemisphere alone. |
| `--label` | `label` | Only the vertices of this label count. |
| `--no-cortex-label` | `no_cortex_label=True` | The vertices outside the cortex count too. |
| `--mask`; `--no-mask` | `mask=True`; `False` | Leaves the regions out where the image is distorted most. |
| `--lh-mask` | `lh_mask` | Leaves the left hemisphere's vertices out where this is 0. |
| `--rh-mask` | `rh_mask` | Leaves the right hemisphere's vertices out where this is 0. |
| `--gm-proj-frac` | `gm_proj_frac` | Where the gray matter is read: a part of the cortex's thickness outwards (0.5). |
| `--gm-proj-abs` | `gm_proj_abs` | Or so many mm outwards. |
| `--wm-proj-frac` | `wm_proj_frac` | Where the white matter is read: a part of the thickness inwards. |
| `--wm-proj-abs` | `wm_proj_abs` | Or so many mm inwards (2). |
| `--interp` | `interp` | How the volume is read between its voxels: `trilinear`, `nearest`, `cubic` or `sinc`. |
| `--exclude-zero-voxels`; `--include-zero-voxels` | `exclude_zero_voxels=True`; `False` | Vertices where the volume is 0, or ends, do not count (they do not). |
| `--frame` | `frame` | The frame of a volume of several (0). |
| `--mid-frame` | `mid_frame=True` | The frame in the middle. |
| `--abs`; `--no-abs` | `abs=True`; `False` | The volume's values without their sign. |
| `--fwhm` | `fwhm` | Smooths the volume first (mm). |
| `--vsm` | `vsm` | A map of the shifts that a distorted image needs, in voxels. |
| `--vsm-pedir` | `vsm_pedir` | Their axis: 1, 2 or 3, or below 0 for the other direction. |
| `--vsm-scale` | `vsm_scale` | Multiplies them. |
| `--vsm-reg` | `vsm_reg` | The registration of the map to the volume. |
| `--target-volume` | `target_volume` | The anatomical volume, instead of the subject's `orig.mgz`. |
| `--rot` | `rot` | Turns the start by three angles first (degrees). |
| `--trans` | `trans` | Moves it first (mm). |
| `--scale` | `scale` | Changes its sizes first. |
| `--shear` | `shear` | Changes its angles first. |
| `--rot-rand` | `rot_rand` | Turns it by chance, up to so many degrees. |
| `--trans-rand` | `trans_rand` | Moves it by chance, up to so many mm. |
| `--noise` | `noise` | Adds noise of this standard deviation to the volume. |
| `--seed` | `seed` | The seed of these random numbers. |
| `--brute` | `brute` | Tries every shift and turn in a grid first: from, to and step (mm and degrees). |
| `--brute_trans` | `brute_trans` | Another grid for the shifts. |
| `--subsamp-brute` | `subsamp_brute` | Every so many vertices count in that search (100). |
| `--1dpreopt` | `preopt` | Tries one of the parameters alone first: from, to and step. |
| `--preopt-dim` | `preopt_dim` | Which one, from 0 to 5 (2). |
| `--preopt-only` | `preopt_only=True` | Ends after that search. |
| `--nsub`, `--subsamp`, `--skip` | `nsub` | Every so many vertices count (1). |
| `--nmax` | `nmax` | The most rounds of the search (36). |
| `--tol` | `tol` | How small a gain ends it (1e-8). |
| `--tol1d` | `tol1d` | The same along one direction (1e-8). |
| `--slope` | `slope` | How fast the cost of a vertex rises with a wrong contrast (0.5). |
| `--c0`, `--offset` | `offset` | The contrast at which it rises, in percent (0). |
| `--gm-gt-wm` | `gm_gt_wm` | Gray matter is brighter, and this slope. |
| `--wm-gt-gm` | `wm_gt_gm` | White matter is brighter, and this slope. |
| `--penalty-abs` | `penalty_abs=True` | Another cost: the contrast's size, whatever its sign. |
| `--ignore-neg` | `ignore_neg=True` | Another: vertices with the wrong sign do not count. |
| `--targ-con` | `targ_con` | The contrast each vertex should have, left and right. |
| `--o` | `resampled` | The volume on the anatomical volume's grid. `True`: in memory. |
| `--sum` | `summary` | What was done and found; beside the registration's file without a name. `True`: in memory. |
| `--cur-reg` | `cur_reg` | The best registration so far, while it runs. `True`: in memory. |
| `--mincost` | `mincost` | The least cost, and the mean intensities and the contrast there. `True`: in memory. |
| `--initcost` | `initcost` | The same at the start. `True`: in memory. |
| `--param` | `param` | The parameters found. `True`: in memory. |
| `--rms` | `rms` | How far the vertices moved (mm). `True`: in memory. |
| `--relcost` | `relcost` | The cost at the end by the costs around it. `True`: in memory. |
| `--cost-eval` | `cost_eval` | The cost at every step of the search. `True`: in memory. |
| `--preopt-file` | `preopt_file` | The costs of the first search. `True`: in memory. |
| `--sd` | `subjects_dir` | |
| `--surf-cost`, `--surf-con`, `--init-surf-cost`, `--init-surf-cost-only`, `--surf-cost-diff` | | The first parts of names for one map a hemisphere: use the command line. |
| `--cf`, `--profile`, `--debug` | | For looking at its work. |
| `--tx-mmd`, `--az-mmd`, `--n1dmin`, `--cost` | | Read, and without an effect on anything, like the four of the first kind between the two. |
| `--tril`, `--neare` | `interp` | |
| `--9` | `dof=9` | |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto` or `replica`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_segreg`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1925**: mri_segreg --seed with --rot-rand, --trans-rand or --noise: FreeSurfer has taken its random numbers' seed from the clock before it reads --seed, which changes only what it prints; larmorx uses it by default (rule A), noted; reproduce: the clock's seed.
- **FS-1926**: mri_segreg --penalty-abs, --ignore-neg and --init-surf-cost-only take no value, but FreeSurfer leaves out the word after them (bbregister's --mask or --no-cortex-label, for instance); larmorx reads it by default when it is an option (rule A), noted; reproduce: FreeSurfer's reading.
- **FS-1927**: mri_segreg --version or --all-info among other options: FreeSurfer prints the version and then reads the last word of the command line once more; larmorx goes on with the words given by default (rule A), noted; reproduce: FreeSurfer's reading.
- **FS-1928**: mri_segreg --sd: FreeSurfer looks for the cortex labels in the environment's SUBJECTS_DIR, not in the folder given (it warns and goes on without them, or takes another subject's); larmorx takes the folder given by default (rule A), noted; reproduce: FreeSurfer's folder.
- **FS-1929**: mri_segreg crashes when a text file it writes (the summary, --mincost, --param, --rms, --initcost, --relcost, --cost-eval, --preopt-file, --cf) cannot be opened; larmorx ends with an error, noted (reproduce: the crash's exit status, 139).
- **FS-1930**: mri_segreg ends with status 0 when its registration or a volume could not be written; larmorx ends with an error by default (rule B), noted; reproduce: status 0.
- **FS-1931**: mri_segreg --interp with --brute or --brute_trans: after the search FreeSurfer goes on with the trilinear interpolation whatever was asked (bbregister's --nearest among them); larmorx keeps the one asked by default (rule A), noted; reproduce: the trilinear one.
- **FS-1932**: mri_segreg --lh-only: FreeSurfer reports 0 for the standard deviation of the surfaces' displacement; larmorx computes it by default (rule A), noted; reproduce: 0.
- **FS-1933**: mri_segreg --surf-cost-diff: without --surf-cost FreeSurfer writes 0 at every vertex, without --init-surf-cost it crashes; larmorx writes the difference in the first case and ends with an error in the second by default, noted; reproduce: FreeSurfer's zeros, the crash's exit status.
- **FS-1934**: mri_segreg --surf-cost with --init-surf-cost and a subsampling (--nsub): FreeSurfer leaves the initial cost at the vertices it does not evaluate among the final ones; larmorx writes 0 there by default (rule A), noted; reproduce: FreeSurfer's values.
- **FS-1935**: mri_segreg --mask: FreeSurfer looks for the right hemisphere's regions in the left annotation's colour table and crashes when the left hemisphere has none (--rh-only, --lh-mask); larmorx takes the right annotation's own by default (rule A), noted; reproduce: the left's, the crash's exit status.
- **FS-1936**: mri_segreg with a mask or a contrast volume of fewer values than the surface has vertices: FreeSurfer reads past its end; larmorx ends with an error by default, noted (reproduce: 0 for the values missing).
- **FS-1937**: mri_segreg --targ-con with a volume that cannot be read: FreeSurfer goes on without it for that hemisphere; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's result.
- **FS-1938**: mri_segreg --dof other than 3, 6, 9 and 12: FreeSurfer gives the parameters left of a group of three (three rotations, three scales, three shears) what its memory held; larmorx keeps their starting values, noted; below 0 or above 12 it ends with an error by default.
- **FS-1939**: mri_segreg --frame with a frame the volume does not have: FreeSurfer crashes; larmorx ends with an error, noted (reproduce: the crash's exit status, 139).
- **FS-2050**: mri_segreg never ends with --nsub 0, a search with a step of 0 or --brute_trans without --brute (it turns by 0 degrees in steps of 0), and crashes with a negative --nsub; larmorx ends with an error, and searches the translations alone for --brute_trans, by default, noted.
- **FS-2051**: mri_segreg when no vertex of the surfaces has a value in the volume (zeros, surfaces outside it): FreeSurfer writes the registration it began with and ends with status 0; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's result.
- **FS-2052**: mri_segreg --preopt-dim with a parameter the registration does not have: FreeSurfer searches nothing, or writes outside its table; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's search.
- **FS-2053**: mri_segreg --label or --surf as the last word, without its value: FreeSurfer crashes, or looks for the surface (null); larmorx says what is missing by default, noted; reproduce: FreeSurfer's end.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
