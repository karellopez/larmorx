# larmorx-nc-tkregister2: FreeSurfer's tkregister2_cmdl for larmorx (non-commercial research and education only)

> **For non-commercial internal research and educational purposes by not-for-profit entities
> only.** This program is distributed under the
> [FreeSurfer/CorTechs Software License Agreement](https://github.com/karellopez/larmorx/blob/main/crates-nc/larmorx-nc-tkregister2/LICENSE),
> the terms of FreeSurfer's tkregister2, from which it is translated: not for research sponsored by
> a commercial entity, not for the evaluation or treatment of patients, without any warranty.
> `larmorx-nc-tkregister2 --license` prints the agreement.

This product includes FreeSurfer developed by CorTechs Labs, Inc. and The General Hospital Corporation.

larmorx-nc-tkregister2 is a companion of [larmorx](https://pypi.org/project/larmorx/), the
neuroimaging toolbox reimplemented in Rust. It holds **one program**: FreeSurfer 8.2.0's
`tkregister2_cmdl`, which reads, computes and converts the registration between two volumes, ported
to Rust. With `--upstream-defects reproduce` it gives the original program's files, messages and
exit status byte for byte; by default a few of its defects are corrected, each with a notice.

It is a package of its own because of its licence: every other FreeSurfer program is under
FreeSurfer's own licence, this one's source file alone under CorTechs' agreement. It is a modified
version of FreeSurfer's tkregister2, not the original software, and not endorsed by CorTechs Labs,
Inc. or The General Hospital Corporation.

## Installation

```bash
pip install larmorx-nc-tkregister2
```

installs it by name, so that its licence is accepted knowingly; `pip install "larmorx[all]"`
installs everything: larmorx and all its companions, this one included.

Python 3.12 or newer; wheels for Linux (x86-64, aarch64; glibc 2.28 or newer), macOS (11 or newer,
Intel and Apple silicon) and Windows (x64, arm64). Nothing else is needed: no FreeSurfer
installation, but for `--fstal`, which reads FreeSurfer's own Talairach volume.

## Use

```bash
larmorx-nc-tkregister2 freesurfer tkregister2_cmdl --s bert --mov f.nii.gz --regheader --reg register.dat
```

The arguments after `tkregister2_cmdl` are the original's (`... tkregister2_cmdl --help` prints its
help). larmorx's own options go before the family: `--upstream-defects fix|reproduce` (in place of
`LARMORX_UPSTREAM_DEFECTS`) and `--rounding auto|exact|original` (`LARMORX_ROUNDING`).

larmorx (Apache-2.0) runs it as a separate process and imports nothing from it: FreeSurfer's
`bbregister`, in larmorx-freesurfer, starts it for its header registration and its last conversions,
and finds it beside its own program, on the `PATH`, or where `LARMORX_NC_TKREGISTER2_BIN` says.

## Licence

The [FreeSurfer/CorTechs Software License Agreement](https://github.com/karellopez/larmorx/blob/main/crates-nc/larmorx-nc-tkregister2/LICENSE)
goes with every copy. The program links FreeSurfer's library, ported to Rust, under the
[FreeSurfer Software License](https://github.com/karellopez/larmorx/blob/main/crates-freesurfer/LICENSE), and
parts of larmorx (Apache-2.0); the wheel carries every licence and notice in its
`.dist-info/licenses/`, and the source of the modifications. It holds no code of FSL and is separate
from larmorx-nc, the FSL replicas' package.

- Documentation: <https://karellopez.github.io/larmorx_documentation/>
- Source: [crates-nc/larmorx-nc-tkregister2/](https://github.com/karellopez/larmorx/tree/main/crates-nc/larmorx-nc-tkregister2)
- Changes: [CHANGELOG.md](https://github.com/karellopez/larmorx/blob/main/CHANGELOG.md)
