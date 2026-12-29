# `mris_fix_topology`'s clean room beside the official program

What the implementer of `crates/larmorx-fs-topology` compared with FreeSurfer's official program while writing it, all from outside: files, printed lines, exit statuses. Open to clean rooms. The judging rule and the
runs with other seeds are the open tool's, [`../freesurfer-mris-fix-topology-compare/`](../freesurfer-mris-fix-topology-compare/README.md).

```sh
export PYTHONPATH=validation/src
B="scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-topology/beside.py --program '<command line of larmorx: a program's name and its arguments follow>'"
$B recorded [--heads ds005454-sub-16] [--threads 4]        # recon-all's call on the recorded hemispheres: the four files and every line of the run
$B one --head ds005454-sub-16 --hemi lh -- -niters 0 -patches 400 -correct_defect 11 -seed 3   # both programs on one call: the lines, first patches by their fitness
$B patches --head ds005454-sub-16 --hemi lh --defect 6 -- -niters 1       # `-save`: each first patch as it is made, smoothed and fitted, bit by bit
$B calls --file <calls> --balls <folder> [--only <name>] [--keep <folder>]   # both programs on the calls of a file (`<name> | <a ball, or head:hemi> | <NAME=value ...> | <options>`): status, both streams, every file
LARMORX_KEEP_TOPOLOGY=<folder> cargo test --release -p larmorx-fs-topology --test fix_topology; $B balls --folder <folder>   # the crate's own small cases by the official program
```

- Every official run goes through the oracle-output cache; `beside.py` refuses any option it does not know to be harmless (a debugging option of an official FreeSurfer program prints the licence file).
- **One term at a time**: `-mri 0 -curv 0 -unmri 0` leaves the curvatures alone in the printed fitness, six decimals of it, over a thousand first patches a run (`-niters 0 -patches 1000`): the way each rounding was found.

## `mris_topo_fixer` (relay 4, 2026-12-28)

`loops.py` asks both programs for ONE loop of a large defect from the same seed and reads the faces it went through off the written surface:

```sh
scripts/orchestration/boxed.sh 12 python -P validation/investigations/freesurfer-cleanroom-topology/loops.py --run ds005454-sub-16-classic --hemi lh --defect 14 --seeds 1-20 --program 'python -m larmorx --implementation clean-room freesurfer'
```

So the loop finder's last rules were found: what the races leave to the front (a closed region keeps the race's values in the front's own queue, whose order they spoil), who joins when neither race can by itself. With them 134 of 134 single loops
of two large defects are FreeSurfer's, and on three whole hemispheres every printed line but one count; before, every made subject was right and no whole head.

### Whole heads (relay 5, 2026-12-29)

`fixer_heads.py` compares on whole recorded heads, where made balls had shown nothing: `loops` reads the loop of every cut of every defect off the patches one run writes, `defects` draws whole corrections of single
defects over all heads, `caps` makes balls whose sphere is folded back, so that one defect holds many handles and other defects.

```sh
P="python -m larmorx --implementation clean-room freesurfer"
scripts/orchestration/boxed.sh 12 python -P validation/investigations/freesurfer-cleanroom-topology/fixer_heads.py loops --run ds005003-sub-RS001-classic --hemi lh --seeds 1-12 --program "$P"
```

- **Which race's faces join the front**: the one that ends first decides, by whether it touches the patch's border and by its own Euler number. The rule before was right on every made ball, and wrong wherever a region with holes of its own
  was closed off: 23 of 40 seeds of ds005003's defect 19, 26 of 48 of ds004173's defect 23. With it the loops of 20 hemispheres, 12 seeds each, are FreeSurfer's: about 15,000.
- **A defect takes what it encloses before the next one is looked for**: ds000256's left hemisphere lost its largest defect, of 16,718 vertices, for a small one inside it.
- **The last digits** came from the end: crossing faces are drawn apart by means of neighbours added up in single precision, in the order of a surface put together anew.
- `defects`: 314 of 314 calls every byte; `caps`: 450, one with a face in more voxels than FreeSurfer's list holds (FS-911, told since).

