<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_robust_register.toml: edit that. -->
# mri_robust_register (two volumes of a head registered, what differs left out)

`lx.freesurfer.mri_robust_register` (command line `larmorx freesurfer mri_robust_register`) is FreeSurfer 8.2.0's `mri_robust_register`. Registers two volumes of a head, and gives no weight to the regions where they differ, such as a jaw that moved or a lesion that grew.

The differences of intensity are summed so that large ones count little (Tukey's biweight), and both volumes are moved to a place half way
between them, so that neither is favoured. How large a difference must be to count little is found by the program (`satit`) or given
(`sat`): one of the two is needed with the robust cost. The other costs, mutual information among them, are for volumes of different contrasts.

recon-all's longitudinal stream registers the time points of a subject with it, fMRIPrep T1- and T2-weighted images.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-robust-register.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_robust_register.md`](../../specs/mri_robust_register.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-robust-register.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its transform, every line of its report and every image are FreeSurfer's, bit for bit, with `reproduce` and by default; by default it differs only
where a defect below is corrected. FreeSurfer's program is taken with the correctly rounded complex square root that larmorx uses. The result is
the same for any number of threads.

**Speed.** First estimates on a very busy machine (a load of 65), whole program, each program on the same number of threads: a head's `T1.mgz` onto its
scan 34 s on one thread and 22 on four (FreeSurfer 97 and 102). It takes 0.7 GB where FreeSurfer takes 1.4 (two heads of 256 voxels a side, the finest level).

It needs nothing of a FreeSurfer installation.

## Python

`lx.freesurfer.mri_robust_register(moving, reference, output=None, *, satit=False, sat=None, wlimit=None, affine=False, isoscale=False, transonly=False, iscale=False, iscaleonly=False, cost=None, ixform=None, initorient=False, initscaling=False, noinit=False, nosym=False, maxit=None, highit=None, epsit=None, nomulti=False, maxsize=None, minsize=None, subsample=None, powelltol=None, maskmov=None, maskdst=None, whitebgmov=False, whitebgdst=False, uchar=False, floattype=False, doubleprec=False, sobel=False, entradius=None, entball=False, entcorrection=False, iscalein=None, iscaleout=None, vox2vox=False, mapmov=False, mapmovhdr=False, weights=False, oneminusw=False, halfmov=False, halfdst=False, halfweights=False, halfmovlta=False, halfdstlta=False, entmov=False, entdst=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_robust_register("visit2_T1w.nii.gz", "visit1_T1w.nii.gz", satit=True, weights=True)
r.output.matrix                                                        # 4 x 4, from visit 2 to visit 1
r.weights.data                                                         # what differed
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriRobustRegisterResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `LinearTransform` or `Path` | The transform. |
| `mapmov` | `Image` or `Path` or `None` | The moving volume on the reference's grid. |
| `mapmovhdr` | `Image` or `Path` or `None` | The moving volume with its voxels as they were and the transform in its header. |
| `weights` | `Image` or `Path` or `None` | How little each voxel counted, from 0 to 1, on the reference's grid. |
| `halfmov` | `Image` or `Path` or `None` | The moving volume half way. |
| `halfdst` | `Image` or `Path` or `None` | The reference half way. |
| `halfweights` | `Image` or `Path` or `None` | The weights half way. |
| `halfmovlta` | `LinearTransform` or `Path` or `None` | The moving volume's transform to that place. |
| `halfdstlta` | `LinearTransform` or `Path` or `None` | The reference's. |
| `entmov` | `Image` or `Path` or `None` | The moving volume's entropy. |
| `entdst` | `Image` or `Path` or `None` | The reference's entropy. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_robust_register [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_robust_register` | Python | Meaning |
|---|---|---|
| `--mov`, `-m` | `moving` | The volume that moves. |
| `--dst`, `-d` | `reference` | The volume it is registered to. |
| `--lta` | `output` | The transform. Without a name it comes back in memory. |
| `--satit` | `satit=True` | Finds how large a difference may be before it counts little. |
| `--sat` | `sat` | That size instead: smaller leaves more out (4.685 is Tukey's own). |
| `--wlimit` | `wlimit` | The part of the weights that `satit` lets be left out (0.16). |
| `--affine`, `-a` | `affine=True` | Twelve parameters instead of a rigid transform's six. |
| `--isoscale` | `isoscale=True` | A rigid transform and one scale. |
| `--transonly` | `transonly=True` | Translations alone. |
| `--iscale`, `-i` | `iscale=True` | The intensities of the two may differ by a factor, which is found too. |
| `--iscaleonly` | `iscaleonly=True` | That factor alone, and no transform. |
| `--cost` | `cost` | What makes two volumes alike: `ROB` (it is), `ROBENT` (the same on images of the entropy around each voxel), or `MI`, `NMI`, `ECC`, `SCR` (from the joint histogram), `NCC`, `LNCC`, `LS`, `SAD`, `TB`, `SB`. |
| `--ixform`, `--transform` | `ixform` | The transform it starts from. |
| `--initorient` | `initorient=True` | Starts with the two heads' orientations from their moments. |
| `--initscaling` | `initscaling=True` | Starts with a scale from the volumes' sizes. |
| `--noinit` | `noinit=True` | Starts with the scanner coordinates of the two. |
| `--nosym` | `nosym=True` | Moves the one volume to the other, not both half way. |
| `--maxit` | `maxit` | The rounds on each resolution at most (5). |
| `--highit` | `highit` | The rounds on the highest resolution at most. |
| `--epsit` | `epsit` | Ends when the transform changes by less than this (0.01). |
| `--nomulti` | `nomulti=True` | The highest resolution alone. |
| `--maxsize` | `maxsize` | Leaves out resolutions with more voxels a side than this. |
| `--minsize` | `minsize` | Leaves out those with fewer. |
| `--subsample` | `subsample` | Reads a part of the voxels where every side has more than this. |
| `--powelltol` | `powelltol` | The end of the search with the other costs (1e-5). |
| `--maskmov` | `maskmov` | Only voxels of the moving volume where this one is not 0. |
| `--maskdst` | `maskdst` | The same for the reference. |
| `--whitebgmov` | `whitebgmov=True` | The moving volume's background is white. |
| `--whitebgdst` | `whitebgdst=True` | The reference's is. |
| `--uchar` | `uchar=True` | First makes both volumes of one byte a voxel. |
| `--floattype` | `floattype=True` | Works in 32-bit numbers whatever the volumes' types. |
| `--doubleprec` | `doubleprec=True` | Works in 64-bit numbers. |
| `--sobel` | `sobel=True` | Registers the volumes' edges. |
| `--entradius`, `--radius` | `entradius` | The radius of the neighbourhood whose entropy is taken with `ROBENT`. |
| `--entball` | `entball=True` | A ball instead of a box for that. |
| `--entcorrection` | `entcorrection=True` | Another way to count that entropy. |
| `--iscalein` | `iscalein` | The factor of intensity it starts from. |
| `--iscaleout` | `iscaleout` | The factor that was found, written to this file. |
| `--vox2vox` | `vox2vox=True` | The file's matrix is between voxels; the same transform. |
| `--mapmov`, `--warp` | `mapmov` | The moving volume on the reference's grid. `True`: in memory. |
| `--mapmovhdr` | `mapmovhdr` | The moving volume with its voxels as they were and the transform in its header. `True`: in memory. |
| `--weights` | `weights` | How little each voxel counted, from 0 to 1, on the reference's grid. `True`: in memory. |
| `--oneminusw` | `oneminusw=True` | How much instead. |
| `--halfmov` | `halfmov` | The moving volume half way. `True`: in memory. |
| `--halfdst` | `halfdst` | The reference half way. `True`: in memory. |
| `--halfweights` | `halfweights` | The weights half way. `True`: in memory. |
| `--halfmovlta` | `halfmovlta` | The moving volume's transform to that place. `True`: in memory. |
| `--halfdstlta` | `halfdstlta` | The reference's. `True`: in memory. |
| `--entmov` | `entmov` | The moving volume's entropy. `True`: in memory. |
| `--entdst` | `entdst` | The reference's entropy. `True`: in memory. |
| `--leastsquares`, `--satest`, `--conform` | | Read, and without an effect on the result. |
| `--test` | | The library's own tests. |
| `--debug`, `--verbose` | | What the program says and writes while it runs. |
| `--help`, `-h` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_robust_register`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1062**: mri_robust_register and mri_robust_template with --subsample estimate a step's rotation, scale and shear as if every voxel's place were halved; by default each voxel's own place in the image (on nine pairs of heads nearer to the registration without subsampling every time: 0.0003 to 0.26 degrees from it instead of 0.0019 to 0.42).
- **FS-1070**: mri_robust_register given an option that takes an argument as its last argument crashes: it aborts (an uncaught std::logic_error, status 134) for a name and dies of a segmentation fault for a number; by default an error naming the option, status 1.
- **FS-1071**: mri_robust_register given an --lta name of 1,024 bytes or more aborts (*** buffer overflow detected ***, status 134) after printing its results, without writing the transform; by default the name is used.
- **FS-1072**: mri_robust_register given a non-linear initial transform (--ixform of a morph) reads the morph as a linear transform array: memory it does not own; an error in both modes.
- **FS-1074**: mri_robust_register's entropy images (--cost ROBENT) with an --entradius below 0 abort (an uncaught std::bad_array_new_length, status 134) for a 3-D image and give an image of zeros for a 2-D one; a radius whose box of weights holds 2^31 or more entries aborts or writes past its weights; by default an error, status 1.
- **FS-1075**: mri_robust_register's half-way outputs (--halfmov, --halfdst, --halfmovlta, --halfdstlta, --halfweights) after a registration with a cost other than ROB and ROBENT take the half-way space's geometry from memory the program has already released: the half-way transforms' target geometry and the half-way images' grids are memory contents (garbage sizes, voxel sizes and directions, which may change from run to run; a size that cannot be allocated, status 1, or that exhausts the memory); larmorx uses the registration's target (the destination as the registration resampled it, at the last resolution it registered), in both modes.
- **FS-1076**: mri_robust_register's test mode (--test) on an image of 16 to 31 voxels along its smallest axis reads past the end of its one-level image pyramid (it takes the level it dropped, smaller than 16 voxels); by default an error, status 1.
- **FS-1077**: mri_robust_register's test mode (--test) on an image that does not read prints that it was read successfully, then dies of a segmentation fault; an error in both modes.
- **FS-1078**: mri_robust_register's test modes 5 and 6 (--test 5, --test 6) write their pattern of integers as bytes into an image of floating-point numbers, so the bytes of the first voxels of each row change instead of the pattern's voxels; by default the pattern's values are written as voxel values.
- **FS-1079**: mri_robust_register --debug with a half-way image (--halfmov, --halfdst) after a registration with a cost other than ROB and ROBENT writes the image, then dies of a segmentation fault where it would print the image's means over the registration's weights (that registration has no weights); by default the means are not printed.
- **FS-1336**: mri_robust_register's Powell registration (every --cost but ROB and ROBENT) adds its cost's partial sums from OpenMP's threads in the order the threads finish: with more than one thread its printed costs, and at times its transform, change from run to run; larmorx gives the one-thread result for any thread count, in both modes, noted.
- **FS-2082**: make_upright does not notice when mri_convert or mri_robust_register fails: it prints 'make_upright done' and ends with status 0, so recon-all -base goes on without the transform; corrected: the failed program's status.
- **FS-1842**: mri_robust_register --satit with a --wlimit below 0 looks for a saturation that leaves out less than nothing of the images, doubling it without end; an error in both modes.
- **FS-1843**: mri_robust_register --whitebgmov and --whitebgdst have no effect: the images go on in black outside their field of view all the same, in the registration and in every resampled output; by default they go on in white.
- **FS-1846**: mri_robust_register and mri_robust_template --iscaleonly on images whose grids differ compare them voxel by voxel, not where they lie, and lose the transform between them; by default they are compared where they lie, and the transform stays.
- **FS-1847**: mri_robust_register --cost NCC and --cost LNCC with --nosym on two images of different extents take the moving image on a grid of its own size and read it by the reference's voxel places: voxels of other rows, and memory past its end; by default both images are taken at the same places.
- **FS-1848**: mri_robust_register and mri_robust_template with an intensity scale on images of 32-bit integers do not scale them (MRIvalScale: unsupported type 1): the factor that is found is wrong, and with --iscaleonly the images compared are zeros; by default they are scaled.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
