# `mris_expand`: the search over the sphere and the push, checked by models of the text

**Closed to the clean room of `mris_expand`** (written by the specification's author, who has read FreeSurfer's source; `docs/porting-guide.md` §1).

- `search.py <table> <made head> [--surface <official surface>]`: `specs/mris_expand.md` §6: every vertex's two axes (the sphere's quadratic form in the **white** surface's tangent plane), the arithmetic of its pull (slopes, the cut, the look 0.2 ahead, the turn), and the end (the pial points of the places after the step, halfway to them the official surface).
- `push.py <table>`: `-norm`'s push (§4; `specs/freesurfer-surfio.md` §136.6a, §158.9): the matrix, the plane's distance, the hit, the force, the gradient.

The made head is the open probe's (`make_small` in `validation/investigations/freesurfer-mris-expand-probe/compare.py`). The tables are numbers printed by a copy of FreeSurfer's program built from its source with lines that print them (its code is not in this repository; its surfaces are the official program's, vertex for vertex); each script's text says what a line holds.

**Results (relay 57, 2026-12-27)**, `mris_expand -thickness lh.white 0.5 lh.out` and `-norm 0.2 -navgs 1 0 -s 0 -t 0.5 lh.groove 0.7 lh.out`:

- the axes of 2,562 vertices (90 of them left out before the search) within 0.033 degrees of FreeSurfer's, `float`'s own limit; the same with one and with three rings, with a label (`-label`), and with `-n 2 -a 3 -o`;
- the lines' part of every vertex to the last bit from the printed energies; 2,557 of 2,562 vertices of the official surface within 0.001 mm (the other five have no thickness: FS-2067);
- 142 of 142 pushes to the last bit; with the plane's distance worked out in `double` 4 of the 142 distances.
