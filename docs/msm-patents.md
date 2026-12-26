# MSM: what stands in the way of a clean room (first look, 2026-12-23)

Facts read from public pages on 2026-12-23 by the orchestrator, no legal advice: Google marks its status lines "an assumption and not a legal conclusion". Before a surface registration in MSM's place is published, somebody who may
give legal advice (a university's technology-transfer office) should read this page.

## Two United States patents, both in force

| | [US 8,131,069 B2](https://patents.google.com/patent/US8131069B2/en) | [US 8,126,291 B2](https://patents.google.com/patent/US8126291B2/en) |
|---|---|---|
| Title | optimizing single and dynamic Markov random fields with primal dual strategies (FastPD) | dense image registration using Markov Random Fields and efficient linear programming |
| Inventors | Komodakis, Paragios, Tziritas | Paragios, Glocker, Komodakis |
| Owner as listed | CentraleSupélec | CentraleSupélec |
| Filed, granted | 2008-06-12, 2012-03-06 | 2008-07-08, 2012-02-28 |
| Expiry as shown | 2031-01-03 | 2030-12-19 |
| Fees | the 12th year's paid (2023-09-03) | the 12th year's paid (2023-08-25) |
| Other countries | none listed | an international application, ceased; no other country listed |
| Independent claims, in short | 1 and 13: labels on a graph with single and pairwise costs, improved label by label with a maximum flow and a primal-dual pair, the labels dividing an image into regions; 11: the same set-up with copies of all labels at each node and balance variables | 1 and 16: two images, a coarser grid of control points, displacements as labels of a Markov random field with a dissimilarity and a pairwise smoothness cost, solved by a primal-dual linear program; **13: the same registration without naming how the energy is minimised**, the grid refined until the energy changes little |

The second one was not in our documents before. Its claim 13 does not depend on FastPD: replacing the optimiser alone may not be enough for a method that registers by displacement labels on a refined grid of control points.

## The other pieces of MSM_HOCR

- **ELC** (excludable local configurations, Ishikawa 2014): its licence forbids distributing derivatives without consent; no patent found in a first search. **HOCR** (Ishikawa 2009): reported to be under the MIT licence; no patent found.
- **QPBO** (Kolmogorov): GPL.
- No patent of MSM's own authors was found. FSL has a licence agreement of its own for FastPD.

## What follows for larmorx

- **No replica**, as decided (docs/licensing.md).
- **The clean room does not label displacements on a grid of control points at all.** It keeps MSM's purpose (align a sphere to the standard one by sulcal depth or other maps, with a limit on the distortion) and MSM's measured behaviour as its target, and minimises
  a continuous energy over the vertices, as `mris_register` and other published methods do, with derivatives. It is judged as the other program-level clean rooms are: within MSM's own spread, on the outputs fMRIPrep uses.
- Whether such a method comes close enough to MSM's result is an open question: a trial decides, before anything is promised.
- **Its method comes from what was public before these patents' first date (16 July 2007)**: aligning spheres by the sulcal depth with a continuous energy and a limit on the distortion was published in 1999 (Fischl, Sereno, Tootell and Dale, Human Brain
  Mapping 8). Each published method it takes is noted with its date and source; newer ones only after a look of their own.
- **The aim may be a better method, not a likeness of MSM** (the user, 2026-12-23: "what if we just develop a better method on top of that one?"): in its place, never built upon it: whatever still labels displacements as the patents claim stays under them,
  however improved. Better is measured: how well the folds, and maps the registration never saw (thickness, areas, function), agree between people; the distortion; the same person twice; the time. MSM, run as the user's own installed program, is the comparison.
  Published early (a preprint), the method stays free for everybody.
- **larmorprepx does not depend on it**: fMRIPrep itself has `--no-msm` (the alignment of the spheres then comes from FreeSurfer's registration), and only the outputs on the fsLR surface and in CIFTI use MSM's result. Until the clean room exists,
  larmorprepx offers the same switch, and may run an MSM the user has installed under its own licence.
- A clean room answers a licence (it copies no text), never a patent (which covers the method, however it was found).
- Its author reads neither MSM_HOCR's source nor the patents' texts beyond this page.

## The first trial (2026-12-23)

The method this page asks for exists as `crates/larmorx-surface-registration` ([its provenance](../crates/larmorx-surface-registration/PROVENANCE.md):
every idea in it was published before 16 July 2007, none labels displacements) and was measured beside MSM and FreeSurfer's registration on six heads:
[the bench](../validation/investigations/surface-registration/README.md). At MSM's own distortion it lays the folds on fsLR's better than MSM in all twelve hemispheres, in
seconds instead of half an hour. More heads, and maps of function, come next.

## The second trial (2026-12-24)

The same method, its prices untouched, on forty people chosen by rule before anything of them was downloaded: at MSM's distortion the folds and the place in
the head agree better than after MSM in all six people both ran on, thickness and grey-white contrast as well or better; against FreeSurfer's registration a draw between
people at a little over half its distortion; by function (eighteen people who saw one film) hardly a difference. [The record](validation/surface-register.md). It is
`lx.surface.register` now, experimental; larmorprepx does not run it yet.

## The third trial (2026-12-24)

Fifty more people, whose parcels were drawn by hand (Mindboggle-101): at MSM's distortion these parcels agree better than after MSM in all six people both ran on, and
the signals of people who saw one film in all seven. FreeSurfer's own registration, at more than twice the distortion, still keeps 1.2 % more of the cortex in
the same hand-drawn parcel than larmorx (85.4 % against 84.2 %); those parcels began from its automatic ones. Every rotation is tried now (a tenth of a
second), so a sphere may arrive in any position. [The record](validation/surface-register.md); larmorprepx does not run it yet.

## The fourth trial (2026-12-24)

Lesions: a mask on the person's image takes the cortex it touches out of the fit; that halves the error a wrong map brings around it, and brings the cortex around real
tumours nearer to healthy partners'. *Gentle* changes shape no more than MSM now. FreeSurfer's lead in the hand-drawn parcels lies where the rater kept its automatic
ones: with the folds laid on each other as well as after its registration it stays. [The record](validation/surface-register.md).

## The fifth trial (2026-12-25): MSM on lesions, and the method finished as a tool

Eight healthy hemispheres with a lesion of our own making, so that the right answer is known: with the lesion's mask larmorx lays the cortex beside it 5.0 mm from its
place (first 10 mm), MSM as fMRIPrep runs it 6.4 mm (its own weight for the lesion changes nothing), FreeSurfer's registration 6.5 mm; larmorx is nearer than MSM in all eight.
MSM needs 700 MB and half an hour for a hemisphere, larmorx 150 MB and one to four seconds. [The record](validation/surface-register.md); larmorprepx does not run it yet.
