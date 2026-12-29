<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_watershed.toml: edit that. -->
# mri_watershed (a head without its skull)

`lx.freesurfer.mri_watershed` (command line `larmorx freesurfer mri_watershed`) is FreeSurfer 8.2.0's `mri_watershed`. Takes the skull, the scalp and everything else around the brain away from a T1-weighted head.

The head's intensities are flooded from the brightest voxels down, as water fills basins, which separates the brain from
what touches it; then a balloon grows inside the head until it lies on the brain, held by what an atlas knows of the
brain's shape. recon-all runs it on `T1.mgz` with the atlas and the transform of `mri_em_register -skull`, which gives
`brainmask.auto.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-watershed.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_watershed.md`](../../specs/mri_watershed.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-watershed.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The brain, the surfaces, the labels and every line of its report are FreeSurfer's, bit for bit, with `reproduce` and by default: recon-all's call on every
recorded head and every option of `specs/mri_watershed.md`. By default it differs only where a defect below is corrected; two of them can meet recon-all's
call: a brain region without fluid (FS-1663) and a registration that leaves the atlas (FS-1661). The result is the same for any number of threads.

An image that is not FreeSurfer's conformed volume (a scanner's own file) is conformed first. With `brain_atlas` FreeSurfer then joins the transform
the wrong way round (FS-1853): on the scanners' files of five recorded heads the brain overlapped the right one by 0.77 to 0.96 (Dice), by default it is
0.994 to 0.999.

**Speed.** Whole program on a quiet machine, each program on the same number of threads: recon-all's call 1.6 s on one thread, 1.1 on four and eight
(FreeSurfer 7.5 on any), in 0.24 GB (FreeSurfer 0.81); the flooding has become faster since. `atlas`, whose search turns the template 2,916 times, takes
8 s on one thread (a busy machine).

Without `wat` it reads two spheres and a template of FreeSurfer's (`lib/bem/ic4.tri`, `ic5.tri` and `average/rigidly_aligned_brain_template.tif`): the
installation's that `FREESURFER_HOME` names, or larmorx's own copies, fetched once at the first use.

## Python

