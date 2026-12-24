# `mris_sphere` as a black box: FreeSurfer's own spread, and a candidate against it

**Open to the clean-room implementer** of [`specs/freesurfer-mris-sphere.md`](../../../specs/freesurfer-mris-sphere.md):
`sphere.py` holds no FreeSurfer code and no description of its source; it runs the official programs through the
oracle-output cache and compares files. The model that checked the spec's text lies in
`../freesurfer-mris-sphere-spec-check/`, **closed** to the clean room.

```sh
T=validation/investigations/freesurfer-mris-sphere-compare/sphere.py
B="scripts/orchestration/boxed.sh 3 python -P $T"       # PYTHONPATH=validation/src, OPENBLAS_NUM_THREADS=1
$B heads                                                 # the six recorded heads and their files
$B queue --variants e1,e2 --call full --after            # FreeSurfer's runs, one command line each (minutes to half an hour)
$B job --head ds005454-sub-16 --variant e1 --call quick --hemi rh --threads 1 [--after]     # one of them
$B base                                                  # the atlas's values at the recorded registrations (once)
$B band --write                                          # every finished run against the recorded one: band.json
$B limits --runs 3                                       # FreeSurfer's pooled averages, margins, limits
$B measure <reference sphere> <other sphere> <original surface>
$B cli [--candidate '<command line>'] [--show 5]         # 25 short command lines on fsaverage4's surfaces
$B diagnostics [--candidate '<command line>'] [--show 10]  # -v, -w, -debug, -expand: 20 calls against a prebuilt program (`expand*`: the candidate's default mode)
$B candidate --head <head> --hemi lh --call full --input recorded --tag <tag> --candidate '<command line>' --threads 4 --after
$B trial --tag <tag> --candidate '<command line>' --threads 4 --after        # every surface, call and input, the rule
$B forms --head <head> --hemi lh --calls full --variants cand-<tag>-recorded [--show 5]
$B speed --head <head> --hemi lh --calls full,quick --threads 1,4,8 --candidate '<command line>'
```

- **Inputs**: the recorded heads' files (`<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/`), read only.
  Every run has its own folder under `<workspace>/oracles/inputs/fs-sphere-compare/<head>/<variant>/<call>-<hemi>/`, with
  `run.log` (every program's output) and the marks `DONE-sphere`, `DONE-after`.
- **Variants**: `e<k>` the last bit of the coordinates of 1 % of the inflated surface's vertices, up or down;
  `u<k>` one unit of noise in `brain.finalsurfs.mgz` and recon-all's steps from it to the inflated surface, on the
  recorded mesh; `s<k>` another `-seed`; `t<n>` the recorded files again.
- **`--after`** (full call): recon-all's `mris_register`, `mris_jacobian`, two parcellations (`mris_ca_label`), and the
  atlas's sulcal depth and curvature painted at the registered vertices (`mrisp_paint`); (quick call): `mris_fix_topology`.
- **Measures**: the spec's §6.2. The original surface's distances (2,000 fixed vertices, every vertex within seven
  edges, 370,000 pairs) are computed once per surface, 20 seconds, and kept.
- **A candidate** is given recon-all's arguments after its own, in the run's `scripts` folder. `trial` runs it on
  the recorded inputs with three seeds (full call: `-seed` 1234, 1, 2) and on three inputs (quick call: `recorded`, `e1`, `e2`), 72 runs, compares each with FreeSurfer's run
  with the same arguments and input, and prints the rule of the spec's §6.3 item by item once every run is there.
- Run it in a memory box; give `job` 3 GiB (`mris_ca_label` takes 2.5 GB on the largest surface: a box that kills it is not an answer of FreeSurfer). No command sets a diagnostic level: the official program's licence
  check would print the licence file.

Results: `band.json`; the spec's §6.4 holds the tables and what they show.
