# `mris_register` as a black box: FreeSurfer's own spread, and a candidate against it

**Open to the clean-room implementer** of [`specs/freesurfer-mris-register.md`](../../../specs/freesurfer-mris-register.md): `register.py`
holds no FreeSurfer code and no description of its source; it runs the official programs through the oracle-output cache and compares files. The
model that checked the spec's text lies in `../freesurfer-mris-register-spec-check/`, **closed** to the clean room.

```sh
T=validation/investigations/freesurfer-mris-register-compare/register.py
B="scripts/orchestration/boxed.sh 3 python -P $T"       # PYTHONPATH=validation/src, OPENBLAS_NUM_THREADS=1
$B queue --variants e1,a1,e2,a2,e3,a3,r1                       # FreeSurfer's runs, one command line each (6 to 20 minutes)
$B job --head ds000228-sub-pixar008 --variant e1 --hemi lh --threads 1     # one of them
$B band --write                                          # every finished run and pair measured: band.json
$B limits; $B tables; $B chance                          # the rule's limits, FreeSurfer's runs, the rule's chances
$B candidate --head <head> --hemi lh --input recorded --tag <tag> --candidate '<command line>' --threads 4
$B queue --variants e21,e22,e23,e24,e25,e26,e27           # FreeSurfer's own runs a new trial needs beside the candidate's
$B trial --tag <tag> --candidate '<command line>' --threads 4               # 84 runs on e21 to e27, the rule of the spec's §6.3 item by item (item 5: version 2)
$B band --new                                            # those runs measured against FreeSurfer's twelve and each other: band-new.json (they set no limit)
$B trial --tag <tag> --rule 1                            # runs that are there already, by version 1 and its inputs (recorded, e1 to e6)
$B trial --tag <tag> --inputs recorded,e1,e2,e3,e4,e5,e6 # the same runs by version 2: information, no verdict
$B forms --head <head> --hemi lh --variants cand-<tag>-recorded [--show 5]  # the printed lines, numbers aside
$B cli [--candidate '<command line>'] [--only <names>] [--show 5]           # 15 short command lines on fsaverage4's left hemisphere
$B speed --head <head> --hemi lh --threads 1,4,8 --candidate '<command line>'
```

- **Inputs**: the recorded heads' files (`<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/`), read only, copied first. Every run has its own folder under
  `<workspace>/oracles/inputs/fs-register-compare/<head>/<variant>/<hemi>/`, with `run.log` and the mark `DONE`.
- **Variants**: `e<k>` the last bit of the coordinates of 1 % of the sphere's vertices, up or down; `a1` the recorded files with FreeSurfer's own switch for the C library's
  arctangent in place of its table (`FREESURFER_fastApproxAtan2f_use_atanf2`), `a<k>` the same on `e<k-1>`'s sphere; `r<k>` the sphere turned as a whole by 5 degrees; `b<k>` the `k`-th of the twelve runs `recorded`, `e1` to `e6`, `a1` to `a5` with its sphere first turned to
  where `s1`'s run ended and registered without the search (`-norot`): FreeSurfer's own descent from the other place of the surface with two minima (ds005454-sub-16's right hemisphere, the only one they are run on); `t<k>` the same turned spheres with recon-all's call; `s<k>` FreeSurfer's sphere of the same surface
  with `mris_sphere -seed <k>`, read from `../freesurfer-mris-sphere-compare/`'s runs (`sphere.py job --call full --after`).
- **After each registration**: recon-all's `mris_jacobian` and two parcellations (`mris_ca_label`), and the atlas's sulcal depth and curvature painted at the registered vertices (`mrisp_paint`).
- **Measures**: the spec's §6.2 (`../freesurfer-mris-sphere-compare/sphere.py`'s).
- **A candidate** is given recon-all's arguments after its own, in the run's `scripts` folder.
- Run it in a memory box of 3 GiB. No command sets a diagnostic level: the official program's licence check would print the licence file.

Results: `band.json`, and `band-new.json` (FreeSurfer's runs on `e21` to `e27`: the limits do not come from them; `chance` asks how often they pass); the spec's §6.3 and §6.4 hold the tables and what they show. In `band.json` the runs `e<k>`, `a<k>` and `r1` were
measured on larmorx's replica under `reproduce`, whose registered spheres equal every official run finished so far (the spec's §6.4 counts them); `e4` to `e6`, `a4`, `a5` and `t1` to `t8` by the replica alone. `band --write --again` measures the official runs in their place (the
numbers stay equal when the spheres are).
