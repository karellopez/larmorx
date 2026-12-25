# mris_ca_label, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_ca_label.cpp | same | `mris_ca_label -seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |

## Options (21 of 21, 1 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_ca_label.cpp:317 | same | `mris_ca_label --help` (prints and stops) |
| `--usage` | mris_ca_label.cpp:317 | same | `mris_ca_label --usage` (prints and stops) |
| `--version` | mris_ca_label.cpp:321 | same | `mris_ca_label --version subj lh lh.sphere.reg a1.gcs subj/label/out.annot` [FreeSurfer's result now; its stored one was another] |
| `-ml-annot` | mris_ca_label.cpp:325 | dead | always a failed assertion (FS-1681); by default larmorx writes the annotation; both end alike: `mris_ca_label -ml-annot lh.curvature.buckner40.filled.desikan_killiany.2010-03-25.gcs 7 ml.annot -seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/ou...` |
| `-SDIR` (word) | mris_ca_label.cpp:366 | same | `mris_ca_label -seed 1234 -sdir small-sdir-fs subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-aseg` (word) | mris_ca_label.cpp:372 | same | `mris_ca_label -l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-surf_dir` (word) | mris_ca_label.cpp:382 | same | `mris_ca_label -seed 1234 -surf_dir label/../surf subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-MINAREA` (float) | mris_ca_label.cpp:388 | same | `mris_ca_label -seed 1234 -minarea x subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-ORIG` (word) | mris_ca_label.cpp:399 | same | `mris_ca_label -seed 1234 -orig sphere.reg subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-LONG` | mris_ca_label.cpp:405 | same | `mris_ca_label -seed 1234 -r given.annot -long -w 2 snap subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-NOVAR` | mris_ca_label.cpp:410 | same | `mris_ca_label -seed 1234 -novar -l subj/label/lh.cortex.label subj lh lh.sphere.reg a2.gcs subj/label/out.annot` |
| `-nbrs` (int) | mris_ca_label.cpp:427 | same | `mris_ca_label -seed 1234 -nbrs 1 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-seed` (int) | mris_ca_label.cpp:433 | same | `mris_ca_label -seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-f` (int) | mris_ca_label.cpp:448 | same | `mris_ca_label -seed 1234 -F 3 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-l` (word) | mris_ca_label.cpp:453 | same | `mris_ca_label -seed 1234 -r subj/label/lh.given.annot -l subj/label/lh.cortex.label subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-t` (word) | mris_ca_label.cpp:461 | same | `mris_ca_label -seed 1234 -t names.txt subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-v` (int) | mris_ca_label.cpp:468 | diagnostic |  |
| `-w` (int, word) | mris_ca_label.cpp:473 | same | `mris_ca_label -seed 1234 -w 1 snap subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-r` (word) | mris_ca_label.cpp:481 | same | `mris_ca_label -seed 1234 -r subj/label/nosuch.annot subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-p` (word) | mris_ca_label.cpp:486 | same | `mris_ca_label -seed 1234 -p nodir/p.mgz subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `-h` | mris_ca_label.cpp:493 | same | `mris_ca_label -h` (prints and stops) |
| `-u` | mris_ca_label.cpp:493 | same | `mris_ca_label -u` (prints and stops) |
