# FreeSurfer's surfaces hang on their input's last digit: the pial surface by 0.14 mm, a vertex's thickness by 0.06 mm (unrestricted)

FreeSurfer 8.2.0, seen from outside: its programs run as black boxes on the surfaces and volumes of its own recon-all, nothing from its source. Measured by the spec writer (track E) in its relay 48 (2026-12-24) for the clean room's judging rule
([`specs/freesurfer-mris-place-surface.md`](../../specs/freesurfer-mris-place-surface.md) §4); this file is open to everyone.

**What.** recon-all places the white surface twice and then the pial one (`mris_place_surface`), each from the one before. In 1 % of the vertices of the first surface (`?h.orig`) the last bit of each coordinate was changed: a few millionths of a millimetre. Everything else as recorded, the same mesh, the same volumes, labels and statistics.
Twelve hemispheres (six heads), two draws each:

| what changed | surface | runs | moved, mm: mean (least to largest run) | 95 % within | 99.9 % within | the largest | across the surface: mean, 95 % |
|---|---|---|---|---|---|---|---|
| a last bit of `orig` | white.preaparc | 24 | 0.0029 (0.0001 to 0.0125) | 0.0125 | 0.183 | 1.77 | 0.0023, 0.0097 |
| a last bit of `orig` | white | 24 | 0.0261 (0.0020 to 0.0676) | 0.0915 | 0.644 | 4.33 | 0.0182, 0.0706 |
| a last bit of `orig` | pial.T1 | 24 | 0.1418 (0.0647 to 0.2592) | 0.4425 | 1.693 | 6.40 | 0.0612, 0.2280 |
| a last bit of `orig` | thickness | 24 | 0.0640 (0.0331 to 0.1048) | 0.2327 | 0.959 | 3.27 | a head's mean by 0.00227, at most 0.01089 |

(The vertices of the cortex label; each vertex's distance between the two finished surfaces.) Between two such runs a vertex's thickness differs by 0.03 to 0.10 mm on average, by more than 0.23 mm at one vertex in twenty; the two thickness maps correlate at 0.97 to 0.99.

**What does not change.** A hemisphere's mean thickness: 0.002 mm on average, at most 0.011. And with the same input nothing changes at all: recon-all's recorded runs at one and at four threads give the same three surfaces bit for bit on all twelve hemispheres.

**Why.** Each step moves the vertices one after the other, a vertex staying where it is when its faces would cut another's; steps are kept or refused by the whole surface's error. A vertex that goes the other way at one of these forks takes its neighbours along, and each placement starts from the last one's result: 0.003 mm after the first, 0.026 after the second, 0.142 after the third.

**What it means.**

- **For a comparison of any program, version or platform with FreeSurfer, vertex by vertex: this is the floor.** Surfaces that agree within 0.03 mm (white) and 0.14 mm (pial) on average, thickness within 0.065 mm, are as near to FreeSurfer as FreeSurfer is to itself. PLAN.md §11.3's first thickness threshold (a mean absolute difference of 0.05 mm) lies below it for a comparison that does not reproduce the bits.
- **For a user of FreeSurfer**: a vertex's thickness carries about 0.06 mm of the program's own noise, besides the image's; averages over regions or subjects do not. Two builds whose arithmetic differs in one digit would give two such maps.
- **Bit-for-bit checks of the replica are not touched**: the same input gives the same output.

**How to see it.** `python -P validation/investigations/freesurfer-mris-place-surface-compare/placement.py job --head ds005454-sub-16 --hemi lh --variant e1` (then `band`, `tables`). The runs were made with larmorx's replica under `reproduce`, which gives FreeSurfer's recorded surfaces bit for bit; @@OFFICIAL@@
