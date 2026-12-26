# mris_calc, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| the call without the options below | mris_calc.cpp | same | `mris_calc lh.a add 1` | yes: `mris_calc -o rh.area.mid rh.area.mid div 2` | same |  |

## Options (20 of 20, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `-version` | mris_calc.cpp:1431 | same | `mris_calc -version` | yes: `mris_calc -version lh.a add 1` | same |  |
| `--all-info` | mris_calc.cpp:1431 | same | `mris_calc --all-info` | yes: `mris_calc --all-info lh.a add 1` | same |  |
| `-all-info` | mris_calc.cpp:1431 | same | `mris_calc -all-info` | yes: `mris_calc -all-info lh.a add 1` | same |  |
| `--output` (word) | mris_calc.cpp:1550 | same | `mris_calc --output o2.crv lh.a add 1` | yes: `mris_calc --output o2.crv lh.a add 1` | same |  |
| `-o` (word) | mris_calc.cpp:1550 | same | `mris_calc -o u_sqrt.crv lh.a sqrt` | yes: `mris_calc -o rh.area.mid rh.area.mid div 2` | same |  |
| `-threads` (int) | mris_calc.cpp:1556 | same | `mris_calc -threads 2 -o o.crv lh.a add 1` | yes: `mris_calc -threads 2 -o o.crv lh.a add 1` | same |  |
| `-nthreads` (int) | mris_calc.cpp:1556 | same | `mris_calc -nthreads 3 -o o.crv lh.a add 1` | yes: `mris_calc -nthreads 3 -o o.crv lh.a add 1` | same |  |
| `--strictExtensions` | mris_calc.cpp:1566 | same | `mris_calc --strictExtensions -o 3.5 lh.a add 1` | yes: `mris_calc --strictExtensions -o 3.5 lh.a add 1` | same |  |
| `-e` | mris_calc.cpp:1566 | same | `mris_calc -e -o v16.nii vf.mgz add 1` | yes: `mris_calc -e -o v16.nii vf.mgz add 1` | same |  |
| `--version` | mris_calc.cpp:1570 | same | `mris_calc --version lh.a add 1` | yes: `mris_calc --version lh.a add 1` | same |  |
| `-v` | mris_calc.cpp:1570 | same | `mris_calc -v` (prints and stops) | - | same |  |
| `--verbosity` (int) | mris_calc.cpp:1574 | diagnostic |  | - | - |  |
| `--label` (word) | mris_calc.cpp:1579 | same | `mris_calc --label lh.in.label -o l2.crv lh.a mul lh.b` | yes: `mris_calc --label lh.in.label -o l2.crv lh.a mul lh.b` | same |  |
| `-l` (word) | mris_calc.cpp:1579 | same | `mris_calc -l lh.in.label lh.a set 7` | yes: `mris_calc -l lh.in.label lh.a set 7` | same |  |
| `--help` | mris_calc.cpp:1585 | same | `mris_calc --help` (prints and stops) | - | same |  |
| `--usage` | mris_calc.cpp:1585 | same | `mris_calc --usage` (prints and stops) | - | same |  |
| `-t` | mris_calc.cpp:1592 | same | `mris_calc -t -o o.crv lh.a add 1` | yes: `mris_calc -t -o o.crv lh.a add 1` | same |  |
| `-?` | mris_calc.cpp:1595 | same | `mris_calc -?` (prints and stops) | - | same |  |
| `-u` | mris_calc.cpp:1595 | same | `mris_calc -u` (prints and stops) | - | same |  |
| `-h` | mris_calc.cpp:1595 | same | `mris_calc -h` (prints and stops) | - | same |  |
| `--` | mris_calc.cpp:1601 | same | `mris_calc -- -o o.crv lh.a add 1` | yes: `mris_calc -- -o o.crv lh.a add 1` | same |  |

## Operations (46 of 46)

