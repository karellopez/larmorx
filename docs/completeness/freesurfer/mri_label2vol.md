# mri_label2vol, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_label2vol.cpp | same | `mri_label2vol --defects lh.orig.nofix lh.defect_nan origi.mgz 0 0 o.mgh s.label` |

## Options (36 of 36)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mri_label2vol.cpp:570 | same | `mri_label2vol --help` (prints and stops) |
| `--version` | mri_label2vol.cpp:571 | same | `mri_label2vol --version` |
| `--debug` | mri_label2vol.cpp:572 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity --debug` |
| `--native-vox2ras` | mri_label2vol.cpp:573 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity --native-vox2ras` |
| `--invertmtx` | mri_label2vol.cpp:574 | same | `mri_label2vol --label a.label --temp orig.mgz --reg regi.dat --invertmtx --o o.mgz` |
| `--new-aseg2vol` | mri_label2vol.cpp:575 | same | `mri_label2vol --seg segq.mgz --temp t3.nii.gz --identity --new-aseg2vol --o o.mgz` |
| `--no-new-aseg2vol` | mri_label2vol.cpp:576 | same | `mri_label2vol --seg seg.mgz --temp t.mgz --regheader --o o.mgz --new-aseg2vol --no-new-aseg2vol` |
| `--aparc+aseg` | mri_label2vol.cpp:577 | same | `mri_label2vol --aparc+aseg --temp t.mgz --reg reg.dat --o o.mgz` |
| `--ttype` | mri_label2vol.cpp:578 | same | `mri_label2vol --o o.mgz --seg seg.mgz --temp t.mgz --reg reg.dat --ttype` |
| `--ttype+head` | mri_label2vol.cpp:580 | same | `mri_label2vol --seg seg.mgz --temp t3.nii.gz --identity --ttype+head --o o.mgz` |
| `--fill-ribbon` | mri_label2vol.cpp:582 | same | `mri_label2vol --fill-ribbon --subject subj --hemi lh --identity --annot subj/label/lh.dense.annot --o o.mgz` |
| `--surf` (word) | mri_label2vol.cpp:584 | same | `mri_label2vol --label s.label --temp t2.mgz --reg reg.dat --subject subj --hemi lh --surf orig --o o.mgz` |
| `--label` (word) | mri_label2vol.cpp:589 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity` |
| `--label-stat` (word) | mri_label2vol.cpp:595 | same | `mri_label2vol --label s.label --temp t3.nii.gz --regheader t.mgz --label-stat st.mgz --o o.mgh` |
| `--annot` (word) | mri_label2vol.cpp:600 | same | `mri_label2vol --annot subj/label/lh.a.annot --temp orig.mgz --identity --subject subj --hemi lh --o o.mgz` |
| `--seg` (word) | mri_label2vol.cpp:605 | same | `mri_label2vol --seg segh.mgz --temp t2.mgz --regheader --o o.mgz` |
| `--upsample` (int) | mri_label2vol.cpp:610 | same | `mri_label2vol --seg segn.mgz --temp orig.mgz --reg reg.dat --upsample 2 --o o.nii.gz` |
| `--resmm` (float) | mri_label2vol.cpp:615 | same | `mri_label2vol --seg seg.mgz --temp t.mgz --regheader --o o.mgz --resmm 0.5` |
| `--temp` (word) | mri_label2vol.cpp:620 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity` |
| `--tkr-template` (word) | mri_label2vol.cpp:625 | same | `mri_label2vol --label scan.label --o o.mgz --temp t.mgz --identity --tkr-template t.mgz` |
| `--reg` (word) | mri_label2vol.cpp:631 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --reg x.lta` |
| `--lta` (word) | mri_label2vol.cpp:635 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity --lta x.lta` |
| `--fillthresh` (float) | mri_label2vol.cpp:641 | same | `mri_label2vol --seg segh.mgz --temp t3.nii.gz --identity --fillthresh 0.2 --o o.nii.gz` |
| `--labvoxvol` (float) | mri_label2vol.cpp:645 | same | `mri_label2vol --o o.nii.gz --label a.label --temp t2.mgz --identity --labvoxvol 0.5` |
| `--proj` (float, float, float, word) | mri_label2vol.cpp:649 | same | `mri_label2vol --label s.label --o o.mgz --temp orig.mgz --identity --proj frac 0.5 0.5 0 --subject subj --hemi lh` |
| `--subject` (word) | mri_label2vol.cpp:671 | same | `mri_label2vol --aparc+aseg --subject subj --temp t.mgz --regheader subj/mri/aparc+aseg.mgz --o o.mgz` |
| `--stat-thresh` (float) | mri_label2vol.cpp:676 | same | `mri_label2vol --o o.mgh --label s.label --temp orig.mgz --identity --stat-thresh 0` |
| `--identity` | mri_label2vol.cpp:682 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity` |
| `--regheader` (word) | mri_label2vol.cpp:685 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --regheader t2.mgz` |
| `--hemi` (word) | mri_label2vol.cpp:699 | same | `mri_label2vol --o o.mgz --label s.label --temp t2.mgz --regheader t.mgz --subject subj --hemi lh` |
| `--hits` (word) | mri_label2vol.cpp:705 | same | `mri_label2vol --label a.label --o o.mgz --temp t1.mgz --identity --hits h.mgz` |
| `--pvf` (word) | mri_label2vol.cpp:710 | same | `mri_label2vol --seg segn.mgz --temp t.mgz --identity --pvf p.mgz --o o.nii.gz` |
| `--sd` (word) | mri_label2vol.cpp:716 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity --sd outdir` |
| `--o` (word) | mri_label2vol.cpp:721 | same | `mri_label2vol --label a.label --o o.mgz --temp t.mgz --identity` |
| `--offset` (int) | mri_label2vol.cpp:726 | same | `mri_label2vol --label a.label --o o.mgz --temp t3.nii.gz --identity --offset 100` |
| `--defects` | mri_label2vol.cpp:731 | same | `mri_label2vol --defects lh.orig.nofix lh.defect_nan origi.mgz 0 0 o.mgh s.label` |

## Values (2 of 2)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--hemi lh` | mri_label2vol.cpp:1241 | same | `mri_label2vol --o o.mgz --label s.label --temp t2.mgz --regheader t.mgz --subject subj --hemi lh` |
| `--hemi rh` | mri_label2vol.cpp:1242 | same | `mri_label2vol --fill-ribbon --subject subj --hemi rh --identity --annot subj/label/rh.dense.annot --o o.mgz` |
