# mri_ca_label (every voxel of a head labelled with its brain structure)

`lx.freesurfer.mri_ca_label` (command line `larmorx freesurfer mri_ca_label`) gives every voxel of a head
the brain structure it belongs to, as FreeSurfer 8.2.0's `mri_ca_label` does: the hippocampus, the
thalamus, the ventricles and the others, the cortex and the white matter among them. recon-all's classic
stream runs it once per subject, on the head that `mri_ca_register` has registered to the atlas. The
result, `aseg.auto_noCCseg.mgz`, holds the subcortical labels. FreeSurfer's program takes 20 to 35
minutes for it.

The method is Fischl et al.'s (2002, "Whole brain segmentation: automated labeling of neuroanatomical
structures in the human brain", Neuron 33:341-355). A voxel takes the structure that is most likely by
three things together: how bright the voxel is, how often each structure was at that place in the
atlas's training heads, and which structures lie beside it. Rules about single structures and small
stray pieces follow.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

`mri_ca_label` has one port in `pip install larmorx`, **the clean room** (`crates/larmorx-fs-atlas`,
Apache-2.0). It was written from [`specs/mri_ca_label.md`](../../specs/mri_ca_label.md), a description
of what the whole program does, by an author who never read FreeSurfer's source
([PROVENANCE](../../crates/larmorx-fs-atlas/PROVENANCE.md)), and is built for speed.

`implementation="clean-room"` runs it. `"replica"` runs FreeSurfer's exact replica, the program of a
package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/` until its first release),
and `"auto"` (the default) takes the replica where that program is found. Without it `"replica"`
raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

Its labels are FreeSurfer's, voxel for voxel: on six heads with four versions of each, after every step
of the method, with thirteen other morphs of each head, and with the options below, on a small atlas and on
real heads with FreeSurfer's own atlas ([the record](../validation/freesurfer-mri-ca-label-clean-room.md)). FreeSurfer visits the voxels in random
orders that it draws from a fixed seed, and the labels depend on them: the clean room visits them in the
same orders. The result is the same at any thread count and on every processor.

## `mri_ca_label`

### Python (`mri_ca_label`)

`lx.freesurfer.mri_ca_label(image, transform, atlas, output=None, *, align=False, prior=None, relabel_unlikely=None, neighbours=True, hippocampus=True, hypointensities=True, hemisphere=None, cerebellum=True, max_passes=None, label_intensities=(), mask=None, options=(), implementation="auto", rounding="auto", upstream_defects="fix", n_threads=1)`

```python
import larmorx as lx

