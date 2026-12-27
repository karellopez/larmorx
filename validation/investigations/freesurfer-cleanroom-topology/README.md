# `mris_fix_topology`'s clean room beside the official program

What the implementer of `crates/larmorx-fs-topology` compared with FreeSurfer's official program while writing it, all from outside: files, printed lines, exit statuses. Open to clean rooms. The judging rule and the
runs with other seeds are the open tool's, [`../freesurfer-mris-fix-topology-compare/`](../freesurfer-mris-fix-topology-compare/README.md).

```sh
export PYTHONPATH=validation/src
B="scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-topology/beside.py --program '<command line of larmorx: a program's name and its arguments follow>'"
$B recorded [--heads ds005454-sub-16] [--threads 4]        # recon-all's call on the recorded hemispheres: the four files and every line of the run
$B one --head ds005454-sub-16 --hemi lh -- -niters 0 -patches 400 -correct_defect 11 -seed 3   # both programs on one call: the lines, first patches by their fitness
$B patches --head ds005454-sub-16 --hemi lh --defect 6 -- -niters 1       # `-save`: each first patch as it is made, smoothed and fitted, bit by bit
LARMORX_KEEP_TOPOLOGY=<folder> cargo test --release -p larmorx-fs-topology --test fix_topology; $B balls --folder <folder>   # the crate's own small cases by the official program
```

- Every official run goes through the oracle-output cache; `beside.py` refuses any option it does not know to be harmless (a debugging option of an official FreeSurfer program prints the licence file).
- **One term at a time**: `-mri 0 -curv 0 -unmri 0` leaves the curvatures alone in the printed fitness, six decimals of it, over a thousand first patches a run (`-niters 0 -patches 1000`): the way each rounding was found.

## Results (relay 1, 2026-12-25; `reproduce`)

- **The corrected surface and the three defect files are FreeSurfer's, bit for bit, on the twelve recorded hemispheres** (the surface's provenance aside), and every line of the runs on nine; on the other three one generation's line each differs in its last digit.
- 2,000 of 2,000 first patches of five defects have FreeSurfer's fitness to the sixth decimal; four small balls with a handle and a fold (`tests/fix_topology.rs`) its files and lines.
- **Open.** One term at a time, over 6,012 first patches of three large defects (seeds 3 to 6): four patches differ in the intensities' term (one of them in the curvatures' too), by 1e-6 to 1e-3; a fifth differs in
  all four terms, so its shape or its place does. The generations' lines that differ on three hemispheres are of this kind. No kept patch of the twelve hemispheres is touched.
- The program is not in larmorx's command line yet (it refuses, by name, the options it does not do): until it is, `--program` is a small runner of `larmorx_fs_topology::run`.
