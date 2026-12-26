# mris_convert, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_convert.cpp | same | `mris_convert paint.w o.txt` | yes: `mris_convert lh.out.gii ./lh.back.asc` |

## Options (52 of 52)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_convert.cpp:175 | same | `mris_convert -version` | yes: `mris_convert -version paint.w o.txt` |
| `--all-info` | mris_convert.cpp:175 | same | `mris_convert --all-info` | yes: `mris_convert --all-info paint.w o.txt` |
| `-all-info` | mris_convert.cpp:175 | same | `mris_convert -all-info` | yes: `mris_convert -all-info paint.w o.txt` |
| `--help` | mris_convert.cpp:780 | same | `mris_convert --help` (prints and stops) | - |
| `--version` | mris_convert.cpp:784 | same | `mris_convert --version` | yes |
| `-center` | mris_convert.cpp:788 | same | `mris_convert -center -s 1.5 subj/surf/lh.white o.asc` | yes |
| `--center` | mris_convert.cpp:788 | same | `mris_convert --center --left-right-rev subj/surf/lh.white o.asc` | yes |
| `--annot` (word) | mris_convert.cpp:793 | same | `mris_convert --annot subj/label/lh.parts.annot subj/surf/lh.white ./lh.o.annot` | yes: `mris_convert --annot ../label/lh.aparc.annot ../surf/lh.white o.gii` |
| `--ctab` (word) | mris_convert.cpp:799 | same | `mris_convert --annot subj/label/lh.parts.annot --ctab t.txt subj/surf/lh.white o.gii` | yes |
| `--no-writect` | mris_convert.cpp:804 | same | `mris_convert --annot subj/label/lh.parts.annot --no-writect subj/surf/lh.white o.gii` | yes |
| `--label2mask` | mris_convert.cpp:809 | same | `mris_convert --label2mask subj/surf/lh.white subj/label/lh.part.label o.mgh` | yes |
| `--area` | mris_convert.cpp:820 | same | `mris_convert --area subj/surf/lh.white o.mgh` | yes: `mris_convert --area ../surf/rh.white o.mgh` |
| `--max-edge-stat` | mris_convert.cpp:836 | same | `mris_convert --max-edge-stat subj/surf/lh.white 2 o.mgh` | yes |
| `--angle` | mris_convert.cpp:852 | same | `mris_convert --angle subj/surf/lh.white o.mgh` | yes |
| `--volume` | mris_convert.cpp:863 | same | `mris_convert --volume subj lh subj/surf/lh.o` | yes |
| `--volume2` | mris_convert.cpp:872 | same | `mris_convert --volume2 subj/surf/lh.white subj/surf/lh.pial nolabel ./lh.vol` | yes |
| `--da_num` (int) | mris_convert.cpp:893 | same | `mris_convert --da_num 1 paint.w o.txt` | yes |
| `--label` (word, word) | mris_convert.cpp:898 | same | `mris_convert --label subj/label/lh.part.label Left-Thing subj/surf/lh.white o.gii` | yes |
| `--labelstats` (word) | mris_convert.cpp:905 | same | `mris_convert --label subj/label/lh.part.label part --labelstats s.gii subj/surf/lh.white o.gii` | yes |
| `--parcstats` (word) | mris_convert.cpp:911 | same | `mris_convert --annot subj/label/lh.parts.annot --parcstats stats.txt subj/surf/lh.white o.gii` | yes |
| `--combinesurfs` (word) | mris_convert.cpp:917 | same | `mris_convert --combinesurfs subj/surf/lh.white subj/surf/lh.pial o` | yes |
| `--mergegifti` | mris_convert.cpp:925 | same | `mris_convert -c subj/surf/lh.curv subj/surf/lh.sulc map.mgh --mergegifti subj/surf/lh.white o.gii` | yes: `mris_convert -c ../surf/rh.thickness ../surf/rh.curv --mergegifti ../surf/rh.white o.gii` |
| `--splitgifti` | mris_convert.cpp:929 | same | `mris_convert --splitgifti --giftioutdir split both.gii lh.white.split` | yes |
| `--giftioutdir` (word) | mris_convert.cpp:933 | same | `mris_convert --splitgifti --giftioutdir split both.gii lh.white.split` | yes |
| `--delete-cmds` | mris_convert.cpp:938 | same | `mris_convert --delete-cmds subj/surf/lh.white o` | yes |
| `--userealras` | mris_convert.cpp:942 | same | `mris_convert --userealras subj/surf/lh.white o` | yes |
| `--usesurfras` | mris_convert.cpp:947 | same | `mris_convert --usesurfras scanner.white lh.tkr.gii` | yes |
| `--cras_correction` | mris_convert.cpp:952 | same | `mris_convert --CRAS_CORRECTION subj/surf/lh.white lh.o.gii` | yes |
| `--cras_add` | mris_convert.cpp:952 | same | `mris_convert --cras_add subj/surf/lh.white o` | yes |
| `--cras_remove` | mris_convert.cpp:958 | same | `mris_convert --to-scanner --cras_remove subj/surf/lh.white o.asc` | yes |
| `--cras_subtract` | mris_convert.cpp:958 | same | `mris_convert --cras_subtract subj/surf/lh.white o` | yes |
| `--to-scanner` | mris_convert.cpp:964 | same | `mris_convert --to-scanner plain o` | yes: `mris_convert --to-scanner ../surf/rh.pial rh.o.gii` |
| `--to-tkr` | mris_convert.cpp:970 | same | `mris_convert --to-tkr scanner.white lh.tkr.asc` | yes |
| `--upsample` (int, int) | mris_convert.cpp:976 | same | `mris_convert --upsample 0 7 subj/surf/lh.white o` | yes |
| `--to-surf` (word) | mris_convert.cpp:981 | same | `mris_convert --to-surf plain subj/surf/lh.white o.asc` | yes |
| `--vol-geom` (word) | mris_convert.cpp:987 | same | `mris_convert --vol-geom subj/mri/orig.mgh subj/surf/lh.white o` | yes |
| `--remove-vol-geom` | mris_convert.cpp:996 | same | `mris_convert --remove-vol-geom subj/surf/lh.white o` | yes |
| `--left-right-rev` | mris_convert.cpp:1000 | same | `mris_convert --center --left-right-rev subj/surf/lh.white o.asc` | yes |
| `--to-curv` | mris_convert.cpp:1001 | same | `mris_convert --to-curv map.mgh subj/surf/lh.white ./lh.fromvol` | yes |
| `-a` | mris_convert.cpp:1018 | same | `mris_convert -a subj/surf/lh.white o.txt` | yes |
| `-f` (word) | mris_convert.cpp:1021 | same | `mris_convert -f map.mgh subj/surf/lh.white o.mgh` | yes |
| `-c` (word) | mris_convert.cpp:1026 | same | `mris_convert -c map.mgh subj/surf/lh.white o.gii` | yes: `mris_convert -c ../surf/rh.thickness ../surf/rh.white o.gii` |
| `-n` | mris_convert.cpp:1051 | same | `mris_convert -n subj/surf/lh.white o.asc` | yes |
| `-o` (word) | mris_convert.cpp:1054 | same | `mris_convert -p -o subj/surf/lh.pial subj/surf/lh.flat lh.o.patch` | refused: exit 251: error: MRISreadPatch: bad vertex # (62977023) found in patch file |
| `-s` (float) | mris_convert.cpp:1059 | same | `mris_convert -s none subj/surf/lh.white o` | yes |
| `-r` | mris_convert.cpp:1063 | same | `mris_convert -r paint.w o.txt` | yes |
| `-p` | mris_convert.cpp:1066 | same | `mris_convert -p subj/surf/lh.flat lh.o.patch` | refused: exit 251: error: MRISreadPatch: bad vertex # (62977023) found in patch file |
| `-t` (word) | mris_convert.cpp:1070 | same | `mris_convert -t subj subj/surf/lh.white o.asc` | yes |
| `-v` | mris_convert.cpp:1075 | same | `mris_convert -v subj/surf/lh.white o.txt` | yes |
| `-?` | mris_convert.cpp:1079 | same | `mris_convert -?` (prints and stops) | - |
| `-u` | mris_convert.cpp:1079 | same | `mris_convert -u` (prints and stops) | - |
| `-h` | mris_convert.cpp:1079 | same | `mris_convert -h` (prints and stops) | - |

