larmorx container images (ghcr.io/karellopez/larmorx)
=====================================================

Two images per release, for linux/amd64 and linux/arm64, built from the release's own wheels:

  ghcr.io/karellopez/larmorx:<version>        larmorx with its [prep] dependencies,
                                              without the replica packages: commercial use
                                              allowed.
  ghcr.io/karellopez/larmorx:<version>-all    also larmorx-gpl (the GNU GPL version 3),
                                              larmorx-nc (the FSL Licence: NON-COMMERCIAL USE
                                              ONLY) and larmorx-nc-tkregister2 (the
                                              FreeSurfer/CorTechs agreement: non-commercial
                                              research and education by not-for-profit
                                              entities only). With larmorx-nc installed,
                                              implementation="auto" runs the FSL replicas, so
                                              FSL's terms cover the results of default calls.

"latest" and "latest-all" name the newest final release (never an alpha, beta or release
candidate).

Use
---
  apptainer pull docker://ghcr.io/karellopez/larmorx:<version>
  apptainer exec larmorx_<version>.sif larmorx --version
  docker run --rm -v "$PWD:/data" -w /data ghcr.io/karellopez/larmorx:<version> larmorx ...
  podman run --rm -v "$PWD:/data" -w /data ghcr.io/karellopez/larmorx:<version> larmorx ...

The programs: larmorx (and its short name lx), larmorprepx (a preview: no report), and in the
-all image larmorx-nc, larmorx-gpl and larmorx-nc-tkregister2; Python 3.12 with `import larmorx`.

Under Docker the image runs as root; under Apptainer as you, with your home directory. Caches:
matplotlib's in /tmp/larmorx-matplotlib; the files from outside that programs need (atlases,
standard images, larmorprepx's templates) are downloaded on first use, or all at once by
`larmorx fetch all`, into $HOME/.cache/larmorx (LARMORX_DATA_DIR to choose another folder);
TemplateFlow's client keeps its own in $HOME/.cache/templateflow (TEMPLATEFLOW_HOME). With
Docker, mount a volume at /root/.cache to keep both.

In this image
-------------
  /opt/larmorx/pip-freeze.txt   every Python package installed, with its version
  /opt/larmorx/source/          (the -all image) the source distributions of larmorx-nc,
                                larmorx-gpl and larmorx-nc-tkregister2: the GNU GPL's
                                Corresponding Source, FSL's original and amended source the FSL
                                Licence asks for, and the source of the modified tkregister2
  /usr/local/lib/python3.12/site-packages/larmorx*.dist-info/licenses/
                                each package's licence files (LICENSE, NOTICE, LICENSES/)

larmorx's own licence is Apache-2.0; the works it bundles and their licences are listed in its
NOTICE. The base image is Debian's python:3.12-slim (Debian 13, trixie) with its own licences.

Documentation: https://karellopez.github.io/larmorx_documentation/
Source:        https://github.com/karellopez/larmorx