`lx.freesurfer.mri_watershed(image, output=None, *, t1=False, not1=False, brain_atlas=None, atlas=False, no_ta=False, no_wta=False, no_seedpt=False, preflooding_height=None, threshold=None, less=False, more=False, wat=False, wat_temp=False, first_temp=False, no_analysis=False, preweight=None, basin_prior=None, seed_points=(), centre=None, radius=None, intensities=None, dark=None, xthresh=None, masks=(), xmask=None, keep=None, label=False, surf=None, brainsurf=None, shk_br_surf=None, usesras=False, copy=False, rusage=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_watershed("mri/T1.mgz", "brainmask.auto.mgz", t1=True,
                                brain_atlas=("RB_all_withskull_2020_01_02.gca", "mri/transforms/talairach_with_skull.lta"))   # recon-all's call
brain = lx.freesurfer.mri_watershed("mri/T1.mgz", t1=True).output                                                              # without the atlas, in memory
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriWatershedResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The head with 0 outside the brain. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_watershed [options] <image> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_watershed` | Python | Meaning |
|---|---|---|
| `-T1` | `t1=True` | The head is one whose white matter was brought to 110 (`T1.mgz`). |
| `-noT1` | `not1=True` | Whether it is one is not looked at. |
| `-brain_atlas` | `brain_atlas` | A labelled atlas with its skull (`.gca`) and the transform from the head to it: where the brain is, how large and how bright. |
| `-atlas` | `atlas=True` | The atlas is also used to correct the brain's surface. |
| `-no_ta` | `no_ta=True` | The atlas's regions do not steer the balloon. |
| `-no_wta` | `no_wta=True` | The atlas's weights do not steer the balloon. |
| `-no_seedpt` | `no_seedpt=True` | The atlas gives no points to flood from in the cerebellum. |
| `-h` | `preflooding_height` | How much higher than its surroundings a basin's rim must be to hold the water, in percent (25). |
| `-t` | `threshold` | How sure a border between two basins must be to stay (100). |
| `-less` | `less=True` | A smaller brain: the balloon ends further inside. |
| `-more` | `more=True` | A larger brain: the balloon ends further outside. |
| `-wat` | `wat=True` | The flooding only, no balloon. |
| `-wat+temp` | `wat_temp=True` | The flooding and the balloon's first shape only. |
| `-first_temp` | `first_temp=True` | The flooding, the balloon's first shape and its fit to the image around it. |
| `-n` | `no_analysis=True` | The basins are not joined by what they hold. |
| `-w` | `preweight` | How much bright voxels count before the flooding (off). |
| `-b` | `basin_prior` | How far the basins may keep apart (off). |
| `-s` | `seed_points` | A voxel in the brain to flood from. At most 30. As many as wanted. |
| `-c` | `centre` | The brain's centre, in voxels, instead of the one found. |
| `-r` | `radius` | The brain's radius, in voxels, instead of the one found. |
| `-man` | `intensities` | The intensities of fluid, of the border and of gray matter, instead of those found. |
| `-dark` | `dark` | Moves the brain's surface to the darkest points near it, so many times. |
| `-xthresh` | `xthresh` | Voxels above this are taken out of the brain. |
| `-mask` | `masks` | Another volume to cut the same way, and the file to write. As many as wanted. |
| `-xmask` | `xmask` | Voxels where this volume is not 0 are taken out of the brain. |
| `-keep` | `keep` | The brain of an earlier run, the same after a person's edits, and the file for this run's brain with those edits. |
| `-LABEL` | `label=True` | The output holds a number for each tissue (0 outside, scalp, skull, fluid, gray and white matter, fat) instead of the head. |
| `-surf` | `surf` | Writes the surfaces of the brain, the skull and the scalp, their names starting with this. |
| `-brainsurf` | `brainsurf` | Writes the brain's surface, its name starting with this. |
| `-shk_br_surf` | `shk_br_surf` | Writes the brain's surface moved inwards by so many mm, its name starting with the second. |
| `-useSRAS` | `usesras=True` | Those surfaces in the coordinates of FreeSurfer's surfaces. |
| `-copy` | `copy=True` | Only copies the head. |
| `-rusage` | `rusage` | A file for what the run used of the machine. |
| `<image>` | `image` | The head; white matter near 110 with `t1`. |
| `<output>` | `output` | The head with 0 outside the brain. Without a name it comes back in memory. |
| `-sa-xmask` | | A program of its own, which cuts masks out of a volume: use the command line. |
| `-debug_voxel`, `-surf_debug` | | What the program says and writes to look into it. |
| `-help`, `-usage`, `--help`, `--usage` | | FreeSurfer's help. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_watershed`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-578**: MRImaxsegment (mri_watershed), when it removes small segments during its scan, renumbers the segments it keeps but not the voxels already scanned: the voxels scanned next join the wrong segment or start a new one, so a connected region can be split or joined to another.
- **FS-2399**: mri_watershed's analysis of the basins beside the brain's: a basin that is not taken for brain, but whose first voxel was marked as looking like white matter, goes into the brain's basin from that voxel on in the order of the voxels, its voxels before it do not; larmorx leaves the whole basin outside by default (rule A), noted; reproduce: the part that FreeSurfer takes.
- **FS-1829**: recon-all's error file names another command than the one that failed: mri_watershed for the mri_em_register before it (-skullstrip), the command before for bbregister, mri_convert, mri_normalize and mri_mask on a second image (-T2pial, -FLAIRpial); corrected: the command that failed.
- **FS-1835**: recon-all loses the expert options of a program when they are -n alone (mri_tessellate -n, mri_watershed -n): the program runs without them; corrected: it gets -n.
- **FS-1650**: mri_watershed with a brain radius (estimated, or given with -r) too large for the volume's size: the white matter statistics are taken in a cube that starts outside the volume, and FreeSurfer reads outside it (memory it does not own); larmorx stops with an error by default and in reproduce (mri_watershed Error: the brain radius is too large for the volume's size (use -r), status 1), noted.
- **FS-1651**: mri_watershed -s with -brain_atlas: the atlas's seeds (up to 20) are added after the user's in a table of 30, so from 11 of the user's on they can be written past it, over the seeds' count and the other parameters; larmorx keeps every seed in both modes, noted.
- **FS-1652**: mri_watershed -s with a seed beyond the volume's size (only negative coordinates are refused): FreeSurfer writes outside the volume (memory it does not own); larmorx stops with an error by default and in reproduce (mri_watershed Error: seed point outside the volume, status 1), noted.
- **FS-1653**: mri_watershed without -T1 on a volume whose white matter histogram puts the low end of its line fit below the histogram's first value: FreeSurfer reads the memory beside the histogram; larmorx takes those values as 0 in both modes, noted.
- **FS-1654**: mri_watershed with an option that takes values given last (or before too few arguments): FreeSurfer reads past its arguments and crashes (status 139); larmorx gives a clear error by default (mri_watershed: option <opt> needs <n> value(s), then the help, status 1); reproduce: the crash.
- **FS-1655**: mri_watershed with more than 50 -mask options: FreeSurfer's error message is built with a number where it expects text and the program crashes (status 139); larmorx prints mri_watershed: too many mask volumes specified (max=50) and ends with status 1 by default; reproduce: the crash.
- **FS-1656**: mri_watershed with seed points (the atlas's, -brain_atlas, or -s): the main basin's size it prints after the watershed's analysis adds, for each seed, a number read from memory that is not a size (about 10^14, changing from run to run), and its later test for a main basin too small then never succeeds; larmorx counts the main basin's voxels by default (rule A), noted; reproduce: each seed adds the fixed stand-in 93824992251904.
- **FS-1657**: mri_watershed, when the main basin found by the watershed is under a fifth of the brain's estimated size (possible only without seed points): the search for a complementary basin reads each basin's own voxel wrongly, so it passes over those voxels, and a basin whose intensity depth is 1 or 2 makes FreeSurfer crash (status 139); larmorx looks at every voxel of the search box by default (rule A), noted; reproduce: FreeSurfer's reading and the crash.
- **FS-1658**: mri_watershed on a volume whose brain lies near an edge, or a volume wider than 256 voxels: the search for a complementary main basin, the border search of -wat (with coordinates kept in bytes) and its growth can reach voxels outside the volume, which FreeSurfer reads and writes (memory it does not own); larmorx passes over those voxels in both modes, noted.
- **FS-1659**: mri_watershed -no_ta, -no_seedpt and -no_wta never change anything: with -brain_atlas the program turns the template's region parameters, the atlas's seed points and the template's weighting on whatever these options said, and without an atlas they are off anyway; larmorx turns the feature off with the atlas when its option is given by default (rule A), noted; reproduce: no effect.
- **FS-1660**: mri_watershed: the counts it prints after the cerebrospinal fluid's values (nb = <n>) start from memory FreeSurfer never wrote: 0 in every recorded run, but not defined; larmorx counts from 0 in both modes, not noted.
- **FS-1661**: mri_watershed with -brain_atlas where the atlas does not cover the head's surface (a wrong registration): a vertex near which the first point has no atlas label is given no region, and FreeSurfer then counts its intensities and reads its bounds outside its tables; the brain it finds changes; larmorx by default looks further inside for a region, as FreeSurfer does past unnamed labels (rule A), noted; reproduce: what FreeSurfer's official program computes.
- **FS-1662**: mri_watershed: when the cerebrospinal fluid's value is 0 or 1 FreeSurfer reads the histogram values around it from before its tables; larmorx counts them as 0 by default (rule A), noted; reproduce: the values the official program finds there where they are defined, else 0.
- **FS-1663**: mri_watershed: a brain region without cerebrospinal fluid around the fluid's value makes the correction of its grey matter histogram a division of 0 by 0: every count becomes 2^63 and the region's grey matter bounds come from that; larmorx leaves such a histogram as it is by default (rule A), noted; reproduce: FreeSurfer's bounds.
- **FS-1664**: mri_watershed checks the brain surface's shape against a template, but its erosion of the wrong vertices averages them with zeros and clears them all (0.00% of inaccurate vertices after it, whatever came before): a wrong shape is always accepted, and -atlas never corrects one (kept, rule C: with the marks themselves eroded and dilated the brain of five recorded heads is the same, and that of the sixth, whose strip fails either way, comes no nearer to another method's).
- **FS-1665**: mri_watershed -LABEL without -useSRAS on a volume whose centre is not at the scanner's origin: the surfaces are written in scanner coordinates, read back in tkregister coordinates and used as if they were still in scanner coordinates: every label is shifted by the volume's centre; larmorx uses the read coordinates as what they are by default (rule A), noted; reproduce: FreeSurfer's shifted labels.
- **FS-1666**: mri_watershed -brainsurf, -surf, -shk_br_surf or -LABEL with a surface name that reaches 512 bytes with its ending: FreeSurfer writes it into 512 bytes and is stopped (buffer overflow detected, status 134) after the skull strip, without an output; larmorx writes the surfaces by default, noted; reproduce: the stop.
- **FS-1667**: mri_watershed -keep with edited volumes that are not as deep as they are high: the slices are counted by the height, so edits in later slices are lost, or slices past the last are read; larmorx uses the depth by default (rule A), noted; reproduce: the height.
- **FS-1668**: mri_watershed -brain_atlas with a transform between scanner coordinates (not voxel to voxel): FreeSurfer sets the centre of the atlas's space from the transform's target, then copies the input's header over it, so the atlas lies off by the difference of the two centres; larmorx keeps the target's centre by default (rule A), noted; reproduce: the input's centre.
- **FS-1669**: mri_watershed -brain_atlas with a nonlinear morph (.m3z) as the transform: FreeSurfer reads it as a linear transform and crashes; larmorx ends with an error by default, noted; reproduce: the crash's status, 139.
- **FS-1670**: mri_watershed -dark with a negative number: the last iterations count down from it and go on for hours; larmorx ends with an error in both modes (rule B), noted.
- **FS-1671**: mri_watershed with more than 20 exclusion masks (-xmask, or -sa-xmask's): FreeSurfer writes past its table of 20 and crashes when it applies them; larmorx applies them all by default, noted; reproduce: the crash's status, 139.
- **FS-1851**: mri_watershed on a volume that it has to conform first: the surfaces are fitted and written in coordinates in which the conformed volume's centre lies at the scanner's origin, so the files of -surf, -brainsurf, -shk_br_surf lie off by the volume's centre (their voxels are the right ones, the brain differs by last bits); larmorx writes them in the volume's own scanner space by default (rule A), noted; reproduce: FreeSurfer's coordinates.
- **FS-1853**: mri_watershed -brain_atlas on a volume that it has to conform first: the matrix from the conformed volume to the input and the transform from the input to the atlas are multiplied the wrong way round, so the atlas lies elsewhere than the transform says (a head turned by its scanner, or stored in other axes, gets another brain, without a word); larmorx takes a conformed voxel to the input's, then to the atlas's by default (rule A), noted; reproduce: FreeSurfer's product.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
