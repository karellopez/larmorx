# `mris_fix_topology` (FreeSurfer 8.2.0): program-level behaviour spec

**A program-level spec** (after `specs/freesurfer-mris-sphere.md` and `specs/freesurfer-mris-register.md`, whose way it follows): it says what recon-all's calls must achieve, what of FreeSurfer's way there is free, how far FreeSurfer's own runs lie apart, and how a candidate is to be judged. Written by the spec writer (FreeSurfer's
foundations, track E, relays 47 and 48, 2026-12-23) from FreeSurfer 8.2.0's source, black-box runs of the official program and the replica author's `specs/mris_fix_topology.md` (**"the options spec"** below, with its section); behaviour, maths, conventions, messages and the validation plan, never code or routines
(`docs/porting-guide.md` §1). What black-box runs confirmed is marked **(observed)**.

**The two specs.** The options spec holds every option, message, file and defect, operation by operation, as the replica proves it (36 of 36 recorded steps): it is complete and stays the reference. This file says which of it a clean room must keep and which it may do its own way.

| Part | State |
|---|---|
| §1 Where it runs, §2 The reading path | READY: the options spec's §2 to §4c checked by models (§5.3), the making of a patch included |
| §3 What must hold and what is free | **DECIDED** (the orchestrator, 2026-12-23) |
| §4 The random numbers | READY |
| §5 FreeSurfer's own spread | READY: seven runs on each of the twelve hemispheres |
| §6 The judging rule | **FINAL** (2026-12-23, before any candidate existed) |
| §7 The speed plan | first estimates |
| §8 What is left to do | |

**Whoever implements it must not open** FreeSurfer's source, the replica crates (`crates-freesurfer/`), the findings `docs/findings/freesurfer-*.md`, `docs/freesurfer/`, the closed probes (`validation/probes/fs-*`), nor `docs/parts/`. Allowed: this file, the other specs, the papers, FreeSurfer's documentation and black-box runs of the
official program.

**Papers.** Fischl B, Liu A, Dale AM (2001), *Automated manifold surgery: constructing geometrically accurate and topologically correct models of the human cerebral cortex*, IEEE Transactions on Medical Imaging 20:70-80 (the defects on the sphere, the retessellation). Ségonne F, Pacheco J, Fischl B (2007), *Geometrically accurate
topology-correction of cortical surfaces using nonseparating loops*, IEEE Transactions on Medical Imaging 26:518-529 (what a good correction is judged by: intensity and curvature). The genetic search: Ségonne F, Grimson E, Fischl B (2005), *A genetic algorithm for the topology correction of cortical surfaces*, IPMI 2005, 393-405.

## 1. Where it runs

The white matter's first surface, cut out of a volume, has handles and holes; a sphere has none. `mris_fix_topology` finds the places (**defects**) where the surface, blown up to a sphere, folds over itself, takes their triangles out and spans each hole with new ones, over some of the same vertices, so that the whole becomes a sphere.
recon-all runs it once a hemisphere in the classic stream and in the v8 one, one thread, in the subject's `scripts` folder:

    mris_fix_topology -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 <subject> <?h>

| Reads | Writes | Read by |
|---|---|---|
| `?h.qsphere.nofix` (`mris_sphere -q`), `?h.inflated.nofix`, `?h.orig.nofix`, `mri/brain.mgz`, `mri/wm.mgz` | `?h.orig.premesh`; `?h.defect_labels`, `?h.defect_borders`, `?h.defect_chull` | `mris_remesh` (`?h.orig`, from which the white and the pial surfaces grow); the defect files: `mris_defects_pointset` and people who check a head |

FreeSurfer's time, one thread, twelve recorded calls **(observed**; recon-all's logs, other jobs beside):

| head | defects, lh / rh | the four largest, vertices (both) | handles before, lh / rh | s, lh / rh |
|---|---|---|---|---|
| ds000005-sub-01 | 15 / 15 | 473, 749, 789, 1156 | 8 / 14 | 209 / 126 |
| ds000228-sub-pixar008 (3.5 years) | 28 / 27 | 240, 334, 592, 679 | 20 / 25 | 166 / 166 |
| ds002422-sub-02 (1.5 T) | 35 / 40 | 1347, 1351, 1791, 2144 | 28 / 33 | 231 / 319 |
| ds004173-sub-603309 (strong motion) | 96 / 78 | 2270, 2806, 5672, 6143 | 109 / 125 | 630 / 1,925 |
| ds005003-sub-RS001 (a glioma) | 28 / 17 | 804, 1061, 1334, 4518 | 61 / 14 | 272 / 96 |
| ds005454-sub-16 | 15 / 16 | 502, 701, 830, 1190 | 11 / 11 | 98 / 420 |

