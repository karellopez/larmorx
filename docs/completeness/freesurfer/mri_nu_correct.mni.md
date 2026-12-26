# mri_nu_correct.mni, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mri_nu_correct.mni | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |

## Options (39 of 39, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-h` | mri_nu_correct.mni:254 | same | `mri_nu_correct.mni -h` (prints and stops) | - |
| `-u` | mri_nu_correct.mni:254 | same | `mri_nu_correct.mni -u` (prints and stops) | - |
| `-usage` | mri_nu_correct.mni:254 | same | `mri_nu_correct.mni -usage` (prints and stops) | - |
| `--usage` | mri_nu_correct.mni:254 | same | `mri_nu_correct.mni --usage` (prints and stops) | - |
| `-help` | mri_nu_correct.mni:254 | same | `mri_nu_correct.mni -help` (prints and stops) | - |
| `--help` | mri_nu_correct.mni:254 | same | `mri_nu_correct.mni --help` (prints and stops) | - |
| `--i` (word) | mri_nu_correct.mni:264 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |
| `--o` (word) | mri_nu_correct.mni:269 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |
| `--mask` (word) | mri_nu_correct.mni:274 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/x.mgz --n 0 --uchar nu/talairach.xfm --mask nu/mask.mgz --no-cleanup` | yes: `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --n 0 --mask mask.mgz --mask-dilate 1` |
| `--mask-dilate` (word) | mri_nu_correct.mni:279 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --n 0 --mask mask.mgz --mask-dilate 1` | yes |
| `--ants4-threads-nondetermistic` (word) | mri_nu_correct.mni:284 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --ants-n4 --ants4-threads-nondetermistic 1` | - |
| `--ants-n3` | mri_nu_correct.mni:291 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --ants-n3 --no-ants-n3 --ants-n4` | - |
| `--no-ants-n3` | mri_nu_correct.mni:294 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --ants-n3 --no-ants-n3 --ants-n4` | long: more than 150 s |
| `--ants-n4` | mri_nu_correct.mni:298 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |
| `--no-ants-n4` | mri_nu_correct.mni:301 | same | `mri_nu_correct.mni --i u8.mgz --o o.mgz --n 1 --n 0 --ants-n4 --no-ants-n4` | yes |
| `--ants-no-char` | mri_nu_correct.mni:305 | same | `mri_nu_correct.mni --i nu/float.mgz --o o/f.mgz --uchar nu/talairach.xfm --ants-n4 --ants-no-char` | long: more than 150 s |
| `--ants-n4-replace-zeros` | mri_nu_correct.mni:309 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --ants-n4-replace-zeros` | long: more than 150 s |
| `--no-ants-n4-replace-zeros` | mri_nu_correct.mni:312 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --ants-n4-replace-zeros --no-ants-n4-replace-zeros` | long: more than 150 s |
| `--n` (word) | mri_nu_correct.mni:316 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/x.mgz --n 0 --uchar nu/talairach.xfm` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |
| `--proto-iters` (word) | mri_nu_correct.mni:321 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |
| `--stop` (word) | mri_nu_correct.mni:326 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` | - |
| `--distance` (word) | mri_nu_correct.mni:331 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |
| `--fwhm` (word) | mri_nu_correct.mni:336 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` | - |
| `--shrink` (word) | mri_nu_correct.mni:341 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` | - |
| `--lambda` (word) | mri_nu_correct.mni:346 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --proto-iters 1000 --distance 50 --stop 0.001 --fwhm 0.1 --sh...` | - |
| `--uchar` (word) | mri_nu_correct.mni:351 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o2/nu.mgz --uchar nu/talairach.xfm --ants-n4` | yes: `mri_nu_correct.mni --i orig.mgz --o nu.mgz --uchar transforms/talairach.xfm --n 2 --ants-n4` |
| `--no-uchar` | mri_nu_correct.mni:361 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-uchar --cm` | long: more than 150 s |
| `--nouchar` | mri_nu_correct.mni:361 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --nouchar --no-float` | long: more than 150 s |
| `--cm` | mri_nu_correct.mni:366 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-uchar --cm` | long: more than 150 s |
| `--float` | mri_nu_correct.mni:370 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-float --float` | long: more than 150 s |
| `--no-float` | mri_nu_correct.mni:375 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-float` | long: more than 150 s |
| `--rescale` | mri_nu_correct.mni:379 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-rescale --rescale` | long: more than 150 s |
| `--no-rescale` | mri_nu_correct.mni:383 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-rescale` | yes: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50` |
| `--tmp` (word) | mri_nu_correct.mni:387 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --tmp t2 --cleanup` | - |
| `--tmpdir` (word) | mri_nu_correct.mni:387 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --tmpdir <D>/t1` | - |
| `--cleanup` | mri_nu_correct.mni:394 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --tmp t2 --cleanup` | long: more than 150 s |
| `--no-cleanup` | mri_nu_correct.mni:398 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --no-cleanup` | long: more than 150 s |
| `--log` (word) | mri_nu_correct.mni:402 | same | `mri_nu_correct.mni --i nu/orig.mgz --o o/nu.mgz --uchar nu/talairach.xfm --n 2 --ants-n4 --log <D>/my.log` | - |
| `--debug` | mri_nu_correct.mni:407 | diagnostic |  | - |
| `--version` | its help | same | `mri_nu_correct.mni --version` (prints and stops) | - |
