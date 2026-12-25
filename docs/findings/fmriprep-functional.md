# fMRIPrep 25.2.6's functional fit: what the port found

Found while its functional steps were written as plain functions for larmorprepx (from 2026-12-25; fMRIPrep 25.2.6, niworkflows 1.15.2 and 1.15.4). The
defects have their rows in the [register](upstream-defects.md); the numbers are in [larmorprepx's comparison](../larmorprepx/comparison.md).

- **PIPE-97**: `init_enhance_and_skullstrip_bold_wf` means N4 to work on the functional reference shrunk by 2, and writes the number in the wrong place:
  `pe.Node(N4BiasFieldCorrection(...), shrink_factor=2, name='n4_correct')` gives it to nipype's node, which keeps it as an attribute nobody
  reads. N4 gets no `-s` and shrinks by its own 4. *Verified*: no recorded `n4_correct/command.txt` of a functional run has `-s`. Rule D: kept in
  both modes until its effect is measured.
- **niworkflows 1.15.3 changed how the mask starts**: `antsAI` looks for a rigid transform instead of an affine one (its pull request 1064). larmorprepx follows the newest
  release, and 1.15.2 when it is compared with the recorded runs (`Versions.niworkflows`).
- **PIPE-100**: after `3dTshift`, niworkflows' `CopyXForm` reads the series and writes it again, in the type of `3dTshift`'s file, to fix its header. ds005040-sub-002's run is
  stored as int16 with a scale of 47.7: AFNI's file keeps that scale, `CopyXForm`'s has another (2.98 and an offset), so every value is rounded a second time (up to
  1.48 in values near 97,600). *Verified*: larmorx's `3dTshift` equals AFNI's file bit for bit, and the second file with `reproduce`. larmorprepx keeps float32. (A uint16 series, ds004958's, becomes float32 in `3dTshift` and is not rounded again.)
- **The affine start of the mask depends on ANTs' threads.** For ds002422-sub-02's `task-arithm_run-01` `antsAI` finds another start on one thread than on six, and the template's
  brain on the reference differs (r = 0.93). *Verified*: ANTs itself on 6 threads gives fMRIPrep's record exactly. No defect of the port; larmorx's result is ANTs' on one thread, whatever its own thread count.
- **N4's last bit.** The bias field differs from fMRIPrep's in some runs (at most 0.2 %) where glibc's `expf` or `logf` is not exactly rounded; larmorx equals ANTs run with exactly rounded
  maths ([ants-n4](../validation/ants-n4.md)). A few dozen voxels on the mask's rim follow it.

## The template's brain lies elsewhere in 3 of 26 functional runs (PIPE-101)

The first step of the functional mask (`init_enhance_and_skullstrip_bold_wf`) lays the template's brain on the run's reference by `antsAI` and an affine registration, and
N4 fits the bias field where that brain lies. fMRIPrep does not look at the result. *Verified* on the 26 different functional runs on record (`validation/investigations/larmorprepx/expected_brain.py`), by its overlap
(Dice) with a crude mask of the image itself (AFNI's `3dAutomask`, clip fraction 0.5):

| Run | Laid brain against the crude mask | fMRIPrep's final mask against the T1w's brain | The same, N4 looking at the crude mask |
|---|---:|---:|---:|
| ds005003-sub-RS001 `task-motor` | 0.02 | 0.942 | 0.945 |
| ds002422-sub-02 `task-arithm_run-02` | 0.23 | 0.968 | 0.970 |
| ds002422-sub-02 `task-arithm_run-01` | 0.38 | 0.971 | 0.970 |
| the other 23 runs | 0.87 to 0.95 | 0.900 to 0.961 | |

The final mask hardly suffers, because BET and `3dAutomask` make it from the image, not from the laid brain; what is fitted in the wrong place is the bias field of the reference. ds002422's two runs cover 24 slices of
3.3 mm, a part of the head. The rigid start of niworkflows 1.15.3 and later does not help there (0.25 for `run-02`, against 0.23 with the affine one). larmorprepx looks: where the overlap is below 0.7 N4
gets the crude mask in place of the laid brain, with a notice (rule A); `reproduce` keeps fMRIPrep's.
