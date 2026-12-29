// SPDX-License-Identifier: Apache-2.0
//! The one table of the files that larmorx fetches: what they are, whose, under which licence, how
//! large, their SHA-256 and where they come from. larmorx holds none of them.
//!
//! An address in the code outside this folder is an error (`validation/tests/test_assets_table.py`
//! looks for them). `scripts/release/check_assets.py` asks every address before a release.

use std::borrow::Cow;

use super::{freesurfer, templateflow};

/// Files that belong together: one owner, one folder in larmorx's data cache.
#[derive(Clone, Copy, Debug)]
pub struct Set {
    /// Its name for `larmorx fetch <set>`.
    pub name: &'static str,
    /// The software family it belongs to (`larmorx fetch <family>`).
    pub family: &'static str,
    /// What it is, in a few words that a sentence can hold.
    pub what: &'static str,
    pub owner: &'static str,
    /// The licence of its files, but of those that name their own.
    pub licence: &'static str,
    /// Its folder in the data cache, laid out as the original's own folder.
    pub folder: &'static str,
    /// Where an installed original keeps the same files.
    pub installed: Option<Installed>,
    pub files: &'static [File],
}

/// The place of an installed original: the folder `below` in the one that the variable `env` names.
#[derive(Clone, Copy, Debug)]
pub struct Installed {
    pub env: &'static str,
    pub below: &'static str,
    /// Whether a file there counts only when it is the table's, byte for byte: its owner changes files
    /// under the same names. (Another release of FreeSurfer or FSL is taken as it is.)
    pub exact: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct File {
    /// Its place in the set's folder, with `/`.
    pub path: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    pub source: Source,
    /// Its own licence, where it is not the set's.
    pub licence: Option<&'static str>,
}

pub(super) const fn file(
    path: &'static str,
    bytes: u64,
    sha256: &'static str,
    source: Source,
    licence: Option<&'static str>,
) -> File {
    File {
        path,
        bytes,
        sha256,
        source,
        licence,
    }
}

/// Where a file comes from.
#[derive(Clone, Copy, Debug)]
pub enum Source {
    /// Its address.
    Url(&'static str),
    /// FreeSurfer's public content store: the folder in it, and the extension that the file's key ends with.
    FreeSurferStore(&'static str, &'static str),
    /// FreeSurfer's public source at version 8.2.0: the path in it.
    FreeSurferSource(&'static str),
    /// TemplateFlow's server: the version of the file of the same path.
    TemplateFlow(&'static str),
    /// A member of an archive.
    Archive(&'static Archive, &'static str),
    /// Its whole content.
    Text(&'static str),
}

const FREESURFER_STORE: &str =
    "https://surfer.nmr.mgh.harvard.edu/pub/dist/freesurfer/repo/annex.git/annex/objects/";
const FREESURFER_SOURCE: &str = "https://raw.githubusercontent.com/freesurfer/freesurfer/v8.2.0/";
const TEMPLATEFLOW: &str = "https://templateflow.s3.amazonaws.com/";

impl File {
    /// The address it is fetched from: its archive's when it is a member of one, `None` when it is
    /// written from the table.
    pub fn url(&self) -> Option<Cow<'static, str>> {
        Some(match self.source {
            Source::Url(url) => url.into(),
            Source::FreeSurferStore(folder, extension) => {
                // (git-annex: a key of the backend SHA256E ends with the file's extension)
                let e = if extension.is_empty() { "" } else { "E" };
                let key = format!("SHA256{e}-s{}--{}{extension}", self.bytes, self.sha256);
                format!("{FREESURFER_STORE}{folder}/{key}/{key}").into()
            }
            Source::FreeSurferSource(path) => format!("{FREESURFER_SOURCE}{path}").into(),
            Source::TemplateFlow(version) => {
                format!("{TEMPLATEFLOW}{}?versionId={version}", self.path).into()
            }
            Source::Archive(archive, _) => archive.url.into(),
            Source::Text(_) => return None,
        })
    }

    /// The archive it is a member of.
    pub fn archive(&self) -> Option<&'static Archive> {
        match self.source {
            Source::Archive(archive, _) => Some(archive),
            _ => None,
        }
    }
}

/// A packed folder: fetched whole, its members of the table kept, then removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Archive {
    pub name: &'static str,
    /// Whose it is, for a sentence: `FSL's`.
    pub whose: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    pub packing: Packing,
    /// The variable that names a copy of it, a file or another address.
    pub copy_env: Option<&'static str>,
}

/// How a tar archive is compressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packing {
    Gzip,
    Bzip2,
}

impl Set {
    /// The bytes its files take.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.bytes).sum()
    }

    /// The bytes that travel for it: an archive counts whole, once.
    pub fn download_bytes(&self) -> u64 {
        let mut archives: Vec<&Archive> = Vec::new();
        let mut sum = 0;
        for f in self.files {
            match f.source {
                Source::Archive(a, _) if archives.contains(&a) => {}
                Source::Archive(a, _) => {
                    archives.push(a);
                    sum += a.bytes;
                }
                Source::Text(_) => {}
                _ => sum += f.bytes,
            }
        }
        sum
    }

