# freesurfer-mri-ca-label-spec-check: a model of `mri_ca_label`'s text (CLOSED to the clean room)

**Closed to the clean room of `mri_ca_label`**: written by the spec writer (track E, relay 44, 2026-12-23), who has read FreeSurfer's
source. What the clean room may use is the spec, the open tool
[`../freesurfer-mri-ca-label-compare/`](../freesurfer-mri-ca-label-compare/README.md) and FreeSurfer's programs as black boxes.

- `model.cpp`: §4.2 to §4.11 of `specs/mri_ca_label.md` for recon-all's call, first written from the text alone, then corrected together with the
  text where FreeSurfer's own step volumes differed. Not a port: plain loops in double precision, whole volumes. The renormalisation itself
  (`specs/freesurfer-mri-ca-register.md` §4.9) is not modelled: its atlas comes from FreeSurfer's `-write_renorm`.
- `orders.py`: prepares a head, runs the model, compares it with FreeSurfer's labels, and keeps the labels of other random orders
  as the variants `o<k>` of the open tool.

What it showed: the text's five corrections (the spec's head), and with them FreeSurfer's labels bit for bit on all six recorded heads where the model draws
FreeSurfer's own random orders (seed -1); with other seeds, how much the order of the visits decides (the spec's §7.3). Results: the spec's §7.4.

## The renormalisation with a linear transform (relay 49, 2026-12-24)

`linear.cpp`: `specs/freesurfer-mri-ca-register.md` §4.9a, what `mri_ca_label -align <image> <affine> <atlas> <out>` does from `renormalizing input #0` to the last structure (built with `../freesurfer-volume-probe/build.sh`, which brings ITK's `vnl_qr`; its input
files are named at its head). FreeSurfer's run ends there with `EXIT_AFTER_INT=1`. **ds000005-sub-01 (274 lines) and ds005003-sub-RS001 (273): 0 lines differ**, matrices to five decimals and voxel counts included. One thing the text had left open: the atlas voxel's sums are single precision throughout (in double: one voxel of 19,233 in one structure, the third decimal of three matrices).

With a third argument (the factor of the first distances: 0 for the official program's, FS-1804) the lateral ventricles first take the start of `-bigventricles` (§5.18 of `specs/mri_ca_label.md`, relay 50): 348 and 554 lines of two small images, 0 differ. The signed distances and Powell's method are FreeSurfer's own functions there, called by name (their
texts are elsewhere); everything between them is the model's.

## The options (relay 50, 2026-12-24)

`options/`: plain Python models of `specs/mri_ca_label.md` §5's options, and `options/check.py`, which runs FreeSurfer's program through the oracle cache on small images (32³, the replica probes' and noise on them, from fixed seeds) and compares every voxel, every number of the atlases written and every line printed:

    scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-mri-ca-label-spec-check/options/check.py [iter smooth histo filter grow wmsa images aqueduct]

| Files | The text |
|---|---|
| `gca.py`, `hist.py`, `base.py` | the atlas file, the histogram functions, the voxel's place, §4.2 |
| `renorm.py` | §5.17: `-renormalize_iter`, `-cross-sequence`, `-cross-sequence-new` |
| `gsm.py`, `histnorm.py` | §5.20 `-gsmooth`, §5.19 `-histo-norm` |
| `lap.py`, `edits.py`, `wmsa.py` | §5.2 `-f`, §5.6 `-e` and §5.7 `-expand`, §5.9 `-wmsa` |
| `probs.py`, `aqueduct.py` | §5.15's images, `-mri` and `-normpd`, §5.14 `-sa-aqueduct` |
| `late.py` (relay 53; `check.py late`) | §5.1 `-nowmsa`, §5.4 `-wm`, §5.8 `-bigventricles`, §5.10 `-fcd`, §5.11 to §5.13 (white matter by the putamen, labels of another segmentation, `-vent-fix`), §5.16 mixtures; `check.py surf`: §5.9 with surfaces (`surfdist.cpp`, built like `several.cpp`, its name in `SURFDIST`: FreeSurfer's own distances) |
| `several.py`, `several.cpp` (relay 52; built with `../freesurfer-volume-probe/build.sh`, its name in `SEVERAL`) | §4.14: two and three inputs: the first labelling and §4.7, the densities, `-e`'s cortex, `-expand` |

**2026-12-24: 50 comparisons, 0 with a difference** (8 minutes at one thread). **2026-12-25, `several`: 20 comparisons, 0 with a difference; `late`: 86, 0 with a difference** (2 minutes); `surf`: 6, `two` (`-bigventricles` and `-fcd` with two inputs, §4.14 item 7): 4, `gradients` (§4.14 item 9; `gradframes.cpp` built likewise, its name in `GRADFRAMES`): 5, 0 with a difference. FreeSurfer's older renormalisation ends only with an atlas that has a label above 100 with one clear peak (FS-1352): `check.py` keeps one in its images.
