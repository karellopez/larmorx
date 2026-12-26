# FreeSurfer version 8's networks: a design note

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source, as everything in this folder). A plan only, no code yet: by the user's order the
work begins when fMRIPrep is matched (`docs/next-steps.md`, "The order from here", step 4). Track A, relay 87, 2026-12-25.

`recon-all` 8.2.0 runs neural networks where the classic stream runs atlases: the skull (SynthStrip), the labels of the structures (SynthSeg), the registration to
MNI space (SynthMorph) and three small structures (the dura beside the middle cerebral artery, the venous sinuses, the entorhinal white matter). Everything else
of that stream is the classic programs', which larmorx has. **Eleven of the queue's fourteen programs are left** (`csvprint`, `mri_concatenate_lta` and `mri_diff`
are there), and `rca-surfreg --josa`, two more.

## The programs that are left

| Program | Kind | Runs networks | In the stream |
|---|---|---|---|
| `mri_synthstrip` (326 lines) | Python, PyTorch | 1 (and `--no-csf`'s) | the brain's mask |
| `mri_synthseg` (2,715) | Python, TensorFlow | 1; `--robust`, `--parc`, `--qc`, `--v1` and two of `--photo`: 6 more | the structures, their volumes |
| `mri_sclimbic_seg` (1,077) | Python, TensorFlow | 3 (its own default model is a fourth) | through the next three |
| `mri_mcadura_seg` (507), `mri_vsinus_seg` (673), `mri_entowm_seg` (180) | tcsh | through `mri_sclimbic_seg` | dura, sinuses, entorhinal white matter |
| `mri_synthmorph` (419, and 406 of its package) | Python, TensorFlow | affine, deformable (and rigid) | through the next two |
| `fs-synthmorph-reg` (1,001), `rca-talairach` (299) | tcsh | through `mri_synthmorph` | MNI152 warp, Talairach matrix |
| `mri_warp_convert` (1,005), `mri_compute_seg_overlap` (732) | C++ | none | inside the scripts above |
| `josareg`, `mris_register_josa` | tcsh, Python | 1 a hemisphere, on the sphere's map | only with `--josa` |

## The networks

Read from the weight files themselves. "Work": multiplications of one call, computed from the layers for the size named; time and memory (the address space the program reports): FreeSurfer's own on the
six recorded heads, 4 threads on the main machine, beside other work.

| Network | File | Weights used | Shape | Work | FreeSurfer's time and peak memory |
|---|---|---|---|---|---|
| SynthStrip | `synthstrip.1.pt`, 31 MB (two thirds is the training's own state) | 2.6 million, 10 MB | U-Net, 7 levels, 16 to 64 features, 3x3x3, leaky ReLU | 0.6 x 10^12 (192 x 256 x 192) | 13 to 25 s |
| SynthSeg | `synthseg_2.0.h5`, 53 MB | 13.2 million | U-Net, 5 levels, 24 to 384 features, ELU, batch normalisation, softmax over 33 labels; run twice (the head and its mirror image) | 2 x 1.3 x 10^12 (192 x 224 x 192) | 66 to 85 s; about 23 GiB |
| ScLimbic's three | 3.3 MB each | 0.8 million each | the same net with 3 levels | 0.05 to 0.5 x 10^12 | not timed |
| SynthMorph affine (and rigid) | 51 MB each | 12.8 million | 9 convolutions of 256 features at half size, the centres of 64 feature maps, a weighted least-squares fit | 2 x 0.5 x 10^12 | within `rca-talairach`'s 14 to 20 s; 10.8 GiB |
| SynthMorph deformable | `synthmorph.deform.3.h5`, **3,509 MB** | 877 million, but **26.6 million (106 MB) for one value of `-r`** (below) | U-Net, 5 levels of 256 features at half size, run in both directions; the field integrated in 7 steps | 2 x 20 x 10^12 | most of `fs-synthmorph-reg`'s 281 to 384 s; 19.5 GiB |
| JOSA (lh, rh) | 13 MB each | 3.2 million | 2-D U-Net of 128 features on a 288 x 544 map | small | not recorded |

**The large file is a small network in disguise.** Its layers make the U-Net's weights from the one number `-r` (how smooth the warp shall be): each kernel is a
matrix times 32 values, plus a constant. `recon-all` never gives `-r`, so the kernels are always the same 106 MB. larmorx can work them out once, keep them beside
the file (named by the file's SHA-256 and the value of `-r`), and never load 3.5 GB again. This changes nothing in the result.

## What inference needs: one small crate, `larmorx-nn`

- **Layers**, all of them: convolution in 3-D and 2-D (3x3x3, 5x5x5 for SynthSeg's quality score, 1x1x1; stride 1; "same" borders), maximum pooling by 2, nearest up-sampling by 2,
  concatenation, leaky ReLU, ReLU, ELU, softmax, batch normalisation with fixed means, dense layers, argmax and one-hot; from voxelmorph the linear resampler, the composition
  of warps and the integration by squaring. No training, no gradients, no graph: each network is a plain Rust function.
- **Readers of weights:** Keras' HDF5 through `larmorx-hdf5` (to check: every file's layout); PyTorch's archive with a reader of our own that takes names, shapes and
  numbers and refuses everything else, so that no pickled code can ever run.
- **An engine of our own** rather than `tract` or `burn`: so few layers, control of memory, and one answer for any number of threads and any processor (hard rule 5; whether
  either gives that is to be read in their documentation when the step begins: not looked up for this note). The kernel is one loop over 3x3x3 blocks, through `larmorx_core::wide` (the same bits in every width).
- **Memory is the hard part.** A map of 256 features at half size is 2 GiB, and SynthMorph's upper levels join two. TensorFlow holds them whole. Going
  through the upper levels in slabs, a few planes at a time through several layers, holds one full map and thin slabs of the others: aim at 6 GiB or less.
- **Around the networks** the programs use SciPy (labelled regions, distance transform, Gaussian filter, linear interpolation), numpy's percentiles and FreeSurfer's Python package `surfa` (MIT:
  conforming, resampling, warps' files). `larmorx-ndimage` has most of the first; what they use of `surfa`'s 11,000 lines (volumes, their geometry, affine transforms, warps, the largest region) is new.

## How a result is judged

As decided on 2026-10-19: equivalence, not equal bits. TensorFlow and PyTorch choose their kernels by processor and share sums among threads, so
FreeSurfer's own bits are one machine's. First, therefore, **FreeSurfer's own spread**, on the six recorded heads: 1, 4 and 8 threads, and the processor's widest instructions switched off
(`ONEDNN_MAX_CPU_ISA`). larmorx's labels, masks and warps must lie within it (voxels that change label, the structures' volumes, the warp's distance in mm), then the whole stream's
end (thickness, volumes). The replica takes sums in the order the layer is written; each layer is also checked alone against the installed TensorFlow and PyTorch.
The steps around the networks (conforming, resampling, the largest region, the files) are compared byte for byte, with the network's output taken from FreeSurfer's.

The clean rooms: the same networks' weights, the published descriptions (SynthStrip, SynthSeg, SynthMorph, ScLimbic and JOSA have papers; for the three small structures' networks one is still to be found), an engine built for speed (fewer multiplications by
Winograd's method, half-size numbers where the spread allows it, the slabs above).

## Licences

- The programs: FreeSurfer's licence; so `larmorx-freesurfer-networks`. SynthSeg, voxelmorph and neurite are Apache-2.0, `surfa` MIT, TensorFlow and Keras Apache-2.0,
  PyTorch BSD-3-Clause: what is translated from them may go into the main package with their notices (`third-party.md`, TP-12, P-07).
- **The weights are data under FreeSurfer's licence** (its Part B covers "software and/or data"; the files carry no terms of their own). The plan's rule 3 holds: larmorx ships none; it reads those of an installed FreeSurfer, or fetches
  each file from FreeSurfer's own server on first use and checks its SHA-256. The 106 MB of the deformable network are made on the user's machine, so no changed copy of
  FreeSurfer's file is handed out.

## The order

| Step | What |
|---|---|
| 1 | FreeSurfer's own spread; `larmorx-nn` with SynthStrip's layers and the `.pt` reader; `mri_synthstrip` complete |
| 2 | ELU, batch normalisation, softmax, the HDF5 weights; `mri_synthseg` with its default network, then `--robust`, `--parc`, `--qc`, `--photo`, `--v1` |
| 3 | `mri_sclimbic_seg`, `mri_compute_seg_overlap` and the three scripts |
| 4 | SynthMorph: affine and rigid, `rca-talairach`; then the deformable network with its memory, `mri_warp_convert`, `fs-synthmorph-reg` |
| 5 | the whole v8 stream on the six recorded heads; `josareg` |

`mri_warp_convert` and `mri_compute_seg_overlap` need no network: they can fill any free place before that. SynthStrip first because it is the smallest and useful alone; SynthMorph last because it is
fifteen times the others' work.

**For the user, when the step begins:** whether larmorx may fetch the weights by itself on first use (about 3.7 GB for a whole v8 run, once), or only with an explicit command
(`larmorx freesurfer fetch-models`), which is what I would choose: nothing large is ever loaded without having been asked for.