    /// The licences of its files, the set's own first.
    pub fn licences(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for l in self.files.iter().map(|f| f.licence.unwrap_or(self.licence)) {
            if !out.contains(&l) {
                out.push(l);
            }
        }
        out.sort_by_key(|l| *l != self.licence);
        out
    }

    pub fn file(&self, path: &str) -> Option<&'static File> {
        self.files.iter().find(|f| f.path == path)
    }
}

/// The folder of FreeSurfer 8.2.0's files in the data cache, laid out as FreeSurfer's own.
pub const FREESURFER_FOLDER: &str = "freesurfer-8.2.0";

const FREESURFER_HOME: Option<Installed> = Some(Installed {
    env: "FREESURFER_HOME",
    below: "",
    exact: false,
});

/// FSL 6.0.7.23's data package, of which larmorx keeps the three standard images.
pub const FSL_PACKAGE: Archive = Archive {
    name: "fsl-data_standard-2208.0-0",
    whose: "FSL's",
    url: "https://fsl.fmrib.ox.ac.uk/fsldownloads/fslconda/public/noarch/fsl-data_standard-2208.0-0.tar.bz2",
    bytes: 196_312_969,
    sha256: "2faefb4d366b6427cbf4e5c3e54c63c040ec9bcfe11b1f10848f89a1571b828a",
    packing: Packing::Bzip2,
    copy_env: Some("LARMORX_FSL_DATA_PACKAGE"),
};

/// FSL's standard images (`specs/bet.md` §5.4).
pub const FSL_STANDARD: Set = Set {
    name: "fsl-standard",
    family: "fsl",
    what: "FSL's standard images",
    owner: "the University of Oxford (FMRIB)",
    licence: "FSL Licence, non-commercial use only; the MNI152 template also MNI's notice",
    folder: "fsl/fsl-data_standard-2208.0-0",
    installed: Some(Installed {
        env: "FSLDIR",
        below: "data",
        exact: false,
    }),
    files: &[
        file(
            "standard/MNI152_T1_2mm.nii.gz",
            1_406_977,
            "0585cd056bf5ccfb8bf97a5f6a66082d4e7caad525718fc11e40d80a827fcb92",
            Source::Archive(&FSL_PACKAGE, "data/standard/MNI152_T1_2mm.nii.gz"),
            None,
        ),
        file(
            "standard/MNI152_T1_2mm_brain_mask_dil.nii.gz",
            11_132,
            "342d41e1c445d87a812ca288786a116306e96a5595a198e46ba7e7515d4f221c",
            Source::Archive(
                &FSL_PACKAGE,
                "data/standard/MNI152_T1_2mm_brain_mask_dil.nii.gz",
            ),
            None,
        ),
        file(
            "standard/MNI152_T1_2mm_eye_mask.nii.gz",
            2_788,
            "5ce2da5f524da4562d2274192010c69e152b83166f214ac75dbcc5a778493ad5",
            Source::Archive(&FSL_PACKAGE, "data/standard/MNI152_T1_2mm_eye_mask.nii.gz"),
            None,
        ),
    ],
};

/// The Talairach step's atlas and mask.
pub const FREESURFER_TALAIRACH: Set = Set {
    name: "freesurfer-talairach",
    family: "freesurfer",
    what: "FreeSurfer's Talairach atlas",
    owner: "Washington University in St. Louis, given out by FreeSurfer",
    licence: "no licence is stated with these files",
    folder: FREESURFER_FOLDER,
    installed: FREESURFER_HOME,
    files: freesurfer::TALAIRACH,
};

/// sdcflows 2.17.1's prior of strong susceptibility distortions (the same in 2.15.1).
pub const SDCFLOWS_SYN: Set = Set {
    name: "sdcflows-syn",
    family: "sdcflows",
    what: "sdcflows' prior of susceptibility distortions",
    owner: "the NiPreps developers",
    licence: "Apache-2.0",
    folder: "sdcflows-2.17.1",
    installed: None,
    files: &[file(
        "fmap_atlas.nii.gz",
        5_801_500,
        "72b8d2cc7ff3324f3bfaf52712bc191256e795bcff5ee168563b89e584aa40bb",
        Source::Url(
            "https://raw.githubusercontent.com/nipreps/sdcflows/2.17.1/sdcflows/data/fmap_atlas.nii.gz",
        ),
        None,
    )],
};

