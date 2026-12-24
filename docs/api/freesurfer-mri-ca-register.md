# mri_ca_register (the nonlinear registration to FreeSurfer's atlas)

`lx.freesurfer.mri_ca_register` (command line `larmorx freesurfer mri_ca_register`) moves a grid of
nodes, one every 2 mm, through a head until each node lies on tissue of the brightness its structure
has in a labelled atlas, as FreeSurfer 8.2.0's `mri_ca_register` does. recon-all's classic stream runs
it once per subject, on the intensity-normalised head without its skull (`norm.mgz`), and labels the
subcortical structures from its result, the morph `transforms/talairach.m3z`. It is one of the
stream's slowest steps: more than two hours on one thread.

The method is Fischl et al.'s (2002, "Whole brain segmentation: automated labeling of neuroanatomical
structures in the human brain", Neuron 33:341-355; 2004, "Sequence-independent segmentation of
magnetic resonance images", NeuroImage 23:S69-S84). The nodes follow the gradient of an energy that
weighs how well the head's brightness fits the atlas, how smoothly neighbouring nodes move and how
much each cell of the grid is compressed. They do so on six levels of smoothing, four times over. After
the first registration the atlas's brightness is matched to the head's, structure by structure.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

`mri_ca_register` has one port in `pip install larmorx`, **the clean room**
(`crates/larmorx-fs-atlas`, Apache-2.0). It was written from
[`specs/freesurfer-mri-ca-register.md`](../../specs/freesurfer-mri-ca-register.md), a description of
what the whole program does, by an author who never read FreeSurfer's source
([PROVENANCE](../../crates/larmorx-fs-atlas/PROVENANCE.md)), and is built for speed.

`implementation="clean-room"` runs it. `"replica"` runs FreeSurfer's exact replica, the program of a
package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/` until its first release),
and `"auto"` (the default) takes the replica where that program is found. Without it `"replica"`
raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

Its morphs are not FreeSurfer's bit for bit. The registration follows thousands of small steps, and
FreeSurfer's own morph moves by several tenths of a millimetre on average when the input's voxels
change by one unit. So the clean room is judged against that spread, on six heads with seven versions
of each: how far its morphs are from FreeSurfer's, and how much the labels made from them differ
([the record](../validation/freesurfer-mri-ca-register-clean-room.md)). The result is the same bytes at any thread
count and on every processor.

## `mri_ca_register`

`mri_ca_register` finds the morph that carries a labelled atlas onto a head.

### Python (`mri_ca_register`)

`lx.freesurfer.mri_ca_register(image, atlas, output=None, *, transform=None, mask=None, align_after=False, levels=None, averages=None, iterations=None, integration="both", dt=None, momentum=None, tolerance=None, small_steps=None, sigma=None, blur=None, log_likelihood=None, label=None, label_distance=None, smoothness=None, scale_smoothness=None, jacobian=None, exp_k=None, max_gradient=None, folds=None, min_averages=None, reset_averages=None, reset=False, regularize=None, regularize_mean=None, use_variance=False, hemisphere="both", cerebellum=True, intensity_scales=(), atlas_output=None, vector_field=None, implementation="auto", rounding="auto", upstream_defects="fix", n_threads=1)`

```python
import larmorx as lx

