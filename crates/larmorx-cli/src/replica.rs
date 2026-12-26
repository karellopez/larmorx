// SPDX-License-Identifier: Apache-2.0
//! Replicas: choosing between a tool's clean-room original and its bit-exact replica, and
//! running the replica (`docs/licensing.md`, "Choosing at run time").
//!
//! Some tools have two implementations: the clean-room original, and a replica translated from
//! the upstream source. Where the upstream's licence allows it, the replica is part of this
//! Apache-2.0 package and runs in the same process ([`Location::Builtin`]: AFNI's 3dTshift,
//! 3dAutomask and 3dUnifize since 2026-10-29, when AFNI 26.3.05 released the Medical College of
//! Wisconsin's code under CC BY 4.0). Otherwise it is in a package of the upstream's licence
//! family (`larmorx-nc`, `larmorx-gpl`; [`Location::Program`]), which this crate never links: it
//! finds that
//! package's program and runs it as a child process, with the tool's original arguments; the
//! two exchange files only, so the licences stay separate, and this module knows the program's
//! name and arguments, nothing more.
//!
//! The same rules serve the command line (`larmorx afni 3dTshift ...`) and the Python wrappers
//! (`lx.afni.tshift(..., implementation="auto")`, through `larmorx._core`):
//! - [`REPLICAS`] lists every tool that has a replica: adding one is one line;
//! - [`find`] looks for a separate replica's program: the package's environment variable
//!   (`LARMORX_NC_BIN`, `LARMORX_GPL_BIN`), then the directories the caller gives (the Python environment's
//!   scripts directory, or the directory of the `larmorx` binary), then `PATH`;
//! - [`choose`] applies `auto`, `replica` or `clean-room` (the old spelling `original`
//!   accepted);
//! - [`run`] runs a separate replica's program and passes its output and exit code on
//!   unchanged; [`run_builtin`] and [`run_builtin_in`] run a built-in replica.

use std::ffi::OsString;
use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

/// A package of replicas, installed separately from `larmorx`, with its own program.
#[derive(Debug, PartialEq, Eq)]
pub struct Package {
    /// The distribution name (`pip install <name>`).
    pub name: &'static str,
    /// The program the package installs (without `.exe`).
    pub program: &'static str,
    /// The environment variable that gives the program's path explicitly.
    pub env: &'static str,
    /// The licence of the package (an SPDX expression).
    pub licence: &'static str,
    /// The command that installs it.
    pub install: &'static str,
}

/// The replicas of FSL tools (`crates-nc/`), under the FSL Licence's terms: non-commercial use
/// only. Installed by name, so that its licence is accepted knowingly (`docs/licensing.md`).
pub const LARMORX_NC: Package = Package {
    name: "larmorx-nc",
    program: "larmorx-nc",
    env: "LARMORX_NC_BIN",
    licence: "LicenseRef-FSL",
    install: "pip install larmorx-nc (FSL Licence: non-commercial use only)",
};

/// The replicas of tools of the GPL licence family (`crates-gpl/`): tedana's t2smap (tedana's
/// LGPL-2.1 converted to the GNU GPL version 3 under its section 3), later Connectome
/// Workbench's. A program under the GNU GPL version 3, run as a separate process: larmorx and
/// it exchange files only (`docs/licensing.md`, "A replica package is a program").
pub const LARMORX_GPL: Package = Package {
    name: "larmorx-gpl",
    program: "larmorx-gpl",
    env: "LARMORX_GPL_BIN",
    licence: "GPL-3.0-only",
    install: "pip install larmorx-gpl (GNU GPL version 3)",
};

/// The replicas of FreeSurfer 8.2.0's programs (`crates-freesurfer/`), under the FreeSurfer
/// Software License. Its installation says what it is until its first release.
pub const LARMORX_FREESURFER: Package = Package {
    name: "larmorx-freesurfer",
    program: "larmorx-freesurfer",
    env: "LARMORX_FREESURFER_BIN",
    licence: "LicenseRef-FreeSurfer",
    install: "pip install larmorx-freesurfer (FreeSurfer Software License: research use only); \
              until its first release, build it from larmorx's repository (crates-freesurfer/)",
};

/// The replica of CorTechs Labs' `tkregister2_cmdl`, which FreeSurfer's scripts run, under its
/// authors' non-commercial terms: a program of its own (`crates-nc/larmorx-nc-tkregister2`).
pub const LARMORX_NC_TKREGISTER2: Package = Package {
    name: "larmorx-nc-tkregister2",
    program: "larmorx-nc-tkregister2",
    env: "LARMORX_NC_TKREGISTER2_BIN",
    licence: "LicenseRef-FreeSurfer-CorTechs",
    install: "pip install larmorx-nc-tkregister2 (CorTechs' terms: non-commercial use only); until \
              its first release, build it from larmorx's repository (crates-nc/)",
};

/// A replica in larmorx-freesurfer; `original` is what this program's clean rooms say.
const fn freesurfer(tool: &'static str) -> Replica {
    Replica {
        family: "freesurfer",
        tool,
        location: Location::Program(&LARMORX_FREESURFER),
        original: crate::freesurfer::has_clean_room(tool),
    }
}

/// The licence of the AFNI replicas' code (`crates/larmorx-afni-replica`): Apache-2.0, with CC
/// BY 4.0's attribution for the Medical College of Wisconsin's code (`NOTICE`).
pub const AFNI_REPLICA_LICENCE: &str = "Apache-2.0 AND CC-BY-4.0";