/// The standard sphere of fMRIPrep's CIFTI files on its mesh of 164,000 vertices, and the average
/// sulcal depth: the left half's two files, then the right half's.
pub const FSLR: Set = Set {
    name: "fslr-164k",
    family: "surface",
    what: "the fsLR standard sphere and its sulcal depth",
    owner: "the Human Connectome Project (HCP pipelines 5.0.0)",
    licence: "the HCP pipelines' licence (of the BSD kind)",
    folder: "fsLR-164k",
    installed: None,
    files: &[
        file(
            "fsaverage.L_LR.spherical_std.164k_fs_LR.surf.gii",
            3_614_784,
            "6968ef7d9638de54ade78cdbb7f0c6f25025c60477f72456ab2fb77c53a85cfa",
            Source::Url(
                "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases/fsaverage.L_LR.spherical_std.164k_fs_LR.surf.gii",
            ),
            None,
        ),
        file(
            "L.refsulc.164k_fs_LR.shape.gii",
            846_142,
            "10f5e3fd775bb2f77278b0b69126f6f67abefb3c76de6f1233128d9914ddcb5c",
            Source::Url(
                "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases/L.refsulc.164k_fs_LR.shape.gii",
            ),
            None,
        ),
        file(
            "fsaverage.R_LR.spherical_std.164k_fs_LR.surf.gii",
            3_492_005,
            "85e718e424a1d87521fb0f3942538db16d8c745fe5b9ee20405baac2aff1dbb1",
            Source::Url(
                "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases/fsaverage.R_LR.spherical_std.164k_fs_LR.surf.gii",
            ),
            None,
        ),
        file(
            "R.refsulc.164k_fs_LR.shape.gii",
            847_311,
            "4eefc7807cdd9076cfc9ffc933da3d0c100a4770d5359c3e5f4fb37d71097520",
            Source::Url(
                "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases/R.refsulc.164k_fs_LR.shape.gii",
            ),
            None,
        ),
    ],
};

/// Where fsaverage's vertices lie on fsLR's sphere: the left half's file, then the right half's. What
/// larmorprepx's surfaces and CIFTI files need besides TemplateFlow's.
pub const FSAVERAGE_ON_FSLR: Set = Set {
    name: "fslr-fsaverage",
    family: "surface",
    what: "fsaverage's vertices on the fsLR standard sphere",
    owner: "the Human Connectome Project (HCP pipelines 5.0.0)",
    licence: "the HCP pipelines' licence (of the BSD kind)",
    folder: "fsaverage-on-fsLR",
    installed: None,
    files: &[
        file(
            "fs_L-to-fs_LR_fsaverage.L_LR.spherical_std.164k_fs_L.surf.gii",
            4_323_015,
            "a92b7c63eff6d04d8ce74b38e9f0060390b88d24b7c109bf13b194f0e8a54221",
            Source::Url(
                "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases/fs_L/fs_L-to-fs_LR_fsaverage.L_LR.spherical_std.164k_fs_L.surf.gii",
            ),
            None,
        ),
        file(
            "fs_R-to-fs_LR_fsaverage.R_LR.spherical_std.164k_fs_R.surf.gii",
            4_320_251,
            "d4b5808a75df1d9499f9f8339931fd385766ba625953823d662cb11f4b5e68cf",
            Source::Url(
                "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases/fs_R/fs_R-to-fs_LR_fsaverage.R_LR.spherical_std.164k_fs_R.surf.gii",
            ),
            None,
        ),
    ],
};

/// TemplateFlow's files that larmorprepx reads, each in one version for good: the volumes' of 2025-11,
/// which the comparisons with fMRIPrep used, the surfaces' of 2026-12. TemplateFlow gives newer ones under
/// the same names (docs/findings/templateflow-versions.md); another selection gets another folder.
const TEMPLATES: Set = Set {
    name: "templateflow-larmorprepx",
    family: "templateflow",
    what: "larmorprepx's templates",
    owner: "the templates' authors, given out by TemplateFlow",
    licence: "each template's own",
    folder: "templateflow-1",
    installed: Some(Installed {
        env: "TEMPLATEFLOW_HOME",
        below: "",
        exact: true,
    }),
    files: templateflow::LARMORPREPX,
};

/// Every set, a family's together.
pub const TABLE: &[Set] = &[
    Set {
        name: "freesurfer-atlases",
        family: "freesurfer",
        what: "FreeSurfer's atlases, tables and meshes for recon-all",
        owner: "The General Hospital Corporation (FreeSurfer 8.2.0)",
        licence: "FreeSurfer Software License",
        folder: FREESURFER_FOLDER,
        installed: FREESURFER_HOME,
        files: freesurfer::ATLASES,
    },
    FREESURFER_TALAIRACH,
    Set {
        name: "freesurfer-fsaverage",
        family: "freesurfer",
        what: "the labels of FreeSurfer's standard subject fsaverage, and the surfaces they lie on",
        owner: "The General Hospital Corporation (FreeSurfer 8.2.0)",
        licence: "FreeSurfer Software License",
        folder: FREESURFER_FOLDER,
        installed: FREESURFER_HOME,
        files: freesurfer::FSAVERAGE_FILES,
    },
    FSL_STANDARD,
    SDCFLOWS_SYN,
    FSLR,
    FSAVERAGE_ON_FSLR,
    TEMPLATES,
];