## Results (relay 3, 2026-12-27; `reproduce`)

- **Every line of the runs on the twelve recorded hemispheres is FreeSurfer's**, and every file (relay 2: nine of twelve). Question 16 below was which corner of a new face stands first: the
  specification says now that each corner's normal is the unsmoothed original surface's, looked at from the sphere's middle to the face's; 1,500 of 1,500 first patches of the two defects then have FreeSurfer's fitness.
- **Four of the five random cases left open are mended**, all by one rule: when FreeSurfer measures a surface it moves a vertex whose faces' directions cancel, and its neighbours in the order of their list, by up to a thousandth of a millimetre,
  but the sets of positions it keeps are the ones from before. So the sphere is centred from the kept positions, the original surface is the one that was read, and the greedy search's surface is moved once more at its end (its counts of crossing faces are
  FreeSurfer's since then on three recorded heads: 644, 1,220 and 432 at the first step). Left: one line about a triangle in a plane through the sphere's centre.
- **Random testing** (2026-12-27, half an hour, seed 20261228): the four small programs 14,295 of 14,295 calls; `mris_fix_topology` 1,498 calls, the 6 that differed the same since the rule above.
- Faster with the same bits, three to four times on one thread (`crates/larmorx-fs-topology`): ds005454 lh 27 s of processor time before, 10 after, on a busy machine.
- `many_pieces.py`: `mris_extract_main_component` on surfaces of up to 65,919 pieces, both modes as FreeSurfer or as the specification corrects it.

## Results (relay 2, 2026-12-27; `reproduce`)

- **Every option but the printed counts of FreeSurfer's own data structure**: 103 calls on small made subjects give the official program's status, both streams and every file (up to 945 files a call): the three searches, every kind of smoothing, `-edge_table`, `-variable`, `-add`, the soap bubble, `-save` with `-movie`, the louder
  modes, the environment's switches; on recorded heads the same but for the lines about crossing faces (below). The suite `freesurfer-fix-topology` holds the lines.
- **Found by these runs, not in the options' specification** (all sent to its writer): one number per edge in the order the third smoothing chooses by, kept by the border from patch to patch; the lists of crossing edges hold 1,000 whatever the defect's size, in the table's order, and a general exchange does not note where the edges went;
  a replacement's files are named by its parent's place; the elimination's number of `-save`; the positions `-wi` writes after each kind of smoothing, which the removal of crossing faces does not change.
- **Question 16 is one face**: in the patches that differ, FreeSurfer has turned the corners of one thin triangle round (the same face at the same place of the list, another first corner), so its normal's last bits differ and the rounds of moves blow them up. ds005454 lh, defect 11, seed 3, patch 938: the face 92690, 63345, 69997 is
  63345, 69997, 92690 in FreeSurfer; ds002422 lh, defect 15, seed 6, patch 266: 146259, 90668, 146308 is 146308, 146259, 90668. In both the first vertex lies nearly on the line between the other two. The corners' normals as the specification has them do not say so in either precision.
