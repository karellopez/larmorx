# freesurfer-cleanroom-mris-ca-label: `mris_ca_label`'s program-level clean room against FreeSurfer (open)

The clean room of `specs/mris_ca_label.md` is `crates/larmorx-fs-atlas/src/cortex/`. This folder holds what checks it; it
holds no FreeSurfer code. The official program runs as a black box through the oracle-output cache, and never with an option
of debugging, of a watched vertex (`-v`) or with `-w` (`larmorx_validation.parity.freesurfer_words` refuses them: FreeSurfer
may then print its licence file). larmorx has these options from the specification; no run compares them.

- **`candidate/`**: the clean room as a program of its own: larmorx's own options first (`--upstream-defects fix|reproduce`,
  `--n-threads N`), then FreeSurfer's command line. `cargo build --release` in the folder; `fs-cortex-candidate`. With
  `LARMORX_CORTEX_TIMES=1` it writes the time of its parts on standard error.
- **`probe.py --candidate '<command> --upstream-defects {mode}' [--only <case,...>] [--random <n>] [--no-big]`**: the open probe
  (`../freesurfer-mris-ca-label-probe/compare.py`) in a work folder of its own, without the calls named above.
- **`heads.py recorded --candidate ...`**: recon-all's six calls on the six recorded heads, against the annotations and the lines that
  recon-all recorded; FreeSurfer does not run. **`heads.py changed --candidate ...`**: FreeSurfer beside the candidate on the same
  heads, every vertex of the surfaces moved and the sulcal depth with noise by the case's own seed: recon-all's call, atlases of two
  inputs, normalised ones, the options, an annotation that is read.

Every command inside a memory box (`scripts/orchestration/boxed.sh 8 ...`), with `LD_LIBRARY_PATH` as the cache's key holds it.

## Results (the reference machine, relay 45, 2026-12-25)

- **recon-all's 36 recorded calls** (six heads, two hemispheres, three atlases): every vertex, the colours and every line.
- **`heads.py changed`**: 12 of 12 FreeSurfer's. **The probe**: every call, and sixty atlases drawn at random.
- **Random testing** (`difftest`, three trials of 2026-12-25): the first some 700 calls showed two mistakes of the clean room, corrected
  since, and FS-340 (a vertex outside the segmentation's volume reads memory: two runs of FreeSurfer's program differ); of the 1,360 calls
  of the last none differs, 45 are undefined by FS-340.
- By default a difference always names its defect. On recon-all's calls one can show: FS-1685 (the small islands' likelihoods cut to
  whole numbers) changed 0 to 6 vertices of some 120,000.
- Peak memory 240 MB, FreeSurfer's 1,120 MB (recon-all's log).
- Speed, **first estimates on a busy machine** (load 48 on 32 threads; ds000005, left hemisphere, `aparc`): 1.29, 0.68 and 0.65 s at 1, 4 and
  8 threads. FreeSurfer's program: 11.8 s in recon-all's log.

## What FreeSurfer's runs showed where the text was silent

A vertex that no region fits has the number -1, which counts as a region of its own among the islands. An annotation that is
read (`-r`) brings its own colour table, which names the regions from then on, and is relabelled (`-long`) without the aseg; the mode
filter still counts by the atlas's table (FS-978, which therefore shows in this program). `-novar` comes after the covariances were
made usable. A density of 0 leaves `ERANGE` behind, which the classifier's next message shows.

## How it is fast

FreeSurfer searches two spheres and inverts a covariance for every likelihood. Here a vertex's place and its regions' classes are
found once, and every logarithm is a number in a list. The passes go through the vertices in a random order, each on the labels the
ones before it left, so they cannot be cut up between threads; but a pass changes one vertex in forty at most. So every vertex is judged
beforehand, all at once, and judged again at its turn only when a label within two steps of it has changed. The curvature's small
matrices are decomposed once a vertex in place of twice.