atlas = "/usr/local/freesurfer/average/RB_all_2020-01-02.gca"
# recon-all's call, from the subject's mri folder
r = lx.freesurfer.mri_ca_label(
    "norm.mgz",
    "transforms/talairach.m3z",
    atlas,
    "aseg.auto_noCCseg.mgz",
    align=True,
    prior=0.5,
    relabel_unlikely=(9, 0.3),
    n_threads=8,
)
r.labels.data             # each voxel's structure, FreeSurfer's label numbers
r.label_intensities[17]   # how the left hippocampus's brightness was matched: name, scale, offset, peak
r.files                   # {"labels": ..., "label_intensities": ...}
```

`image` and `mask` are paths or in-memory images (an `lx.Image`, a nibabel image, an `(array, affine)`
pair). `.mgh` and `.mgz` files are read as they are. Any other file is loaded with `lx.load` and its
first volume used. `transform` is a morph of `mri_ca_register` (`.m3z`), a linear transform from voxels to
voxels (`.lta`), or `None` for an image already on the atlas's grid. `atlas` is a `.gca` or `.gcz` file:
FreeSurfer's data, which larmorx does not ship.

With `output`, an `.mgz` or `.mgh` file, the call writes the labels there and, with `align`, the label
intensities beside it (`<name>.label_intensities.txt`). The folder is created. Without `output` nothing
is written.

`options` takes any option of the table below that has no argument of its own, as the command line takes
it: `options=("-write_probs", "probabilities")`. The files it names are looked for, and written, in the
output's folder unless their path is absolute.

The result is a `CaLabelResult`:

| Field | What |
|---|---|
| `labels` | each voxel's structure on the head's grid, an `lx.Image` |
| `label_intensities` | per label how its brightness in the atlas was matched to the head's; empty without `align` |
| `log` | the program's standard output |
| `files` | the files written, by what they hold |
| `implementation` | what computed the result (the clean room) |

A run that fails raises `RuntimeError` with the program's messages, and a missing input
`FileNotFoundError`.

### Options of `mri_ca_label`

`None` leaves FreeSurfer's default. Option names are read without case, as FreeSurfer reads them.

| `mri_ca_label` | Python | Notes |
|---|---|---|
| `<input>` | `image` | the head, one volume |
| `<transform>` | `transform` | a morph, a linear transform from voxels to voxels, or `none` |
| `<atlas>` | `atlas` | the atlas, `.gca` or `.gcz`, of one contrast, or of T1 and proton density (or FLASH images), whose brightness is then computed for the head's sequence and the head scaled to it |
| `<output>` | `output` | the labels, whole numbers with FreeSurfer's colour table |
| `-align`, `-align-after`, `-align-cross-sequence` | `align` | the atlas's brightness first matched to the head's, structure by structure; with a linear transform each structure is first moved onto the image by a search of its own |
| `-prior <v>` | `prior` | how much the structures beside a voxel count (1; recon-all: 0.5) |
| `-relabel_unlikely <size> <p>` | `relabel_unlikely` | labels rarer than `p` at their place given up where a window of that size gains by it |
| `-nogibbs` | `neighbours=False` | each voxel by itself |
| `-n <n>` | `max_passes` | the most passes over the voxels; FreeSurfer's number is of those after the first (200), Python's of all |
| `-nohippo` | `hippocampus=False` | without the rules about the hippocampus and the amygdala |
| `-nowmsa` | `hypointensities=False` | no white matter hypointensities labelled |
| `-lh`, `-rh` | `hemisphere` | `"left"` or `"right"`: the other side's structures taken out of the atlas |
| `-nocerebellum` | `cerebellum=False` | brain stem and cerebellum taken out of the atlas |
| `-ri <file>`, `-read_intensities <file>` | `label_intensities` | an earlier run's label intensities applied to the atlas; of several files the means |
| `-m <file>` | `mask` | labels where it is below 1 set to 0 |
| `-r <file>` | `options` | labels to start from: only the passes among the neighbours follow (`-nogibbs` has no hold on them); the output is this file with the new labels |
| `-a <n>`, `-regularize <v>`, `-regularize_mean <v>`, `-novar`, `-lscale <label> <v>` | `options` | the atlas's means smoothed, its variances and means drawn together, one variance for all, a label's means scaled |
| `-gsmooth <mm>` | `options` | the atlas smoothed by a Gaussian first |
| `-renormalize_iter <w> <n>`, `-cross-sequence`, `-cross-sequence-new`, `-histo-norm` | `options` | the atlas's brightness by the head's own histogram at the places where the atlas is sure of a label; the same with `-a 2 -regularize 0.5`; by three tissues; by the histograms of FreeSurfer's own subjects whose images are most like the head (`label_scales.dat`, from the output's folder or `FREESURFER_HOME`) |
| `-vent_topo_dist <v>`, `-vent_topo_volume_thresh1 <v>`, `-vent_topo_volume_thresh2 <v>` | `options` | which small pieces of the ventricles stay |
| `-insert-from-seg <file> <label> ...`, `-cblum-from-seg <file>` | `options` | the labels named, or the cerebellum's, taken from another segmentation |
| `-insert-wm-bet-putctx <n>` | `options` | white matter put between putamen and cortex |
| `-sa-insert-from-seg`, `-sa-cblum-from-seg`, `-sa-insert-wm-bet-putctx` | (command line only) | the same three on a file of labels, and nothing else |
| `-example <T1> <segmentation>`, `-renormalize <file>` (`-renorm`) | `options` | the atlas's brightness taken from a labelled head, or from a list of labels and intensities |
| `-flash`, `-flash_parms <file>` | `options` | the atlas's brightness computed for the head's sequence from the atlas's T1 and proton density; the T1 and proton density of some labels |
| `-h`, `-heq <file>`, `-conform` | `options` | the head scaled to the atlas as `mri_em_register` does; its histogram matched to another image's; resampled to 256 voxels of 1 mm first |
| `-wm <file>`, `-fwm <file>` | `options` | white matter taken from another segmentation after the first labelling; `-fwm`: these voxels keep it through the passes |
| `-expand`, `-bigventricles` | `options` | the lateral ventricles grown into dark voxels beside them; the four ventricles grown ten times into voxels nearer to their brightness in the image, for a head with large ones |
| `-vent-fix <steps> <most> <n>` | `options` | the ventricles grown into the unlabelled holes beside them: at most `steps` steps (below 1: no limit) and about `most` voxels, through 6, 18 or 26 neighbours (`n` 1, 2 or 3) |
| `-sa-vent-fix <steps> <most> <n> <in> <mask> <out>` | (command line only) | the same on a file of labels, and nothing else |
| `-wmsa` | `options` | white matter hypointensities found once more: deep white matter as dark as they are, then three growths. The atlas needs classes of both sides' hypointensities (78, 79) and caudates; recon-all's has them of no side |
| `-surf <folder> <name>` | `options` | with `-wmsa`: cortex more than 1.5 mm inside `<folder>/lh.<name>` or `rh.<name>` that is as dark as the hypointensities becomes one first |
| `-tl <atlas>` | `options` | the thin white matter of the temporal lobe labelled with an atlas of its own. FreeSurfer's program always crashes in this step, so no result of its exists to compare with |
| `-sa-aqueduct <labels> <image> <out>` | (command line only) | the aqueduct (label 540) found in a file of labels, from the fourth ventricle to the third, and nothing else |
| `-f` | `options` | the head weighted by its second derivative along its gradient, written as `filtered.mgz` with the weights (`lap.mgz`), and nothing else; the exit status is 1, as FreeSurfer's |
| `-e 1` | `options` | white matter beside a pallidum that is nearer to it in brightness becomes it; cortex and white matter made again at their edges |
| `-fcd` | `options` | dysplasias looked for: white matter hypointensities, and white matter as dark as cortex, labelled as hypointensities outside the white matter |
| `-write_probs <name>` | `options` | `<name>.mgz`: each voxel's three likeliest labels, each followed by its share; `<name>000.mgz`, ...: for each pass how unlikely each label was |
| `-write_likelihood <file>`, `-wmsa_probs <name>` | `options` | minus the logarithm (base 10) of how likely each voxel's intensity is for its label; each voxel's prior of a hypointensity |
| `-mri <file>` | `options` | the image of the atlas's likeliest labels written, and nothing else done; `-lh`, `-rh`, `-nocerebellum`, `-nowmsa`, `-gsmooth`, `-a`, `-example` and `-flash_parms` change it |
| `-w <n> <stem>`, `-pregibbs <file>` | `options` | the labels after the steps written as volumes |
| `-write_renorm <file>`, `-read_renorm <file>`, `-save_gca <file>` | `options` | the atlas with its brightness matched, written or read |
| `-tr`, `-te`, `-alpha` | `options` | written into the output's header |
| `-sd <folder>`, `-rusage <file>` | `options` | FreeSurfer's subjects folder; the resources used written to a file |
| `-threads <n>`, `OMP_NUM_THREADS`, `--n-threads` | `n_threads` | the result does not depend on it. Without any of them the command uses every logical CPU |
| `--help`, `--usage`, `-u`, `-?`, fewer than four names | (command line only) | FreeSurfer's help |
| `--version`, `--all-info` | (command line only) | FreeSurfer's version lines |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

Options without an effect in FreeSurfer 8.2.0 (`-pthresh`, `-niter`, `-no_old_renormalize`,
`-nobigventricles`, `-debug_voxel`, `-debug_node`, `-debug_prior`, `-debug_label`, `-v`) are accepted with
FreeSurfer's messages. `-l` ends the command with FreeSurfer's message that it is not supported.

**Several inputs**: an atlas of several images (of FreeSurfer's own only `wmsa_new_eesmith.gca`; recon-all does not use it)
takes as many volumes before the transform, on one grid: `mri_ca_label T1.mgz T2.mgz PD.mgz talairach.m3z atlas.gca out.mgz`.
They are held in the first one's voxel type. `-normpd` scales the second of two. An atlas that also asks for the images'
derivatives makes them itself. By default the second image's structures are found in volumes of bytes too (FS-341), every image's means are
fitted by its own (FS-279), and the derivatives of several images are made, where FreeSurfer crashes (FS-342).

The environment: `USE_PARTIAL_VOLUME_STUFF` set looks for voxels that hold two structures; `BUILD_GCA_HISTO` set prints how many
nodes of an atlas hold one label, two, and so on, and nothing else.

### Examples of `mri_ca_label`

recon-all's call, from the subject's `mri` folder:

```bash
larmorx --n-threads 8 freesurfer mri_ca_label -relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z $FREESURFER_HOME/average/RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz
```

The labels keep FreeSurfer's colour table where `FREESURFER_HOME` names a FreeSurfer installation (the
table is `FreeSurferColorLUT.txt` there).

### Defects of FreeSurfer's program

Corrected by default. `upstream_defects="reproduce"` (`--upstream-defects reproduce`) gives FreeSurfer's
behaviour where it has one ([the register](upstream-defects.md)). recon-all's call meets none of them.

- **FS-271**: an option without its value. FreeSurfer reads past the end of the command line. Here the
  command ends with a message.
- **FS-332**: `-insert-wm-bet-putctx`. FreeSurfer's output loses its colour table and its command lines
  after an error message. Here it keeps them.
- **FS-1426**: `-wm`, `-fwm`. FreeSurfer reads any segmentation as one of bytes. Here it is read by its type.
- **FS-1427, FS-1428**: `-fcd`. FreeSurfer gives every hypointensity the left side's label and compares white
  matter with the left cortex twice, which finds nothing. Here both are the voxel's own side's.
- **FS-1431, FS-1432**: `-e`. FreeSurfer compares a voxel with the class of a neighbour's label in place of its
  own, and gives left labels to unknown voxels away from any tissue. Here a voxel is compared with its own
  label's class, and such voxels stay unknown.
- **FS-1435, FS-1436**: `-wmsa`. FreeSurfer takes the caudate's covariance for the white matter's, and crashes on
  white matter outside the atlas. Here the white matter has its own, and such voxels keep their labels.
- **FS-2191**: `-wmsa_probs`. FreeSurfer's image holds the prior of one hypointensity label. Here it holds their sum.
- **FS-2190**: `-gsmooth`. FreeSurfer loses the training counts of the atlas's prior points. Here they are kept.
- **FS-2192**: `-mri`. Where the atlas has no class of the likeliest label FreeSurfer leaves the head's own
  intensity. Here the image is 0 there.
- **FS-1352**: `-renormalize_iter`, `-cross-sequence`. FreeSurfer crashes with every atlas that has no label above 100,
  recon-all's among them. Here every label is looked at.
- **FS-1354, FS-1355**: `-histo-norm`. FreeSurfer scales the labels its list does not hold by memory contents, and
  leaves the first subject out of an average. Here such labels keep their intensities, and every subject counts.
- **FS-1438, FS-1439**: `-sa-aqueduct`. FreeSurfer crashes without a third or fourth ventricle, and writes past a short
  colour table. Here the aqueduct ends, and the table is made longer.
- **FS-1440**: `-tl`. FreeSurfer's program always crashes. Here the step that its text describes is done.
- **FS-1804**: `-bigventricles` with `-align` and a linear transform. FreeSurfer lays the atlas's ventricles on the
  image's by their distances, but multiplies the atlas's own by a number it never sets (0 in its runs). Here they count.
- **FS-2198**: `-bigventricles` with an atlas of several inputs. FreeSurfer adds a label's covariances with the other inputs to
  its variance, so its deviation is wrong. Here it is the first input's own.
- **FS-608**: `-wmsa -surf` with a surface that lies outside the volume. FreeSurfer ends for want of memory. Here the
  message says why.
- **FS-291**: `-f`. FreeSurfer reads any head as one of bytes. Here a head of another type is refused.
- **FS-01**: FreeSurfer writes a zero byte after the text of an error. Here there is none.
- **FS-2190**: `-gsmooth`. FreeSurfer's smoothed atlas forgets how many voxels taught each point, so a label the point does
  not list can hardly be chosen there. Here the counts are smoothed too.
- **FS-2191**: `-wmsa_probs`. FreeSurfer's image holds the prior of one hypointensity class. Here it is the sum of them all.
- **FS-2192**: `-mri`. Where the atlas has no class FreeSurfer's image keeps the input's own values. Here it is 0 there.

- **FS-339**: a file that is no atlas. FreeSurfer's program crashes on some of them. Here the command ends with a message.

At its end the command names on standard error the defects that changed something in this run.

## Speed and memory

First measurements on one head (ds005454), beside many other jobs on the machine (2026-12-23): 15, 10 and
8 seconds at 1, 4 and 8 threads, where FreeSurfer's program takes about half an hour at any thread count.
The two will be timed in turns on a machine doing nothing else. With a linear transform in the morph's place
(`-align`, ds000005, 4 threads, 2026-12-25): 34 seconds, FreeSurfer's program two hours.

The clean room's peak memory is about 1.0 GiB, FreeSurfer's 2.0 GiB.
