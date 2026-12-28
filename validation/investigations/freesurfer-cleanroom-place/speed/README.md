# Where the placement's time goes

Tools of the fifth FreeSurfer clean-room chain, relay 7 (2026-12-28), behind the design of `mris_place_surface`'s moves (`crates/larmorx-fs-surfaces/src/mris_place_surface/moves/`).

- `timed_copy.sh <folder> <name>`: a copy of the clean rooms' programs that prints the time of each part at the end of a placement or an expansion, by a clock that does not see what else the machine does (its header says how). `OMP_NUM_THREADS` as always; run the program in the folder of the call.
- `pairs/`: three studies of the pairs of faces near each other in one step, on steps written to files. A file: four numbers (vertices, faces, pairs left, pairs of boxes; all of 4 bytes, little-endian), for each vertex its place and its step (four floats each, the fourth of the step: how much further it may go), for each face its three corners, the pairs left, for each face 1 where it has nearly no area, for each vertex its turn (the last number: it stays).

What they said, on the pial surface of ds005454-sub-16's left hemisphere (190,316 faces, 46 steps):

| | |
|---|---|
| pairs of boxes in a late step | 387,000 to 440,000; 146,000 are left when eight planes are asked |
| of these a plane keeps apart for the whole step, whatever plane | 38 %: the banks of a fold touch |
| with eight directions between the axes, before any plane | 229,000 pairs are left (a white surface: 700 of 59,000) |
| faces in the file's order, sixteen together | boxes of 7 to 8 mm; along Hilbert's curve through their middles 4.5 mm |
| of the turns of the corners of a pair's faces | at half of them the two could meet: asking pair by pair and turn by turn beforehand gains nothing |
