<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_segreg.toml: edit that. -->
# mri_segreg (a volume registered by the contrast across the white surface)

`lx.freesurfer.mri_segreg` (command line `larmorx freesurfer mri_segreg`) is FreeSurfer 8.2.0's `mri_segreg`. Moves a volume of a subject, such as a functional one, until its intensities differ most evenly across the border of the subject's white matter.

At each vertex of the white surfaces it reads the volume a little inside the white matter and a little out in the cortex. The contrast between
the two, in percent, costs little when it has the expected sign and is strong; the mean cost of all vertices is made as small as it gets by
Powell's method, from a registration near the right one (Greve and Fischl, NeuroImage 2009). A search over shifts and turns can come before.

`bbregister` runs it twice, first coarsely with a hundredth of the vertices, then with all; fMRIPrep reaches it through `bbregister` for every
functional series, sMRIPrep for a T2-weighted image.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-segreg.md).

It has **a clean room** too (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_segreg.md`](../../specs/mri_segreg.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-segreg.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files and lines are FreeSurfer's: every number of `bbregister`'s two calls on five real heads (four functional images, a T2-weighted
one), and of every option; by default it differs only where a defect below is corrected. The files are the same for any number of threads.

**Speed.** FreeSurfer reads the volume at two points of every vertex some 500 times, one point after another. Here sixteen vertices go side
by side from the registration to the cost; their costs are added in FreeSurfer's order, because the last bits of the sum steer the search.
`bbregister`'s second call on a functional image, a first estimate on a busy machine, whole program: 2.4 to 2.8 s on one thread, 1.3 to
1.8 on four, 1.1 to 1.7 on eight (FreeSurfer, which has one thread: 23 to 32 s); on a T2-weighted image of 224 x 256 x 256 voxels 15,
4.8 and 3.5 s (FreeSurfer: 59). It holds 40 to 200 MiB (FreeSurfer: 600 to 800).

## Python

`lx.freesurfer.mri_segreg(moving, output=None, *, init_reg=None, regheader=None, subject=None, summary=False, cur_reg=None, target_volume=None, resampled=False, rotate=None, translate=None, scale=None, shear=None, rot_rand=None, trans_rand=None, noise=None, seed=None, frame=None, mid_frame=False, abs=None, fwhm=None, surf=None, lh_only=False, rh_only=False, gm_proj_frac=None, gm_proj_abs=None, wm_proj_frac=None, wm_proj_abs=None, no_cortex_label=False, mask=None, lh_mask=None, rh_mask=None, label=None, interp=None, include_zero_voxels=None, voxel_shift_map=None, vsm_pedir=None, vsm_scale=None, vsm_reg=None, t1=False, t2=False, wm_gt_gm=None, gm_gt_wm=None, slope=None, offset=None, penalty_abs=False, ignore_neg=False, target_contrasts=None, dof=None, nsub=None, nmax=None, tol=None, tol1d=None, search_one=None, search_one_of=None, brute=None, brute_trans=None, subsamp_brute=None, search_costs=False, search_only=False, mincost=False, initcost=False, parameters=False, rms=False, relcost=False, evaluations=False, surf_cost=None, surf_con=None, init_surf_cost=None, init_surf_cost_only=False, surf_cost_diff=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_segreg("boldref.nii.gz", init_reg="init.lta", brute=(-0.1, 0.1, 0.1), subjects_dir="derivatives/freesurfer")
r.output.matrix                                                        # 4 x 4, from boldref to the subject's T1
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriSegregResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `LinearTransform` or `Path` | The registration. |
| `summary` | `str` or `Path` or `None` | The summary, which the command writes beside the registration (`<registration>.sum`). |
| `resampled` | `Image` or `Path` or `None` | The moving volume on the grid of the subject's. |
| `search_costs` | `str` or `Path` or `None` | The costs of these searches. |
| `mincost` | `str` or `Path` or `None` | The final cost and the three mean values, as text. |
| `initcost` | `str` or `Path` or `None` | The same at the start. |
| `parameters` | `str` or `Path` or `None` | The parameters found, as text. |
| `rms` | `str` or `Path` or `None` | How far the registration moved the surface, in mm, with the costs and parameters, as text. |
| `relcost` | `str` or `Path` or `None` | The cost at the start over the mean cost around it; it ends there. |
| `evaluations` | `str` or `Path` or `None` | Every evaluation of the cost, a line each. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_segreg [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_segreg` | Python | Meaning |
|---|---|---|
| `--mov` | `moving` | The volume that is registered. |
| `--out-reg` | `output` | The registration. Without a name it comes back in memory. |
| `--init-reg`, `--reg` | `init_reg` | The registration it starts from; it names the subject. |
| `--regheader` | `regheader` | Starts from the scanner coordinates of the two instead; the subject, by the name of its folder. |
| `--s` | `subject` | The subject, where the registration given does not name the right one. |
| `--sum` | `summary` | The summary, which the command writes beside the registration (`<registration>.sum`). `True`: in memory. |
| `--cur-reg` | `cur_reg` | The best registration so far, written each time there is a better one. |
| `--target-volume` | `target_volume` | The volume the registration is to, instead of the subject's `mri/orig.mgz`. |
| `--o` | `resampled` | The moving volume on the grid of the subject's. `True`: in memory. |
| `--rot` | `rotate` | Turns the start by so many degrees about x, y and z. |
| `--trans` | `translate` | Shifts the start by so many mm. |
| `--scale` | `scale` | Scales the start. |
| `--shear` | `shear` | Shears the start (xy, xz, yz). |
| `--rot-rand` | `rot_rand` | Turns the start at random, by up to so many degrees about each axis. |
| `--trans-rand` | `trans_rand` | Shifts the start at random, by up to so many mm along each axis. |
| `--noise` | `noise` | Adds Gaussian noise of this standard deviation to the volume. |
| `--seed` | `seed` | The seed of the random numbers. |
| `--frame` | `frame` | The frame of the moving volume that is registered (0). |
| `--mid-frame` | `mid_frame=True` | The frame in the middle. |
| `--abs`; `--no-abs` | `abs=True`; `False` | The absolute values of the volume. |
| `--fwhm` | `fwhm` | Smooths the volume first, by so many mm. |
| `--surf` | `surf` | The name of the surface (`white`). |
| `--lh-only` | `lh_only=True` | The left hemisphere alone. |
| `--rh-only` | `rh_only=True` | The right hemisphere alone. |
| `--gm-proj-frac` | `gm_proj_frac` | Reads the gray matter at this part of the thickness outside the surface (0.5). |
| `--gm-proj-abs` | `gm_proj_abs` | Reads it at this distance in mm instead. |
| `--wm-proj-frac` | `wm_proj_frac` | Reads the white matter at this part of the thickness inside the surface. |
| `--wm-proj-abs` | `wm_proj_abs` | Reads it so many mm inside (2). |
| `--no-cortex-label` | `no_cortex_label=True` | The vertices outside the cortex count too. |
| `--mask`; `--no-mask` | `mask=True`; `False` | Leaves out the regions where a functional image is distorted, by the subject's parcellation. |
| `--lh-mask` | `lh_mask` | The left hemisphere's mask: the vertices that count, 0.5 or more. |
| `--rh-mask` | `rh_mask` | The right hemisphere's. |
| `--label` | `label` | Only the vertices of this label, in both hemispheres. |
| `--interp` | `interp` | How the volume is read: `trilinear` (it is), `nearest`, `cubic` or `sinc`. |
| `--include-zero-voxels`; `--exclude-zero-voxels` | `include_zero_voxels=True`; `False` | Vertices where the volume is exactly 0 count too. |
| `--vsm` | `voxel_shift_map` | A voxel-shift map: the volume's distortion is corrected while it is read. |
| `--vsm-pedir` | `vsm_pedir` | The axis of that map: 1, 2 (it is) or 3, negative for the other direction. |
| `--vsm-scale` | `vsm_scale` | The map times this number. |
| `--vsm-reg` | `vsm_reg` | The registration of that map to the volume. |
| `--T1` | `t1=True` | The white matter is brighter than the cortex. |
| `--T2`, `--bold` | `t2=True` | The cortex is brighter than the white matter (it is). |
| `--wm-gt-gm` | `wm_gt_gm` | The white matter is brighter, with this slope of the cost. |
| `--gm-gt-wm` | `gm_gt_wm` | The cortex is brighter, with this slope of the cost. |
| `--slope` | `slope` | How sharply the cost takes a contrast (0.5). |
| `--c0`, `--offset` | `offset` | The contrast, in percent, in the middle of the cost (0). |
| `--penalty-abs` | `penalty_abs=True` | The cost takes the size of the contrast alone. |
| `--ignore-neg` | `ignore_neg=True` | A contrast below 0 costs the same whatever its size. |
| `--targ-con` | `target_contrasts` | Contrasts to come near to instead, one a vertex: the left hemisphere's and the right's. |
| `--dof` | `dof` | The parameters: 6, or 3 (shifts), 9 (with scales), 12 (with shears too). |
| `--nsub`, `--subsamp`, `--skip` | `nsub` | Reads one vertex of so many (1). |
| `--nmax` | `nmax` | The rounds of Powell's method at most (36). |
| `--tol` | `tol` | It ends when a round changes the cost by less than this part of it (1e-8). |
| `--tol1d` | `tol1d` | The same for the search along one line (1e-8). |
| `--1dpreopt` | `search_one` | Searches one parameter first: from, to, step. |
| `--preopt-dim` | `search_one_of` | Which one: 0 to 2 a shift, 3 to 5 a turn (2). |
| `--brute` | `brute` | Searches the shifts and turns together first, each from, to, step (mm and degrees). |
| `--brute_trans` | `brute_trans` | Another range for the shifts of that search. |
| `--subsamp-brute` | `subsamp_brute` | That search reads one vertex of so many (100). |
| `--preopt-file` | `search_costs` | The costs of these searches. `True`: in memory. |
| `--preopt-only` | `search_only=True` | Ends after them. |
| `--mincost` | `mincost` | The final cost and the three mean values, as text. `True`: in memory. |
| `--initcost` | `initcost` | The same at the start. `True`: in memory. |
| `--param` | `parameters` | The parameters found, as text. `True`: in memory. |
| `--rms` | `rms` | How far the registration moved the surface, in mm, with the costs and parameters, as text. `True`: in memory. |
| `--relcost` | `relcost` | The cost at the start over the mean cost around it; it ends there. `True`: in memory. |
| `--cost-eval` | `evaluations` | Every evaluation of the cost, a line each. `True`: in memory. |
| `--surf-cost` | `surf_cost` | The name's beginning of files that hold each vertex's cost at the end. |
| `--surf-con` | `surf_con` | The same for each vertex's contrast. |
| `--init-surf-cost` | `init_surf_cost` | The same for each vertex's cost at the start. |
| `--init-surf-cost-only` | `init_surf_cost_only=True` | Ends after those. |
| `--surf-cost-diff` | `surf_cost_diff` | The same for the difference of the two costs. |
| `--sd` | `subjects_dir` | |
| `--cf` | | Writes the cost's curve instead of a registration: use the command line. |
| `--profile` | | Times a hundred evaluations instead of a registration: use the command line. |
| `--tx-mmd`, `--az-mmd`, `--n1dmin`, `--cost` | | Read, with the four between the first two, and without an effect on anything. |
| `--tril`, `--neare` | `interp` | |
| `--9` | `dof=9` | |
| `--debug` | | Each option printed as it is read. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_segreg`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2024**: mri_segreg --out-reg with an .lta: FreeSurfer writes the anatomical volume as the transform's source and the registered volume as its destination, the wrong way round for a registration of tkregister's type, so a program that reads the file mirrors the image; larmorx writes them the right way round by default (rule A), noted; reproduce: FreeSurfer's order.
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
- **FS-2024**: mri_segreg --out-reg with an .lta: FreeSurfer writes the anatomical volume as the transform's source and the registered volume as its destination, the wrong way round for a registration of tkregister's type, so a program that reads the file mirrors the image; larmorx writes them the right way round by default (rule A), noted; reproduce: FreeSurfer's order.
- **FS-2350**: mri_segreg --label with a vertex the surface does not have (a label of one hemisphere, which FreeSurfer applies to both): FreeSurfer writes past its memory and goes on, or crashes; larmorx leaves such a vertex out in both modes, noted.
- **FS-2351**: mri_segreg --mask with an annotation that has no colour table (a file cut short): FreeSurfer crashes; larmorx ends with an error by default (rule B), noted (reproduce: the crash's exit status, 139).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