# recon-all's call, from the subject's mri folder
r = lx.freesurfer.mri_ca_register(
    "norm.mgz",
    "/usr/local/freesurfer/average/RB_all_2020-01-02.gca",
    "transforms/talairach.m3z",
    transform="transforms/talairach.lta",
    mask="brainmask.mgz",
    align_after=True,
    n_threads=8,
)
r.positions            # (128, 128, 128, 3): each node's place in the head, in voxels
r.labels               # (128, 128, 128): each node's structure, FreeSurfer's numbers
r.label_intensities[2] # LabelIntensity(name="Left_Cerebral_White_Matter", scale=1.04, ...)
r.files                # {"morph": ..., "label_intensities": ...}
```

`image` and `mask` are paths or in-memory images (an `lx.Image`, a nibabel image, an `(array, affine)`
pair). `.mgh` and `.mgz` files are read as they are. Any other file is loaded with `lx.load` and its
first volume used. `atlas` is a `.gca` or `.gcz` file: FreeSurfer's data, which larmorx does not ship.
`transform` is an `.lta` file, the head's linear transform to the atlas.

With `output`, the call writes the morph there (compressed when the name holds `.m3z`), and with
`align_after` the label intensities beside it (`<name>.label_intensities.txt`). The folder is created.
Without `output` neither is written. The command writes the label intensities in the current folder,
as FreeSurfer's does.

The result is a `CaRegisterResult`:

| Field | What |
|---|---|
| `positions` | each node's position in the head, in voxel coordinates, single precision |
| `original` | the nodes' positions before the registration: the linear transform's |
| `labels` | each node's structure (FreeSurfer's label numbers) |
| `spacing` | the grid's step in the atlas's voxels |
| `label_intensities` | per label, how the atlas's brightness was matched to the head's (`name`, `scale`, `offset`, `peak`); empty without `align_after` |
| `log` | the program's standard output |
| `files` | the files written, by what they hold |
| `implementation` | what computed the result (the clean room) |

A run that fails raises `RuntimeError` with the program's messages, and a missing input
`FileNotFoundError`.

### Options of `mri_ca_register`

`None` leaves FreeSurfer's default. Option names are read without case, as FreeSurfer reads them.

| `mri_ca_register` | Python | Notes |
|---|---|---|
| `<input>` | `image` | the head; `.mgh`, `.mgh.gz` and `.mgz` on the command line. Several inputs (an atlas of several contrasts) are not supported yet |
| `<atlas>` | `atlas` | the atlas, `.gca` or `.gcz` |
| `<output>` | `output` | the morph |
| `-T <file>` | `transform` | the linear transform, an `.lta` file from voxels to voxels |
| `-mask <file>` | `mask` | voxels where it is 0 are set to 0 |
| `-align-after` | `align_after` | recon-all's: a first, stiff registration, the atlas's brightness matched to the head's, then three more |
| `-levels <n>` | `levels` | the levels of smoothing (6) |
| `-A <n>` | `averages` | the smoothing of the first level, in averages (256) |
| `-N <n>` | `iterations` | the steps per level (500) |
| `-FIXED`, `-OPTIMAL` | `integration` | `"fixed"`: steps of a fixed size; `"optimal"`: each step's size searched; `"both"` (default): one after the other |
| `-dt <v>` | `dt` | the fixed step's size (0.05) |
| `-M <v>` | `momentum` | the momentum of the fixed steps (0.9) |
| `-tol <v>` | `tolerance` | a level ends when a step lowers the error by less than this percentage (0.05) |
| `-SMALL <n>` | `small_steps` | how many such steps are allowed (1) |
| `-S <v>` | `sigma` | the first blurring of the head on each level, in voxels (2) |
| `-B <v>` | `blur` | the head blurred once before the registration |
| `-LL <w>` | `log_likelihood` | the weight of the brightness's fit (0.2) |
| `-LABEL <w>` | `label` | the weight of the hippocampus's border term (1) |
| `-LDIST <v>` | `label_distance` | how far that term looks, in voxels (10) |
| `-SMOOTH <w>` | `smoothness` | the weight of the smoothness (2) |
| `-SCALE_SMOOTHNESS <k>` | `scale_smoothness` | two passes per registration; 0: the smoothness's weight not scaled by the averages |
| `-J <w>` | `jacobian` | the weight of the compression (1) |
| `-K <v>` | `exp_k` | how sharply compression is penalised (20) |
| `-MAX_GRAD <v>` | `max_gradient` | the longest gradient a node follows (0.3) |
| `-NONEG <n>` | `folds` | 1 (default): no folds; 0: folds allowed while a registration runs, then removed |
| `-NEG <n>` | (command line only) | the same choice with 0 and 1 exchanged |
| `-MIN_AVGS <n>` | `min_averages` | the levels end below this many averages |
| `-RESET_AVGS <n>` | `reset_averages` | the averages at which the smoothness starts again from the current positions |
| `-RESET` | `reset` | the same before the first and the last registration |
| `-REGULARIZE <v>`, `-REGULARIZE_MEAN <v>` | `regularize`, `regularize_mean` | how much the classes' variances and means are drawn to the atlas's average (0; 0.5 with `-align-after`) |
| `-USEVAR`, `-NOVAR` | `use_variance` | the atlas's own variances instead of one for all |
| `-LH`, `-RH` | `hemisphere` | `"left"` or `"right"`: the other hemisphere's structures removed from the atlas |
| `-NOCEREBELLUM` | `cerebellum=False` | the cerebellum and brain stem removed from the atlas |
| `-ri <file>` | `intensity_scales` | label intensities of earlier runs, whose mean is applied to the atlas; up to 100 |
| `-write_gca <file>` | `atlas_output` | the atlas after the matching, with `-align-after` |
| `-VF <file>` | `vector_field` | each node's displacement, as text |
| `-invert-and-save <morph> <inverse>` | (command line only) | writes a morph's inverse; no registration |
| `-threads <n>`, `OMP_NUM_THREADS`, `--n-threads` | `n_threads` | the result does not depend on it. Without any of them the command uses every logical CPU |
| `-help`, `-u`, `-?`, no argument | (command line only) | FreeSurfer's help, exit status 1 |
| `--version` | (command line only) | FreeSurfer's version line |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

FreeSurfer's options that do nothing in its version 8.2.0 (`-F`, `-P`, `-SAMPLES`, `-FSAMPLES`,
`-NSAMPLES`, `-CONTRAST`, `-TRANSONLY`, `-PRIOR`, `-CENTER`, `-NOSCALE`, `-REDUCE`, `-norm`, `-avgs`,
`-WRITE_MEAN`, `-rusage`), its default `-nobigventricles` and those that only write diagnostic images are
accepted with FreeSurfer's messages.

**Not supported yet**, each ending the command with a message and exit status 1: `-GSMOOTH`,
`-bigventricles`, `-uncompress`, `-NOBRIGHT`, `-TL`, `-WM`, `-TWM`, `-L`, `-X`, `-FLASH`,
`-FLASH_PARMS`, `-EXAMPLE`, `-RENORM`, `-RENORM_MAP`, `-align`, `-secondpassrenorm`, `-read_lta`,
`-cross-sequence`, `-cross-sequence-new`, `-histo-norm`, `-T2MASK`, `-AMASK`, `-INSERT`, `-area`,
`-DIST`, and `-LIKELIHOOD`, `-MAP` and `-RELABEL` with a value other than 0. recon-all uses none of
them.

### Examples of `mri_ca_register`

recon-all's call, from the subject's `mri` folder:

```bash
larmorx --n-threads 8 freesurfer mri_ca_register -nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz $FREESURFER_HOME/average/RB_all_2020-01-02.gca transforms/talairach.m3z
```

A morph's inverse:

```bash
larmorx freesurfer mri_ca_register -invert-and-save transforms/talairach.m3z inverse.m3z
```

### Defects of FreeSurfer's program

Corrected by default. `upstream_defects="reproduce"` (`--upstream-defects reproduce`) gives FreeSurfer's
behaviour where it has one ([the register](upstream-defects.md)). recon-all's call meets none of them.

- **FS-271**: an option without its number or file. FreeSurfer reads past the end of the command line: it
  crashes, or goes on with the name `(null)`. Here the command ends with a message.
- **FS-273**: more than 100 `-ri` files are written past a table of 100. Here the command ends with a
  message, in both modes.
- **FS-280**: `-VF` with a file that cannot be made crashes after the last registration, before the
  morph is written. Here a message, in both modes.
- **FS-1483**: a line of a `-ri` file that does not read keeps the previous line's numbers. Here it is
  an error that names the line.
- **FS-1486**: a head of unsigned 16-bit voxels is never blurred. Here it is blurred like the other
  types.

Several other behaviours are kept in both modes, because pipelines may rely on them or because
correcting them has not been measured yet. The specification lists them
([section 8](../../specs/freesurfer-mri-ca-register.md)).

## Speed and memory

recon-all's call on one head (ds000005), FreeSurfer's program and the clean room in turns with the same
number of threads, on a machine that other jobs were using (2026-12-22):

| Threads | FreeSurfer 8.2.0 | larmorx |
|---|---|---|
| 1 | 158 min | 22.5 min |
| 4 | 64 min | 5.3 min |
| 8 | 54 min | 3.4 min |

These times are of an earlier build (2026-12-21), before the loops were rewritten for the processor's
wide vectors. That and leaving out repeated work halved the time: run at the same time on four threads,
the build just before those changes took 889 s and the present one 457 s, with the same bytes
written. The present build has not been timed against FreeSurfer's program yet; that waits for a machine
doing nothing else.

The processor's widest vectors are used where they help (AVX2 on Intel and AMD processors since 2013 to
2017, AVX-512 on many newer ones). The program asks the processor once and takes the copy of its
loops compiled for it; the result is the same bytes on all of them, and there is nothing to set.

The clean room's peak memory is 876 MiB through the Python command, FreeSurfer's 1,277 MiB (recon-all's
call at eight threads, shortened to one step per registration).
