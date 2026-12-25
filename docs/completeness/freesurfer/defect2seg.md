# defect2seg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | defect2seg | same | `defect2seg --version` |

## Options (19 of 19)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--o` (word) | defect2seg:177 | same | `defect2seg --o seg2.mgz --t sd/subj/mri/orig.mgz --rh sd/subj/surf/rh.orig.nofix sd/subj/surf/rh.defect_labels rh2.pts 7` |
| `--s` (word) | defect2seg:182 | same | `defect2seg --s subj` |
| `--subject` (word) | defect2seg:182 | same | `defect2seg --subject subj --lh-only --cortex` |
| `--lh-only` | defect2seg:189 | same | `defect2seg --s subj --lh-only` |
| `--rh-only` | defect2seg:193 | same | `defect2seg --s subj --rh-only` |
| `--lh` (word, word, word, word) | defect2seg:198 | same | `defect2seg --o x-version.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels v.pts 1` |
| `--rh` (word, word, word, word) | defect2seg:206 | same | `defect2seg --o seg2.mgz --t sd/subj/mri/orig.mgz --rh sd/subj/surf/rh.orig.nofix sd/subj/surf/rh.defect_labels rh2.pts 7` |
| `--cortex` | defect2seg:214 | same | `defect2seg --s subj --cortex` |
| `--no-cortex` | defect2seg:217 | same | `defect2seg --s subj --rh-only --lh-only --cortex --no-cortex` |
| `--t` (word) | defect2seg:221 | same | `defect2seg --o seg2.mgz --t sd/subj/mri/orig.mgz --rh sd/subj/surf/rh.orig.nofix sd/subj/surf/rh.defect_labels rh2.pts 7` |
| `--sd` (word) | defect2seg:226 | same | `defect2seg --sd sd --s subj --rh-only` |
| `--log` (word) | defect2seg:231 | same | `defect2seg --s subj --log mylog.txt` |
| `--nolog` | defect2seg:236 | same | `defect2seg --s subj --nolog` |
| `--no-log` | defect2seg:236 | same | `defect2seg --sd sd --s subj --no-log` |
| `--tmp` (word) | defect2seg:241 | same | `defect2seg --o seg5.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh5.pts 1 --tmp mytmp` |
| `--tmpdir` (word) | defect2seg:241 | same | `defect2seg --o seg6.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh6.pts 1 --tmpdir mytmp2 --cleanup` |
| `--nocleanup` | defect2seg:248 | same | `defect2seg --o seg4.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh4.pts 1 --nolog --nocleanup` |
| `--cleanup` | defect2seg:252 | same | `defect2seg --o seg6.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh6.pts 1 --tmpdir mytmp2 --cleanup` |
| `--debug` | defect2seg:256 | same | `defect2seg --sd sd --s subj --cortex --debug` |
