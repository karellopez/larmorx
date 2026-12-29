# `larmorx fetch`, `lx.fetch`, `lx.assets`: the files from outside

Some programs read files that LARMORX does not hold: atlases, standard images, templates. They belong to others
(FreeSurfer, FSL, the Human Connectome Project, sdcflows, TemplateFlow's authors) and stay on their owners' servers. LARMORX fetches them
by itself: **a program brings the files it needs at its first use**, once, and says in one line what it fetches,
from where, how large it is, whose it is and under which licence. Nothing has to be prepared
([which programs do so already](#the-sets)).

`larmorx fetch` brings them ahead: everything at once before a journey, or on a computer with a network for one
without. Without a word it lists what there is, how large, whose, and what is there already:

```bash
larmorx fetch
```

Everything (about 1,080 MB travel, 600 MB stay; some minutes), or one software family, or one set:

```bash
larmorx fetch all
larmorx fetch freesurfer
larmorx fetch fsl-standard
```

Every checksum again, nothing fetched:

```bash
larmorx fetch --check
```

The same in Python:

```python
import larmorx as lx

for a in lx.assets():
    print(a.name, a.family, a.size, a.licence, a.complete)
lx.fetch("all")
lx.fetch("freesurfer", "surface")
lx.fetch(check=True)
```

## The sets

| Set | Family | Stays | Travels | What it is | Owner and licence |
|---|---|---|---|---|---|
| `freesurfer-atlases` | `freesurfer` | 303 MB | 303 MB | FreeSurfer 8.2.0's atlases, colour tables and meshes for recon-all | The General Hospital Corporation, FreeSurfer Software License; `mni305.cor.mgz` the MNI's notice |
| `freesurfer-talairach` | `freesurfer` | 134 MB | 134 MB | the atlas of the Talairach step and its mask | Washington University in St. Louis, given out by FreeSurfer; no licence is stated with the files |
| `freesurfer-fsaverage` | `freesurfer` | 33 MB | 320 MB | the labels of the standard subject `fsaverage`, and the surfaces they lie on (`?h.white`, `?h.sphere.reg`) | as `freesurfer-atlases` |
| `fsl-standard` | `fsl` | 1.4 MB | 196 MB | the three standard images that `bet` and `standard_space_roi` read | the University of Oxford, FSL Licence (non-commercial use only); the MNI152 template also MNI's notice |
| `sdcflows-syn` | `sdcflows` | 5.8 MB | 5.8 MB | sdcflows' prior of susceptibility distortions, for its method without a field map | the NiPreps developers, Apache-2.0 |
| `fslr-164k` | `surface` | 8.8 MB | 8.8 MB | the fsLR sphere and its sulcal depth, for `larmorx surface register --reference fsLR` and larmorprepx's CIFTI files | the Human Connectome Project, its pipelines' licence (of the BSD kind) |
| `fslr-fsaverage` | `surface` | 8.6 MB | 8.6 MB | where fsaverage's vertices lie on the fsLR sphere, for larmorprepx's surfaces and CIFTI files | as `fslr-164k` |
| `templateflow-larmorprepx` | `templateflow` | 105 MB | 105 MB | larmorprepx's templates: those of its default run, of its CIFTI files (91k and 170k) and of every surface of `--output-spaces` (fsaverage, fsLR, onavg) | the templates' authors, given out by TemplateFlow: OASIS30ANTs CC BY 4.0; MNI152NLin2009cAsym the MNI's notice; MNI152NLin6Asym (CIFTI files) FSL Licence, non-commercial use only; fsaverage FreeSurfer Software License; fsLR the HCP pipelines' licence; onavg CC0 |

More travels than stays where the files come in an archive: it is fetched whole, the files of the table are taken
out, and the archive is removed.

**The templates have one fixed version.** TemplateFlow changes files under the same names: on 15 December 2026 the 2 mm T1w of
MNI152NLin2009cAsym became another image ([what changed](../findings/templateflow-versions.md)). LARMORX's table names the versions
that its comparisons with fMRIPrep were made with (the volumes' of November 2025, the surfaces' of December 2026), by addresses that
stay, so a study gives the same results on every computer and next year too. TemplateFlow has newer ones; larmorx moves to them in a
planned step, measured first. To use another version now, name a folder of your own: `larmorprepx --templates <folder>`, whose files are taken as they
are. A template that the table does not have (`--output-spaces MNIPediatricAsym:cohort-3`, ...) comes through TemplateFlow's own client
in its newest version. The run's record lists every template file with its SHA-256.

The owners' terms bind the use of their files, whichever program reads them. LARMORX copies none of them into its
packages.

**Which programs ask by themselves today:** `talairach_avi`, `bet` (`-S`, `-B`, `-A`, `-A2`), `standard_space_roi`, sdcflows' method without a
field map, `surface register --reference fsLR`, and `larmorprepx` (its templates). FreeSurfer's other programs follow one after the other; until then, for a
computer without FreeSurfer, bring the files with `larmorx fetch freesurfer` and give the programs their folder:
`FREESURFER_HOME=<the data cache>/freesurfer-8.2.0`.

## Where they are looked for

1. the folder that a call names (`fsl_data=`, `atlas_dir=`, `LARMORX_FSL_DATA`, `LARMORX_SDCFLOWS_ATLAS`): when it is
   given, nothing else is searched;
2. an installed original: `$FREESURFER_HOME`, `$FSLDIR/data` (and larmorx-nc's own copy of FSL's three images). Its files are
   used as they are: another release's files give that release's results. TemplateFlow's folder (`$TEMPLATEFLOW_HOME`, or its client's
   own) is the exception: a file there counts only when it is the very version of the table;
3. LARMORX's data cache;
4. the owner's server, from which the file goes into the cache.

**The data cache** is the folder that `LARMORX_DATA_DIR` names, else `~/.cache/larmorx` on Linux (`$XDG_CACHE_HOME/larmorx` where
that variable is set), `~/Library/Caches/larmorx` on macOS and `%LOCALAPPDATA%\larmorx\cache` on Windows. FreeSurfer's files lie
in its `freesurfer-8.2.0` as in FreeSurfer's own folder, so a program can take it for `$FREESURFER_HOME`. A `MANIFEST.tsv` in each
folder lists its files with their owners, licences and addresses.

## A computer without a network

Fill the cache on another computer (`larmorx fetch all`), copy the folder, and name it with `LARMORX_DATA_DIR`. FSL's images can
also be taken from a copy of FSL's own package: `larmorx fetch fsl-standard <package>`, or `LARMORX_FSL_DATA_PACKAGE=<package>`.

`LARMORX_OFFLINE=1` forbids every download: a program that lacks a file then ends at once, and its message names the file, the
places it looked in and the `larmorx fetch` that would bring it. (`0` or an empty value allows downloads.)

## What makes it safe

- **Only the right file.** Every file's size and SHA-256 are in LARMORX's table. A file gets its name only when it is whole and
  right; a program never sees half of one.
- **A stopped download goes on.** What has arrived is kept in the cache's `downloads` folder, for 30 days, and the next call asks for
  the rest.
- **Several programs at once.** One process at a time asks a server; the others wait, then find the file there.
- **Patience with the servers.** FreeSurfer's server shuts a computer out when it is asked quickly (ten requests in half a minute
  were enough on 2026-12-28). Between two requests to it LARMORX therefore waits 10 seconds, whichever of its programs asks, so
  its three sets take five to ten minutes; the first line says how long, and how many requests it makes. When it refuses all the same, no program that uses the same cache asks it for an hour: the
  message says so, what has arrived is kept, and the same command goes on later. Any other failure is tried again, a few times.
- **Nothing about you.** A request names the program that asks (`larmorx/<version>`) and nothing else.

The download itself is made by `curl` (part of Windows 10 and later, of macOS and of most Linux systems), else `wget`, else
`python3`, with the proxies that they read from the environment.

## The command

`larmorx fetch [all | <family> | <set>] ...`, `larmorx fetch fsl-standard <package>`, `larmorx fetch --check [...]`,
`larmorx fetch --help`.

- Standard output gets the list, the folders that hold what was fetched (one a line), or the result of the check; standard error
  gets a line for each download.
- What is there already is checked by its SHA-256 and not fetched again; a damaged file is.
- With several sets, one that cannot be had does not keep the others from coming.
- Exit status: 0; 1 when a file could not be had, or `--check` found one damaged (or missing, where its set was named); 2 for a wrong
  command line; 130 when it was stopped from the keyboard.

## Python

| Function | What it does |
|---|---|
| `lx.fetch(*names, check=False, fsl_package=None, quiet=False)` | the same as the command; returns the folder of each set by its name; `lx.FetchError` (a `RuntimeError`) when a file cannot be had or is damaged, `ValueError` for a name that is none |
| `lx.assets()` | a list of `lx.Asset`: `name`, `family`, `description`, `owner`, `licence`, `files`, `size`, `download` (bytes), `present` (files in the cache), `complete`, `folder`, and `installed` (an installed original's folder that has every file) |

larmorprepx fetches what its run needs before the first stage; `lx.fetch("templateflow", "surface")` ahead of it brings all of it.

## For authors of programs

A program asks for a file with one function, in Rust `larmorx_core::assets::need(family, path, env, talk)`, in Python
`larmorx._fetch.need(family, path, say=..., home=...)` (`home`: the installed original's folder, where its variable does not name it); one that reads many files of FreeSurfer's asks for its folder,
`larmorx_core::assets::freesurfer_home(paths, env, talk)`. Every address is in one table, `crates/larmorx-core/src/assets/table.rs`:
an address elsewhere in the code makes a test fail (`validation/tests/test_assets_table.py`). `scripts/release/check_assets.py` asks
every address before a release.