/// Where a replica's code is.
#[derive(Debug, PartialEq, Eq)]
pub enum Location {
    /// Part of this package (`larmorx`), run in the same process ([`run_builtin`]); `licence`
    /// is its code's licence.
    Builtin { licence: &'static str },
    /// In a package of its own, run as its program ([`run`]).
    Program(&'static Package),
}

/// A tool with a replica: `larmorx <family> <tool> ...` runs it in this process
/// ([`Location::Builtin`]) or as `<package.program> <family> <tool> ...`.
#[derive(Debug)]
pub struct Replica {
    pub family: &'static str,
    pub tool: &'static str,
    pub location: Location,
    /// Whether larmorx has a clean-room original of the tool. Without one (a tool whose
    /// original is still to be written from its spec), the replica is the only implementation:
    /// `auto` runs it or fails like `replica`, and `clean-room` is an error.
    pub original: bool,
}

impl Replica {
    /// The package of a replica run as a separate program; `None` for a built-in one.
    pub fn package(&self) -> Option<&'static Package> {
        match self.location {
            Location::Program(p) => Some(p),
            Location::Builtin { .. } => None,
        }
    }

    /// The licence of the replica's code (an SPDX expression).
    pub fn licence(&self) -> &'static str {
        match self.location {
            Location::Program(p) => p.licence,
            Location::Builtin { licence } => licence,
        }
    }
}

