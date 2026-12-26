# defect2seg, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | defect2seg | same | `defect2seg --version` | yes: `defect2seg --sd sd --s subj --cortex` |

## Options (18 of 18, 1 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--o` (word) | defect2seg:177 | same | `defect2seg --o seg2.mgz --t sd/subj/mri/orig.mgz --rh sd/subj/surf/rh.orig.nofix sd/subj/surf/rh.defect_labels rh2.pts 7` | - |
| `--s` (word) | defect2seg:182 | same | `defect2seg --s subj` | yes: `defect2seg --sd sd --s subj --cortex` |
| `--subject` (word) | defect2seg:182 | same | `defect2seg --subject subj --lh-only --cortex` | yes: `defect2seg --sd sd --subject subj --no-log` |
| `--lh-only` | defect2seg:189 | same | `defect2seg --s subj --lh-only` | yes: `defect2seg --lh-only --sd sd --s subj --no-log` |
| `--rh-only` | defect2seg:193 | same | `defect2seg --s subj --rh-only` | yes: `defect2seg --rh-only --sd sd --s subj --no-log` |
| `--lh` (word, word, word, word) | defect2seg:198 | same | `defect2seg --o x-version.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels v.pts 1` | - |
| `--rh` (word, word, word, word) | defect2seg:206 | same | `defect2seg --o seg2.mgz --t sd/subj/mri/orig.mgz --rh sd/subj/surf/rh.orig.nofix sd/subj/surf/rh.defect_labels rh2.pts 7` | - |
| `--cortex` | defect2seg:214 | same | `defect2seg --s subj --cortex` | yes: `defect2seg --sd sd --s subj --cortex` |
| `--no-cortex` | defect2seg:217 | same | `defect2seg --s subj --rh-only --lh-only --cortex --no-cortex` | yes: `defect2seg --no-cortex --sd sd --s subj --no-log` |
| `--t` (word) | defect2seg:221 | same | `defect2seg --o seg2.mgz --t sd/subj/mri/orig.mgz --rh sd/subj/surf/rh.orig.nofix sd/subj/surf/rh.defect_labels rh2.pts 7` | - |
| `--sd` (word) | defect2seg:226 | same | `defect2seg --sd sd --s subj --rh-only` | yes: `defect2seg --sd sd --s subj --cortex` |
| `--log` (word) | defect2seg:231 | same | `defect2seg --s subj --log mylog.txt` | - |
| `--nolog` | defect2seg:236 | same | `defect2seg --s subj --nolog` | yes: `defect2seg --sd sd --s subj --nolog` |
| `--no-log` | defect2seg:236 | same | `defect2seg --sd sd --s subj --no-log` | yes |
| `--tmp` (word) | defect2seg:241 | same | `defect2seg --o seg5.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh5.pts 1 --tmp mytmp` | - |
| `--tmpdir` (word) | defect2seg:241 | same | `defect2seg --o seg6.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh6.pts 1 --tmpdir mytmp2 --cleanup` | - |
| `--nocleanup` | defect2seg:248 | same | `defect2seg --o seg4.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh4.pts 1 --nolog --nocleanup` | yes: `defect2seg --nocleanup --sd sd --s subj --no-log` |
| `--cleanup` | defect2seg:252 | same | `defect2seg --o seg6.mgz --t sd/subj/mri/orig.mgz --lh sd/subj/surf/lh.orig.nofix sd/subj/surf/lh.defect_labels lh6.pts 1 --tmpdir mytmp2 --cleanup` | yes: `defect2seg --cleanup --sd sd --s subj --no-log` |
| `--debug` | defect2seg:256 | diagnostic |  | - |
