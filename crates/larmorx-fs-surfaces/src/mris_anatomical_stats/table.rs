// SPDX-License-Identifier: Apache-2.0
//! The table and the other lines (`specs/mris_anatomical_stats.md` §4, §5).

use larmorx_fs_core::Process;
use larmorx_fs_core::system::{effective_user, host_name, machine_type, system_name};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::volume::cma::BRAIN_VOLUME_MEASURES;

use super::PROGRAM;
use super::measures::Measures;
use crate::mris_curvature::text;

/// The columns: the head's name, the whole name, the unit (with FreeSurfer's odd blanks).
const COLUMNS: [[&str; 3]; 10] = [
    ["StructName", "Structure Name", "NA"],
    ["NumVert", "Number of Vertices", "unitless"],
    ["SurfArea", "Surface Area", "mm^2"],
    ["GrayVol", "Gray Matter Volume", "mm^3"],
    ["ThickAvg ", "Average Thickness", "mm"],
    ["ThickStd", "Thickness StdDev", "mm "],
    ["MeanCurv", "Integrated Rectified Mean Curvature", "mm^-1"],
    [
        "GausCurv ",
        "Integrated Rectified Gaussian Curvature",
        "mm^-2",
    ],
    [" FoldInd", " Folding Index ", " unitless "],
    ["CurvInd", "Intrinsic Curvature Index", "unitless"],
];

/// What the table's head says.
pub(super) struct About<'a> {
    pub argv: &'a [Vec<u8>],
    pub subjects: &'a [u8],
    pub subject: &'a [u8],
    pub side: &'a [u8],
    pub surface: &'a [u8],
    /// What decided the structures, and the file whose time is told (a label's, where it was found).
    pub file: &'a [u8],
    pub dated: &'a [u8],
    pub vertices: usize,
    pub area: f32,
    /// The cortex's mean thickness, when a label says what the cortex is.
    pub thickness: Option<f32>,
}

/// The brain's own measures.
pub(super) struct Brain {
    pub volumes: Vec<f64>,
    pub intracranial: f64,
    /// Whether the voxels are not 1 mm³.
    pub other_voxels: bool,
}

/// The head up to the cortex's measures.
pub(super) fn head(p: &mut Process, a: &About) -> Vec<u8> {
    let mut to = Vec::new();
    let mut line = |parts: &[&[u8]]| {
        to.extend_from_slice(b"# ");
        to.extend_from_slice(&parts.concat());
        to.push(b'\n');
    };
    line(&[b"Table of FreeSurfer cortical parcellation anatomical statistics "]);
    line(&[b""]);
    line(&[b"CreationTime ", &p.cur_time_stamp()]);
    line(&[b"generating_program ", PROGRAM.as_bytes()]);
    line(&[b"cvs_version ", VERSION.as_bytes()]);
    line(&[b"mrisurf.c-cvs_version ", VERSION.as_bytes()]);
    let command: Vec<u8> = a
        .argv
        .iter()
        .flat_map(|w| [&w[..], b" "].concat())
        .collect();
    line(&[b"cmdline ", &command]);
    line(&[b"sysname  ", &system_name()]);
    line(&[b"hostname ", &host_name().unwrap_or_default()]);
    line(&[b"machine  ", &machine_type()]);
    line(&[
        b"user     ",
        &effective_user().unwrap_or(b"UNKNOWN".to_vec()),
    ]);
    line(&[b""]);
    line(&[b"SUBJECTS_DIR ", a.subjects]);
    line(&[b"anatomy_type surface"]);
    line(&[b"subjectname ", a.subject]);
    line(&[b"hemi ", a.side]);
    line(&[b"AnnotationFile ", a.file]);
    let time = p.file_time_stamp(a.dated).unwrap_or(b"(null)".to_vec());
    line(&[b"AnnotationFileTimeStamp ", &time]);
    line(&[format!(
        "Measure Cortex, NumVert, Number of Vertices, {}, unitless",
        a.vertices
    )
    .as_bytes()]);
    let (short, long) = match a.surface {
        b"white" => ("WhiteSurfArea", "White Surface Total Area"),
        b"pial" => ("PialSurfArea", "Pial Surface Total Area"),
        _ => ("SurfArea", "Surface Total Area"),
    };
    line(&[format!(
        "Measure Cortex, {short}, {long}, {}, mm^2",
        text("%g", a.area.into())
    )
    .as_bytes()]);
    if let Some(t) = a.thickness {
        line(&[format!(
            "Measure Cortex, MeanThickness, Mean Thickness, {}, mm",
            text("%g", t.into())
        )
        .as_bytes()]);
    }
    to
}

