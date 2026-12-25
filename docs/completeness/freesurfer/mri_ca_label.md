# mri_ca_label, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| the call without the options below | mri_ca_label.cpp | same | `mri_ca_label small_s.mgh small.lta small_s.gca out.mgz` | same |  |

## Options (87 of 87, 2 never compared)

| Item | In the source | Replica | The call, or what is open | Clean room | How near, or what it says |
|---|---|---|---|---|---|
| `-NOGIBBS` | mri_ca_label.cpp:1491 | same | `mri_ca_label -nogibbs small.mgh small.lta small.gca out.mgz` | same |  |
| `-THREADS` (int) | mri_ca_label.cpp:1496 | same | `mri_ca_label -threads 3 h.mgh h.m3z a.gca o.mgh` | same |  |
| `-PREGIBBS` (word) | mri_ca_label.cpp:1507 | same | `mri_ca_label -pregibbs pre.mgz small.mgh small.lta small.gca out.mgz` | same |  |
| `-LH` | mri_ca_label.cpp:1513 | same | `mri_ca_label -lh renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-vent_topo_dist` (float) | mri_ca_label.cpp:1518 | same | `mri_ca_label -vent_topo_dist 1.5 -vent_topo_volume_thresh1 5 -vent_topo_volume_thresh2 20.5 renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-vent_topo_volume_thresh1` (float) | mri_ca_label.cpp:1524 | same | `mri_ca_label -vent_topo_dist 1.5 -vent_topo_volume_thresh1 5 -vent_topo_volume_thresh2 20.5 renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-vent_topo_volume_thresh2` (float) | mri_ca_label.cpp:1530 | same | `mri_ca_label -vent_topo_dist 1.5 -vent_topo_volume_thresh1 5 -vent_topo_volume_thresh2 20.5 renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-RH` | mri_ca_label.cpp:1536 | same | `mri_ca_label -rh renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-PRIOR` (float) | mri_ca_label.cpp:1541 | same | `mri_ca_label -prior 2.25 small.mgh small.lta small.gca out.mgz` | same |  |
| `-NOCEREBELLUM` | mri_ca_label.cpp:1547 | same | `mri_ca_label -nocerebellum renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-nowmsa` | mri_ca_label.cpp:1552 | same | `mri_ca_label -nowmsa renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-insert-from-seg` (int) | mri_ca_label.cpp:1557 | same | `mri_ca_label -insert-from-seg seg2.mgz 17 3 53 renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | same |  |
| `-sa-insert-from-seg` (int) | mri_ca_label.cpp:1557 | same | `mri_ca_label -sa-insert-from-seg seg2.mgz 17 4 seg.mgz out.mgz` | same |  |
| `-cblum-from-seg` (word) | mri_ca_label.cpp:1594 | same | `mri_ca_label -cblum-from-seg aq.mgz renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | same |  |
| `-sa-cblum-from-seg` (word) | mri_ca_label.cpp:1594 | same | `mri_ca_label -sa-cblum-from-seg aq.mgz seg.mgz out.mgz` | same |  |
| `-insert-wm-bet-putctx` (int) | mri_ca_label.cpp:1629 | same | `mri_ca_label -insert-wm-bet-putctx 1 renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | same |  |
| `-sa-insert-wm-bet-putctx` | mri_ca_label.cpp:1633 | same | `mri_ca_label -sa-insert-wm-bet-putctx aqct.mgz 2 out.mgz` | same |  |
| `-sa-aqueduct` | mri_ca_label.cpp:1645 | same | `mri_ca_label -sa-aqueduct aqras.mgz aqt1.mgz out.mgz` | fails | mri_cc |
| `-fcd` | mri_ca_label.cpp:1658 | same | `mri_ca_label -fcd renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -fcd is not supported yet |
| `-read_intensities` (word) | mri_ca_label.cpp:1664 | same | `mri_ca_label -ri ri1.txt -read_intensities ri2.txt small.mgh small.lta small.gca out.mgz` | same |  |
| `-ri` (word) | mri_ca_label.cpp:1664 | same | `mri_ca_label -ri i.txt h.mgh h.m3z a.gca o.mgh` | same |  |
| `-WM` (word) | mri_ca_label.cpp:1678 | same | `mri_ca_label -wm segi.mgz renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -wm is not supported yet |
| `-SURF` (word, word) | mri_ca_label.cpp:1684 | same | `mri_ca_label -wmsa -surf . white renorm_s.mgh renorm.lta renorm_h.gca out.mgz` | refused | mri_ca_label: -wmsa is not supported yet |
| `-SD` (word) | mri_ca_label.cpp:1691 | same | `mri_ca_label -sd subjects small.mgh small.lta small.gca out.mgz` | near | the same files, other messages |
| `-rusage` (word) | mri_ca_label.cpp:1696 | same | `mri_ca_label -rusage usage.txt small.mgh small.lta small.gca out.mgz` | near | cwd/out.mgz: 0 % of the voxels differ, by 0 at most |
| `--HELP` | mri_ca_label.cpp:1702 | same | `mri_ca_label --help` | same |  |
| `--USAGE` | mri_ca_label.cpp:1702 | same | `mri_ca_label --usage` | same |  |
| `-histo-norm` | mri_ca_label.cpp:1706 | same | `mri_ca_label -histo-norm -sa-cblum-from-seg aq.mgz seg.mgz out.mgz` | same |  |
| `-SAVE_GCA` (word) | mri_ca_label.cpp:1711 | same | `mri_ca_label -nocerebellum -save_gca q.gca h.mgh h.m3z a.gca o.mgh` | same |  |
| `-RELABEL_UNLIKELY` (int, float) | mri_ca_label.cpp:1717 | same | `mri_ca_label -relabel_unlikely 5 0.4 renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-CONFORM` | mri_ca_label.cpp:1743 | same | `mri_ca_label -CONFORM -sa-cblum-from-seg aq.mgz seg.mgz out.mgz` | same |  |
| `-WMSA` | mri_ca_label.cpp:1748 | same | `mri_ca_label -wmsa renorm_s.mgh renorm.lta renorm_h.gca out.mgz` | refused | mri_ca_label: -wmsa is not supported yet |
| `-NORMPD` | mri_ca_label.cpp:1753 | same | `mri_ca_label -normpd renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -normpd is not supported yet |
| `-bigventricles` | mri_ca_label.cpp:1758 | same | `mri_ca_label -bigventricles renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -bigventricles is not supported yet |
| `-nobigventricles` | mri_ca_label.cpp:1763 | same | `mri_ca_label -pthresh 0.5 -niter 3 -no_old_renormalize -nobigventricles -tr 20 -te 3 -alpha 30 -v 0 h.mgh h.m3z a.gca o.mgh` | same |  |
| `-write_probs` (word) | mri_ca_label.cpp:1768 | same | `mri_ca_label -write_probs probs renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -write_probs is not supported yet |
| `-write_likelihood` (word) | mri_ca_label.cpp:1774 | same | `mri_ca_label -write_likelihood lik.mgz renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -write_likelihood is not supported yet |
| `-wmsa_probs` (word) | mri_ca_label.cpp:1781 | same | `mri_ca_label -wmsa_probs w renorm_s.mgh renorm.lta renorm_h.gca out.mgz` | refused | mri_ca_label: -wmsa_probs is not supported yet |
| `-TL` (word) | mri_ca_label.cpp:1789 | same | `mri_ca_label -TL @gca@ -mri likely.mgz small.mgh small.lta small.gca out.mgz` | refused | mri_ca_label: -tl is not supported yet |
| `-DEBUG_VOXEL` (int, int, int) | mri_ca_label.cpp:1795 | same | `mri_ca_label -debug_voxel 9 12 14 renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | near | the same files, other messages |
| `-DEBUG_NODE` (int, int, int) | mri_ca_label.cpp:1803 | same | `mri_ca_label -debug_node 16 12 8 -sa-insert-wm-bet-putctx seg.mgz 1 out.mgz` | same |  |
| `-DEBUG_PRIOR` (int, int, int) | mri_ca_label.cpp:1811 | same | `mri_ca_label -DEBUG_PRIOR 1 1 1 small_s.mgh small.lta small_s.gca out.mgz` | same |  |
| `-VENT-FIX` (int, int, int) | mri_ca_label.cpp:1819 | same | `mri_ca_label -vent-fix 0 3 2 h.mgh h.m3z a.gca o.mgh` | refused | mri_ca_label: -vent-fix is not supported yet |
| `-SA-VENT-FIX` | mri_ca_label.cpp:1836 | same | `mri_ca_label -sa-vent-fix 3 0 3 holes.mgz ones.mgz out.mgz` | fails | mri_cc |
| `-DEBUG_LABEL` (int) | mri_ca_label.cpp:1852 | same | `mri_ca_label -debug_voxel 9 12 14 -debug_label 17 renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | near | the same files, other messages |
| `-DEBUG` | mri_ca_label.cpp:1858 | diagnostic |  | - |  |
| `-TR` (float) | mri_ca_label.cpp:1862 | same | `mri_ca_label -tr 20 -te 3.5 -alpha 30 small.mgh small.lta small.gca out.mgz` | same |  |
| `-expand` | mri_ca_label.cpp:1868 | same | `mri_ca_label -expand renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -expand is not supported yet |
| `-EXAMPLE` (word, word) | mri_ca_label.cpp:1873 | same | `mri_ca_label -example renorm.mgh seg.mgz renorm.mgh renorm.lta renorm.gca out.mgz` | refused | mri_ca_label: -example is not supported yet |
| `-TE` (float) | mri_ca_label.cpp:1881 | same | `mri_ca_label -tr 20 -te 3.5 -alpha 30 small.mgh small.lta small.gca out.mgz` | same |  |
| `-ALPHA` (float) | mri_ca_label.cpp:1887 | same | `mri_ca_label -tr 20 -te 3.5 -alpha 30 small.mgh small.lta small.gca out.mgz` | same |  |
| `-PTHRESH` (float) | mri_ca_label.cpp:1893 | same | `mri_ca_label -pthresh 0.5 -niter 3 -no_old_renormalize -nobigventricles -tr 20 -te 3 -alpha 30 -v 0 h.mgh h.m3z a.gca o.mgh` | same |  |
| `-NITER` (int) | mri_ca_label.cpp:1900 | same | `mri_ca_label -pthresh 0.5 -niter 3 -no_old_renormalize -nobigventricles -tr 20 -te 3 -alpha 30 -v 0 h.mgh h.m3z a.gca o.mgh` | same |  |
| `-NOVAR` | mri_ca_label.cpp:1906 | same | `mri_ca_label -novar small.mgh small.lta small.gca out.mgz` | same |  |
| `-GSMOOTH` (float) | mri_ca_label.cpp:1911 | same | `mri_ca_label -gsmooth 1.5 small.mgh small.lta small.gca out.mgz` | refused | mri_ca_label: -gsmooth is not supported yet |
| `-LSCALE` (int, float) | mri_ca_label.cpp:1918 | same | `mri_ca_label -lscale 3 1.05 h.mgh h.m3z a.gca o.mgh` | same |  |
| `-REGULARIZE` (float) | mri_ca_label.cpp:1933 | same | `mri_ca_label -regularize .25 small.mgh small.lta small.gca out.mgz` | same |  |
| `-REGULARIZE_MEAN` (float) | mri_ca_label.cpp:1940 | same | `mri_ca_label -regularize_mean .25 small.mgh small.lta small.gca out.mgz` | same |  |
| `-align-cross-sequence` | mri_ca_label.cpp:1947 | same | `mri_ca_label -align-cross-sequence -sa-cblum-from-seg aq.mgz seg.mgz out.mgz` | same |  |
| `-align` | mri_ca_label.cpp:1947 | same | `mri_ca_label -r k.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` | same |  |
| `-align-after` | mri_ca_label.cpp:1947 | same | `mri_ca_label -align-after -sa-cblum-from-seg aq.mgz seg.mgz out.mgz` | same |  |
| `-no_old_renormalize` | mri_ca_label.cpp:1960 | same | `mri_ca_label -pthresh 0.5 -niter 3 -no_old_renormalize -nobigventricles -tr 20 -te 3 -alpha 30 -v 0 h.mgh h.m3z a.gca o.mgh` | same |  |
| `-cross-sequence` | mri_ca_label.cpp:1965 | same | `mri_ca_label -cross-sequence -save_gca s.gca n1.mgh mapren.lta mapren_s.gca out.mgz` | refused | mri_ca_label: -cross-sequence is not supported yet |
| `-cross_sequence` | mri_ca_label.cpp:1965 | same | `mri_ca_label -cross_sequence mapren.mgh prev.mgz mapren.gca out.mgz` | refused | mri_ca_label: -cross_sequence is not supported yet |
| `-cross-sequence-new` | mri_ca_label.cpp:1965 | same | `mri_ca_label -cross-sequence-new -save_gca s.gca f1.mgh mapren.lta mapren_s.gca out.mgz` | refused | mri_ca_label: -cross-sequence-new is not supported yet |
| `-cross_sequence-new` | mri_ca_label.cpp:1965 | same | `mri_ca_label -cross_sequence-new renorm.mgh renorm.lta renorm.gca out.mgz` | fails | unknown option -cross_sequence-new |
| `-nohippo` | mri_ca_label.cpp:1985 | same | `mri_ca_label -nohippo renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-FWM` (word) | mri_ca_label.cpp:1990 | same | `mri_ca_label -fwm seg.mgz renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -fwm is not supported yet |
| `-MRI` (word) | mri_ca_label.cpp:1998 | same | `mri_ca_label -mri likely.mgz small.mgh small.lta small.gca out.mgz` | refused | mri_ca_label: -mri is not supported yet |
| `-HEQ` (word) | mri_ca_label.cpp:2005 | same | `mri_ca_label -heq renorm.mgh renorm.mgh renorm.lta renorm.gca out.mgz` | refused | mri_ca_label: -heq is not supported yet |
| `-RENORM` (word) | mri_ca_label.cpp:2012 | same | `mri_ca_label -RENORM labels.txt small.mgh small.lta small.gca out.mgz` | refused | mri_ca_label: -renormalize is not supported yet |
| `-RENORMALIZE` (word) | mri_ca_label.cpp:2012 | same | `mri_ca_label -renormalize labels.txt -align mapren_s.mgh mapren_mid.lta mapren_s.gca out.mgz` | refused | mri_ca_label: -renormalize is not supported yet |
| `-WRITE_RENORM` (word) | mri_ca_label.cpp:2019 | same | `mri_ca_label -write_renorm w.gca -align mapren_s.mgh mapren_mid.lta mapren_s.gca out.mgz` | refused | mri_ca_label: -align with a linear transform is not supported yet |
| `-READ_RENORM` (word) | mri_ca_label.cpp:2025 | same | `mri_ca_label -read_renorm mapren_s.gca -align mapren_s.mgh mapren_mid.lta mapren_s.gca out.mgz` | refused | mri_ca_label: -align with a linear transform is not supported yet |
| `-FLASH` | mri_ca_label.cpp:2031 | same | `mri_ca_label -FLASH -sa-cblum-from-seg aq.mgz seg.mgz out.mgz` | same |  |
| `-FLASH_PARMS` (word) | mri_ca_label.cpp:2036 | same | `mri_ca_label -flash_parms fp.txt -a 1 h.mgh h.m3z a.gca o.mgh` | refused | mri_ca_label: -flash_parms is not supported yet |
| `-renormalize_iter` (int, int) | mri_ca_label.cpp:2043 | same | `mri_ca_label -renormalize_iter 9 1 -save_gca s.gca n0.mgh mapren.lta mapren_s.gca out.mgz` | refused | mri_ca_label: -renormalize_iter is not supported yet |
| `-v` (int) | mri_ca_label.cpp:2054 | diagnostic |  | - |  |
| `-l` (word, word) | mri_ca_label.cpp:2058 | same | `mri_ca_label -l @vol@ @lta@ -mri likely.mgz small.mgh small.lta small.gca out.mgz` | refused | mri_ca_label: -mri is not supported yet |
| `-r` (word) | mri_ca_label.cpp:2066 | same | `mri_ca_label -r seg.mgz renorm.mgh renorm.lta renorm.gca out.mgz` | near | cwd/out.mgz: 0 % of the voxels differ, by 0 at most |
| `-h` | mri_ca_label.cpp:2071 | same | `mri_ca_label -h` (prints and stops) | same |  |
| `-a` (int) | mri_ca_label.cpp:2075 | same | `mri_ca_label -a 3 small.mgh small.lta small.gca out.mgz` | same |  |
| `-w` (int, word) | mri_ca_label.cpp:2082 | same | `mri_ca_label -w 1 snap renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-m` (word) | mri_ca_label.cpp:2090 | same | `mri_ca_label -m small.mgh small.mgh small.lta small.gca out.mgz` | same |  |
| `-e` (int) | mri_ca_label.cpp:2095 | same | `mri_ca_label -e 1 renorm_s.mgh renorm.lta renorm_s.gca out.mgz` | refused | mri_ca_label: -e is not supported yet |
| `-n` (int) | mri_ca_label.cpp:2099 | same | `mri_ca_label -n 0 renorm.mgh renorm.lta renorm.gca out.mgz` | same |  |
| `-f` | mri_ca_label.cpp:2104 | same | `mri_ca_label -f -sa-cblum-from-seg aq.mgz seg.mgz out.mgz` | same |  |
| `-?` | mri_ca_label.cpp:2115 | same | `mri_ca_label '-?'` | same |  |
| `-u` | mri_ca_label.cpp:2115 | same | `mri_ca_label -u` | same |  |