/// Every tool that has a replica. Add one line per replica (and the Python wrapper's
/// `implementation` argument; see `docs/architecture.md`, "Adding a replica").
pub const REPLICAS: &[Replica] = &[
    // AFNI 26.3.05's programs, built in since 2026-10-29 (crates/larmorx-afni-replica).
    Replica {
        family: "afni",
        tool: "3dTshift",
        location: Location::Builtin {
            licence: AFNI_REPLICA_LICENCE,
        },
        original: true,
    },
    Replica {
        family: "afni",
        tool: "3dAutomask",
        location: Location::Builtin {
            licence: AFNI_REPLICA_LICENCE,
        },
        original: true,
    },
    Replica {
        family: "afni",
        tool: "3dUnifize",
        location: Location::Builtin {
            licence: AFNI_REPLICA_LICENCE,
        },
        original: true,
    },
    Replica {
        family: "afni",
        tool: "3dvolreg",
        location: Location::Builtin {
            licence: AFNI_REPLICA_LICENCE,
        },
        original: true,
    },
    // The clean-room original is `larmorx mri hmc` (`lx.mri.hmc`), which takes mcflirt's
    // arguments.
    Replica {
        family: "fsl",
        tool: "mcflirt",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // FSL's BET: the clean-room originals of bet, bet2 and betsurf are `larmorx_fsl::cli`
    // (written from specs/bet.md).
    Replica {
        family: "fsl",
        tool: "bet",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "bet2",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "betsurf",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // FSL's FLIRT and its programs (2026-11-01): flirt and convert_xfm have their clean-room
    // originals (`larmorx_fsl::cli`, written from specs/flirt.md, 2026-11-02), and so have
    // FLIRT's other programs and scripts (part 2).
    Replica {
        family: "fsl",
        tool: "flirt",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "convert_xfm",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "avscale",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "img2imgcoord",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "std2imgcoord",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "img2stdcoord",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "rmsdiff",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "makerot",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "midtrans",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "pointflirt",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "applyxfm4D",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "pairreg",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "extracttxt",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "aff2rigid",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // FSL's FAST (2026-11-02): the replica, and since 2026-11-03 the clean-room original
    // (`larmorx_fsl::cli`, written from specs/fast.md).
    Replica {
        family: "fsl",
        tool: "fast",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // FSL's topup and applytopup (2026-11-03): the replicas, and since 2026-11-03 their
    // clean-room originals (`larmorx_fsl::cli`, written from specs/topup.md).
    Replica {
        family: "fsl",
        tool: "topup",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "applytopup",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // FSL's fslmaths and fslstats (2026-11-03): the replicas, and since 2026-11-03 their
    // clean-room originals (`larmorx_fsl::cli`, written from specs/fslmaths.md and
    // specs/fslstats.md).
    Replica {
        family: "fsl",
        tool: "fslmaths",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "fslstats",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // FSL's fslroi and FLIRT's standard_space_roi script (2026-11-04, BET's -S/-B/-A/-A2 part):
    // the replicas, and since 2026-11-05 their clean-room originals (`larmorx_fsl::cli`,
    // written from specs/standard_space_roi.md in the clean-room catch-up).
    Replica {
        family: "fsl",
        tool: "fslroi",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    Replica {
        family: "fsl",
        tool: "standard_space_roi",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // FSL's PRELUDE (2026-11-06): the replica, and its clean-room original (`larmorx_fsl::cli`,
    // written from specs/prelude.md).
    Replica {
        family: "fsl",
        tool: "prelude",
        location: Location::Program(&LARMORX_NC),
        original: true,
    },
    // tedana 26.0.3's t2smap: the replica (2026-11-08, in larmorx-gpl), and its clean-room
    // original (`larmorx_tedana::cli`, written from specs/t2smap.md, 2026-11-11).
    Replica {
        family: "tedana",
        tool: "t2smap",
        location: Location::Program(&LARMORX_GPL),
        original: true,
    },
    // FreeSurfer 8.2.0's programs, in the order larmorx-freesurfer lists them; a program that
    // joins `crates-freesurfer/` gets its line here (validation/tests/test_wrappers.py says so).
    freesurfer("AntsDenoiseImageFs"),
    freesurfer("AntsN4BiasFieldCorrectionFs"),
    freesurfer("fs_temp_file"),
    freesurfer("fscalc"),
    freesurfer("fslregister"),
    freesurfer("getfullpath"),
    freesurfer("lta_convert"),
    freesurfer("mergeseg"),
    freesurfer("mni152reg"),
    freesurfer("mri_add_xform_to_header"),
    freesurfer("mri_binarize"),
    freesurfer("mri_cc"),
    freesurfer("mri_concat"),
    freesurfer("mri_convert"),
    freesurfer("mri_coreg"),
    freesurfer("mri_edit_wm_with_aseg"),
    freesurfer("mri_info"),
    freesurfer("mri_label2vol"),
    freesurfer("mri_make_uchar"),
    freesurfer("mri_mask"),
    freesurfer("mri_normalize"),
    freesurfer("mri_fill"),
    freesurfer("mri_pretess"),
    freesurfer("mri_nu_correct.mni"),
    freesurfer("mri_robust_register"),
    freesurfer("mri_robust_template"),
    freesurfer("mri_segment"),
    freesurfer("mri_segstats"),
    freesurfer("mri_vol2vol"),
    freesurfer("mri_volsynth"),
    freesurfer("mris_calc"),
    freesurfer("seg2cc"),
    freesurfer("mri_em_register"),
    freesurfer("mri_ca_normalize"),
    freesurfer("mri_ca_register"),
    freesurfer("mri_ca_label"),
    freesurfer("mri_tessellate"),
    freesurfer("mris_extract_main_component"),
    freesurfer("mris_smooth"),
    freesurfer("mris_defects_pointset"),
    freesurfer("mri_label2label"),
    freesurfer("defect2seg"),
    freesurfer("mris_inflate"),
    freesurfer("mris_remove_intersection"),
    freesurfer("mris_euler_number"),
    freesurfer("mris_sphere"),
    freesurfer("mris_remesh"),
    freesurfer("mris_fix_topology"),
    freesurfer("mris_topo_fixer"),
    freesurfer("mris_autodet_gwstats"),
    freesurfer("mris_curvature"),
    freesurfer("mris_jacobian"),
    freesurfer("mris_place_surface"),
    freesurfer("mris_register"),
    freesurfer("mrisp_paint"),
    freesurfer("mris_ca_label"),
    freesurfer("mris_volmask"),
    freesurfer("mri_surf2surf"),
    freesurfer("mri_segreg"),
    freesurfer("bbregister"),
    freesurfer("mris_expand"),
    freesurfer("mris_curvature_stats"),
    freesurfer("mris_anatomical_stats"),
    freesurfer("mri_brainvol_stats"),
    freesurfer("mri_relabel_hypointensities"),
    freesurfer("mris_label2annot"),
    freesurfer("mri_surf2volseg"),
    freesurfer("mri_cor2label"),
    freesurfer("mris_convert"),
    freesurfer("fsr-getxopts"),
    freesurfer("mri_mergelabels"),
    freesurfer("vertexvol"),
    freesurfer("mri_vol2surf"),
    freesurfer("rca-surfreg"),
    freesurfer("label-cortex"),
    freesurfer("pctsurfcon"),
    freesurfer("mri_watershed"),
    freesurfer("talairach_afd"),
    freesurfer("mri_matrix_multiply"),
    freesurfer("fs_temp_dir"),
    freesurfer("avi2talxfm"),
    freesurfer("extract_talairach_avi_QA.awk"),
    freesurfer("mri_seg_diff"),
    freesurfer("rca-config"),
    freesurfer("rca-config2csh"),
    freesurfer("fsr-checkxopts"),
    freesurfer("UpdateNeeded"),
    freesurfer("fs-check-version"),
    freesurfer("fs-check-os"),
    freesurfer("csvprint"),
    freesurfer("rca-long-tp-init"),
    freesurfer("rca-base-init"),
    freesurfer("longmc"),
    freesurfer("mri_add_new_tp"),
    freesurfer("make_upright"),
    freesurfer("fname2stem"),
    freesurfer("recon-all"),
    freesurfer("mri_compile_edits"),
    freesurfer("mri_concatenate_lta"),
    freesurfer("mri_diff"),
    freesurfer("mri_fuse_segmentations"),
    freesurfer("mri_map_cpdat"),
    freesurfer("mri_fwhm"),
    // tkregister2_cmdl is not FreeSurfer's own: CorTechs Labs' terms, its own package; its clean room is in
    // larmorx-fs-cortex.
    Replica {
        family: "freesurfer",
        tool: "tkregister2_cmdl",
        location: Location::Program(&LARMORX_NC_TKREGISTER2),
        original: true,
    },
    // Connectome Workbench 2.2.1's wb_command (2026-12-23, in larmorx-gpl), and its clean room
    // (`larmorx_workbench::cli`, written from specs/wb-*.md, 2026-12-24); the commands each has are
    // listed by `-list-commands`.
    Replica {
        family: "workbench",
        tool: "wb_command",
        location: Location::Program(&LARMORX_GPL),
        original: true,
    },
];

/// The tools of `family` that have a replica and no clean-room original yet: the command line
/// lists them with the family's own tools.
pub fn replica_only(family: &str) -> impl Iterator<Item = &'static str> {
    REPLICAS
        .iter()
        .filter(move |r| r.family == family && !r.original)
        .map(|r| r.tool)
}

/// The replica of `larmorx <family> <tool>`, if there is one.
pub fn lookup(family: &str, tool: &str) -> Option<&'static Replica> {
    REPLICAS
        .iter()
        .find(|r| r.family == family && r.tool == tool)
}

/// Which implementation runs a tool that has both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Implementation {
    /// The replica when it is built in or its program is found, the clean-room original
    /// otherwise (the default).
    Auto,
    /// The replica; an error if it is a separate program that is not found.
    Replica,
    /// The clean-room original, always: `clean-room` (`original`, the old spelling, accepted).
    Original,
}

/// The environment variable that sets the [`Implementation`] of the command line.
pub const IMPLEMENTATION_ENV: &str = "LARMORX_IMPLEMENTATION";

impl Implementation {
    /// `auto`, `replica` or `clean-room`; `original`, the old spelling of `clean-room` (the
    /// user's decision of 2026-11-11: on the command line "the original" is FSL's or AFNI's own
    /// program), is accepted as well.
    pub fn parse(name: &str) -> Option<Implementation> {
        match name {
            "auto" => Some(Implementation::Auto),
            "replica" => Some(Implementation::Replica),
            "clean-room" | "original" => Some(Implementation::Original),
            _ => None,
        }
    }

    /// The name [`Implementation::parse`] reads: `auto`, `replica` or `clean-room`.
    pub fn name(self) -> &'static str {
        match self {
            Implementation::Auto => "auto",
            Implementation::Replica => "replica",
            Implementation::Original => "clean-room",
        }
    }
}

/// `larmorx --implementation NAME` ([`larmorx_core::cli::parse`]).
impl larmorx_core::cli::ImplementationOption for Implementation {
    const VALUES: &'static str = "auto, replica or clean-room";
    // (for FreeSurfer's exact replicas, which this program runs through larmorx-freesurfer; it
    // refuses `exact` and `original` for anything else)
    const TAKES_ROUNDING: bool = true;
    // (for the programs that read DICOM files; it refuses `remove` for the others)
    const TAKES_PERSONAL_DETAILS: bool = true;

    fn from_option(value: &str) -> Result<Self, String> {
        Implementation::parse(value)
            .ok_or_else(|| format!("--implementation must be {}, not '{value}'", Self::VALUES))
    }
}

impl Implementation {
    /// [`IMPLEMENTATION_ENV`]: unset or empty is [`Implementation::Auto`].
    pub fn from_env() -> Result<Implementation, Error> {
        match std::env::var_os(IMPLEMENTATION_ENV) {
            None => Ok(Implementation::Auto),
            Some(v) if v.is_empty() => Ok(Implementation::Auto),
            Some(v) => v
                .to_str()
                .and_then(Implementation::parse)
                .ok_or_else(|| Error::BadImplementation(v.to_string_lossy().into_owned())),
        }
    }
}

/// Why a replica cannot be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// [`IMPLEMENTATION_ENV`] holds something other than `auto`, `replica` or `clean-room`
    /// (or `original`, its old spelling).
    BadImplementation(String),
    /// The package's environment variable names something that is not a file.
    BadPath { env: &'static str, value: String },
    /// `replica` was asked for and the program was not found.
    NotFound {
        family: &'static str,
        tool: &'static str,
        package: &'static Package,
    },
    /// The tool has no clean-room original yet, and its replica's program was not found (or
    /// `clean-room` was asked for). `package` is `None` for a built-in replica.
    NoOriginal {
        family: &'static str,
        tool: &'static str,
        package: Option<&'static Package>,
        /// `clean-room` was asked for explicitly.
        asked: bool,
    },
}

impl Error {
    /// The command line's exit code: 2 for a usage error, 127 (a shell's "command not found")
    /// when the replica's program is missing.
    pub fn exit_code(&self) -> u8 {
        match self {
            Error::BadImplementation(_) | Error::BadPath { .. } => 2,
            Error::NotFound { .. } | Error::NoOriginal { .. } => EXIT_NOT_FOUND,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadImplementation(v) => write!(
                f,
                "{IMPLEMENTATION_ENV} must be 'auto', 'replica' or 'clean-room', not '{v}'"
            ),
            Error::BadPath { env, value } => {
                write!(f, "{env} is set to '{value}', which is not a file")
            }
            Error::NotFound {
                family,
                tool,
                package,
            } => write!(
                f,
                "the replica of {family} {tool} was asked for, but the {} program was not found \
                 ({}, the Python environment's scripts directory, PATH); install it with: {} \
                 (licence {})",
                package.program, package.env, package.install, package.licence
            ),
            Error::NoOriginal {
                family,
                tool,
                package,
                asked,
            } => {
                let Some(package) = package else {
                    return write!(
                        f,
                        "the clean-room original was asked for (--implementation clean-room, \
                         {IMPLEMENTATION_ENV}=clean-room), but larmorx has none of {family} \
                         {tool} yet; its bit-exact replica is built in: use --implementation \
                         auto or replica"
                    );
                };
                let start = if *asked {
                    format!(
                        "the clean-room original was asked for (--implementation clean-room, \
                         {IMPLEMENTATION_ENV}=clean-room), but larmorx has no clean-room \
                         original of {family} {tool} yet"
                    )
                } else {
                    format!(
                        "larmorx has no clean-room original of {family} {tool} yet, and the {} \
                         program of its replica was not found ({}, the Python environment's \
                         scripts directory, PATH)",
                        package.program, package.env
                    )
                };
                write!(
                    f,
                    "{start}; its bit-exact replica is in the {} package: install it with: {} \
                     (licence {})",
                    package.name, package.install, package.licence
                )
            }
        }
    }
}

impl std::error::Error for Error {}

/// Exit code when the replica's program is missing (a shell's "command not found").
pub const EXIT_NOT_FOUND: u8 = 127;

/// Exit code when the replica's program exists but cannot be started (a shell's "cannot
/// execute").
pub const EXIT_CANNOT_RUN: u8 = 126;

/// Finds `package`'s program: the path in its environment variable if that is set (an error
/// if it is not a file), else the first match in `dirs`, else in `PATH`.
pub fn find(package: &Package, dirs: &[PathBuf]) -> Result<Option<PathBuf>, Error> {
    find_with(
        package,
        std::env::var_os(package.env),
        dirs,
        std::env::var_os("PATH"),
    )
}

/// [`find`] with the environment given: the package's variable and `PATH`.
pub fn find_with(
    package: &Package,
    explicit: Option<OsString>,
    dirs: &[PathBuf],
    path: Option<OsString>,
) -> Result<Option<PathBuf>, Error> {
    if let Some(value) = explicit.filter(|v| !v.is_empty()) {
        let program = PathBuf::from(&value);
        return if program.is_file() {
            Ok(Some(program))
        } else {
            Err(Error::BadPath {
                env: package.env,
                value: value.to_string_lossy().into_owned(),
            })
        };
    }
    let path_dirs: Vec<PathBuf> =
        path.map_or_else(Vec::new, |p| std::env::split_paths(&p).collect());
    Ok(dirs
        .iter()
        .chain(&path_dirs)
        // An empty PATH entry means the current directory to a shell; it is never searched.
        .filter(|dir| !dir.as_os_str().is_empty())
        .find_map(|dir| executable_in(dir, package.program)))
}

/// `dir/program` if it is an executable file (on Windows, `dir/program` plus an extension
/// from `PATHEXT` that a process can be started from: `.com`, `.exe`, `.bat`, `.cmd`).
#[cfg(not(windows))]
fn executable_in(dir: &Path, program: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let candidate = dir.join(program);
    let meta = std::fs::metadata(&candidate).ok()?;
    (meta.is_file() && meta.permissions().mode() & 0o111 != 0).then_some(candidate)
}

#[cfg(windows)]
fn executable_in(dir: &Path, program: &str) -> Option<PathBuf> {
    const RUNNABLE: [&str; 4] = [".com", ".exe", ".bat", ".cmd"];
    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_owned());
    pathext
        .split(';')
        .map(str::to_ascii_lowercase)
        .filter(|ext| RUNNABLE.contains(&ext.as_str()))
        .map(|ext| dir.join(format!("{program}{ext}")))
        .find(|candidate| candidate.is_file())
}

/// What runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Original,
    /// The replica, with the path of its program.
    Replica(PathBuf),
    /// The built-in replica, in this process ([`run_builtin`]).
    Builtin,
}

/// Applies `implementation` to `replica`, looking for its program (see [`find`]) when it is a
/// separate one and the original is not asked for.
pub fn choose(
    implementation: Implementation,
    replica: &Replica,
    dirs: &[PathBuf],
) -> Result<Choice, Error> {
    choose_with(implementation, replica, || match replica.location {
        Location::Program(package) => find(package, dirs),
        Location::Builtin { .. } => Ok(None),
    })
}

/// [`choose`] with another way to look for the program.
pub fn choose_with(
    implementation: Implementation,
    replica: &Replica,
    find: impl FnOnce() -> Result<Option<PathBuf>, Error>,
) -> Result<Choice, Error> {
    let no_original = |asked: bool| Error::NoOriginal {
        family: replica.family,
        tool: replica.tool,
        package: replica.package(),
        asked,
    };
    if implementation == Implementation::Original {
        return if replica.original {
            Ok(Choice::Original)
        } else {
            Err(no_original(true))
        };
    }
    let Location::Program(package) = replica.location else {
        // Built in: always available.
        return Ok(Choice::Builtin);
    };
    match (find()?, implementation) {
        (Some(program), _) => Ok(Choice::Replica(program)),
        (None, Implementation::Replica) => Err(Error::NotFound {
            family: replica.family,
            tool: replica.tool,
            package,
        }),
        (None, _) if !replica.original => Err(no_original(false)),
        (None, _) => Ok(Choice::Original),
    }
}

/// Runs the built-in replica of `family tool` with `args`, with this process's environment and
/// working directory; `None` if it has none.
pub fn run_builtin(
    family: &str,
    tool: &str,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<u8> {
    match family {
        "afni" => larmorx_afni_replica::cli::run(tool, args, out, err),
        _ => None,
    }
}

/// [`run_builtin`] with larmorx's own options (`--n-threads`, `--upstream-defects`): without
/// any, [`run_builtin`]; else [`run_builtin_in`] with this process's environment, the options in
/// place of the variables they replace (`OMP_NUM_THREADS`, `LARMORX_UPSTREAM_DEFECTS`), and its
/// working directory.
pub fn run_builtin_given(
    family: &str,
    tool: &str,
    args: &[String],
    given: &larmorx_core::cli::Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<u8> {
    if given.is_empty() {
        return run_builtin(family, tool, args, out, err);
    }
    let mut env: Vec<(String, String)> = std::env::vars_os()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect();
    for (name, value) in given.environment() {
        env.retain(|(k, _)| k != name);
        if let Some(v) = value {
            env.push((name.to_owned(), v));
        }
    }
    run_builtin_in(family, tool, args, env, None, out, err)
}

/// [`run_builtin`] inside a caller's process that must not depend on its own environment or
/// directory (the Python wrappers): `env` stands for the process environment (D13's
/// `LARMORX_UPSTREAM_DEFECTS`, the upstream's variables, `OMP_NUM_THREADS`), and relative file
/// names start in `dir` when one is given.
pub fn run_builtin_in(
    family: &str,
    tool: &str,
    args: &[String],
    env: Vec<(String, String)>,
    dir: Option<PathBuf>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<u8> {
    match family {
        "afni" => larmorx_afni_replica::cli::run_in(tool, args, env, dir, out, err),
        _ => None,
    }
}

/// How the child process's output reaches the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// Collected, then written to the `out` and `err` writers (`larmorx._core.cli_main`'s
    /// strings).
    Capture,
    /// The child writes to this process's own standard output and error (the standalone
    /// binaries), so progress appears as it is made.
    Inherit,
    /// Read as the child writes it and passed to the `out` and `err` writers piece by piece (the
    /// Python console script, whose writers are `sys.stdout` and `sys.stderr`), so progress
    /// appears as it is made there too.
    Stream,
}

/// Runs `program <family> <tool> args...` and returns its exit code: the replica's own, so
/// that callers see exactly what the replica produced. A program that cannot be started gives
/// [`EXIT_CANNOT_RUN`]; one killed by a signal gives 128 + the signal (as a shell reports it);
/// an exit code outside 0-255 (a crash on Windows) gives 1.
pub fn run(
    program: &Path,
    replica: &Replica,
    args: &[String],
    output: Output,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    run_env(program, replica, args, &[], output, out, err)
}

/// [`run`] with changes to the program's environment (this process's otherwise): `(name,
/// Some(value))` sets a variable, `(name, None)` removes it. larmorx's own options reach a
/// replica's program this way (`OMP_NUM_THREADS`, `LARMORX_UPSTREAM_DEFECTS`,
/// `LARMORX_IMPLEMENTATION`), as the variables they replace would.
pub fn run_env(
    program: &Path,
    replica: &Replica,
    args: &[String],
    env: &[(&str, Option<String>)],
    output: Output,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut command = Command::new(program);
    command
        .arg(replica.family)
        .arg(replica.tool)
        .args(args)
        .stdin(Stdio::null());
    for (name, value) in env {
        match value {
            Some(v) => command.env(name, v),
            None => command.env_remove(name),
        };
    }
    let result = match output {
        Output::Capture => command.output().map(|o| {
            let written = out.write_all(&o.stdout).and(err.write_all(&o.stderr));
            (o.status, written.is_ok())
        }),
        Output::Inherit => command.status().map(|s| (s, true)),
        Output::Stream => stream(&mut command, out, err),
    };
    match result {
        Ok((status, true)) => exit_code(status),
        Ok((_, false)) => 1,
        Err(e) => {
            let _ = writeln!(
                err,
                "error: cannot run the replica of {} {} ({}): {e}",
                replica.family,
                replica.tool,
                program.display()
            );
            EXIT_CANNOT_RUN
        }
    }
}

/// Runs `command` with its output piped, passing each piece of its standard output and error
/// to `out` and `err` as it arrives (one thread reads each pipe); waits for it. The second value
/// is false when a piece could not be written (the pipes are still read to their end, so that
/// the child never blocks).
fn stream(
    command: &mut Command,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> std::io::Result<(ExitStatus, bool)> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (Some(mut child_out), Some(mut child_err)) = (child.stdout.take(), child.stderr.take())
    else {
        return Err(std::io::Error::other("the child's pipes are missing"));
    };
    let (tx, rx) = std::sync::mpsc::channel::<(bool, Vec<u8>)>();
    let mut written = true;
    std::thread::scope(|s| {
        let tx_out = tx.clone();
        s.spawn(move || pipe(&mut child_out, false, &tx_out));
        s.spawn(move || pipe(&mut child_err, true, &tx));
        for (is_err, piece) in rx {
            let w: &mut dyn Write = if is_err { &mut *err } else { &mut *out };
            written &= w.write_all(&piece).is_ok();
        }
    });
    written &= out.flush().is_ok() & err.flush().is_ok();
    Ok((child.wait()?, written))
}

/// Sends what `reader` gives, piece by piece, until its end (or the receiver is gone).
fn pipe(reader: &mut dyn Read, is_err: bool, tx: &std::sync::mpsc::Sender<(bool, Vec<u8>)>) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if tx.send((is_err, buf[..n].to_vec())).is_err() {
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

fn exit_code(status: ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        return u8::try_from(code).unwrap_or(1);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return u8::try_from(128 + signal).unwrap_or(1);
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    const TSHIFT: &Replica = &REPLICAS[0];
    const MCFLIRT: &Replica = &REPLICAS[4];

    #[test]
    fn tools_without_an_original() {
        // A separate replica without an original: `auto` runs it or fails like `replica`;
        // `original` is an error. BET is in that state; the rule is also checked on a stand-in.
        const ONLY: Replica = Replica {
            family: "fsl",
            tool: "something",
            location: Location::Program(&LARMORX_NC),
            original: false,
        };
        let found = || Ok(Some(PathBuf::from("bin/larmorx-nc")));
        let missing = || Ok(None);
        assert!(matches!(
            choose_with(Implementation::Auto, &ONLY, found),
            Ok(Choice::Replica(_))
        ));
        let e = choose_with(Implementation::Auto, &ONLY, missing).unwrap_err();
        assert_eq!(e.exit_code(), EXIT_NOT_FOUND);
        assert!(
            e.to_string()
                .contains("no clean-room original of fsl something"),
            "{e}"
        );
        let e = choose_with(Implementation::Original, &ONLY, found).unwrap_err();
        assert!(
            e.to_string().starts_with(
                "the clean-room original was asked for (--implementation clean-room, \
                 LARMORX_IMPLEMENTATION=clean-room)"
            ),
            "{e}"
        );
        // A built-in replica without an original: `original` is an error that says so.
        const BUILTIN_ONLY: Replica = Replica {
            family: "afni",
            tool: "3dSomething",
            location: Location::Builtin {
                licence: AFNI_REPLICA_LICENCE,
            },
            original: false,
        };
        let never = || -> Result<Option<PathBuf>, Error> { panic!("not searched") };
        assert_eq!(
            choose_with(Implementation::Auto, &BUILTIN_ONLY, never),
            Ok(Choice::Builtin)
        );
        let e = choose_with(Implementation::Original, &BUILTIN_ONLY, never).unwrap_err();
        assert!(e.to_string().contains("built in"), "{e}");
        // The AFNI tools have their replicas built in, and their clean-room originals
        // (3dvolreg's since 2026-11-08). FSL's bet, bet2 and betsurf have their clean-room
        // originals (since 2026-10-31 betsurf's too).
        assert!(
            REPLICAS
                .iter()
                .filter(|r| r.family == "afni")
                .all(|r| r.original && r.package().is_none())
        );
        assert_eq!(replica_only("afni").count(), 0);
        let volreg = lookup("afni", "3dvolreg").unwrap();
        assert_eq!(
            choose_with(Implementation::Auto, volreg, never),
            Ok(Choice::Builtin)
        );
        assert_eq!(
            choose_with(Implementation::Original, volreg, never),
            Ok(Choice::Original)
        );
        assert_eq!(replica_only("ants").count(), 0);
        // every FSL tool has its clean-room original (prelude's since 2026-11-06)
        assert_eq!(replica_only("fsl").count(), 0);
        // tedana's t2smap: its replica (larmorx-gpl) and, since 2026-11-11, its clean-room
        // original; Workbench's wb_command both too, since 2026-12-24
        let t2smap = lookup("tedana", "t2smap").unwrap();
        assert!(t2smap.original);
        assert_eq!(replica_only("tedana").count(), 0);
        assert_eq!(replica_only("workbench").count(), 0);
        assert_eq!(t2smap.package(), Some(&LARMORX_GPL));
        assert_eq!(t2smap.licence(), "GPL-3.0-only");
        assert!(matches!(
            choose_with(Implementation::Auto, t2smap, found),
            Ok(Choice::Replica(_))
        ));
        assert_eq!(
            choose_with(Implementation::Auto, t2smap, missing),
            Ok(Choice::Original)
        );
        assert_eq!(
            choose_with(Implementation::Original, t2smap, found),
            Ok(Choice::Original)
        );
        let e = choose_with(Implementation::Replica, t2smap, missing).unwrap_err();
        assert_eq!(e.exit_code(), EXIT_NOT_FOUND);
        assert!(e.to_string().contains("pip install larmorx-gpl"), "{e}");
        assert!(e.to_string().contains("LARMORX_GPL_BIN"), "{e}");
        let prelude = lookup("fsl", "prelude").unwrap();
        assert!(matches!(
            choose_with(Implementation::Auto, prelude, found),
            Ok(Choice::Replica(_))
        ));
        assert_eq!(
            choose_with(Implementation::Auto, prelude, missing),
            Ok(Choice::Original)
        );
        let betsurf = lookup("fsl", "betsurf").unwrap();
        assert_eq!(betsurf.package().unwrap().env, "LARMORX_NC_BIN");
        assert_eq!(
            choose_with(Implementation::Auto, betsurf, missing),
            Ok(Choice::Original)
        );
        let bet = lookup("fsl", "bet").unwrap();
        assert_eq!(
            choose_with(Implementation::Auto, bet, missing),
            Ok(Choice::Original)
        );
        let automask = lookup("afni", "3dAutomask").unwrap();
        assert_eq!(
            choose_with(Implementation::Auto, automask, never),
            Ok(Choice::Builtin)
        );
        assert_eq!(automask.licence(), "Apache-2.0 AND CC-BY-4.0");
    }

    #[test]
    fn the_registry_names_each_tool_once() {
        let r = lookup("afni", "3dTshift").unwrap();
        assert!(matches!(r.location, Location::Builtin { .. }));
        assert_eq!(
            lookup("fsl", "mcflirt").unwrap().package().unwrap().program,
            "larmorx-nc"
        );
        assert!(lookup("afni", "3dAllineate").is_none());
        assert!(lookup("ants", "3dTshift").is_none());
        for (i, a) in REPLICAS.iter().enumerate() {
            assert!(
                REPLICAS[..i]
                    .iter()
                    .all(|b| (a.family, a.tool) != (b.family, b.tool))
            );
        }
    }

    #[test]
    fn implementation_names() {
        for i in [
            Implementation::Auto,
            Implementation::Replica,
            Implementation::Original,
        ] {
            assert_eq!(Implementation::parse(i.name()), Some(i));
        }
        assert_eq!(Implementation::parse("Replica"), None);
        assert_eq!(Implementation::parse(""), None);
        // the old spelling of clean-room (0.1.0rc1), accepted silently
        assert_eq!(
            Implementation::parse("original"),
            Some(Implementation::Original)
        );
        assert_eq!(Implementation::Original.name(), "clean-room");
    }

    #[test]
    fn choices() {
        let found = || Ok(Some(PathBuf::from("bin/larmorx-nc")));
        let missing = || Ok(None);
        let never = || -> Result<Option<PathBuf>, Error> { panic!("not searched") };
        // A built-in replica: never searched for, always chosen unless the original is asked
        // for.
        for implementation in [Implementation::Auto, Implementation::Replica] {
            assert_eq!(
                choose_with(implementation, TSHIFT, never),
                Ok(Choice::Builtin)
            );
        }
        assert_eq!(
            choose_with(Implementation::Original, TSHIFT, never),
            Ok(Choice::Original)
        );
        assert_eq!(
            choose(Implementation::Auto, TSHIFT, &[]),
            Ok(Choice::Builtin)
        );
        // A separate program.
        let replica = Choice::Replica(PathBuf::from("bin/larmorx-nc"));
        assert_eq!(
            choose_with(Implementation::Auto, MCFLIRT, found),
            Ok(replica.clone())
        );
        assert_eq!(
            choose_with(Implementation::Auto, MCFLIRT, missing),
            Ok(Choice::Original)
        );
        assert_eq!(
            choose_with(Implementation::Replica, MCFLIRT, found),
            Ok(replica)
        );
        let e = choose_with(Implementation::Replica, MCFLIRT, missing).unwrap_err();
        assert_eq!(e.exit_code(), EXIT_NOT_FOUND);
        assert!(e.to_string().contains("pip install larmorx-nc"), "{e}");
        assert_eq!(
            choose_with(Implementation::Original, MCFLIRT, never),
            Ok(Choice::Original)
        );
        // A broken explicit path is an error, not a silent fallback.
        let bad = || {
            Err(Error::BadPath {
                env: "LARMORX_NC_BIN",
                value: "nowhere".into(),
            })
        };
        assert!(choose_with(Implementation::Auto, MCFLIRT, bad).is_err());
    }

    #[test]
    fn find_follows_the_search_order() {
        let tmp = tempfile::tempdir().unwrap();
        let [env_dir, first, second] = ["env", "first", "second"].map(|d| {
            let dir = tmp.path().join(d);
            std::fs::create_dir(&dir).unwrap();
            dir
        });
        let empty = tmp.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        let p = &LARMORX_NC;
        let put = |dir: &Path| {
            let name = if cfg!(windows) {
                "larmorx-nc.exe"
            } else {
                "larmorx-nc"
            };
            let file = dir.join(name);
            std::fs::write(&file, "").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            file
        };
        let explicit = put(&env_dir);
        let in_first = put(&first);
        let in_second = put(&second);
        let path_of = |dirs: &[&Path]| Some(std::env::join_paths(dirs).unwrap());

        // The variable wins, then the given directories, then PATH; empty entries are skipped.
        let all = find_with(
            p,
            Some(explicit.clone().into()),
            std::slice::from_ref(&first),
            path_of(&[&second]),
        );
        assert_eq!(all, Ok(Some(explicit)));
        let dirs = find_with(
            p,
            Some(OsString::new()),
            &[empty.clone(), first.clone()],
            path_of(&[&second]),
        );
        assert_eq!(dirs, Ok(Some(in_first)));
        let on_path = find_with(
            p,
            None,
            std::slice::from_ref(&empty),
            path_of(&[&empty, &second]),
        );
        assert_eq!(on_path, Ok(Some(in_second)));
        assert_eq!(
            find_with(p, None, &[PathBuf::new()], path_of(&[&empty])),
            Ok(None)
        );
        assert_eq!(find_with(p, None, &[], None), Ok(None));
        let missing = tmp.path().join("missing");
        assert!(matches!(
            find_with(p, Some(missing.into()), &[first], None),
            Err(Error::BadPath { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn files_that_cannot_be_executed_are_not_found() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("larmorx-nc");
        std::fs::write(&file, "").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        let dirs = [tmp.path().to_path_buf()];
        assert_eq!(find_with(&LARMORX_NC, None, &dirs, None), Ok(None));
    }
}
