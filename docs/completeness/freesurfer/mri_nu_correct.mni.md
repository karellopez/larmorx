# mri_nu_correct.mni, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mri_nu_correct.mni | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` |

## Options (30 of 33)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--i` (word) | mri_nu_correct.mni:264 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` |
| `--o` (word) | mri_nu_correct.mni:269 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` |
| `--mask` (word) | mri_nu_correct.mni:274 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/x.mgz --n 0 --uchar nu/talairach.xfm --mask nu/mask.mgz --no-cleanup` |
| `--mask-dilate` (word) | mri_nu_correct.mni:279 | not shown | with N4 the script gives a wrong option (`-x`) for the mask, with N3 it starts MNI's `nu_correct` (exit 1: error: unexpected argument '-x' (`mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --ants-n4 --mask mask.mgz --mask-dilate 1`)) |
| `--ants4-threads-nondetermistic` (word) | mri_nu_correct.mni:284 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --ants-n4 --ants4-threads-nondetermistic 1` |
| `--ants-n3` | mri_nu_correct.mni:291 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --ants-n3 --no-ants-n3 --ants-n4` |
| `--no-ants-n3` | mri_nu_correct.mni:294 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --ants-n3 --no-ants-n3 --ants-n4` |
| `--ants-n4` | mri_nu_correct.mni:298 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` |
| `--no-ants-n4` | mri_nu_correct.mni:301 | not shown | it starts MNI's own `nu_correct` (N3, Perl), which is not part of larmorx (exit 1: (`mri_nu_correct.mni --i nu/orig.mgz --o o/x.mgz --ants-n3 --no-ants-n3 --ants-n4 --no-ants-n4 --n abc`)) |
| `--ants-no-char` | mri_nu_correct.mni:305 | same | `mri_nu_correct.mni --i nu/float.mgz --o o/f.mgz --uchar nu/talairach.xfm --ants-n4 --ants-no-char` |
| `--ants-n4-replace-zeros` | mri_nu_correct.mni:309 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --ants-n4-replace-zeros` |
| `--no-ants-n4-replace-zeros` | mri_nu_correct.mni:312 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --ants-n4-replace-zeros --no-ants-n4-replace-zeros` |
| `--n` (word) | mri_nu_correct.mni:316 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/x.mgz --n 0 --uchar nu/talairach.xfm` |
| `--proto-iters` (word) | mri_nu_correct.mni:321 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` |
| `--stop` (word) | mri_nu_correct.mni:326 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` |
| `--distance` (word) | mri_nu_correct.mni:331 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` |
| `--fwhm` (word) | mri_nu_correct.mni:336 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` |
| `--shrink` (word) | mri_nu_correct.mni:341 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` |
| `--lambda` (word) | mri_nu_correct.mni:346 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` |
| `--uchar` (word) | mri_nu_correct.mni:351 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` |
| `--no-uchar` | mri_nu_correct.mni:361 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-uchar --cm` |
| `--nouchar` | mri_nu_correct.mni:361 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --nouchar --no-float` |
| `--cm` | mri_nu_correct.mni:366 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-uchar --cm` |
| `--float` | mri_nu_correct.mni:370 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-float --float` |
| `--no-float` | mri_nu_correct.mni:375 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-float` |
| `--rescale` | mri_nu_correct.mni:379 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-rescale --rescale` |
| `--no-rescale` | mri_nu_correct.mni:383 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-rescale` |
| `--tmp` (word) | mri_nu_correct.mni:387 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --tmp t2 --cleanup` |
| `--tmpdir` (word) | mri_nu_correct.mni:387 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --tmpdir <D>/t1` |
| `--cleanup` | mri_nu_correct.mni:394 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --tmp t2 --cleanup` |
| `--no-cleanup` | mri_nu_correct.mni:398 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-cleanup` |
| `--log` (word) | mri_nu_correct.mni:402 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --log <D>/my.log` |
| `--debug` | mri_nu_correct.mni:407 | differs | its probe: not the same (`mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --debug`) |
