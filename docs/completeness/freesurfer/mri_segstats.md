# mri_segstats, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_segstats.cpp | same | `mri_segstats --xfm2etiv talairach.xfm etiv.txt` | same |  |

## Options (89 of 89)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `--help` | mri_segstats.cpp:1530 | same | `mri_segstats --help` (prints and stops) | same |  |
| `--usage` | mri_segstats.cpp:1530 | same | `mri_segstats --usage` (prints and stops) | same |  |
| `-h` | mri_segstats.cpp:1530 | same | `mri_segstats -h` (prints and stops) | same |  |
| `-u` | mri_segstats.cpp:1530 | same | `mri_segstats -u` (prints and stops) | same |  |
| `--version` | mri_segstats.cpp:1535 | same | `mri_segstats --version` | same |  |
| `--debug` | mri_segstats.cpp:1539 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --debug --in t1_u8_32.mgz --snr` | same |  |
| `--newprint` | mri_segstats.cpp:1543 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --no-newprint --newprint` | same |  |
| `--no-newprint` | mri_segstats.cpp:1544 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --no-newprint --newprint` | same |  |
| `--dontrun` | mri_segstats.cpp:1545 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --dontrun --in t1_u8_32.mgz` | same |  |
| `--nonempty` | mri_segstats.cpp:1549 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --ctab lut.txt --empty --nonempty` | same |  |
| `--non-empty` | mri_segstats.cpp:1549 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --ctab lut.txt --in t1_u8_32.mgz --non-empty --snr` | same |  |
| `--empty` | mri_segstats.cpp:1551 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --id x 2 --empty` | same |  |
| `--no-cached` | mri_segstats.cpp:1555 | same | `mri_segstats --seg seg.mgz --surf-wm-vol --no-cached --subject no-6 --sum n6.stats` | same |  |
| `--brain-vol-from-seg` | mri_segstats.cpp:1556 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --brain-vol-from-seg --etiv --brainmask t1_u8_32.mgz --subcortgray --in t1_u8_32.mgz` | same |  |
| `--subcortgray` | mri_segstats.cpp:1560 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --brain-vol-from-seg --etiv --brainmask t1_u8_32.mgz --subcortgray --in t1_u8_32.mgz` | same |  |
| `--supratent` | mri_segstats.cpp:1564 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --surf-wm-vol --surf-ctx-vol --totalgray --supratent` | same |  |
| `--totalgray` | mri_segstats.cpp:1568 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --surf-wm-vol --surf-ctx-vol --totalgray --supratent` | same |  |
| `--etiv` | mri_segstats.cpp:1572 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --etiv` | same |  |
| `--etiv-only` | mri_segstats.cpp:1576 | same | `mri_segstats --etiv-only --talxfm talairach.xfm` | same |  |
| `--old-etiv-only` | mri_segstats.cpp:1580 | same | `mri_segstats --old-etiv-only --xfm2etiv talairach.xfm etiv.txt` | same |  |
| `--stiv` (float) | mri_segstats.cpp:1584 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --stiv 1234.5` | same |  |
| `--surf-ctx-vol` | mri_segstats.cpp:1596 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --surf-wm-vol --surf-ctx-vol --totalgray --supratent` | same |  |
| `--surf-wm-vol` | mri_segstats.cpp:1600 | same | `mri_segstats --seg seg.mgz --surf-wm-vol --subject no-6 --sum n6.stats` | same |  |
| `--no-global-stats` | mri_segstats.cpp:1604 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --surf-wm-vol --no-global-stats` | same |  |
| `--euler` | mri_segstats.cpp:1607 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject nobody --euler` [FreeSurfer's result now; its stored one was another] | near | the same files, other messages |
| `--abs` | mri_segstats.cpp:1611 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_f32_32.mgz --abs` | same |  |
| `--sqr` | mri_segstats.cpp:1615 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_f32_32.mgz --sqr` | same |  |
| `--sqrt` | mri_segstats.cpp:1619 | same | `mri_segstats --seg-from-input --in t1.mgz --sum s5.stats --sqrt` | same |  |
| `--snr` | mri_segstats.cpp:1623 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --snr` | same |  |
| `--segborder` | mri_segstats.cpp:1627 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --pv t1_f32_32.mgz --segborder --id 2 17` | same |  |
| `--no-segborder` | mri_segstats.cpp:1628 | same | `mri_segstats --no-segborder --xfm2etiv talairach.xfm etiv.txt` | same |  |
| `--acc` | mri_segstats.cpp:1629 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --acc` | same |  |
| `--accumulate` | mri_segstats.cpp:1629 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --accumulate` | same |  |
| `--mul` (float) | mri_segstats.cpp:1634 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --mul x` | fails | mri_segstats: --mul: x is not a number (FreeSurfer takes memory contents here) |
| `--div` (float) | mri_segstats.cpp:1643 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --mul 2 --div 8` | same |  |
| `--robust` (float) | mri_segstats.cpp:1652 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --robust 10` | same |  |
| `--talxfm` (word) | mri_segstats.cpp:1659 | same | `mri_segstats --etiv-only --talxfm talairach.xfm` | same |  |
| `--sd` (word) | mri_segstats.cpp:1668 | same | `mri_segstats --sd subjects --seg seg_32.mgz --sum out.stats --subject subj --etiv` | same |  |
| `--ctab-default` | mri_segstats.cpp:1677 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --ctab-default` | same |  |
| `--ctab-gca` (word) | mri_segstats.cpp:1684 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --ctab-gca face.gca` | refused | larmorx does not read GCA atlases (mri_segstats --ctab-gca) yet |
| `--seg` (word) | mri_segstats.cpp:1693 | same | `mri_segstats --seg seg_u8_32.mgz --sum out.stats` | same |  |
| `--seg-from-input` | mri_segstats.cpp:1702 | same | `mri_segstats --seg-from-input --in t1_u8_32.mgz --sum out.stats` | same |  |
| `--seg-erode` (int) | mri_segstats.cpp:1708 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --seg-erode 1 --in t1_u8_32.mgz` | same |  |
| `--vox` (int, int, int) | mri_segstats.cpp:1713 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --vox 10 12 14 --in t1_u8_32.mgz` | same |  |
| `--in` (word) | mri_segstats.cpp:1725 | same | `mri_segstats --seg-from-input --in t1_u8_32.mgz --sum out.stats` | same |  |
| `--i` (word) | mri_segstats.cpp:1725 | same | `mri_segstats --seg-from-input --i t1_u8_32.mgz --sum out.stats` | same |  |
| `--reg` (word) | mri_segstats.cpp:1734 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --reg reg.lta` | same |  |
| `--regheader` | mri_segstats.cpp:1748 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in seg_40x36x28.mgz --regheader` | same |  |
| `--xfm2etiv` | mri_segstats.cpp:1752 | same | `mri_segstats --xfm2etiv talairach.xfm etiv.txt` | same |  |
| `--rescale-by-seg` | mri_segstats.cpp:1766 | same | `mri_segstats --rescale-by-seg t1.mgz seg.mgz 100 rescaled.mgz 2 41` | same |  |
| `--in-intensity-name` (word) | mri_segstats.cpp:1794 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --in-intensity-name norm --in-intensity-units MR` | same |  |
| `--in-intensity-units` (word) | mri_segstats.cpp:1803 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_u8_32.mgz --in-intensity-name norm --in-intensity-units MR` | same |  |
| `--brainmask` (word) | mri_segstats.cpp:1812 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --subject subj --brain-vol-from-seg --etiv --brainmask t1_u8_32.mgz --subcortgray --in t1_u8_32.mgz` | same |  |
| `--id` | mri_segstats.cpp:1821 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --id x 2 --empty` | same |  |
| `--excl-ctxgmwm` | mri_segstats.cpp:1836 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --exclude 3 --excl-ctxgmwm --in t1_u8_32.mgz` | same |  |
| `--excludeid` | mri_segstats.cpp:1849 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --excludeid 0 2` | same |  |
| `--exclude` | mri_segstats.cpp:1849 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --exclude 3 --excl-ctxgmwm --in t1_u8_32.mgz` | same |  |
| `--mask` (word) | mri_segstats.cpp:1866 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --mask mask_f32_32.mgz --maskthresh 2` | same |  |
| `--masksign` (word) | mri_segstats.cpp:1875 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --mask mask_f32_32.mgz --maskthresh 0.7 --masksign NEGATIVE` | same |  |
| `--maskthresh` (float) | mri_segstats.cpp:1892 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --mask mask_f32_32.mgz --maskthresh 2` | same |  |
| `--maskframe` (int) | mri_segstats.cpp:1901 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --mask mask_f32_32x2.mgz --maskframe 1 --maskinvert` | same |  |
| `--maskerode` (int) | mri_segstats.cpp:1910 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --mask mask_f32_32.mgz --maskinvert --maskerode 1` | same |  |
| `--maskinvert` | mri_segstats.cpp:1919 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --mask mask_f32_32.mgz --maskinvert --maskerode 1` | same |  |
| `--sum` (word) | mri_segstats.cpp:1929 | same | `mri_segstats --slabel subj lh lh.cortex.label --sum out.stats` | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--o` (word) | mri_segstats.cpp:1929 | same | `mri_segstats --slabel subj lh lh.cortex.label --o out.stats` | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--sum-in` (word) | mri_segstats.cpp:1935 | same | `mri_segstats --sum-in ./in.stats --xfm2etiv talairach.xfm etiv.txt` (it prints the table it read and ends with status 1, by design: mri_segstats.cpp:1946) | - |  |
| `--avgwf` (word) | mri_segstats.cpp:1948 | same | `mri_segstats --seg seg_32.mgz --in t1_f32_32x3.mgz --avgwf wf.dat` | same |  |
| `--avgwf-remove-mean` | mri_segstats.cpp:1955 | same | `mri_segstats --seg seg_32.mgz --in t1_f32_32x3.mgz --avgwf wf.dat --avgwf-remove-mean` | same |  |
| `--avgwf-norm-mean` (float) | mri_segstats.cpp:1956 | same | `mri_segstats --seg seg_32.mgz --in t1_f32_32x3.mgz --avgwf wf.dat --avgwf-norm-mean 100 --id 2 41` | same |  |
| `--sumwf` (word) | mri_segstats.cpp:1962 | same | `mri_segstats --seg seg_32.mgz --in t1_f32_32x3.mgz --sumwf wf.dat --sum out.stats` | same |  |
| `--sfavg` (word) | mri_segstats.cpp:1970 | same | `mri_segstats --seg seg_32.mgz --in t1_f32_32x3.mgz --sfavg sf.dat --avgwfvol wf.mgz` | same |  |
| `--avgwfvol` (word) | mri_segstats.cpp:1980 | same | `mri_segstats --seg seg_32.mgz --in t1_f32_32x3.mgz --sfavg sf.dat --avgwfvol wf.mgz` | same |  |
| `--ctab` (word) | mri_segstats.cpp:1990 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --ctab lut.txt` | same |  |
| `--ctab-out` (word) | mri_segstats.cpp:1999 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --ctab lut.txt --ctab-out out.ctab` | same |  |
| `--frame` (int) | mri_segstats.cpp:2008 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --in t1_f32_32x3.mgz --frame 2` | same |  |
| `--subject` (word) | mri_segstats.cpp:2017 | same | `mri_segstats --seg seg.mgz --surf-wm-vol --subject no-6 --sum n6.stats` | same |  |
| `--qa-stats` (word, word) | mri_segstats.cpp:2026 | same | `mri_segstats --qa-stats subj qa.txt` | same |  |
| `--annot` (word, word, word) | mri_segstats.cpp:2034 | same | `mri_segstats --annot subj lh aparc --sum out.stats` [FreeSurfer's result now; its stored one was another] | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--surf` (word) | mri_segstats.cpp:2045 | same | `mri_segstats --annot subj rh aparc --sum out.stats --segbase 100 --surf orig.nofix` [FreeSurfer's result now; its stored one was another] | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--slabel` (word, word, word) | mri_segstats.cpp:2050 | same | `mri_segstats --slabel subj lh lh.cortex.label --sum out.stats` | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--label-thresh` (float) | mri_segstats.cpp:2059 | same | `mri_segstats --slabel subj lh lh.cortex.label --sum out.stats --label-thresh 0.4 --in measure_6.mgz` | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--segbase` (int) | mri_segstats.cpp:2065 | same | `mri_segstats --annot subj rh aparc --sum out.stats --segbase 100 --surf orig.nofix` [FreeSurfer's result now; its stored one was another] | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--synth` (int) | mri_segstats.cpp:2074 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --seed 5 --synth 3` | same |  |
| `--pv` (word) | mri_segstats.cpp:2084 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --pv t1_u8_32.mgz --in t1_u8_32.mgz` | same |  |
| `--gtm-default-seg-merge` | mri_segstats.cpp:2093 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --gtm-default-seg-merge` | same |  |
| `--gtm-default-seg-merge-choroid` | mri_segstats.cpp:2095 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --gtm-default-seg-merge-choroid --replace-file replace.txt` | same |  |
| `--replace-file` (word) | mri_segstats.cpp:2099 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --gtm-default-seg-merge-choroid --replace-file replace.txt` | same |  |
| `--replace` (int, int) | mri_segstats.cpp:2105 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --replace 2 41 --replace 3 42` | same |  |
| `--seed` (int) | mri_segstats.cpp:2112 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --seed 5 --synth 3` | same |  |

## Values (6 of 6)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `--annot aparc` | mri_segstats.cpp:442 | same | `mri_segstats --annot subj lh aparc --sum out.stats` [FreeSurfer's result now; its stored one was another] | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--annot lh` | mri_segstats.cpp:444 | same | `mri_segstats --annot subj lh aparc --sum out.stats` [FreeSurfer's result now; its stored one was another] | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--annot aparc.a2005s` | mri_segstats.cpp:453 | same | `mri_segstats --annot subj lh aparc.a2005s --sum out.stats` | refused | larmorx does not compute the areas of FreeSurfer's surfaces (mri_segstats --annot, --slabel) yet |
| `--masksign abs` | mri_segstats.cpp:1883 | same | `mri_segstats --masksign abs --xfm2etiv talairach.xfm etiv.txt` | same |  |
| `--masksign pos` | mri_segstats.cpp:1884 | same | `mri_segstats --seg seg_32.mgz --sum out.stats --mask mask_f32_32.mgz --maskthresh 0.3 --masksign pos` | same |  |
| `--masksign neg` | mri_segstats.cpp:1885 | same | `mri_segstats --masksign neg --xfm2etiv talairach.xfm etiv.txt` | same |  |