## Surfaces written (10 of 10)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `./lh.out.asc` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.asc` | yes |
| `./lh.out.geo` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.geo` | yes |
| `./lh.out.tri` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.tri` | yes |
| `./lh.out.ico` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.ico` | yes |
| `./lh.out.vtk` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.vtk` | yes |
| `./lh.out.stl` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.stl` | yes |
| `./lh.out.gii` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.gii` | yes |
| `./lh.out.mgh` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.mgh` | yes |
| `./lh.out.mgz` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.out.mgz` | yes |
| `./lh.plain` | utils/mrisurf_io.cpp:2542 | same | `mris_convert subj/surf/lh.white ./lh.plain` | yes |

## Surfaces read (10 of 10)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `lh.out.asc` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.out.asc ./lh.back.asc` | yes |
| `lh.out.geo` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.out.geo ./lh.back.asc` | yes |
| `lh.out.tri` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.out.tri ./lh.back.asc` | yes |
| `lh.out.ico` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.out.ico ./lh.back.asc` | yes |
| `lh.out.vtk` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.out.vtk ./lh.back.asc` | yes |
| `lh.out.stl` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.out.stl ./lh.back.asc` | yes |
| `lh.out.gii` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.out.gii ./lh.back.asc` | yes |
| `lh.out.mgh` | utils/mrisurf_io.cpp:2542 | dead | FreeSurfer writes a surface as a volume but reads no volume as a surface; both end alike: `mris_convert lh.out.mgh ./lh.back.asc` | - |
| `lh.out.mgz` | utils/mrisurf_io.cpp:2542 | dead | FreeSurfer writes a surface as a volume but reads no volume as a surface; both end alike: `mris_convert lh.out.mgz ./lh.back.asc` | - |
| `lh.plain` | utils/mrisurf_io.cpp:2542 | same | `mris_convert lh.plain ./lh.back.asc` | yes |
