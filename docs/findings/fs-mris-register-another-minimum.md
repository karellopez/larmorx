# FreeSurfer's `mris_register` can settle in another place: one recorded hemisphere (unrestricted)

FreeSurfer 8.2.0, seen from outside: its own programs run as black boxes on its own surfaces, nothing from its source. Found by the
spec writer (track E) in its relays 43 to 45 (2026-12-23) while measuring `mris_sphere`'s spread
([`specs/freesurfer-mris-sphere.md`](../../specs/freesurfer-mris-sphere.md) §6.4); this file is open to everyone.

**What.** recon-all's registration of the **right hemisphere of `ds005454-sub-16`** to the average folding pattern
(`rh.sphere.reg`, with it `rh.aparc.annot`, `rh.aparc.a2009s.annot` and every map onto fsaverage) lies about **19 mm** from where the
same programs put it when only `mris_sphere`'s random numbers change (`-seed`, an official option; recon-all passes 1234). On the
other eleven recorded surfaces the same change moves the registration 0.2 to 1.6 mm.

| `mris_sphere -seed` | the first rotation `mris_register` prints (degrees) | its error | distance of the registered sphere to seed 1234's | to the other seeds' | rank correlation with the atlas over the cortex: sulcal depth, smoothed curvature |
|---|---|---|---|---|---|
| **1234 (recon-all's)** | (-4.0, 1.0, 12.0) | 236,636 | - | 18.3 to 19.6 mm | 0.642, 0.362 |
| 1 | (6.0, -4.0, 20.0) | 231,862 | 19.6 mm | 1.5 to 2.4 mm | 0.677, 0.398 |
| 2 | (6.5, -2.0, 19.0) | 229,136 | 18.3 mm | 1.7 to 3.4 mm | 0.714, 0.425 |
| 3 | (7.0, -4.0, 20.0) | 235,749 | 18.6 mm | 1.5 to 2.6 mm | 0.694, 0.413 |
| 4 | (5.5, -4.0, 20.5) | 233,396 | 18.6 mm | 2.2 to 3.4 mm | 0.666, 0.380 |

(Distances: the mean over the vertices, along the sphere of 100 mm radius.) **The four other seeds agree with each other; recon-all's own run is the odd one, and the worse one.** The spheres themselves are no further
apart than on other surfaces (1.7 to 2.3 mm after the best rotation), so the difference is made by `mris_register`: its search for the
first rotation ends in one of two places whose errors differ by 0.4 to 3 %, and the rest of the registration stays there. recon-all's
two recorded runs of this head (1 and 4 threads) agree with each other bit for bit: nothing is random, the outcome hangs on the input's
last digits.

**Begun in the other place** (2026-12-25, `register.py job --variant t<k>` and `b<k>`). recon-all's own sphere turned as a whole to where seed 1's run ended, then registered with recon-all's call: the search turns it **back** (rotation (-14, 0.5, -7), error 234,879, lower than the 236,636
it finds from the unturned sphere), and the run ends 1.2 to 1.8 mm from the recorded one; so do seven more such runs with a last bit changed. For recon-all's sphere the worse place is the one with the lower error: a finer search would not leave it. Without the search (`-norot`) twelve such
runs stay in the other place, and correlate better with the atlas: 0.685 to 0.708 (sulcal depth), against 0.614 to 0.642.

**What it means.**

- **The recorded parcellation of this hemisphere is doubtful**: a quarter of its vertices have another `aparc` label than with the other
  seeds; the entorhinal cortex and the isthmus of the cingulate do not overlap at all with seed 1's.
- **Any comparison that takes this hemisphere's recorded `sphere.reg`, `aparc`, `a2009s` or their statistics as "FreeSurfer's answer"
  measures one of two outcomes.** A program that ends at the other one is not wrong. `mris_sphere`'s judging rule therefore leaves this surface
  out of the measures after the registration, by a test on FreeSurfer's own runs, and still asks a candidate to land within 5 mm of one
  of FreeSurfer's outcomes (its §6.3, item 7).
- **Bit-for-bit checks of the replica are not touched**: the same input gives the same output.
- **For a user of FreeSurfer**: one of twelve hemispheres here. A registration can be checked in a minute: run `mris_register` again on a
  sphere made with another `-seed` and compare; or look at the correlation of the head's own `?h.sulc` with the atlas's, which was the lowest of
  the twelve surfaces here.

**How to see it.** `python -P validation/investigations/freesurfer-mris-sphere-compare/sphere.py job --head ds005454-sub-16 --hemi rh --call full
--variant s1 --after` (then `s2`, ...), and `band` for the measures; the printed minima are in each run's `run.log`
(`MRISrigidBodyAlignGlobal_findMinSSE min @ ...`).

**How we know:** *measured* (FreeSurfer's own runs; `band.json` in that folder). Whether the search's coarse start is a defect to correct
belongs to `mris_register`'s own specification and to the user: no defect ID yet, nothing changed in larmorx.
