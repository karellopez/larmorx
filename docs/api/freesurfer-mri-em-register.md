# mri_em_register (the affine registration to FreeSurfer's atlas)

`lx.freesurfer.mri_em_register` (command line `larmorx freesurfer mri_em_register`) finds the affine
transform that places a head in a labelled atlas, as FreeSurfer 8.2.0's `mri_em_register` does.
recon-all's classic stream runs it twice per subject: on the whole head, whose result
(`talairach_with_skull.lta`) guides the skull stripping, and on the brain, whose result
(`talairach.lta`) every later step on the subcortical atlas starts from. FreeSurfer's program takes
about six minutes for each on one thread.

The method is Fischl et al.'s (2002, "Whole brain segmentation: automated labeling of neuroanatomical
structures in the human brain", Neuron 33:341-355). Some 3,000 points of the atlas whose structure is
known are put into the head by a candidate transform, and the head's brightness there is held against
the brightness the atlas expects. The search tries more than a million transforms, from large steps to
small ones, and keeps the most likely.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

`mri_em_register` has one port in `pip install larmorx`, **the clean room** (`crates/larmorx-fs-atlas`,
Apache-2.0). It was written from
[`specs/freesurfer-mri-em-register.md`](../../specs/freesurfer-mri-em-register.md), a description of what
the whole program does, by an author who never read FreeSurfer's source
([PROVENANCE](../../crates/larmorx-fs-atlas/PROVENANCE.md)), and is built for speed.

`implementation="clean-room"` runs it. `"replica"` runs FreeSurfer's exact replica, the program of a
package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/` until its first release),
and `"auto"` (the default) takes the replica where that program is found. Without it `"replica"`
raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

Its transforms are FreeSurfer's to the last digit of the file: on six heads with seven versions of each,
for both of recon-all's calls, and on 53 sets of options on a small atlas
([the record](../validation/freesurfer-mri-em-register-clean-room.md)). The clean room tries the
transforms FreeSurfer tries, and where two are nearly equally likely it rounds as FreeSurfer does. The
result is the same at any thread count and on every processor.

## `mri_em_register`

### Python (`mri_em_register`)

`lx.freesurfer.mri_em_register(image, atlas, output=None, *, mask=None, skull=False, unknown_spacing=None, transform=None, spacing=None, scales=None, max_angle=None, max_scale=None, max_translation=None, angle_steps=None, scale_steps=None, tolerance=None, rigid=False, clamp=None, prior=None, use_variance=True, intensity_scale=None, implementation="auto", rounding="auto", upstream_defects="fix", n_threads=1)`

```python
import larmorx as lx

