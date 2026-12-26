# freesurfer-cleanroom-calabel: `mri_ca_label`'s program-level clean room against FreeSurfer (open)

The clean room of `specs/mri_ca_label.md` is `crates/larmorx-fs-atlas/src/ca/`. This folder holds what checks it; it holds
no FreeSurfer code. The official program runs as a black box through the oracle-output cache, and never with a diagnostic
setting.

- **`candidate/`**: the clean room as a program of its own, for the open tool
  (`../freesurfer-mri-ca-label-compare/calabel.py`): larmorx's own options first (`--upstream-defects fix|reproduce`,
  `--n-threads N`), then FreeSurfer's command line. `cargo build --release` in the folder; `fs-calabel-candidate`. With
  `LARMORX_CALABEL_TIMES=1` it writes the time of its parts on standard error.
- **`small.py --candidate '<command>' [--only <names>] [--show] [--jobs 4] [--mode fix|reproduce]`**: an atlas of 64³ voxels
  counted over ten training heads, two heads, a morph and an affine made by seeded random numbers and plain arithmetic;
  FreeSurfer's program beside the candidate on 158 command lines (the options, the inputs' types, the failures): every file
  byte by byte (the date in the volumes' command line apart), both streams (times and memory masked), the exit status.
  FreeSurfer takes 30 to 60 s a case once, then the cache answers. Where FreeSurfer crashes, its lines count as far as it
  had written them.
- **`heads.py fs|compare --candidate '<command>' [--only <names>] [--keep <folder>] [--jobs 3]`**: the options on the six
  recorded heads with FreeSurfer's own atlas (recon-all's, and two made from it: one with the brain stem under
  a number above 100, one of T1 and proton density, of which FreeSurfer 8.2.0 ships none). Each head's image is changed by the case's own seed (a ramp
  of 6 %, noise of 1.5), so nothing can be fitted to it beforehand. FreeSurfer takes 5 minutes to 2 hours a case once, at one
  thread; two at once need a box of 10 GiB. What was compared is kept with `--keep`.
- **`again.py --candidate '<command>' --out <folder> [--match <text>] [--jobs 4]`**: every labelling that FreeSurfer has already
  made for the trials of `mri_ca_register` (`oracles/inputs/fs-ca-register/<head>/<run>/label`), made again by the candidate:
  six heads, each with some seventy morphs. FreeSurfer's program does not run.
- **`tools/density.py`**: how the density's rounding was found (below).

Every command inside a memory box (`scripts/orchestration/boxed.sh 12 ...`), with `LD_LIBRARY_PATH` as the cache's key holds
it.

## Results (the reference machine, relay 41, 2026-12-23)

- **The six heads** (`docs/validation/freesurfer-mri-ca-label-clean-room.md`): on the recorded files, with voxels moved by one
  unit (twice) and with the last bit of 1 % of the morph's positions changed, 24 of 24 runs give FreeSurfer's labels voxel for
  voxel; on the recorded files after every step too (11 to 13 volumes a head), with the renormalised atlas and the label
  intensities byte for byte and the output line by line.
- **Every labelling FreeSurfer has made for `mri_ca_register`'s trials** (`again.py`; six heads, 423 runs with other morphs
  and images): 423 of 423 FreeSurfer's, every voxel, label intensity and line. Builds that already gave the six
  heads exactly differed on nine of these runs, one of them in 4,082 voxels, the others in eleven voxels at most, in one
  voxel after an early step or in one printed digit. They showed four things that the six heads had not: a node whose
  nearest voxel lies just past the volume's far face is left out of the morph's inverse; the atlas's histograms are summed
  with z outermost; the distance from a class is in single precision throughout; and the first labelling adds the
  prior's logarithm in single precision and rounds the sum to it.
- **`small.py`** (relay 45, 2026-12-25): 162 of 163 the same with `--mode reproduce`. The other: a file that is no atlas (FreeSurfer
  crashes, FS-339: the status is its own, what it prints before is not reproduced). `-bigventricles` with `-align` and an affine
  gave FreeSurfer's 1,268 lines, labels and four volumes at the first run, `-wmsa -surf` (made surfaces: round a hemisphere, with another
  volume's geometry, beside the volume) its 670 voxels. `-write_probs`' images, real numbers that show the last
  digit of every posterior, are FreeSurfer's bit for bit; they showed that every logarithm of a prior is the C library's
  single-precision `logf`, and an atlas computed by the FLASH equation that the peak of a too bright pallidum is a
  single-precision number.
- **`heads.py`** (relay 43, 2026-12-24): what reads the whole atlas or the whole image does not show on a small atlas. The
  options that were FreeSurfer's on every small case gave other labels on real heads: the means over the atlas were weighted
  without the training counts (`-e`, `-expand`), `-n` counted one pass too few, `-mri` was made before a side was taken out,
  `-wm` changed the ventral diencephalon, `-bigventricles`' label means have the priors alone as weights, and four roundings
  (an ill-conditioned class's variance, `-regularize 0.3`, the FLASH angle, the smoothed atlas's products) showed in the
  likelihoods' last digits. All cases are FreeSurfer's now, every file and line.
- Peak memory about 1.0 GiB, FreeSurfer's 2.0 GiB.
- Speed, **first estimates on a busy machine** (load about 28 on 32 threads; ds005454): 15.3, 9.9 and 8.1 s at 1, 4 and 8
  threads. FreeSurfer's program: 1,558, 1,758 and 1,944 s (the orchestrator's figures).

## How it is fast

FreeSurfer asks the transform, the class and the logarithms again at every question about a voxel. Here each is computed
once: a prior point's classes and the logarithms of its priors, a class's density and the logarithms of its neighbours'
shares. Then:

- **Labels unlikely at their place** (more than half of FreeSurfer's time). A voxel with its place's likeliest label, which
  the independent labelling gave it too, starts nothing, so one or two voxels in a hundred are visited. A window's gain is
  the sum of what each unlikely voxel in it adds, which is kept and only made again when a neighbour's label has changed.
- **The passes among the neighbours.** Every voxel's best label is computed once on all threads. A pass visits, in
  FreeSurfer's order, the voxels whose best label is another one, and those beside a voxel that has changed.
- **The random orders** are permutations of all 16.7 million voxels. The generator's numbers are one long subtraction, made
  64 bits at a time, and only the places of the voxels that can matter are followed: one bit per place says whether it
  holds one. On several threads several orders are made at once.
- **The morph's inverse** is filled as FreeSurfer fills it, additions in its order, four numbers of a voxel or sixteen voxels
  of a row at a time.

## The density's rounding

The first pass among the neighbours goes from the least sure voxel to the surest: `255 m / s`, cut to a whole number, `m` the
largest of the classes' densities times priors and `s` their sum. Where one class has everything `m = s`, and `(255 m) / m`
falls just below 255 for one `m` in seven, by the last bit of `m`. On a head this moves about one voxel; on the small atlas
with a hemisphere taken out, whose nodes have one class each, some twenty. `tools/density.py` tries 200 ways to compute `m`
on two such runs: those with `1 / (sqrt(2 pi) sqrt(v))` in front, the squared distance in single precision and glibc's
exponential give FreeSurfer's labels, every other one changes three voxels or more. Whether the distance is rounded at its
end or at each of its three operations shows on none of these runs, nor on the six heads; it shows on five of the
labellings of `again.py`, by one to eleven voxels, and there only single precision throughout gives FreeSurfer's.