/// The brain's measures.
pub(super) fn brain(to: &mut Vec<u8>, b: &Brain) {
    to.extend_from_slice(if b.other_voxels {
        b"# BrainVolStatsFixed see surfer.nmr.mgh.harvard.edu/fswiki/BrainVolStatsFixed\n"
    } else {
        b"# BrainVolStatsFixed-NotNeeded because voxelvolume=1mm3\n"
    });
    let mut one = |names: &str, about: &str, v: f64| {
        let v = text("%f", v);
        to.extend_from_slice(format!("# Measure {names}, {about}, {v}, mm^3\n").as_bytes());
    };
    for k in [0, 1, 14, 7, 2, 3] {
        let (names, about) = BRAIN_VOLUME_MEASURES[k];
        one(names, about, b.volumes[k]);
    }
    let names = "EstimatedTotalIntraCranialVol, eTIV";
    one(names, "Estimated Total Intracranial Volume", b.intracranial);
}

/// The columns' names.
pub(super) fn columns(to: &mut Vec<u8>) {
    to.extend_from_slice(b"# NTableCols 10\n");
    for (k, [short, long, unit]) in COLUMNS.into_iter().enumerate() {
        let k = k + 1;
        to.extend_from_slice(
            format!("# TableCol {k:2} ColHeader {short}\n# TableCol {k:2} FieldName {long}\n# TableCol {k:2} Units     {unit}\n")
                .as_bytes(),
        );
    }
    to.extend_from_slice(b"# ColHeaders StructName NumVert SurfArea GrayVol ThickAvg ThickStd MeanCurv GausCurv FoldInd CurvInd\n");
}

/// A structure's numbers as the table has them.
pub(super) fn row(m: &Measures) -> String {
    format!(
        "{:5}  {}  {}  {} {}  {}  {}  {}  {}",
        m.vertices,
        text("%5.0f", m.area),
        text("%5.0f", m.volume),
        text("%5.3f", m.thickness),
        text("%5.3f", m.spread),
        text("%8.3f", m.mean_curvature),
        text("%8.3f", m.gauss),
        text("%7.0f", m.folding),
        text("%6.1f", m.intrinsic)
    )
}

/// A structure's numbers one under the other.
pub(super) fn paragraph(name: &[u8], m: &Measures) -> Vec<u8> {
    let t = format!(
        "number of vertices                      = {}\ntotal surface area                      = {} mm^2\ntotal gray matter volume                = {} mm^3\n\
         average cortical thickness              = {} mm +- {} mm\naverage integrated rectified mean curvature     = {}\n\
         average integrated rectified Gaussian curvature = {}\nfolding index                           = {}\nintrinsic curvature index               = {}\n",
        m.vertices,
        text("%2.0f", m.area),
        text("%2.0f", m.volume),
        text("%2.3f", m.thickness),
        text("%2.3f", m.spread),
        text("%2.3f", m.mean_curvature),
        text("%2.3f", m.gauss),
        text("%2.0f", m.folding),
        text("%2.1f", m.intrinsic)
    );
    [b"structure is \"", name, b"\"\n", t.as_bytes()].concat()
}

/// A line of the log.
pub(super) fn logged(m: &Measures) -> String {
    let all = [
        text("%2.0f", m.area),
        text("%2.0f", m.volume),
        text("%2.3f", m.thickness),
        text("%2.3f", m.spread),
        text("%2.3f", m.mean_curvature),
        text("%2.3f", m.gauss),
        text("%2.0f", m.folding),
        text("%2.1f", m.intrinsic),
    ];
    all.join("\t") + "\n"
}
