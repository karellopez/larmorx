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

It has two ways to the morph:

- **By default** it goes a quick way of its own: FreeSurfer's model, terms, schedule and rules, with sums and
  roundings made for speed. Its morphs lie as far from FreeSurfer's as FreeSurfer's own lie from each other: 0.32 to
  0.55 mm on average in the brain on six heads, where FreeSurfer's runs lie 0.42 to 0.66 mm apart when a quarter of the
  head's voxels change by one unit. After it 99.6 to 99.8 % of the voxels get the same label.
- **With `upstream_defects="reproduce"`** (`--upstream-defects reproduce`) it makes every number as FreeSurfer makes it, and
  its morph is FreeSurfer's, every node to the last bit, in 40 of 42 whole registrations: recon-all's call on the
  same six heads, each as recorded and with its voxels changed by one unit in six ways. It takes about three times
  as long as the quick way.

A registration makes some 500 steps, and the size of each hangs on the last digits of sums over two million nodes.
Where one of those digits differs, two runs go different ways from there; that is why the quick way's morph is not
FreeSurfer's node for node, and why FreeSurfer's own changes with one voxel
([the record](../validation/freesurfer-mri-ca-register-clean-room.md)). Either way the result is the same bytes at any
thread count and on every processor. The options that recon-all does not use are always computed as FreeSurfer computes them.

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

