# Provenance: larmorx-freesurfer-recon

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.7 of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): `recon-all` (its steps, flags, checks, logs and the resume logic sMRIPrep uses) and its helpers, which run the other crates' programs in-process. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

Each queue item adds its files and functions here, with the third-party code it found in them (CLAUDE.md
rule 3: each ported file is audited for third-party code first). None of the files below holds any.

### recon-all's helpers and `mri_seg_diff` (queue items 3.7-07 to 3.7-13, track A's relay 81)

| FreeSurfer 8.2.0 | What | Module |
|---|---|---|
| `scripts/UpdateNeeded` | the whole script | `src/update_needed.rs` (the rule: `larmorx-freesurfer-volumes`' `script.rs`) |
| `scripts/fsr-checkxopts` | the whole script (FS-1805) | `src/fsr_checkxopts.rs` |
| `scripts/fs-check-os` | the whole script (FS-1806); its help text copied unchanged | `src/fs_check_os.rs`, `src/fs-check-os.help.txt` |
| `scripts/fs-check-version` | the whole script, `--test` included; its help text copied unchanged | `src/fs_check_version.rs`, `src/fs-check-version.help.txt` |
| `scripts/rca-config` | the whole script; the behaviour of Python's `argparse` and of PyYAML that it uses, written from their documentation and from runs of the script | `src/rca_config.rs`, `src/yaml.rs` |
| `scripts/rca-config2csh` | the whole script | `src/rca_config2csh.rs` |
| `scripts/csvprint` | the whole script; the behaviour of Python's `csv` module that it uses, written from its documentation and from runs of the script (FS-1830) | `src/csvprint.rs` |
| `mri_seg_diff/mri_seg_diff.cpp`; `utils/mri2.cpp` 2994-3066 | `main`, `parse_commandline`, `check_options`, `dump_options`, the usage and help texts; `MRIsegDiff`, `MRIsegMergeDiff` (FS-1807, FS-1808) | `src/mri_seg_diff/` |

### `recon-all` (queue items 3.7-01 to 3.7-06, track A's relays 81 to 83)

| FreeSurfer 8.2.0 `scripts/recon-all` | What | Module |
|---|---|---|
| 16-401 | the settings before the arguments, a table made from the script by `validation/probes/fs-recon-all/flags.py` | `src/recon_all/defaults.rs`, `vars.rs` |
| 402-471, 6033-8198 | the arguments: the options added by files, the parameters, every flag (a table made by the same tool; FS-1809, FS-1812 to FS-1814, FS-1816, FS-1817, FS-1820) | `src/recon_all/parse.rs`, `flags.rs`, `special.rs`, `getxopts.rs` |
| 8222-8806 | `check_params` (FS-1810, FS-1811, FS-1815) | `src/recon_all/check_params.rs` |
| 473-1189 | the subject's folders and records, `-superclean`, `-clean-*`, the points, `-show-edits` (FS-1818, FS-1819, FS-1823) | `src/recon_all/start.rs`, `system.rs` |
| 1238-1610 | the first steps: the inputs, `-motioncor` (FS-1821) | `src/recon_all/first_steps.rs`, `engine.rs` |
| 1611-1736 | the networks' volumes, samseg, `-emregmask`, `-deface` (FS-1822) | `src/recon_all/networks.rs` |
| 1737-2042 | the Talairach registration, its LTA, the links that stand for `mri_em_register`'s transforms, the check, `-synthmorph` (FS-1824) | `src/recon_all/talairach.rs` |
| 2044-2208, 3116-3252 | `-nuintensitycor`, `-normalization`, `-normalization2`, `-maskbfs` (FS-1828) | `src/recon_all/intensity.rs` |
| 2210-2645 | the arteries and the sinuses, `-skullstrip`, `-multistrip`, `-gcut`, `-xmask` (FS-1825, FS-1829, FS-1831) | `src/recon_all/skull_strip.rs` |
| 2647-3040, 3066-3114 | `-gcareg` to `-asegmerge` (FS-1826, FS-1827) | `src/recon_all/aseg.rs` |
| 3254-3496 | `-segmentation`, `-fill` | `src/recon_all/white_matter.rs` |
| 3498-3893, 4006-4163 | `-topofit`, `-tessellate` to `-fix`, `-autodetgwstats`, `-smooth2`, `-inflate2`, `-curvHK`; how a step runs for each hemisphere (FS-1833) | `src/recon_all/hemispheres.rs` |
| 3895-4004, 4397-4743 | the stop mask, `-white-preaparc`, `-cortex-label`, `-conf2hires`, `-whitesurfs`, `-pialsurfs`, `-T2pial`, `-FLAIRpial` (FS-1829, FS-1832) | `src/recon_all/placement.rs` |
| 4165-4395 | `-sphere`, `-surfreg`, `-jacobian_white`, `-jacobian_dist0`, `-avgcurv`, `-cortparc`, the label of the myelinated cortex (FS-1834) | `src/recon_all/registration.rs` |
| 4744-4818 | the measures of the surfaces every call brings up to date | `src/recon_all/surface_measures.rs` |
| 4820-5382 | `-curvstats` to `-aparc+aseg-stats` (FS-1836) | `src/recon_all/statistics.rs` |
| 5384-5915 | `-balabels`, `-label-v1`, `-label-exvivo-ec-avg`, `-lgi`, `-qcache`, `-vno-check`, `-subfields`, `-termscript` | `src/recon_all/last_steps.rs` |
| 5897-6028 | the end, the error exit | `src/recon_all/finish.rs` |
| 916-920, 1190-1233, 1335-1356, 3042-3064 | `-restart`; `-long`, `-long-samseg`, `-addtp`; `-base` | `src/recon_all/longitudinal.rs` |
| 8810-10128 | the usage and the help, copied unchanged | `src/recon_all/recon-all.usage.txt`, `recon-all.help.txt` |
| `distribution/etc/recon-config.yaml`, `global-expert-options.v8.txt` | copied unchanged, for an installation without them | `src/recon_all/` |

### The longitudinal stream's scripts (queue item 3.7-06, relay 83)

| FreeSurfer 8.2.0 `scripts/` | Lines | Module |
|---|---|---|
| `rca-long-tp-init` | 521 (its help copied unchanged) | `src/longitudinal/rca_long_tp_init.rs`, `rca-long-tp-init.help.txt` |
| `rca-base-init` | 472 (the same) | `src/longitudinal/rca_base_init.rs`, `rca-base-init.help.txt` |
| `longmc` | 414 (the same) | `src/longitudinal/longmc.rs`, `longmc.help.txt` |
| `mri_add_new_tp` | 261 (its usage as the official script prints it) | `src/longitudinal/mri_add_new_tp.rs`, `mri_add_new_tp.usage.txt` |
| `make_upright` | 78 | `src/longitudinal/make_upright.rs` |
| `fname2stem` | 60 | `src/longitudinal/fname2stem.rs` |

What they share (a log's head, `|& tee -a a |& tee -a b`, `eval $cmd`) is in `src/longitudinal/mod.rs`.

| `scripts/reconbatchjobs` | the commands of several files side by side | `Recon::batch` (`src/recon_all/engine.rs`), `side_by_side` (`src/runner.rs`) |

Not yet: the longitudinal stream's start (1195-1232, 1339-1356; its branches inside the steps above are written and not compared yet) and `Restart` (3042-3064).

`src/registry.rs`, `src/runner.rs` and `src/common.rs` are larmorx's own.

## Changes from the originals

- Every correction is a defect of `larmorx_core::defects` with its `reproduce` switch: FS-1805 to FS-1822, FS-1824 to FS-1836.
- The programs of a step run in recon-all's own process (`src/runner.rs`), so no shell is needed.
- There is no script to list (`ls -l $0`) or to copy (`scripts/recon-all.local-copy` holds one line that says so).
- Python's tracebacks (`rca-config`, `rca-config2csh`) are their last line.
