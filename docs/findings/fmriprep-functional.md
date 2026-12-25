# fMRIPrep 25.2.6's functional fit: what the port found

Found while its functional steps were written as plain functions for larmorprepx (from 2026-12-25; fMRIPrep 25.2.6, niworkflows 1.15.2 and 1.15.4). The
defects have their rows in the [register](upstream-defects.md); the numbers are in [larmorprepx's comparison](../larmorprepx/comparison.md).

- **PIPE-97**: `init_enhance_and_skullstrip_bold_wf` means N4 to work on the functional reference shrunk by 2, and writes the number in the wrong place:
  `pe.Node(N4BiasFieldCorrection(...), shrink_factor=2, name='n4_correct')` gives it to nipype's node, which keeps it as an attribute nobody
  reads. N4 gets no `-s` and shrinks by its own 4. *Verified*: no recorded `n4_correct/command.txt` of a functional run has `-s`. Rule D: kept in
  both modes until its effect is measured.
- **niworkflows 1.15.3 changed how the mask starts**: `antsAI` looks for a rigid transform instead of an affine one (its pull request 1064). larmorprepx follows the newest
  release, and 1.15.2 when it is compared with the recorded runs (`Versions.niworkflows`).