At four threads 69 s where one takes 121 (its volume term alone has threads: so that term is about 57 % of the time), at eight no less; peak memory about 700 MiB (`docs/validation/freesurfer-mris-fix-topology.md`). **A defect of thousands of vertices decides a head's time.**

## 2. The reading path

For recon-all's calls: the options spec's §1 (the options of the command above; `-verbose_low`, which the tool uses), §2, §3 (the defects), §4 (the statistics), §4b to §4d (a patch, its fitness, the search), §4e (the end), §5 (the defects' switches). In `specs/freesurfer-surfio.md` the table of faces and the overlapping faces (§136, §158.11; ready: §173), edges that cross
on the sphere (§36), the second fundamental form (§103; ready: §173), the metric properties (§171), the removal of intersections (§154), the Euler counts and the removal of ripped vertices (§144). The other searches (§4f), the saved files (§4g) and the rest of the options serve options recon-all never gives. **The program is complete with all of them** (CLAUDE.md, "Full completeness for every tool"): a relay that has
only recon-all's calls answers the others with a clear error and status 1, lists them in its record, and the program is not called finished.

## 3. What must hold, and what is free

### 3.1 The way in five steps

1. **The sphere.** The quick sphere is smoothed on itself five times; every pair of faces whose edges cross there is *ambiguous*. Ambiguous faces that touch make a **defect**: its vertices, its **border** (the ring around it) and its **hull** (one ring more). Neighbouring defects that share a border become one.
2. **What is known around it.** Outside the defects the surface tells what gray and white look like here (histograms of the intensities half a millimetre out and in), how curved a cortex is (a map of the two curvatures) and how its faces bend against each other.
3. **A patch.** All pairs of a defect's kept vertices and its border are possible edges. Take them in some order; keep each that crosses none already kept (on the sphere); every triangle that closes is a face. **Any order gives a patch without a handle**: the order is the whole freedom. The patch's inner vertices are then smoothed and pulled to the edge between gray and white.
4. **Its fitness**: a sum of mean log-likelihoods: the intensities at its faces and at its vertices, the intensities of the volume on either side of it (ten times the weight), its curvatures, the angles between its normals.
5. **The search** for the order: first the program's own guess (edges of the original surface first, cluster by cluster), then ten patches a generation, crossed and mutated, until ten generations bring nothing; vertices no good patch uses are dropped on the way. The best is built in for good, and the next defect begins on the surface as it now is.

### 3.2 MUST

| What | Why |
|---|---|
| **The defects**: which vertices belong to which, the border, the hull, the kept vertices (options spec §3): **bit for bit**, the three files byte for byte | nothing random reaches them; they are what quality checks count; every later number depends on them |
| **The surface outside them**: every vertex and face that is in no defect, unmoved but for the smoothing of options spec §3 step 10, in the input's order: bit for bit | it is most of the cortex |
| **A sphere**: Euler number 2, each edge in two faces, the normals outward, **no two faces that cut each other in the file** | the program's purpose. FreeSurfer's own files do not keep the last: it takes the crossings out of positions it does not write (FS-1756; 14 to 754 pairs of crossing faces in the twelve recorded files, 2 to 1,288 in 84 runs: observed). The clean room takes them out of those it writes (`specs/freesurfer-surfio.md` §154), or never makes them |
| **A patch's vertices** are the defect's own and its border's, joined by edges that do not cross on the sphere | a clean room that made up vertices would give a surface with another meaning (and `mris_remesh` spreads them evenly afterwards anyway) |
| **The fitness**: its five terms, their weights, the statistics they rest on (options spec §4.3 to §4.6, §4c.6 and .7) | it says what a good patch is; the judging rule measures with it |
| **The last patch's positions** come from its smoothing and its matching (options spec §4c.2, .3), as every scored patch's do | the fitness is that of the moved patch |
| The lines and files of the options spec for the call; the counts of the search's own lines are the candidate's | recon-all's log is read by people and by tools |

### 3.3 FREE (decided by the orchestrator, 2026-12-23: all of it, as listed)

- **The search**: how orders are proposed, how many are scored, in what order, on how many threads, when it ends, which vertices are dropped. Its answer is judged by the fitness it reaches and by where the patch lies (§6), not by its path.
- **The random numbers** (§4). A clean room uses its own stream per defect, from the call's seed and the defect's number: then one defect's search does not change the next one's, and defects can be searched side by side.
- **The arithmetic of the making and the scoring**: any precision that leaves the choice between patches to more than its error. It cannot be FreeSurfer's by coming near it: the 25 rounds of smoothing and 40 of matching blow up a last digit wherever a patch folds. With one rounding of the face normals changed, 26 of 175 first patches had a vertex more than 0.01 mm elsewhere (the largest 0.53 mm), 23 another fitness by more than 0.01, one by 8.7
  **(observed**, in the closed model). A smoothing that does not do that (smaller steps, normals of the patch as a whole) is welcome where the fitness confirms it.
- **The cost that orders the edges first** (options spec §4.7): FreeSurfer's knows no intensity for the defect's own vertices (FS-1755). With the defect's mean white and gray in their place the first patch is fitter by 1.2 on average, with plain lengths on the sphere by 0.8 (178 defects, eight hemispheres, in the closed model), of the 6.8 the search then gains: a better start for nothing.
- **The crossing test's grid** (options spec §4b.9): FreeSurfer's filter now and then lets a crossing pass or sees one that is none. A clean room tests exactly (the orientation of three points on the sphere, `double`, with a rule for ties); so its patches have no crossing at all.
- **FS-1564, FS-1567, FS-1568** (the parents' weights, the elimination's counts) belong to the search.
- **Which neighbours the smoothing looks at** (FS-1563): FreeSurfer takes every other one in the order their edges were added, an accident of the search. A clean room takes all of them, with the same formula: to be confirmed by the fitness its patches reach.

**Better passes, only while three things hold too** (§6): the surface is one sphere without a crossing; its patches are not coarser than FreeSurfer's; and the white surface that grows from it lies no further from FreeSurfer's than FreeSurfer's own runs lie from each other. A search that climbs further than FreeSurfer's may drop more vertices, and may cut off a real gyrus where the intensities are poor: a higher score that does so is a loss.

## 4. The random numbers: which draws reach the result

One generator (`specs/freesurfer-core.md` §9), seeded once with 1234, in the defects' order. In each defect: the order of the clusters of original edges in each first patch but the first (eleven rounds of swaps), the first patches' mutations (one draw an edge, two where it is swapped), then in each generation the replacement's mutation, the filling of the parents' list, each child's second parent, which parent begins, and the
child's mutation when it is not the best yet. The table of the edges has tens of thousands of entries, so a scored patch has used thousands of draws.

**All of them reach the result only through one comparison**: is this patch's fitness above the best one's? And since the next defect goes on with the same generator, **one comparison that falls otherwise changes every defect after it** **(observed)**: the replica with exactly rounded logarithms, whose fitness differs in the last digit, gives another surface on 12 of the 36 recorded steps. So FreeSurfer's file is one draw among many that
it might as well have given, and a program cannot come near it by being nearly the same: it must be the same in every bit, or be judged by a yardstick that knows this. The way of `mris_inflate` and `mris_curvature` (equality) would mean every one of these thousands of scorings one after another, in FreeSurfer's arithmetic: the replica does that, in half of FreeSurfer's time, and hardly less is possible.

## 5. FreeSurfer's own spread

**The tool**: `validation/investigations/freesurfer-mris-fix-topology-compare/topology.py` (open; its README has every command). Its runs are recon-all's call with another seed (`s1` to `s5`) or the last bit of 1 % of the original surface's vertices changed (`e1`), each with `-verbose_low`, which makes the program say the terms of each defect's first and
kept patch and changes no number **(observed)**. They were made with larmorx's replica under `reproduce`, which gives FreeSurfer's files bit for bit in every one of the runs compared (seed 1 on three hemispheres; seed 1234 on all twelve, recorded).

### 5.1 What the search brings

Over the 84 runs (410 defects, seven times each): a defect's search takes 28 generations on average, 24 for the smallest, 32 for those of 200 to 1,000 vertices. It lifts the fitness by 5.9 (from about -88 to -82); in the first eleven runs, whose terms were taken apart: 1.1 by the curvatures' term, 0.6 by the faces', 0.4 by the vertices', 0.1 by the normals', and 4 by the volume's (0.4, times ten). A finished patch holds a quarter
to a third of a small defect's vertices, a tenth of a large one's: **most of a large defect is folded surface that goes away**.

### 5.2 How far two runs lie apart

Seven runs a hemisphere: the seeds 1234 and 1 to 5, and a last bit of 1 % of the input's vertices (`e1`). Each defect's fitness from the finished file (§5.3); the distances between every two runs (21 pairs): the **patches'** (points over both; the nearest point of the other; the mean over both areas; two samplings of one surface lie 0.02 mm apart by it) and the **first white surfaces'** near the defect
(recon-all's next steps on every run; the vertices that start within 2 mm of the patch, to the nearest place of the other surface). The spread of a fitness is its standard deviation between the runs.

| hemisphere | defects | fitness: first patch, kept | its spread between runs | patches apart, mm: mean, the farthest defect | white surfaces apart near the defects, mm: the same | vertices, most less fewest |
|---|---|---|---|---|---|---|
| ds000005-sub-01 lh | 15 | -98.4, -88.4 | 1.28 | 0.104, 0.27 | 0.111, 0.31 | 96 |
| ds000005-sub-01 rh | 15 | -88.5, -82.6 | 0.48 | 0.117, 0.29 | 0.086, 0.20 | 118 |
| ds000228-sub-pixar008 lh | 28 | -92.9, -84.8 | 1.78 | 0.104, 0.18 | 0.100, 0.23 | 129 |
| ds000228-sub-pixar008 rh | 27 | -92.3, -84.4 | 0.79 | 0.124, 0.36 | 0.110, 0.29 | 218 |
| ds002422-sub-02 lh | 35 | -99.9, -93.6 | 0.75 | 0.158, 0.63 | 0.138, 0.59 | 280 |
| ds002422-sub-02 rh | 40 | -84.6, -80.6 | 1.14 | 0.126, 0.56 | 0.114, 0.31 | 552 |
| ds004173-sub-603309 lh | 96 | -83.2, -77.4 | 1.35 | 0.141, 1.26 | 0.115, 0.43 | 826 |
| ds004173-sub-603309 rh | 78 | -79.7, -74.8 | 0.77 | 0.141, 0.41 | 0.118, 0.36 | 723 |
| ds005003-sub-RS001 lh | 28 | -83.6, -79.0 | 0.63 | 0.141, 0.33 | 0.148, 0.55 | 472 |
| ds005003-sub-RS001 rh | 17 | -86.2, -81.4 | 0.42 | 0.094, 0.17 | 0.069, 0.13 | 26 |
| ds005454-sub-16 lh | 15 | -103.6, -96.9 | 0.64 | 0.147, 0.32 | 0.122, 0.22 | 201 |
| ds005454-sub-16 rh | 16 | -98.9, -93.1 | 0.79 | 0.124, 0.25 | 0.089, 0.15 | 182 |

| defects of | how many | fitness gained by the search | its spread between runs: median, root mean square | patches apart, mm: median, 90 % below | white surfaces apart, mm: median, 90 % below |
|---|---|---|---|---|---|
| 0 to 19 vertices | 72 | 4.4 | 0.25, 0.68 | 0.049, 0.09 | 0.102, 0.17 |
| 20 to 49 vertices | 125 | 6.0 | 0.41, 1.16 | 0.101, 0.15 | 0.080, 0.19 |
| 50 to 199 vertices | 138 | 6.6 | 0.46, 0.86 | 0.132, 0.21 | 0.091, 0.19 |
| 200 to 999 vertices | 60 | 5.1 | 0.49, 0.79 | 0.195, 0.33 | 0.121, 0.22 |
| 1000 vertices or more | 15 | 7.8 | 0.49, 2.79 | 0.333, 0.60 | 0.176, 0.37 |
| all | 410 | 5.9 | 0.42, 1.05 | 0.112, 0.24 | 0.098, 0.20 |

**What it says.**

- **A last bit is as good a draw as another seed**: the pairs with `e1` lie 0.132 mm apart in the patches and 0.114 in the white surfaces, those of two seeds 0.133 and 0.115. So FreeSurfer's own file is no more "right" than any of the seven.
- **Half the defects reach the same fitness within 0.4**, a fifteenth of what the search gains; a few find another kind of patch altogether (the root mean square is more than twice the median, for the largest defects six times).
- **The white surface keeps the difference**: where two patches lie 0.11 mm apart in the middle, so do the white surfaces that grow from them (0.10); the placement does not pull them together. Far from every defect two runs' white surfaces lie 0.03 mm apart (one pair looked at: the even mesh is laid anew over the whole surface each time), at a patch 0.17.
- In 2.2 % of the cases (a run and a defect) 95 % of the white surface near the defect lies more than 1 mm from every other run's: another anatomy.
- The vertices and faces outside the defects are the same in every run, bit for bit.
- **The search's draws matter little where the defect is small and much where it is large**: a clean room that searches the large ones better will be seen there.

### 5.3 The measure itself, and the check of the text

A program written from the options spec's §2 to §4c alone (**closed** to the clean room: by this text's own writer) gives, before the search, the three defect files of the twelve recorded hemispheres byte for byte and every line with a number, and after it, **from nothing but the finished surface, the five terms of each defect's patch** as
the run itself said them: of 630 defects in 21 runs 582 in all five terms to the fourth decimal; the others differ by at most 0.06 in a fitness of about -90, most of them large ones by a thousandth in the volume term, where a few voxels lie at the same distance from two faces **(observed)**. So the measure is FreeSurfer's own, and any program's surface can be held against it. It found seven places where the options spec could be read wrongly; they are corrected there.

**The making of a patch** (relay 48): the same writer's program, from the options spec's §4.7, §4b.9, §4b.10 and §4c.2 to §4c.7, makes the first patch of each defect from the edges in the table's own order: on eleven hemispheres **301 patches, all with FreeSurfer's vertices, edges and faces, 289 with its five terms to the fourth decimal**, the others within 0.001 **(observed)**. Beside a copy of the program that prints them, every edge, its order,
every face and every coordinate after smoothing and matching are bit for bit the same. Six more places of the options spec are corrected.

## 6. The judging rule: FINAL (2026-12-23; one measure of (d) put right on 2026-12-25; both before any candidate existed)

By the orchestrator's decision (§3.3): FreeSurfer's file is one draw among many, so a candidate is judged by a yardstick that knows it, and **better passes only while the surface is one sphere without a crossing, its patches are not coarser, and what grows from it suffers nothing**. The numbers are FreeSurfer's own runs' alone. **No part of it changes after a candidate's result.**

**A candidate runs 60 times**: recon-all's call with the seeds 1 to 5 on the twelve recorded hemispheres (410 defects), at one thread count the report names; after each run recon-all's next steps to the first white surface, by FreeSurfer's programs or by larmorx's replicas under `reproduce`, which give the same bits (`topology.py white`: `mris_remesh`, `mris_remove_intersection`, `mris_autodet_gwstats`,
`mris_place_surface`). Then `rule.py measure` and `rule.py trial`. Each defect counts alike unless said; FreeSurfer's side is its seven runs a hemisphere of §5. The trial is judged once, as a whole; every figure is shown. It passes when all of these hold:

**(a) On every run**: the three defect files byte for byte; every vertex and face outside the defects bit for bit, in their order (§3.2); **one sphere**: Euler number 2, one piece, every edge in two faces and run once each way, the normals outward, **no two faces that cut each other**; exit status 0; the kinds of lines (what stands between `CORRECTING DEFECT` and `After retessellation of defect` is the search's own: free). `rule.py measure` compares all of it with FreeSurfer's recorded run (until 2026-12-25 it counted the vertices and faces outside the
defects and compared nothing else of them, nor the defect files and the lines). FreeSurfer's own files would not pass (a): every one holds crossing faces (FS-1756); the rule asks for better there on purpose, and its chances below leave (a) aside.

**(b) As fit.** The fitness of each patch, computed by the tool from the finished file with FreeSurfer's own measure (§5.3), less the mean of FreeSurfer's seven patches of that defect: its mean over all defects, and the same with each defect weighed by its vertices, not below minus a one-sided 99 % margin; and the share of the candidate's patches less fit than every one of FreeSurfer's seven,
no more than FreeSurfer's own share plus its margin. The last sees what a mean hides: a program that is better on most and lost on some.

**(c) Not coarser.** The vertices kept of each defect, and the area of the patch's largest face, each over FreeSurfer's (geometric means over runs and defects): at least 0.90 and at most 1.10. These two bounds are chosen (and confirmed by the orchestrator, 2026-12-24, before any candidate existed): FreeSurfer's own method given three times the patches climbs higher, keeps 5 % fewer vertices, and its white surfaces lie as near as before (below); `mris_remesh` makes the mesh even right afterwards, and (d) sees what is left.

**(d) What grows from it.** The white surface near each defect (the vertices that start within 2 mm of the patch), as far from FreeSurfer's as FreeSurfer's runs are from each other and no farther than the margin: its mean distance and the distance 95 % of it stay within, pooled over defects and pairs of runs; and the share of defects where 95 % of it lies **more than 1 mm from every one of
six of FreeSurfer's runs** (each choice of six of the seven in turn, averaged), no more than FreeSurfer's own share (each run against the six others) plus its margin: another anatomy, a gyrus cut off or a hole filled where no run of FreeSurfer does it.

**(e) A guard**: the patches themselves lie no farther from FreeSurfer's than 1.25 times its own patches from each other, in the mean and at 95 %.

| measure | FreeSurfer against itself | limit |
|---|---|---|
| fitness, each defect alike, less FreeSurfer's | 0 | >= -0.06999 |
| the same, each defect by its vertices | 0 | >= -0.4405 |
| share of patches less fit than every one of FreeSurfer's on that defect | 0.1171 | <= 0.1375 |
| vertices kept, over FreeSurfer's | 1 | >= 0.9 |
| the largest face's area, over FreeSurfer's | 1 | <= 1.1 |
| the patches' distance (mm) | 0.1328 | <= 0.166 |
| 95 % of a patch within (mm) | 0.4161 | <= 0.5201 |
| the white surfaces' distance near the defects (mm) | 0.1145 | <= 0.1169 |
| 95 % of it within (mm) | 0.4931 | <= 0.5094 |
| share of defects where the white surface lies away from every six of FreeSurfer's seven | 0.01812 | <= 0.02802 |

**The margins**: FreeSurfer's seven runs of each defect are dealt at random, three in the candidate's place and four as FreeSurfer's; the scatter of a defect's figure over 200 deals, brought to five runs against seven, gives the pooled figure's standard error (the defects are independent draws); 2.3263 of them.

**The rule's chances** (`rule.py chance`: three of FreeSurfer's own runs in the candidate's place against the other four, 2,000 deals, the margins made for that): a program exactly as good passes everything at once in **94.5 %** of trials; each measure alone in 98.3 % or more.

**The same with whole runs, five against seven** (2026-12-27; what the figure would decide was written down before it was known, and no candidate existed): FreeSurfer's runs with the seeds 6 to 10 on every hemisphere, twelve runs each now; in 2,000 draws five whole runs of each hemisphere stand in the candidate's place beside the other seven (`whole_runs.py`). A program exactly as good passes everything at once in **95.1 %** of the trials (each measure alone in 98.0 % or more; the scatter of every figure is what the margins were made from: 0.034 for the fitness, 0.0011 mm for the white surfaces). **The rule stays as it is.**

**Two measures hold one run against the extreme of several others** (looked at on 2026-12-25, after the same form had made a condition of `specs/freesurfer-mris-register.md` §6.3 fail FreeSurfer itself in a third of the trials). The share so far off falls with the number of the others, so both sides must have the same number:

| each of FreeSurfer's runs against `n` of its others (410 defects) | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| less fit than all `n` (by counting alone `1 / (n + 1)`, less the ties) | 0.478 | 0.317 | 0.237 | 0.189 | 0.157 | 0.134 |
| its white surface more than 1 mm from all `n` | 0.100 | 0.051 | 0.034 | 0.026 | 0.021 | 0.018 |

- *Less fit than every one of FreeSurfer's seven*: right as it was: FreeSurfer's own share is the 0.134 above, brought from six others to seven (times 7/8: 0.117).
- *Away from all of FreeSurfer's*: **was wrong until 2026-12-25**: the candidate was held against seven runs, FreeSurfer's figure (0.0215) came from five others: the limit, 0.0319, let a program lose 1.8 times as many patches as FreeSurfer does. Now six on both sides: 0.0181, limit 0.0280 (1.5 times).

**What it catches** (`rule.py trial`, FreeSurfer's own method made worse or given more, by the program's options, the crossings of (a) left aside): 

| | FreeSurfer against itself, limit | three generations (`w`: a tenth of the search, 19 to 24 s for 100 to 360 on ds000005-sub-01), twelve hemispheres, three seeds | thirty patches a generation (`b`: three times the search), six hemispheres, two seeds (its limits made for these) |
|---|---|---|---|
| fitness less FreeSurfer's | 0, >= -0.08 | **-1.58: fails** | +0.69 (>= -0.20) |
| by the defects' vertices | 0, >= -0.53 | **-3.01: fails** | +0.64 (>= -0.27) |
| less fit than all of FreeSurfer's | 0.117, <= 0.141 | **0.671: fails** | 0.030 (<= 0.173) |
| vertices kept | 1, >= 0.90 | 1.21 | 0.948 |
| the largest face | 1, <= 1.10 | 0.86 | 1.00 |
| the patches' distance, mm | 0.133, <= 0.166 | 0.152 | 0.115 (own 0.119) |
| **the white surfaces' distance, mm** | 0.1145, <= 0.1171 | **0.1227: fails** | 0.1043 (own 0.1033, <= 0.1083) |
| 95 % of it within, mm | 0.493, <= 0.511 | **0.550: fails** | 0.461 (own 0.450, <= 0.480) |
| away from every six of FreeSurfer's seven | 0.018, <= 0.028 | **0.039: fails** | 0.014 (own 0.010, <= 0.029) |

A tenth of the search is caught by the fitness at once, and by the white surfaces too, though these are only 7 % farther: **a tight limit is needed there, and these data give one.** More search passes: fitter, and no farther from FreeSurfer's. (On two heads alone, 85 defects, the poorer search's white surfaces had passed: the twelve hemispheres are needed.)

## 7. The speed plan

**The goal: a head's two hemispheres in a few seconds at eight threads; the worst head (ds004173, 2,555 s) in under half a minute.** First estimates, from the lines of the runs and the options spec:

- FreeSurfer scores some 17 patches a generation, 20 to 60 generations a defect: about 7,000 patches on ds005454-sub-16's left hemisphere, 12 ms each. **Everything is in those 12 ms**: the crossing tests of the retessellation, the distances of the volume term, the 25 and 40 rounds of smoothing and matching.
- **The crossings once per defect.** Whether two possible edges cross does not depend on the order: a table of bits, one row an edge, made once with vectors and threads. A patch is then a walk through its order with an "is any of my crossing edges kept?" per edge: microseconds. (FreeSurfer has the option, `-edge_table`, off in recon-all, and keeps at most 1,000 crossings an edge.) Large defects: 6,143 vertices make 19 million pairs: keep the possible edges
  short (FreeSurfer's own cost puts long ones last) or build rows only when an edge is reached.
- **The volume term** (57 % of FreeSurfer's time): signed distances from every voxel of the defect's box, at half a millimetre, to every face near it. Only the patch's faces change: the distances to the rest of the surface once per defect (the replica does this: `docs/validation/freesurfer-mris-fix-topology.md`); the patch's own faces in a band of the width that counts (the term only asks inside or outside, half a millimetre away and more).
- **Threads**: a generation's patches are scored side by side; defects far from each other too, since each only sees its own surroundings: the large ones first, alone with all threads.
- **A better search**: a child differs from its parent in few places of the order, so its patch differs in few edges: score only what changed (smoothing reaches 25 rings, but its effect fades). And patches near the best one's shape tried by swapping two crossing edges, the smallest step there is, instead of shuffling a tenth of an order of thousands.

## 8. What is left to do

1. The final white surface and the pial one near the defects, the thickness there: the rule looks at the first white surface (`white.preaparc`), from which the final one starts; the steps between (the sphere, the registration, the labels) take hours a run. To be looked at once, on two heads, when a candidate has passed.
2. The rest of the options (options spec §4f, §4g): the program is complete only with them.