average = "/usr/local/freesurfer/average/"
# recon-all's two calls, from the subject's mri folder
head = lx.freesurfer.mri_em_register(
    "nu.mgz",
    average + "RB_all_withskull_2020_01_02.gca",
    "transforms/talairach_with_skull.lta",
    skull=True,
    n_threads=8,
)
brain = lx.freesurfer.mri_em_register(
    "nu.mgz",
    average + "RB_all_2020-01-02.gca",
    "transforms/talairach.lta",
    mask="brainmask.mgz",
    unknown_spacing=3,
    n_threads=8,
)
brain.matrix           # (4, 4): the head's voxels to the atlas's voxels
brain.log_probability  # how likely the head's brightness is under it, on average over the points
brain.files            # {"transform": ..., "log": ...}
```

`image` and `mask` are paths or in-memory images (an `lx.Image`, a nibabel image, an `(array, affine)`
pair). `.mgh` and `.mgz` files are read as they are. Any other file is loaded with `lx.load` and its
first volume used. `atlas` is a `.gca` or `.gcz` file: FreeSurfer's data, which larmorx does not ship.

With `output`, an `.lta` file, the call writes the transform there and the program's log beside it
(`<name>.log`). The folder is created. The command writes the log in the current folder, as
FreeSurfer's does, and adds to one that is there. Without `output` nothing is written.

The result is an `EmRegisterResult`:

| Field | What |
|---|---|
| `matrix` | the transform from the head's voxels to the atlas's voxels, 4 x 4, single precision |
| `log_probability` | the mean log probability of the points under the transform the search ended with |
| `intensity_scale` | what the head's intensities were multiplied by to match the atlas's |
| `samples` | how many points of the atlas the search used |
| `log` | the program's standard output |
| `files` | the files written, by what they hold |
| `implementation` | what computed the result (the clean room) |

A run that fails raises `RuntimeError` with the program's messages, and a missing input
`FileNotFoundError`.

### Options of `mri_em_register`

`None` leaves FreeSurfer's default. Option names are read without case, as FreeSurfer reads them.

| `mri_em_register` | Python | Notes |
|---|---|---|
| `<input>` | `image` | the head |
| `<atlas>` | `atlas` | the atlas, `.gca` or `.gcz`, of one contrast |
| `<output>` | `output` | the transform, `.lta` |
| `-mask <file>` | `mask` | voxels where it is below 5 are set to 0 |
| `-skull` | `skull` | the atlas has a skull: points of the background count up to 10 mm from other structures |
| `-uns <n>` | `unknown_spacing` | how far from other structures points of the background count, in the atlas's points of 2 mm (1; recon-all's brain call: 3) |
| `-t <file>` | `transform` | a starting transform from voxels to voxels; no search over the translations |
| `-l <file> <file>` | (command line only) | the same from two files: the first's transform times the second's inverse |
| `-spacing <n>` | `spacing` | the distance of the points in mm (8) |
| `-scales <n>` | `scales` | how many times the search is made, each with points twice as dense (1) |
| `-max_angle <v>` | `max_angle` | the largest turn tried at once, in degrees (30) |
| `-max_scale <v>` | `max_scale` | the largest change of size tried at once (0.15) |
| `-trans <v>` | `max_translation` | the range of the translations tried with them (30) |
| `-steps <n>` | `angle_steps` | the angles tried on each axis (5) |
| `-nscales <n>` | `scale_steps` | the sizes tried on each axis (3) |
| `-s <n>` | (command line only) | both |
| `-tol <v>` | `tolerance` | how much better a round must be to go on with steps of the same size (0.001) |
| `-rigid` | `rigid` | turns and translations only |
| `-clamp <v>` | `clamp` | the least log probability of a point is its negative (6) |
| `-prior <v>` | `prior` | how sure the atlas must be of a point's structure (0.5) |
| `-novar` | `use_variance=False` | one variance for all structures |
| `-lh`, `-rh`, `-nocerebellum` | (command line only) | the other side's structures, or brain stem and cerebellum, taken out of the atlas |
| `-lscale <label> <v>` | (command line only) | a structure's brightness in the atlas multiplied |
| `-b <v>` | (command line only) | the head blurred by a Gaussian of that many voxels |
| `-iscale <v>` | `intensity_scale` | the head's intensities multiplied by this, instead of matched to the atlas's white matter |
| `-noiscale` | `intensity_scale=1` | the intensities as they are |
| `-n`, `-dt`, `-m`, `-intensity`, `-dist`, `-area`, `-nlarea` | (command line only) | settings of the last alignment, which FreeSurfer prints; only `-dt` and `-intensity` have a part in it |
| `-threads <n>`, `OMP_NUM_THREADS`, `--n-threads` | `n_threads` | the result does not depend on it. Without any of them the command uses every logical CPU |
| `-help`, `-u`, `-?`, fewer than three names | (command line only) | FreeSurfer's help, exit status 1 |
| `--version` | (command line only) | FreeSurfer's version line |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

Options without an effect in FreeSurfer 8.2.0 (`-nomap`, `-rusage`, `-center`, `-noscale`, `-transonly`,
`-num`, `-levels`, `-reduce`, `-tr`, `-te`, `-alpha` with this kind of atlas, `-debug_voxel`,
`-debug_label`, `-diag`, `-v`, `-p`, `-w 0`) are accepted with FreeSurfer's messages.

**Not supported yet**, each ending the command with a message and exit status 1: `-var`, `-robust`, `-baby`,
`-renorm`, `-example`, `-insert`, `-bigvent`,
`-vent_spacing`, `-flash`, `-flash_parms`, `-t2mask`, `-amask`, `-exvivo`, `-samples`, `-fsamples`,
`-nsamples`, `-norm`, `-f`, `-write_mean`, `-w` with a number other than 0, `-d`, `-r`, an atlas or
an input of several contrasts, and an output named `.xfm`. recon-all uses none of them.

### Examples of `mri_em_register`

recon-all's two calls, from the subject's `mri` folder:

```bash
larmorx --n-threads 8 freesurfer mri_em_register -skull nu.mgz $FREESURFER_HOME/average/RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta
larmorx --n-threads 8 freesurfer mri_em_register -uns 3 -mask brainmask.mgz nu.mgz $FREESURFER_HOME/average/RB_all_2020-01-02.gca transforms/talairach.lta
```

### Defects of FreeSurfer's program

Corrected by default. `upstream_defects="reproduce"` (`--upstream-defects reproduce`) gives FreeSurfer's
behaviour where it has one ([the register](upstream-defects.md)). recon-all's calls meet none of them.

- **FS-1375**: an option without its value. FreeSurfer reads past the end of the command line: it crashes,
  or goes on with the name `(null)`. Here the command ends with a message.
- **FS-1381**: `-t` with a transform of another kind than voxels to voxels. FreeSurfer names the kind by a
  number from its memory. Here it is the kind.
- **FS-1385**: `-rh`. FreeSurfer prints the white matter's mean before it resets it, a number it never set.
  Here it is the right hemisphere's mean. The transform is the same.
- **FS-1488**: a transform that cannot be written. FreeSurfer prints a message and ends with exit status
  0. Here the status is 1.

Several other behaviours are kept in both modes, because recon-all's transforms depend on them. The
specification lists them ([section 8](../../specs/freesurfer-mri-em-register.md)).

## Speed and memory

First measurements on one head (ds000005), beside other jobs on the machine (2026-12-23): 4.5 to 6.4
seconds on one thread for each of recon-all's calls and about 2 seconds on eight, where FreeSurfer's
program takes 353 and 61 seconds on the brain (measured on a quieter machine). The two will be timed in
turns on a machine doing nothing else.

The clean room's peak memory is 180 to 185 MiB through the Python command, FreeSurfer's 600 to 612 MiB
(recon-all's calls on this head, with one step per angle and scale).