- **The normals' term**: the way from a vertex to its neighbour is taken in double precision, before the product with the normal (as single-precision differences, one product in some ten thousand falls into the neighbouring bin): 2,500 first patches of four large defects then have FreeSurfer's term, all but patch 266 above.
- **Random testing** (2026-12-27, half an hour, seed 20261227): 1,968 of 1,974 seeded subjects and calls agree; of the six that did not, one is mended (a message for an edge without faces that is divided) and five are open: the sphere's centring ends two steps later than FreeSurfer's on three small balls (`larmorx-fs-surf`'s; its line, and on one of them the patches), the
  initial terms of the normals and the curvatures have other last digits on one (a ball whose three tubes are no defects; one more among 270 seeded lines before), and a face through the sphere's centre is turned otherwise in the greedy search.
- **Faces of no area**: in 1,200 pairs of small triangles the crossing test of `larmorx-fs-surf` gives the official answer on all 591 proper pairs; where one triangle's corners lie on a line it says "crossing" in 255 pairs of 559 where FreeSurfer says "none" (FreeSurfer: only where the line runs through the other triangle, or lies in its plane as the second of the two).
  The greedy search makes such faces from a surface of whole half millimetres: other counts in the lines, the same corrected surface.

### What the default changes on the recorded heads (`default_moves.py`, 2026-12-27)

Measured with FreeSurfer's own patches, before the default weighed obtuse corners by their own angles (FS-2207): what drawing the crossing faces apart does, and nothing else.

The faces that cross in FreeSurfer's file drawn apart (FS-1756). *off*: how far the brain's intensity at the moved vertices lies from the middle between white and gray around them, in FreeSurfer's file and in larmorx's.

| hemisphere | vertices moved | mean, farthest (mm) | defects they lie at | off before | off after |
|---|---|---|---|---|---|
| ds000005-sub-01 lh | 28 | 0.79, 2.30 | 2 of 15 | 6.9 | 7.6 |
| ds000005-sub-01 rh | 35 | 1.23, 14.84 | 3 of 15 | 8.0 | 3.9 |
| ds000228-sub-pixar008 lh | 36 | 0.71, 1.75 | 3 of 28 | 10.9 | 8.8 |
| ds000228-sub-pixar008 rh | 205 | 0.92, 4.59 | 12 of 27 | 5.6 | 5.5 |
| ds002422-sub-02 lh | 480 | 1.52, 8.91 | 17 of 35 | 15.4 | 17.1 |
| ds002422-sub-02 rh | 609 | 1.92, 11.54 | 11 of 40 | 3.7 | 8.4 |
| ds004173-sub-603309 lh | 954 | 1.34, 11.70 | 28 of 96 | 3.9 | 7.1 |
| ds004173-sub-603309 rh | 724 | 1.04, 8.35 | 20 of 78 | 3.5 | 5.7 |
| ds005003-sub-RS001 lh | 573 | 1.16, 9.38 | 11 of 28 | 2.4 | 3.5 |
| ds005003-sub-RS001 rh | 39 | 0.95, 2.32 | 5 of 17 | 7.2 | 5.9 |
| ds005454-sub-16 lh | 78 | 0.95, 3.58 | 4 of 15 | 7.0 | 8.8 |
| ds005454-sub-16 rh | 53 | 0.59, 2.39 | 3 of 16 | 5.7 | 6.2 |

Every moved vertex is one of a patch or lies within 5 mm of a defect. **The surface no longer cuts itself, but the vertices are not nearer to the image for it**: farther on eight hemispheres of twelve. The way it is done (FreeSurfer's own: 100 rounds of smoothing on the vertices of crossing faces, until none is left) moves some of them far;
a way that moves them less is worth looking for. recon-all goes on with an even mesh and takes crossing faces out again right after this program.

## Results (relay 1, 2026-12-25; `reproduce`)

- **The corrected surface and the three defect files are FreeSurfer's, bit for bit, on the twelve recorded hemispheres** (the surface's provenance aside), and every line of the runs on nine; on the other three one generation's line each differs in its last digit.
- 2,000 of 2,000 first patches of five defects have FreeSurfer's fitness to the sixth decimal; four small balls with a handle and a fold (`tests/fix_topology.rs`) its files and lines.
- **Open.** One term at a time, over 6,012 first patches of three large defects (seeds 3 to 6): four patches differ in the intensities' term (one of them in the curvatures' too), by 1e-6 to 1e-3; a fifth differs in
  all four terms, so its shape or its place does. The generations' lines that differ on three hemispheres are of this kind. No kept patch of the twelve hemispheres is touched.
