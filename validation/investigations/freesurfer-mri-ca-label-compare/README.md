# `mri_ca_label` as a black box: FreeSurfer's own spread, and a candidate against it

**Open to the clean-room implementer** of [`specs/mri_ca_label.md`](../../../specs/mri_ca_label.md): `calabel.py` holds no FreeSurfer code
and no description of its source; it runs the official program through the oracle-output cache and compares label volumes. The
model that checked the spec's text lies in `../freesurfer-mri-ca-label-spec-check/`, **closed** to the clean room.

```sh
T=validation/investigations/freesurfer-mri-ca-label-compare/calabel.py
B="scripts/orchestration/boxed.sh 3 python -P $T"       # PYTHONPATH=validation/src
$B heads                                                 # the six recorded heads and their files
$B queue --variants n1,n2                                # FreeSurfer's runs, one command line each (half an hour each, 2.0 GB)
$B job --head ds005454-sub-16 --variant steps            # one of them; `steps`: with the labels after each step as volumes
$B band --write                                          # every finished run and pair: band.json
$B tables                                                # the spec's table of FreeSurfer's spread
$B limits                                                # the rule's averages, margins, limits
$B chance                                                # how often a program as good as FreeSurfer passes, and a worse one
$B candidate --head ds005454-sub-16 --input recorded --tag <tag> --candidate '<command line>' --threads 4
$B trial --tag <tag> --candidate '<command line>' --threads 4               # the rule of the spec's §7.3, item by item
$B forms --head ds005454-sub-16 --variants cand-<tag>-recorded [--show 5]   # the printed lines, numbers aside
$B cli [--candidate '<command line>'] [--show 5]         # 19 short command lines
$B speed --head ds005454-sub-16 --threads 1,4,8 --candidate '<command line>'
```

- **Inputs**: the recorded heads' `norm.mgz` and `transforms/talairach.m3z` (`<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/`),
  read only, copied into `<workspace>/oracles/inputs/fs-ca-label-compare/<head>/<variant>/mri/`; the atlas `RB_all_2020-01-02.gca`
  of FreeSurfer's own folder.
- **Variants**: `n<k>` one unit of noise in the image; `b<k>` the last bit of the position of 1 % of the morph's nodes; `p<k>` the morph FreeSurfer's
  `mri_ca_register` gives for the image `n<k>` (that program's own band, no run here); `o<k>` other random orders of the visits, from the
  spec writer's model (the program has no option for its seed); `steps` the recorded files with `-w 1 step -write_renorm renorm.gca`.
- **Measures**: over the voxels labelled in either volume the share that agree; per structure of 100 voxels or more in FreeSurfer's recorded
  labels the Dice and the volume's change in per cent of FreeSurfer's; their averages.
- **A candidate** is given recon-all's arguments after its own (`-relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z <atlas>
  aseg.auto_noCCseg.mgz`) in the run's `mri` folder.
- Run it in a memory box of 3 GiB. No command sets a diagnostic level: the official program's licence check would print the licence file.

Results: `band.json`; the spec's §7.2 and §7.3 hold the table and the rule (decided 2026-12-23): `trial` asks first whether every label volume is
FreeSurfer's voxel for voxel, and shows the averages and the structures only when one is not.