The command's output may also be a volume of the nodes' places: `.mgz`, `.mgh`, `.nii` or `.nii.gz`. The
Python function takes `.m3z` and `.m3d` names.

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
| `<input>` | `image` | the head, in any volume format FreeSurfer reads. For an atlas of several contrasts one image a contrast: several names on the command line, a list in Python |
| `<atlas>` | `atlas` | the atlas, `.gca` or `.gcz` |
| `<output>` | `output` | the morph |
| `-T <file>` | `transform` | the linear transform, an `.lta` file from voxels to voxels |
| `-mask <file>` | `mask` | voxels where it is 0 are set to 0 |
| `-L <morph> <lta>` | `previous`, `previous_transform` | the registration starts from an earlier morph, moved by the inverse of the transform (`identity.nofile`: not moved): recon-all's longitudinal call. Writes `<name>.invalid.mgz` and `<name>.status.mgz`, the nodes' states, too |
| `-X <morph>` | `previous` | the same, not moved |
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
| `-align` | `align_before` | the atlas's brightness matched before the first registration, each structure moved onto the head by a transform of its own (written as `<name>_array.lta`), or by the earlier morph with `-L` and `-X`. Without an earlier morph the nodes are then drawn to where their structures were found |
| `-no-re-init` | `same_start` | after `-align`: the nodes stay where they are after the matching (before it, FreeSurfer's `-align` takes it back) |
| `-bigventricles` | `big_ventricles` | for enlarged ventricles: before the other registrations the ventricles are found in the head (written as `v.mgz` in the working folder) and the nodes around them are moved out over them |
| `-secondpassrenorm` | `second_pass` | with `-align`: the matching done twice |
| `-read_lta` | (command line only) | with `-align`: asks for `<name>_array.lta`; its transforms are not used, as in FreeSurfer |
| `-RENORM_MAP`, `-cross-sequence` | `renormalize="map"` | the atlas's brightness matched before the registration by each structure's histogram, or, with an earlier morph, structure by structure |
| `-cross-sequence-new` | `renormalize="tissues"` | the same by the histograms of fluid, grey and white matter |
| `-histo-norm` | `renormalize="subjects"` | the same by the histograms of the subjects the atlas was made from (`label_scales.dat`) |
| `-RENORM <file>` | `intensities` | the atlas's brightness from a text file: a label and its value on each line |
| `-EXAMPLE <T1> <seg>` | `example` | ... from an example head with its labels |
| `-FLASH` | `flash` | ... from an atlas of tissue parameters, for the head's sequence |
| `-FLASH_PARMS <file>` | `tissue_parameters` | ... from a file of labels with their T1 and proton density |
| `-TR`, `-TE`, `-ALPHA` | `repetition_time`, `echo_time`, `flip_angle` | the head's sequence (milliseconds, degrees) for the two before; without them the file's own |
| `-INSERT <label> <value> <x> <y> <z> <half>` | `insertions` | a structure put into the atlas around a voxel of the head |
| `-GSMOOTH <mm>` | `atlas_smoothing` | the atlas's classes blurred |
| `-T2MASK <T2> <t>` | `t2_mask` | bright voxels of a T2 image outside the brain removed from the head |
| `-AMASK <aseg> <T2> <t>` | `aseg_mask` | the same, kept away from the labels of an `aseg` |
| `-LIKELIHOOD <w>` | `likelihood` | the weight of a second brightness term, the slope of the distance to the structure's mean |
| `-MAP <w>` | `prior_likelihood` | the weight of the fit to all the structures possible at a node |
| `-DIST <w>` | `distance` | the weight of the distances between neighbouring nodes |
| `-area <w>` | `area` | the weight of the volume around each node |
| `-RELABEL <0 or 1>` | `relabel` | each node takes the likeliest structure at its place before a level |
| `-RELABEL_AVGS <n>` | `relabel_averages` | the same from `n` averages down |
| `-uncompress` | `uncompress` | nodes whose cells are compressed are freed before a level and after every step |
| `-rthresh <r>` | `compression_ratio` | how small a node's volume may become before that |
| `-WM` | `white_matter_first` | a first registration of the white matter's nodes alone |
| `-TL <atlas>` | `temporal_lobe_atlas` | a first registration to an atlas of the temporal lobes. FreeSurfer throws its result away; larmorx too |
| `-TWM <points>` | `control_points` | control points of the temporal lobes' white matter: the border term keeps the hippocampus off them. Writes `twm.morphed.mgz` too |
| `-Z <k>` | (command line only) | no effect in version 8.2.0 |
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

Every option is supported. `-NOBRIGHT` alone ends with a message: FreeSurfer's program crashes with it on
every head.

Every option gives FreeSurfer's files on the small heads of the validation (`--upstream-defects reproduce`),
the morph too, byte for byte, with three exceptions. With `-LIKELIHOOD` one node in some 200 lies a last digit of
single precision away (0.000008 voxel at most), and with `-align` and a loose `-tol` one in 400. With `-bigventricles` the
first level is the same and the later ones part by a last digit. On whole heads two runs with it part as soon as
one digit of the input changes, FreeSurfer's own as well as larmorx's, so the two programs are compared by how
far their runs lie apart when the seventh digit of the linear transform changes (`-FIXED -levels 1 -bigventricles
-A 4 -N 4`, the nodes' mean distance in voxels; `reproduce`):

| Head | FreeSurfer with itself | larmorx with itself | between the two |
|---|---|---|---|
| ds004173 (noise added; 3 and 8 runs) | 0.174 | 0.245 | 0.211 |
| ds002422, ventricles of 154 mL (3 and 8 runs) | 0.447 | 0.439 | 0.400 |

A run of each lies no farther from the other than larmorx's own runs lie from each other; of all ways to call three of the eleven runs
FreeSurfer's, 36 % and 98 % set the two groups as far apart as they are. Where their nodes stand alike they find the
same ventricles in the head (`v.mgz`), voxel for voxel.

### Examples of `mri_ca_register`

recon-all's call, from the subject's `mri` folder:

```bash
larmorx --n-threads 8 freesurfer mri_ca_register -nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz $FREESURFER_HOME/average/RB_all_2020-01-02.gca transforms/talairach.m3z
```

recon-all's longitudinal call for one time point (`previous` in Python), from its `mri` folder: it starts
from the morph of the subject's template, and only the last levels run:

```bash
larmorx --n-threads 8 freesurfer mri_ca_register -nobigventricles -levels 2 -A 1 -L $SUBJECTS_DIR/template/mri/transforms/talairach.m3z identity.nofile -align-after -mask brainmask.mgz norm.mgz $FREESURFER_HOME/average/RB_all_2020-01-02.gca transforms/talairach.m3z
```

A morph's inverse:

```bash
larmorx freesurfer mri_ca_register -invert-and-save transforms/talairach.m3z inverse.m3z
```

### Defects of FreeSurfer's program

Corrected by default. `upstream_defects="reproduce"` (`--upstream-defects reproduce`) gives FreeSurfer's
behaviour where it has one ([the register](upstream-defects.md)), and FreeSurfer's own arithmetic. recon-all's call meets
none of the defects.

- **FS-271**: an option without its number or file. FreeSurfer reads past the end of the command line: it
  crashes, or goes on with the name `(null)`. Here the command ends with a message.
- **FS-20**: with `-bigventricles` a voxel whose value is a bin's own is not counted in the ventricles' and
  caudates' histograms, so on a head of whole numbers, which every `norm.mgz` is, both stay empty and the
  ventricles are not grown at all. Here they are counted. On a head with ventricles of 154 mL the labels then
  miss 6.3 % of the dark voxels joined to the ventricles, with FreeSurfer's way 10.3 %; on three heads with
  smaller ventricles (11 to 44 mL) the two ways miss as many (within 0.4 %). So the correction stays the
  default: it is better where the ventricles are large, which is what the option is for, and no worse elsewhere.
- **FS-273**: more than 100 `-ri` files are written past a table of 100. Here the command ends with a
  message, in both modes.
- **FS-280**: `-VF` with a file that cannot be made crashes after the last registration, before the
  morph is written. Here a message, in both modes.
- **FS-1483**: a line of a `-ri` file that does not read keeps the previous line's numbers. Here it is
  an error that names the line.
- **FS-1486**: a head of unsigned 16-bit voxels is never blurred. Here it is blurred like the other
  types.

- **FS-343**: `-GSMOOTH` with `-INSERT` crashes where the smoothed atlas has no such structure yet. Here the
  structure is inserted.
- **FS-615**: `-T2MASK` crashes where a voxel outside the brain is left. Here the mask is made.
- **FS-1352**: `-cross-sequence` and `-RENORM_MAP` crash with an atlas that has no label above 100. Here
  every label is looked at.
- **FS-2320**: a missing T2 image is told as `(null)`. Here it is named.
- **FS-2321**: `-cross-sequence-new` with an earlier morph finds no voxel of any tissue, tells an error for
  each and changes nothing. Here the voxels are sorted by the morph.
- **FS-2322**: `-TWM` crashes without `-T`. Here it works.
- **FS-2323**: `-TL` with an earlier morph loses that morph: the registration starts where the temporal
  lobes' ended. Here the earlier morph is kept.
- **FS-2324**: `-NOBRIGHT` always crashes. Here a message, in both modes.
- **FS-2325**: `-INSERT` with several images gives the structure variances without an inverse, and the
  registration ends with an error. Here each image varies by itself.
- **FS-2326**: an output whose name is no morph's is not written after the whole registration, with status 0.
  Here the name is refused at once.
- **FS-2327**: `-LIKELIHOOD` takes the slope at a node near a first face of the head's volume from another
  place, and none near a last face. Here the node's own.
- **FS-2328**: an atlas that holds the head's derivatives beside its values: FreeSurfer does not make them and
  goes on with the values alone, or crashes with several images. Here the atlas is refused.
- **FS-2460**: after `-align` FreeSurfer draws the nodes to where their structures were found, but loses those
  places after its first step, a tenth of the way. Here they are kept.
- **FS-2465**: after `-L` or `-X`, FreeSurfer takes the nodes on the grid's outer faces for folded ones
  whenever it undoes folds, and draws the border inwards. Here the border stays. recon-all's longitudinal
  call makes no folds to undo (measured on one time point), so its result does not change.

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

These times are of an earlier build (2026-12-21). The present one (2026-12-30), a run of each in turns on one head
(ds000005), on a machine that other jobs were using, so a first estimate:

| Threads | the build of 2026-12-28 | larmorx, by default | larmorx, `reproduce` |
|---|---|---|---|
| 1 | 129 s | 68 s | 187 s |
| 4 | 40 s | 24 s | 59 s |
| 8 | 30 s | 19 s | 48 s |

Four things save the time. A look at the nodes' places gives their energy and the direction of the next step in one
pass, as both need the same volumes and brightnesses. A search for a step's size tries several sizes in one pass: along a line the
volume of a cell is a cubic, whose four numbers are made once. A direction that is smoothed over 6 or 13 nodes is made on a coarser grid, and a
cubic spline puts the rest between, within 0.005 % of the full sum. And a step that is taken back keeps its direction for
the next one.

recon-all's longitudinal call for one time point (ds000114, `-levels 2 -A 1 -L`) took 19 s on four threads
on a machine that other jobs were using; FreeSurfer's program took 26 min on four threads in the recorded run (a first
estimate: the two did not run beside each other).

The processor's widest vectors are used where they help (AVX2 on Intel and AMD processors since 2013 to
2017, AVX-512 on many newer ones). The program asks the processor once and takes the copy of its
loops compiled for it; the result is the same bytes on all of them, and there is nothing to set.

The clean room's peak memory is 988 MiB for recon-all's whole call at eight threads (946 MiB at four). FreeSurfer's is
1,277 MiB at eight threads, for the call shortened to one step per registration.
