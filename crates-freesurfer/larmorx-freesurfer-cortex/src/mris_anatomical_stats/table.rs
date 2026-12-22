// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What `mris_anatomical_stats` writes: the table's head (`-f`; `mris_anatomical_stats.cpp` 510-541,
//! 618-689), the columns' list of `-b`, and a structure's lines on the table, standard output and
//! the log (940-1065).

use larmorx_core::cfmt;
use larmorx_freesurfer_core::sse;

/// The table's columns: header, field name, units, in FreeSurfer's spacing (`" ColHeader <h>"`,
/// `" FieldName <f>"`, `" Units     <u>"`).
const COLUMNS: [[&str; 3]; 10] = [
    [
        "ColHeader StructName",
        "FieldName Structure Name",
        "Units     NA",
    ],
    [
        "ColHeader NumVert",
        "FieldName Number of Vertices",
        "Units     unitless",
    ],
    [
        "ColHeader SurfArea",
        "FieldName Surface Area",
        "Units     mm^2",
    ],
    [
        "ColHeader GrayVol",
        "FieldName Gray Matter Volume",
        "Units     mm^3",
    ],
    [
        "ColHeader ThickAvg ",
        "FieldName Average Thickness",
        "Units     mm",
    ],
    [
        "ColHeader ThickStd",
        "FieldName Thickness StdDev",
        "Units     mm ",
    ],
    [
        "ColHeader MeanCurv",
        "FieldName Integrated Rectified Mean Curvature",
        "Units     mm^-1",
    ],
    [
        "ColHeader GausCurv ",
        "FieldName Integrated Rectified Gaussian Curvature",
        "Units     mm^-2",
    ],
    [
        "ColHeader  FoldInd",
        "FieldName  Folding Index ",
        "Units      unitless ",
    ],
    [
        "ColHeader CurvInd",
        "FieldName Intrinsic Curvature Index",
        "Units     unitless",
    ],
];

/// The head's last part: the columns.
pub fn columns() -> String {
    let mut t = String::from("# NTableCols 10\n");
    for (k, column) in COLUMNS.iter().enumerate() {
        for part in column {
            t += &format!("# TableCol {:>2} {part}\n", k + 1);
        }
    }
    t + "# ColHeaders StructName NumVert SurfArea GrayVol ThickAvg ThickStd MeanCurv GausCurv FoldInd CurvInd\n"
}

/// The columns' list `-b` prints first.
pub const TABULAR_HEAD: &str = "
table columns are:
    number of vertices
    total surface area (mm^2)
    total gray matter volume (mm^3)
    average cortical thickness +- standard deviation (mm)
    integrated rectified mean curvature
    integrated rectified Gaussian curvature
    folding index
    intrinsic curvature index
    structure name

";

/// A structure's statistics.
#[derive(Clone, Copy, Default)]
pub struct Row {
    pub vertices: i32,
    pub area: f64,
    pub volume: f64,
    pub thickness: f64,
    /// The thickness's variance.
    pub variance: f64,
    pub mean_curvature: f64,
    pub gaussian_curvature: f64,
    pub folding: f64,
    pub intrinsic: f64,
}

impl Row {
    /// `"%*.*f"` of each value: the area, the volume, the thickness, its deviation, the two
    /// curvatures and the two indices, for the widths given.
    fn numbers(&self, widths: [(usize, usize); 8]) -> [String; 8] {
        let values = [
            self.area,
            self.volume,
            self.thickness,
            sse::sqrt64(self.variance),
            self.mean_curvature,
            self.gaussian_curvature,
            self.folding,
            self.intrinsic,
        ];
        std::array::from_fn(|k| {
            let (w, p) = widths[k];
            cfmt::pad(&cfmt::f(values[k], p), w)
        })
    }

    /// The numbers of the table's and `-b`'s line.
    fn columns(&self) -> String {
        let [a, v, t, s, h, k, f, i] = self.numbers([
            (5, 0),
            (5, 0),
            (5, 3),
            (5, 3),
            (8, 3),
            (8, 3),
            (7, 0),
            (6, 1),
        ]);
        format!(
            "{:>5}  {a}  {v}  {t} {s}  {h}  {k}  {f}  {i}",
            self.vertices
        )
    }

    /// The table's line (`base`: the name without its folders).
    pub fn table_line(&self, base: &str) -> String {
        let blanks = " ".repeat(40usize.saturating_sub(base.len()));
        format!("{base}{blanks}  {}\n", self.columns())
    }

    /// `-b`'s line.
    pub fn tabular_line(&self, name: &str) -> String {
        format!("{}  {name}\n", self.columns())
    }

    /// The nine lines without `-b`.
    pub fn sentences(&self, name: &str) -> String {
        let [a, v, t, s, h, k, f, i] = self.numbers([
            (2, 0),
            (2, 0),
            (2, 3),
            (2, 3),
            (2, 3),
            (2, 3),
            (2, 0),
            (2, 1),
        ]);
        format!(
            "structure is \"{name}\"\n\
             number of vertices                      = {}\n\
             total surface area                      = {a} mm^2\n\
             total gray matter volume                = {v} mm^3\n\
             average cortical thickness              = {t} mm +- {s} mm\n\
             average integrated rectified mean curvature     = {h}\n\
             average integrated rectified Gaussian curvature = {k}\n\
             folding index                           = {f}\n\
             intrinsic curvature index               = {i}\n",
            self.vertices
        )
    }

    /// The log's line, its head before it unless `-noheader`.
    pub fn log_lines(&self, subject: &str, noheader: bool) -> String {
        let head = if noheader {
            String::new()
        } else {
            format!(
                "% {subject}: <surf area> <gray vol> <thick mean> <thick var> <integ rect. mean curv> <integ rect. Gauss curv> <fold index> <intr curv ind>\n"
            )
        };
        let n = self.numbers([
            (2, 0),
            (2, 0),
            (2, 3),
            (2, 3),
            (2, 3),
            (2, 3),
            (2, 0),
            (2, 1),
        ]);
        format!("{head}{}\n", n.join("\t"))
    }
}