| Item | In the source | Replica | The call, or what is open | On a whole head | Clean room | How near, or what it says |
|---|---|---|---|---|---|---|
| `mul` | mris_calc.cpp:1635 | same | `mris_calc -o c_mul.crv lh.a mul lh.b` | yes: `mris_calc -o nu0.mgz nu0.mgz mul 1.19640701185049552099` | same |  |
| `div` | mris_calc.cpp:1639 | same | `mris_calc -o c_div.crv lh.a div lh.b` | yes: `mris_calc -o rh.area.mid rh.area.mid div 2` | same |  |
| `mod` | mris_calc.cpp:1643 | same | `mris_calc -o p_mod.crv lh.sig mod lh.pos` | yes: `mris_calc -o p_mod.crv lh.sig mod lh.pos` | same |  |
| `add` | mris_calc.cpp:1647 | same | `mris_calc lh.a add 1` | yes: `mris_calc -o rh.area.mid rh.area add rh.area.pial` | same |  |
| `pow` | mris_calc.cpp:1651 | same | `mris_calc -o c_pow.crv lh.a pow lh.b` | yes: `mris_calc -o c_pow.crv lh.a pow lh.b` | same |  |
| `sub` | mris_calc.cpp:1655 | same | `mris_calc -o c_sub.crv lh.a sub lh.b` | yes: `mris_calc -o c_sub.crv lh.a sub lh.b` | same |  |
| `sub0` | mris_calc.cpp:1659 | same | `mris_calc -o c_sub0.crv lh.a sub0 lh.b` | yes: `mris_calc -o c_sub0.crv lh.a sub0 lh.b` | same |  |
| `sratio` | mris_calc.cpp:1663 | same | `mris_calc -o c_sratio.crv lh.a sratio lh.b` | yes: `mris_calc -o c_sratio.crv lh.a sratio lh.b` | same |  |
| `pctdiff` | mris_calc.cpp:1667 | same | `mris_calc -o c_pctdiff.crv lh.a pctdiff lh.b` | yes: `mris_calc -o c_pctdiff.crv lh.a pctdiff lh.b` | same |  |
| `pctdiff0` | mris_calc.cpp:1671 | same | `mris_calc -o c_pctdiff0.crv lh.a pctdiff0 lh.b` | yes: `mris_calc -o c_pctdiff0.crv lh.a pctdiff0 lh.b` | same |  |
| `sqd` | mris_calc.cpp:1675 | same | `mris_calc -o c_sqd.crv lh.a sqd lh.b` | yes: `mris_calc -o c_sqd.crv lh.a sqd lh.b` | same |  |
| `sqr` | mris_calc.cpp:1679 | same | `mris_calc -o u_sqr.crv lh.a sqr` | yes: `mris_calc -o u_sqr.crv lh.a sqr` | same |  |
| `sqrt` | mris_calc.cpp:1683 | same | `mris_calc -o u_sqrt.crv lh.a sqrt` | yes: `mris_calc -o u_sqrt.crv lh.a sqrt` | same |  |
| `not` | mris_calc.cpp:1687 | same | `mris_calc -o u_not.crv lh.a not` | yes: `mris_calc -o u_not.crv lh.a not` | same |  |
| `set` | mris_calc.cpp:1691 | same | `mris_calc lh.a set 3` | yes | same |  |
| `atan2` | mris_calc.cpp:1695 | same | `mris_calc -o c_atan2.crv lh.a atan2 lh.b` | yes: `mris_calc -o c_atan2.crv lh.a atan2 lh.b` | same |  |
| `bcor` | mris_calc.cpp:1699 | same | `mris_calc -o p_bcor.crv lh.sig bcor lh.pos` | yes: `mris_calc -o p_bcor.crv lh.sig bcor lh.pos` | same |  |
| `sig2p` | mris_calc.cpp:1703 | same | `mris_calc -o q_sig2p.crv lh.pos sig2p` | yes: `mris_calc -o q_sig2p.crv lh.pos sig2p` | same |  |
| `mag` | mris_calc.cpp:1707 | same | `mris_calc -o c_mag.crv lh.a mag lh.b` | yes: `mris_calc -o c_mag.crv lh.a mag lh.b` | same |  |
| `log10` | mris_calc.cpp:1711 | same | `mris_calc -o u_log10.crv lh.a log10` | yes: `mris_calc -o u_log10.crv lh.a log10` | same |  |
| `abs` | mris_calc.cpp:1715 | same | `mris_calc -o u_abs.crv lh.a abs` | yes: `mris_calc -o u_abs.crv lh.a abs` | same |  |
| `inv` | mris_calc.cpp:1719 | same | `mris_calc -o u_inv.crv lh.a inv` | yes: `mris_calc -o u_inv.crv lh.a inv` | same |  |
| `sign` | mris_calc.cpp:1723 | same | `mris_calc -o u_sign.crv lh.a sign` | yes: `mris_calc -o u_sign.crv lh.a sign` | same |  |
| `eq` | mris_calc.cpp:1728 | same | `mris_calc -o c_eq.crv lh.a eq lh.b` | yes: `mris_calc -o c_eq.crv lh.a eq lh.b` | same |  |
| `lt` | mris_calc.cpp:1732 | same | `mris_calc -o c_lt.crv lh.a lt lh.b` | yes: `mris_calc -o c_lt.crv lh.a lt lh.b` | same |  |
| `lte` | mris_calc.cpp:1736 | same | `mris_calc -o c_lte.crv lh.a lte lh.b` | yes: `mris_calc -o c_lte.crv lh.a lte lh.b` | same |  |
| `gt` | mris_calc.cpp:1740 | same | `mris_calc -o c_gt.crv lh.a gt lh.b` | yes: `mris_calc -o c_gt.crv lh.a gt lh.b` | same |  |
| `gte` | mris_calc.cpp:1744 | same | `mris_calc -o c_gte.crv lh.a gte lh.b` | yes: `mris_calc -o c_gte.crv lh.a gte lh.b` | same |  |
| `masked` | mris_calc.cpp:1748 | same | `mris_calc -o c_masked.crv lh.a masked lh.b` | yes: `mris_calc -o c_masked.crv lh.a masked lh.b` | same |  |
| `and` | mris_calc.cpp:1752 | same | `mris_calc -o i_and.crv lh.int and lh.sig` | yes: `mris_calc -o tmp.mgh tmp.mgh and rh.w-g.pct.mgh` | same |  |
| `or` | mris_calc.cpp:1756 | same | `mris_calc -o c_or.crv lh.a or lh.b` | yes: `mris_calc -o c_or.crv lh.a or lh.b` | same |  |
| `andbw` | mris_calc.cpp:1760 | same | `mris_calc -o c_andbw.crv lh.a andbw lh.b` | yes: `mris_calc -o c_andbw.crv lh.a andbw lh.b` | same |  |
| `orbw` | mris_calc.cpp:1764 | same | `mris_calc -o i_orbw.crv lh.int orbw lh.sig` | yes: `mris_calc -o i_orbw.crv lh.int orbw lh.sig` | same |  |
| `upperlimit` | mris_calc.cpp:1768 | same | `mris_calc -o c_upperlimit.crv lh.a upperlimit lh.b` | yes: `mris_calc -o c_upperlimit.crv lh.a upperlimit lh.b` | same |  |
| `lowerlimit` | mris_calc.cpp:1772 | same | `mris_calc -o c_lowerlimit.crv lh.a lowerlimit lh.b` | yes: `mris_calc -o c_lowerlimit.crv lh.a lowerlimit lh.b` | same |  |
| `stats` | mris_calc.cpp:1777 | same | `mris_calc -o st.txt lh.sig stats` | yes: `mris_calc -o st.txt lh.sig stats` | same |  |
| `size` | mris_calc.cpp:1781 | same | `mris_calc lh.sig size` | yes: `mris_calc lh.sig size` | same |  |
| `min` | mris_calc.cpp:1785 | same | `mris_calc -o mn.txt lh.sig min` | yes: `mris_calc -o mn.txt lh.sig min` | same |  |
| `max` | mris_calc.cpp:1789 | same | `mris_calc -o mx.txt lh.sig max` | yes: `mris_calc -o mx.txt lh.sig max` | same |  |
| `mean` | mris_calc.cpp:1793 | same | `mris_calc -o me.txt lh.sig mean` | yes: `mris_calc -o me.txt lh.sig mean` | same |  |
| `std` | mris_calc.cpp:1797 | same | `mris_calc -o sd.txt lh.sig std` | yes: `mris_calc -o sd.txt lh.sig std` | same |  |
| `sum` | mris_calc.cpp:1801 | same | `mris_calc -o su.txt lh.sig sum` | yes: `mris_calc -o su.txt lh.sig sum` | same |  |
| `prod` | mris_calc.cpp:1805 | same | `mris_calc -o pr.txt lh.sig prod` | yes: `mris_calc -o pr.txt lh.sig prod` | same |  |
| `norm` | mris_calc.cpp:1809 | same | `mris_calc lh.a norm lh.b` | yes: `mris_calc lh.a norm lh.b` | same |  |
| `log` | mris_calc.cpp:1813 | same | `mris_calc -o q_log.crv lh.pos log` | yes: `mris_calc -o q_log.crv lh.pos log` | same |  |
| `ascii` | mris_calc.cpp:1818 | same | `mris_calc lh.sig ascii` | yes: `mris_calc lh.sig ascii` | same |  |
