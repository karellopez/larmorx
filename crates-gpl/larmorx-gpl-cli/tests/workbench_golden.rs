// SPDX-License-Identifier: GPL-3.0-or-later
// Part of larmorx-gpl (GNU GPL; see crates-gpl/LICENSE). Copyright 2026 Karel Lopez Vilaret.
//! Golden tests of Connectome Workbench's commands (`larmorx-gpl workbench wb_command ...`): every
//! platform reproduces what Linux x86_64 gives, bit for bit (CLAUDE.md rule 10,
//! `docs/validation/golden.md`).
//!
//! The inputs are small GIFTI and NIfTI files made here from seeded integers (SplitMix64) and
//! plain arithmetic. Each case runs one command in a folder of its own and hashes (SHA-256) the
//! exit status, both streams and every file it writes, whole: GIFTI arrays are compressed by
//! larmorx's own translation of zlib, so the bytes are the same everywhere. The outputs'
//! provenance (the version, the system, the folder) is left out with `-disable-provenance`; one
//! test looks at it. The date a volume carries does not count.
//!
//! Recording, on Linux x86_64 only, from a committed tree whose parity suites pass:
//! `LARMORX_GOLDEN_RECORD=1 cargo test --locked -p larmorx-gpl-cli --test workbench_golden`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output};

use sha2::{Digest, Sha256};

const EXE: &str = env!("CARGO_BIN_EXE_larmorx-gpl");
const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/workbench_golden.tsv");

/// The program under test: `LARMORX_GOLDEN_PROGRAM`, or cargo's build.
fn program() -> Command {
    Command::new(std::env::var_os("LARMORX_GOLDEN_PROGRAM").unwrap_or_else(|| EXE.into()))
}

struct Case {
    id: &'static str,
    /// The tool and its command.
    tool: &'static str,
    /// The command's arguments, separated by `|`.
    args: &'static str,
    /// `fix` (the default) or `reproduce`.
    mode: &'static str,
    status: i32,
}

/// The program itself, for the check that every listed tool has a case: `tool: "workbench wb_command"`.
const CASES: &[Case] = &[
    // the program's own texts, and an error of its command line
    Case {
        id: "list",
        tool: "workbench wb_command",
        args: "-list-commands",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "global-options",
        tool: "workbench wb_command",
        args: "-global-options",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "completion",
        tool: "workbench wb_command",
        args: "-completion|-metric-mask|a|b|c|-column",
        mode: "fix",
        status: 0,
    },
    // compressed columns with names, the default palette's thresholds from the data
    Case {
        id: "mask",
        tool: "workbench wb_command -metric-mask",
        args: "metric.func.gii|mask.shape.gii|out.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "mask-column",
        tool: "workbench wb_command -metric-mask",
        args: "metric.func.gii|mask.shape.gii|out.func.gii|-column|two|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // a table stored column by column, big-endian, in base64; a mask of whole numbers as text
    Case {
        id: "mask-table",
        tool: "workbench wb_command -metric-mask",
        args: "table.func.gii|ascii.func.gii|out.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // a palette, a name that is not ASCII and one that ends CDATA: corrected, and as Workbench
    Case {
        id: "mask-names",
        tool: "workbench wb_command -metric-mask",
        args: "names.func.gii|mask.shape.gii|out.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "mask-names.reproduce",
        tool: "workbench wb_command -metric-mask",
        args: "names.func.gii|mask.shape.gii|out.func.gii|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // NaN, infinities, signed zeros and subnormal numbers
    Case {
        id: "mask-special",
        tool: "workbench wb_command -metric-mask",
        args: "special.func.gii|mask.shape.gii|out.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "mask-broken",
        tool: "workbench wb_command -metric-mask",
        args: "broken.func.gii|mask.shape.gii|out.func.gii",
        mode: "fix",
        status: 255,
    },
    Case {
        id: "affine",
        tool: "workbench wb_command -surface-apply-affine",
        args: "in.surf.gii|affine.txt|out.surf.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // FLIRT's matrix between a volume with a qform and a NIfTI-2 one with a sform
    Case {
        id: "affine-flirt",
        tool: "workbench wb_command -surface-apply-affine",
        args: "in.surf.gii|affine.txt|out.surf.gii|-flirt|one.nii|two.nii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // a sphere of one mesh moved as another one was; 1,152 triangles, so the octree splits
    Case {
        id: "sphere",
        tool: "workbench wb_command -surface-sphere-project-unproject",
        args: "mesh.surf.gii|before.surf.gii|after.surf.gii|out.surf.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // two vertices of a triangle at one place: corrected, and as Workbench
    Case {
        id: "sphere-joined",
        tool: "workbench wb_command -surface-sphere-project-unproject",
        args: "mesh.surf.gii|joined.surf.gii|after.surf.gii|out.surf.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "sphere-joined.reproduce",
        tool: "workbench wb_command -surface-sphere-project-unproject",
        args: "mesh.surf.gii|joined.surf.gii|after.surf.gii|out.surf.gii|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // exact distances around the vertices, then the approximate ones both ways
    Case {
        id: "distance",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|grid.nii|out.nii|-roi-out|roi.nii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // every voxel looked at, in a volume none of whose axes is vertical
    Case {
        id: "distance-far",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|turned.nii|out.nii|-exact-limit|9|-approx-limit|12|-winding|NEGATIVE|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "distance-normals",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|grid.nii|out.nii|-exact-limit|3|-approx-neighborhood|1|-winding|NORMALS|-fill-value|-7.5|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // two vertices of a triangle at one place: corrected, and as Workbench
    Case {
        id: "distance-joined",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid-joined.surf.gii|grid.nii|out.nii|-winding|NONZERO|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "distance-joined.reproduce",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid-joined.surf.gii|grid.nii|out.nii|-winding|NONZERO|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // values spread over a type's range; NaN among whole numbers: 0, and as Workbench
    Case {
        id: "distance-int",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|grid.nii|out.nii|-nifti-output-datatype|INT32|-nifti-output-range|-9.7|21.3|-fill-value|nan|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "distance-int.reproduce",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|grid.nii|out.nii|-nifti-output-datatype|INT32|-nifti-output-range|-9.7|21.3|-fill-value|nan|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    Case {
        id: "distance-long-double",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|turned.nii|out.nii|-nifti-output-datatype|FLOAT128|-exact-limit|2|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "regression",
        tool: "workbench wb_command -surface-affine-regression",
        args: "solid.surf.gii|solid-moved.surf.gii|out.txt",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "regression-flat",
        tool: "workbench wb_command -surface-affine-regression",
        args: "flat.surf.gii|solid-moved.surf.gii|out.txt",
        mode: "fix",
        status: 255,
    },
    Case {
        id: "modify-sphere",
        tool: "workbench wb_command -surface-modify-sphere",
        args: "solid.surf.gii|12.5|out.surf.gii|-recenter|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // from 578 vertices to 102 and back, with areas, a region, vertices without area
    Case {
        id: "resample",
        tool: "workbench wb_command -metric-resample",
        args: "fine.func.gii|before.surf.gii|mesh.surf.gii|ADAP_BARY_AREA|out.func.gii|-area-surfs|after.surf.gii|mesh-moved.surf.gii|-current-roi|fine-roi.func.gii|-valid-roi-out|roi.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "resample-up",
        tool: "workbench wb_command -metric-resample",
        args: "coarse.func.gii|mesh.surf.gii|after.surf.gii|BARYCENTRIC|out.func.gii|-largest|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "resample-areas",
        tool: "workbench wb_command -metric-resample",
        args: "fine.func.gii|before.surf.gii|mesh.surf.gii|ADAP_BARY_AREA|out.func.gii|-area-metrics|fine-area.func.gii|coarse-area.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "resample-areas.reproduce",
        tool: "workbench wb_command -metric-resample",
        args: "fine.func.gii|before.surf.gii|mesh.surf.gii|ADAP_BARY_AREA|out.func.gii|-area-metrics|fine-area.func.gii|coarse-area.func.gii|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    Case {
        id: "surface-resample",
        tool: "workbench wb_command -surface-resample",
        args: "mesh-moved.surf.gii|mesh.surf.gii|before.surf.gii|BARYCENTRIC|out.surf.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "fill-holes",
        tool: "workbench wb_command -metric-fill-holes",
        args: "before.surf.gii|fine-roi.func.gii|out.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // areas below 1 mm2: corrected, and as Workbench
    Case {
        id: "remove-islands",
        tool: "workbench wb_command -metric-remove-islands",
        args: "before.surf.gii|fine-roi.func.gii|out.func.gii|-corrected-areas|fine-area.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "remove-islands.reproduce",
        tool: "workbench wb_command -metric-remove-islands",
        args: "before.surf.gii|fine-roi.func.gii|out.func.gii|-corrected-areas|fine-area.func.gii|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // two named maps of scaled whole numbers, the high byte first; some vertices outside
    Case {
        id: "map-trilinear",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|solid.surf.gii|out.func.gii|-trilinear|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "map-cubic",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|solid.surf.gii|out.func.gii|-cubic|-subvol-select|second|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // labels: what is outside has the key of "no label"
    Case {
        id: "map-enclosing",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "areas.nii|solid.surf.gii|out.func.gii|-enclosing|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // NaN and infinities, which meet between voxels
    Case {
        id: "map-odd",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "odd.nii|solid.surf.gii|out.func.gii|-trilinear|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // columns of cortex in a volume with a vertical axis, and in a turned one
    Case {
        id: "map-ribbon",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|solid.surf.gii|out.func.gii|-ribbon-constrained|inner.surf.gii|outer.surf.gii|-volume-roi|inside.nii|-bad-vertices-out|bad.func.gii|-output-weights|7|weights.nii|-output-weights-text|weights.txt|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "map-ribbon-thin",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "turned-values.nii|solid.surf.gii|out.func.gii|-ribbon-constrained|inner.surf.gii|outer.surf.gii|-thin-columns|-voxel-subdiv|2|-gaussian|0.75|-dilate-missing|3|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "map-ribbon-thin.reproduce",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "turned-values.nii|solid.surf.gii|out.func.gii|-ribbon-constrained|inner.surf.gii|outer.surf.gii|-thin-columns|-voxel-subdiv|2|-gaussian|0.75|-dilate-missing|3|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // voxels farther from the surface than exact distances are worked out
    Case {
        id: "map-ribbon-far",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|solid.surf.gii|out.func.gii|-ribbon-constrained|inner.surf.gii|outer.surf.gii|-volume-roi|inside.nii|-weighted|-gaussian|0.0625|-output-weights-text|weights.txt|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "map-ribbon-odd",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "odd.nii|solid.surf.gii|out.func.gii|-ribbon-constrained|inner.surf.gii|outer.surf.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // values at points inside the columns
    Case {
        id: "map-inside",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|solid.surf.gii|out.func.gii|-ribbon-constrained|inner.surf.gii|outer.surf.gii|-interpolate|CUBIC|-volume-roi|inside.nii|-weighted|-gaussian|0.5|-bad-vertices-out|bad.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "map-inside-odd",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "odd.nii|solid.surf.gii|out.func.gii|-ribbon-constrained|inner.surf.gii|outer.surf.gii|-interpolate|TRILINEAR|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // a cylinder around each vertex
    Case {
        id: "map-myelin",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|solid.surf.gii|out.func.gii|-myelin-style|inside.nii|solid-thick.func.gii|1.5|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "map-myelin.reproduce",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|solid.surf.gii|out.func.gii|-myelin-style|inside.nii|solid-thick.func.gii|1.5|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // zeros filled from what is around them: means, the nearest value, along the steepest slope
    Case {
        id: "dilate",
        tool: "workbench wb_command -metric-dilate",
        args: "holed.func.gii|before.surf.gii|30|out.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "dilate.reproduce",
        tool: "workbench wb_command -metric-dilate",
        args: "holed.func.gii|before.surf.gii|30|out.func.gii|-exponent|2.75|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    Case {
        id: "dilate-nearest",
        tool: "workbench wb_command -metric-dilate",
        args: "holed.func.gii|before.surf.gii|30|out.func.gii|-nearest|-data-roi|fine-roi.func.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "dilate-linear",
        tool: "workbench wb_command -metric-dilate",
        args: "holed.func.gii|before.surf.gii|40|out.func.gii|-linear|-column|b|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // the vertices a region names, and lengths that follow other areas
    Case {
        id: "dilate-region",
        tool: "workbench wb_command -metric-dilate",
        args: "holed.func.gii|before.surf.gii|20|out.func.gii|-bad-vertex-roi|fine-roi.func.gii|-corrected-areas|fine-area.func.gii|-legacy-cutoff|-exponent|2|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // a region for each map (WB-21)
    Case {
        id: "dilate-maps",
        tool: "workbench wb_command -metric-dilate",
        args: "fine.func.gii|before.surf.gii|20|out.func.gii|-bad-vertex-roi|holed.func.gii|-match-maps|-nearest|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    // a vertex on the line of the edge across from it (WB-26)
    Case {
        id: "dilate-row",
        tool: "workbench wb_command -metric-dilate",
        args: "row.func.gii|row.surf.gii|10|out.func.gii|-nearest|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "dilate-row.reproduce",
        tool: "workbench wb_command -metric-dilate",
        args: "row.func.gii|row.surf.gii|10|out.func.gii|-nearest|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // a triangle without an inside that rounding gives one (WB-25)
    Case {
        id: "distance-thin",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "thin.surf.gii|thin.nii|out.nii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "distance-thin.reproduce",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "thin.surf.gii|thin.nii|out.nii|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // voxels that no way passes, between two limits close to each other (WB-40)
    Case {
        id: "distance-stray",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|grid.nii|out.nii|-exact-limit|1|-approx-limit|3|-fill-value|99|-roi-out|roi.nii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "distance-stray.reproduce",
        tool: "workbench wb_command -create-signed-distance-volume",
        args: "solid.surf.gii|grid.nii|out.nii|-exact-limit|1|-approx-limit|3|-fill-value|99|-roi-out|roi.nii|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // a vertex without a place, and the ways along a line everywhere else (WB-27)
    Case {
        id: "dilate-lost",
        tool: "workbench wb_command -metric-dilate",
        args: "holed.func.gii|lost.surf.gii|40|out.func.gii|-linear|-column|b|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "dilate-lost.reproduce",
        tool: "workbench wb_command -metric-dilate",
        args: "holed.func.gii|lost.surf.gii|40|out.func.gii|-linear|-column|b|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // a bell without a width: NaN of either sign
    Case {
        id: "map-ribbon-pinched.reproduce",
        tool: "workbench wb_command -volume-to-surface-mapping",
        args: "series.nii|pinched.surf.gii|out.func.gii|-ribbon-constrained|pinched-inner.surf.gii|pinched-outer.surf.gii|-gaussian|0.5|-output-weights-text|weights.txt|-disable-provenance",
        mode: "reproduce",
        status: 0,
    },
    // displacements in millimetres, and FNIRT's
    Case {
        id: "warp",
        tool: "workbench wb_command -surface-apply-warpfield",
        args: "solid.surf.gii|field.nii|out.surf.gii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "warp-fnirt",
        tool: "workbench wb_command -surface-apply-warpfield",
        args: "solid.surf.gii|field.nii|out.surf.gii|-fnirt|one.nii|-disable-provenance",
        mode: "fix",
        status: 0,
    },
    Case {
        id: "affine-help",
        tool: "workbench wb_command -surface-apply-affine",
        args: "",
        mode: "fix",
        status: 0,
    },
];

/// SplitMix64 (Steele, Lea and Flood 2014), as the other golden tests.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    /// A number from -range to range in steps of 1/64.
    fn value(&mut self, range: i64) -> f32 {
        let n = (self.next() % (128 * range as u64 + 1)) as i64 - 64 * range;
        n as f32 / 64.0
    }
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for g in bytes.chunks(3) {
        let v = g
            .iter()
            .chain(&[0, 0])
            .take(3)
            .fold(0u32, |v, &b| v << 8 | u32::from(b));
        for k in 0..4 {
            out.push(if k <= g.len() {
                char::from(LETTERS[(v >> (18 - 6 * k) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// A `DataArray` in base64.
fn array(
    intent: &str,
    kind: &str,
    dims: &[usize],
    attributes: [&str; 2],
    name: &str,
    data: &[u8],
) -> String {
    let dims: String = dims
        .iter()
        .enumerate()
        .map(|(i, d)| format!(" Dim{i}=\"{d}\""))
        .collect::<String>()
        + &format!(" Dimensionality=\"{}\"", dims.len());
    let [order, endian] = attributes;
    format!(
        "<DataArray Intent=\"NIFTI_INTENT_{intent}\" DataType=\"NIFTI_TYPE_{kind}\" \
         ArrayIndexingOrder=\"{order}MajorOrder\"{dims} Encoding=\"Base64Binary\" \
         Endian=\"{endian}Endian\" ExternalFileName=\"\" ExternalFileOffset=\"\">\n\
         <MetaData>{name}</MetaData><Data>{}</Data></DataArray>\n",
        base64(data)
    )
}

const LITTLE: [&str; 2] = ["Row", "Little"];

fn entry(name: &str, value: &str) -> String {
    format!("<MD><Name>{name}</Name><Value>{value}</Value></MD>")
}

fn gifti(arrays: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE GIFTI SYSTEM \"gifti.dtd\">\n\
         <GIFTI Version=\"1.0\" NumberOfDataArrays=\"{}\">\n<MetaData>{}</MetaData>\n<LabelTable/>\n\
         {}</GIFTI>\n",
        arrays.len(),
        entry("AnatomicalStructurePrimary", "CortexLeft"),
        arrays.concat()
    )
}

fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Vertices on a plane, moved by seeded amounts.
const SIDE: usize = 9;

/// A NIfTI volume without data: dimensions, voxel sizes and a qform or a sform.
fn nifti(version: u8) -> Vec<u8> {
    if version == 1 {
        let mut h = vec![0u8; 352 + 4 * 3 * 4 * 5];
        h[..4].copy_from_slice(&348i32.to_le_bytes());
        for (i, d) in [3i16, 3, 4, 5, 1, 1, 1, 1].iter().enumerate() {
            h[40 + 2 * i..42 + 2 * i].copy_from_slice(&d.to_le_bytes());
        }
        h[70..72].copy_from_slice(&16i16.to_le_bytes());
        h[72..74].copy_from_slice(&32i16.to_le_bytes());
        let f = |h: &mut [u8], at: usize, v: &[f32]| {
            h[at..at + 4 * v.len()].copy_from_slice(&floats(v));
        };
        f(&mut h, 76, &[-1.0, 1.5, 2.0, 2.5]);
        f(&mut h, 108, &[352.0, 1.0]);
        h[123] = 2;
        h[252..254].copy_from_slice(&1i16.to_le_bytes());
        f(&mut h, 256, &[0.25, -0.5, 0.125, 10.0, -20.0, 30.0]);
        h[344..348].copy_from_slice(b"n+1\0");
        return h;
    }
    let mut h = vec![0u8; 544 + 4 * 3 * 4 * 5];
    h[..4].copy_from_slice(&540i32.to_le_bytes());
    h[4..12].copy_from_slice(b"n+2\0\r\n\x1a\n");
    h[12..14].copy_from_slice(&16i16.to_le_bytes());
    h[14..16].copy_from_slice(&32i16.to_le_bytes());
    for (i, d) in [3i64, 3, 4, 5, 1, 1, 1, 1].iter().enumerate() {
        h[16 + 8 * i..24 + 8 * i].copy_from_slice(&d.to_le_bytes());
    }
    let f = |h: &mut [u8], at: usize, v: &[f64]| {
        for (i, x) in v.iter().enumerate() {
            h[at + 8 * i..at + 8 * i + 8].copy_from_slice(&x.to_le_bytes());
        }
    };
    f(&mut h, 104, &[1.0, 2.0, 2.0, 3.0]);
    h[168..176].copy_from_slice(&544i64.to_le_bytes());
    h[348..352].copy_from_slice(&1i32.to_le_bytes());
    f(&mut h, 400, &[-2.0, 0.0, 0.0, 40.0]);
    f(&mut h, 432, &[0.0, 2.0, 0.0, -50.0]);
    f(&mut h, 464, &[0.0, 0.0, 3.0, 7.5]);
    h[500..504].copy_from_slice(&2i32.to_le_bytes());
    h
}

/// A NIfTI-1 volume without data, by its size and its sform.
fn volume(dims: [i16; 3], form: [[f32; 4]; 3]) -> Vec<u8> {
    let mut h = vec![0u8; 352 + 4 * dims.iter().map(|&d| d as usize).product::<usize>()];
    h[..4].copy_from_slice(&348i32.to_le_bytes());
    for (i, d) in [3, dims[0], dims[1], dims[2], 1, 1, 1, 1]
        .iter()
        .enumerate()
    {
        h[40 + 2 * i..42 + 2 * i].copy_from_slice(&d.to_le_bytes());
    }
    h[70..72].copy_from_slice(&16i16.to_le_bytes());
    h[72..74].copy_from_slice(&32i16.to_le_bytes());
    let size = |j: usize| (0..3).map(|i| form[i][j] * form[i][j]).sum::<f32>().sqrt();
    let head = [1.0, size(0), size(1), size(2)];
    h[76..92].copy_from_slice(&floats(&head));
    h[108..116].copy_from_slice(&floats(&[352.0, 1.0]));
    h[123] = 2;
    h[254..256].copy_from_slice(&1i16.to_le_bytes());
    h[280..328].copy_from_slice(&floats(form.as_flattened()));
    h[344..348].copy_from_slice(b"n+1\0");
    h
}

/// A NIfTI-1 volume with its numbers, 16-bit whole ones or `float`s, and an extension of Caret's.
fn filled(dims: &[i16], form: [[f32; 4]; 3], values: &[f32], caret: &str, scaled: bool) -> Vec<u8> {
    let mut h = volume([dims[0], dims[1], dims[2]], form);
    h.truncate(348);
    h[40..42].copy_from_slice(&(dims.len() as i16).to_le_bytes());
    for (i, d) in dims.iter().enumerate() {
        h[42 + 2 * i..44 + 2 * i].copy_from_slice(&d.to_le_bytes());
    }
    let mut extension = Vec::new();
    if !caret.is_empty() {
        let text = format!("<CaretExtension>{caret}</CaretExtension>");
        let size = (8 + text.len()).next_multiple_of(16);
        extension.extend((size as i32).to_le_bytes());
        extension.extend(30i32.to_le_bytes());
        extension.extend(text.as_bytes());
        extension.resize(size, 0);
    }
    h[108..112].copy_from_slice(&((352 + extension.len()) as f32).to_le_bytes());
    if scaled {
        h[70..72].copy_from_slice(&4i16.to_le_bytes());
        h[72..74].copy_from_slice(&16i16.to_le_bytes());
        h[112..120].copy_from_slice(&floats(&[0.1, -3.7]));
        // the high byte first: every field of the header turned round
        let wide = [0..40, 40..76, 76..252, 252..256, 256..348];
        for (range, size) in wide.into_iter().zip([4, 2, 4, 2, 4]) {
            if range.start == 0 {
                h[..4].reverse();
            } else {
                let end = if range.start == 76 {
                    120
                } else {
                    range.end.min(328)
                };
                h[range.start..end]
                    .chunks_mut(size)
                    .for_each(<[u8]>::reverse);
            }
        }
    }
    h.extend([u8::from(!extension.is_empty()), 0, 0, 0]);
    if scaled {
        extension.chunks_mut(4).take(2).for_each(<[u8]>::reverse);
    }
    h.extend(&extension);
    if scaled {
        h.extend(values.iter().flat_map(|&v| (v as i16).to_be_bytes()));
    } else {
        h.extend(floats(values));
    }
    h
}

/// A file as it counts for a checksum: a volume says when it was written.
fn undated(mut bytes: Vec<u8>) -> Vec<u8> {
    let head = b"<Date><![CDATA[";
    if let Some(at) = bytes.windows(head.len()).position(|w| w == head) {
        let date = &mut bytes[at + head.len()..][.."2026-12-23T21:00:00".len()];
        assert!(date.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            10 => *b == b'T',
            13 | 16 => *b == b':',
            _ => b.is_ascii_digit(),
        }));
        date.fill(b'0');
    }
    bytes
}

/// A surface file.
fn surface(points: &[f32], triangles: &[i32]) -> String {
    let faces: Vec<u8> = triangles.iter().flat_map(|x| x.to_le_bytes()).collect();
    let (n, t) = (points.len() / 3, triangles.len() / 3);
    gifti(&[
        array("POINTSET", "FLOAT32", &[n, 3], LITTLE, "", &floats(points)),
        array("TRIANGLE", "INT32", &[t, 3], LITTLE, "", &faces),
    ])
}

/// An octahedron with each edge in `n` parts: whole numbers whose sizes add up to `n`, and the
/// triangles between them.
fn octahedron(n: i32) -> (Vec<[i32; 3]>, Vec<i32>) {
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    let mut vertex = |p: [i32; 3]| {
        let at = points.iter().position(|q| *q == p).unwrap_or_else(|| {
            points.push(p);
            points.len() - 1
        });
        at as i32
    };
    for octant in 0..8 {
        let sign = [0, 1, 2].map(|k| if octant >> k & 1 == 0 { 1 } else { -1 });
        let mut at = |i: i32, j: i32| vertex([sign[0] * i, sign[1] * j, sign[2] * (n - i - j)]);
        for i in 0..n {
            for j in 0..n - i {
                triangles.extend([at(i, j), at(i + 1, j), at(i, j + 1)]);
                if i + j < n - 1 {
                    triangles.extend([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
        }
    }
    (points, triangles)
}

/// The points moved by up to `by` in steps of 1/64 and brought to a radius of 100.
fn sphere(points: &[[i32; 3]], by: i64, r: &mut Random) -> Vec<f32> {
    let moved = points.iter().flat_map(|p| {
        let q = p.map(|x| x as f32 + if by == 0 { 0.0 } else { r.value(by) });
        let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
        q.map(|x| x / length * 100.0)
    });
    moved.collect()
}

fn write_inputs(dir: &Path) {
    let mut r = Random(20_261_223);
    let n = SIDE * SIDE;
    let mut column = |range: i64| -> Vec<f32> { (0..n).map(|_| r.value(range)).collect() };
    let put = |name: &str, content: &[u8]| std::fs::write(dir.join(name), content).unwrap();
    let named = |name: &str| entry("Name", name);
    let metric =
        |v: &[f32], name: &str| array("NORMAL", "FLOAT32", &[n], LITTLE, &named(name), &floats(v));
    let (one, two) = (column(8), column(1000));
    put(
        "metric.func.gii",
        gifti(&[metric(&one, "one"), metric(&two, "two")]).as_bytes(),
    );
    let mask = column(1);
    put("mask.shape.gii", gifti(&[metric(&mask, "mask")]).as_bytes());
    let table: Vec<u8> = one
        .iter()
        .chain(&two)
        .flat_map(|x| x.to_be_bytes())
        .collect();
    let big = array("NONE", "FLOAT32", &[n, 2], ["Column", "Big"], "", &table);
    put("table.func.gii", gifti(&[big]).as_bytes());
    let numbers: String = mask
        .iter()
        .map(|x| format!("{} ", (x * 4.0) as i32))
        .collect();
    let text = array("SHAPE", "INT32", &[n], LITTLE, "", &[]).replace("Base64Binary", "ASCII");
    let text = text.replace("<Data></Data>", &format!("<Data>\n{numbers}\n</Data>"));
    put("ascii.func.gii", gifti(&[text]).as_bytes());
    let palette = "&lt;PaletteColorMapping Version=\"1\"&gt;&lt;ScaleMode&gt;MODE_USER_SCALE\
                   &lt;/ScaleMode&gt;&lt;UserScaleValues&gt;-39635.1640625 -0 0.5 1e7\
                   &lt;/UserScaleValues&gt;&lt;PaletteName&gt;videen_style&lt;/PaletteName&gt;\
                   &lt;/PaletteColorMapping&gt;";
    let names = [
        metric(&one, "&#xe9;paisseur"),
        metric(&two, "a]]&gt;b"),
        metric(&one, "p").replace(
            "</MetaData>",
            &(entry("PaletteColorMapping", palette) + "</MetaData>"),
        ),
    ];
    put("names.func.gii", gifti(&names).as_bytes());
    let special: Vec<f32> = (0..n as u32)
        .map(|i| {
            f32::from_bits(match i % 6 {
                0 => 0x7fc0_0000,
                1 => 0x7f80_0000,
                2 => 0xff80_0000,
                3 => 0x8000_0000,
                4 => 1 + i,
                _ => 0x7f7f_ffff - i,
            })
        })
        .collect();
    put(
        "special.func.gii",
        gifti(&[metric(&special, "special")]).as_bytes(),
    );
    put(
        "broken.func.gii",
        gifti(&[metric(&one, "one")])
            .replace("<LabelTable/>", "\n <LabelTable></Label>")
            .as_bytes(),
    );
    let mut points = Vec::new();
    for i in 0..n {
        let (x, y) = (
            (i % SIDE) as f32 * 4.0 - 16.0,
            (i / SIDE) as f32 * 3.0 - 12.0,
        );
        points.extend([x + mask[i] / 2.0, y + one[i] / 16.0, one[i]]);
    }
    let mut triangles: Vec<i32> = Vec::new();
    for i in 0..SIDE - 1 {
        for j in 0..SIDE - 1 {
            let a = (i * SIDE + j) as i32;
            let s = SIDE as i32;
            triangles.extend([a, a + 1, a + s, a + 1, a + s + 1, a + s]);
        }
    }
    put("in.surf.gii", surface(&points, &triangles).as_bytes());
    let (mesh, faces) = octahedron(5);
    put(
        "mesh.surf.gii",
        surface(&sphere(&mesh, 0, &mut r), &faces).as_bytes(),
    );
    let (mesh, faces) = octahedron(12);
    let before = sphere(&mesh, 0, &mut r);
    put("before.surf.gii", surface(&before, &faces).as_bytes());
    put(
        "after.surf.gii",
        surface(&sphere(&mesh, 1, &mut r), &faces).as_bytes(),
    );
    let mut lost = before.clone();
    lost[3 * 77 + 1] = f32::NAN;
    put("lost.surf.gii", surface(&lost, &faces).as_bytes());
    let mut joined = before;
    for t in faces.chunks(3).skip(40).step_by(90) {
        let (from, to) = (3 * t[0] as usize, 3 * t[1] as usize);
        joined.copy_within(from..from + 3, to);
    }
    put("joined.surf.gii", surface(&joined, &faces).as_bytes());
    // a bumpy ball about 20 mm wide, moved, with two vertices at one place, and flat; volumes around it
    let (mesh, faces) = octahedron(6);
    let solid: Vec<f32> = sphere(&mesh, 1, &mut r).iter().map(|x| x / 10.0).collect();
    let moved: Vec<f32> = solid
        .chunks(3)
        .flat_map(|p| {
            [
                p[0] * 1.25 + p[1] * 0.25 - 3.0,
                p[1] * 0.75 + r.value(1),
                p[2] * 1.5 - p[0] * 0.125 + 8.0,
            ]
        })
        .collect();
    let mut joined = solid.clone();
    for t in faces.chunks(3).skip(7).step_by(50) {
        let (from, to) = (3 * t[0] as usize, 3 * t[1] as usize);
        joined.copy_within(from..from + 3, to);
    }
    let flat: Vec<f32> = solid.chunks(3).flat_map(|p| [p[0], p[1], 0.0]).collect();
    for (name, points) in [
        ("solid", &solid),
        ("solid-moved", &moved),
        ("solid-joined", &joined),
        ("flat", &flat),
    ] {
        put(
            &format!("{name}.surf.gii"),
            surface(points, &faces).as_bytes(),
        );
    }
    let grid = [
        [-2.0, 0.0, 0.0, 15.0],
        [0.0, 0.0, 2.0, -14.0],
        [0.0, 1.5, 0.0, -13.5],
    ];
    put("grid.nii", &volume([16, 19, 15], grid));
    let turned = [
        [2.0, 0.5, 0.25, -17.0],
        [-0.5, 2.0, 0.5, -14.0],
        [0.25, -0.5, 2.0, -13.0],
    ];
    put("turned.nii", &volume([15, 14, 16], turned));
    // values, a region, and areas on the spheres
    let (coarse, faces) = octahedron(5);
    let moved: Vec<f32> = coarse
        .iter()
        .flat_map(|p| p.map(|x| x as f32 * 8.0))
        .map(|x| x + r.value(2))
        .collect();
    put("mesh-moved.surf.gii", surface(&moved, &faces).as_bytes());
    let (fine, _) = octahedron(12);
    let on = |v: &[f32], name: &str| {
        array(
            "NORMAL",
            "FLOAT32",
            &[v.len()],
            LITTLE,
            &named(name),
            &floats(v),
        )
    };
    let (few, many) = (coarse.len(), fine.len());
    let mut values =
        |n: usize, range: i64| -> Vec<f32> { (0..n).map(|_| r.value(range)).collect() };
    let columns = [on(&values(many, 100), "a"), on(&values(many, 3), "b")];
    put("fine.func.gii", gifti(&columns).as_bytes());
    put(
        "coarse.func.gii",
        gifti(&[on(&values(few, 100), "a")]).as_bytes(),
    );
    let tenth = |v: Vec<f32>| -> Vec<f32> { v.iter().map(|x| x.abs() / 16.0).collect() };
    put(
        "fine-area.func.gii",
        gifti(&[on(&tenth(values(many, 1)), "")]).as_bytes(),
    );
    let mut areas = tenth(values(few, 1));
    areas.iter_mut().step_by(4).for_each(|x| *x = 0.0);
    put("coarse-area.func.gii", gifti(&[on(&areas, "")]).as_bytes());
    // holes and islands: caps around two of the axes and single vertices
    let region: Vec<f32> = fine
        .iter()
        .enumerate()
        .map(|(i, p)| {
            f32::from(u8::from(
                p[2] > 4 || p[0] < -8 || (i % 37 == 0) != (p[2] == 7),
            ))
        })
        .collect();
    put("fine-roi.func.gii", gifti(&[on(&region, "roi")]).as_bytes());
    // zeros where the region is not, in one column more of them than in the other
    let holed = ["a", "b"].map(|name| {
        let more = usize::from(name == "b");
        let v: Vec<f32> = (0..many)
            .map(|i| match region[i] > 0.0 && (more == 0 || i % 5 != 0) {
                true => (fine[i][0] * 3 + fine[i][1]) as f32 + (i % 11) as f32 / 8.0 + 40.0,
                false => 0.0,
            })
            .collect();
        on(&v, name)
    });
    put("holed.func.gii", gifti(&holed).as_bytes());
    // the bumpy ball's inner and outer side, how thick it is, and volumes with values around it
    let mut thick = Vec::new();
    let mut sides = [Vec::new(), Vec::new()];
    for p in solid.chunks(3) {
        let more = 1.0625 + r.value(1).abs() / 16.0;
        sides[0].extend(p.iter().map(|x| x * 0.875));
        sides[1].extend(p.iter().map(|x| x * more));
        thick.push((more - 0.875) * 12.0);
    }
    let (_, faces) = octahedron(6);
    for (name, points) in ["inner", "outer"].iter().zip(&sides) {
        put(
            &format!("{name}.surf.gii"),
            surface(points, &faces).as_bytes(),
        );
    }
    put("solid-thick.func.gii", gifti(&[on(&thick, "")]).as_bytes());
    let mut numbers =
        |n: usize, range: i64| -> Vec<f32> { (0..n).map(|_| r.value(range).trunc()).collect() };
    let count = 16 * 19 * 15;
    let map = |k: usize, name: &str| {
        format!("<VolumeInformation Index=\"{k}\"><GuiLabel>{name}</GuiLabel></VolumeInformation>")
    };
    let maps = map(0, "first") + &map(1, "second");
    let series = filled(
        &[16, 19, 15, 2],
        grid,
        &numbers(2 * count, 500),
        &maps,
        true,
    );
    put("series.nii", &series);
    let mut odd = numbers(count, 100);
    odd.iter_mut().step_by(61).for_each(|v| *v = f32::NAN);
    odd.iter_mut()
        .skip(5)
        .step_by(43)
        .for_each(|v| *v = f32::INFINITY);
    odd.iter_mut()
        .skip(8)
        .step_by(47)
        .for_each(|v| *v = f32::NEG_INFINITY);
    put("odd.nii", &filled(&[16, 19, 15], grid, &odd, "", false));
    let inside: Vec<f32> = numbers(count, 3)
        .iter()
        .map(|v| (v / 4.0).max(0.0))
        .collect();
    put(
        "inside.nii",
        &filled(&[16, 19, 15], grid, &inside, "", false),
    );
    let labels = "<VolumeInformation Index=\"0\"><LabelTable><Label Key=\"0\">V1</Label>\
                  <Label Key=\"-9\">???</Label></LabelTable><VolumeType>Label</VolumeType>\
                  </VolumeInformation>";
    let small = [
        [3.0, 0.0, 0.0, -9.0],
        [0.0, 3.0, 0.0, -9.0],
        [0.0, 0.0, 3.0, -9.0],
    ];
    put(
        "areas.nii",
        &filled(&[7, 7, 7], small, &numbers(343, 5), labels, false),
    );
    let values = numbers(15 * 14 * 16, 100);
    put(
        "turned-values.nii",
        &filled(&[15, 14, 16], turned, &values, "", false),
    );
    let field: Vec<f32> = numbers(3 * count, 40).iter().map(|v| v / 16.0).collect();
    put(
        "field.nii",
        &filled(&[16, 19, 15, 3], grid, &field, "", false),
    );
    put(
        "affine.txt",
        b"0.98 0.1 -0.05 3.5\n-0.09 1.02 0.03 -7\n0.04 -0.02 0.99 12.25\n0 0 0 1\n",
    );
    put("one.nii", &nifti(1));
    put("two.nii", &nifti(2));
    // the third vertex lies between the first two, in a triangle without a height
    let row = [0, 0, 0, 2, 0, 0, 1, 0, 0, 1, 3, 0, 1, -2, 0].map(|x: i8| f32::from(x));
    let faces = [0, 2, 1, 0, 1, 3, 0, 4, 2, 2, 4, 1];
    put("row.surf.gii", surface(&row, &faces).as_bytes());
    let known = on(&[0.0, 0.0, 0.0, 7.0, 9.0], "known");
    put("row.func.gii", gifti(&[known]).as_bytes());
    // a triangle whose last two corners are at one place, found by random testing, beside another one
    let thin = [
        [-1.435_140_6, -1.504_861_4, 2.890_542_5],
        [-1.458_686_1, -2.251_526_6, -7.053_332],
        [-1.458_686_1, -2.251_526_6, -7.053_332],
        [4.0, -9.0, -2.0],
    ];
    let faces = [0, 1, 2, 0, 3, 1];
    put(
        "thin.surf.gii",
        surface(thin.as_flattened(), &faces).as_bytes(),
    );
    let around = [
        [1.5, 0.0, 0.0, -4.0],
        [0.0, 1.5, 0.0, -6.0],
        [0.0, 0.0, 1.5, -9.0],
    ];
    put("thin.nii", &volume([7, 7, 7], around));
    // the ball's sides meet at vertices that stand in the middle of a voxel
    let mut pinched = [solid, sides[0].clone(), sides[1].clone()];
    let (_, faces) = octahedron(6);
    for v in (0..pinched[0].len() / 3).step_by(9) {
        let p = [0, 1, 2].map(|i| pinched[0][3 * v + i]);
        let middle = [
            15.0 - 2.0 * ((15.0 - p[0]) / 2.0).round(),
            1.5 * ((p[1] + 13.5) / 1.5).round() - 13.5,
            2.0 * ((p[2] + 14.0) / 2.0).round() - 14.0,
        ];
        for side in &mut pinched {
            side[3 * v..3 * v + 3].copy_from_slice(&middle);
        }
    }
    for (name, points) in ["pinched", "pinched-inner", "pinched-outer"]
        .iter()
        .zip(&pinched)
    {
        put(
            &format!("{name}.surf.gii"),
            surface(points, &faces).as_bytes(),
        );
    }
}

fn run(case: &Case, dir: &Path) -> Output {
    let command = case
        .tool
        .strip_prefix("workbench wb_command")
        .unwrap()
        .trim();
    let args = case.args.split('|').filter(|a| !a.is_empty());
    program()
        .args(["--n-threads", "2", "--upstream-defects", case.mode])
        .args(["workbench", "wb_command"])
        .args(Some(command).filter(|c| !c.is_empty()))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// What a case gives: its streams' and files' checksums by name.
fn results(case: &Case) -> BTreeMap<(String, String), String> {
    let dir = tempfile::tempdir().unwrap();
    write_inputs(dir.path());
    let given: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let out = run(case, dir.path());
    assert_eq!(
        out.status.code(),
        Some(case.status),
        "{}: {}",
        case.id,
        String::from_utf8_lossy(&out.stderr)
    );
    let key = |what: &str| (case.id.to_owned(), what.to_owned());
    let mut found = BTreeMap::from([
        (key("stdout"), digest(&out.stdout)),
        (key("stderr"), digest(&out.stderr)),
    ]);
    for e in std::fs::read_dir(dir.path()).unwrap() {
        let e = e.unwrap();
        if !given.contains(&e.file_name()) {
            let name = e.file_name().to_string_lossy().into_owned();
            let bytes = undated(std::fs::read(e.path()).unwrap());
            found.insert(key(&name), digest(&bytes));
        }
    }
    found
}

#[test]
fn golden() {
    let found: BTreeMap<_, _> = CASES.iter().flat_map(results).collect();
    if std::env::var_os("LARMORX_GOLDEN_RECORD").is_some() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            panic!("golden checksums are recorded on Linux x86_64 only (CLAUDE.md rule 10)");
        }
        let mut text = String::from(
            "# SPDX-License-Identifier: GPL-3.0-or-later\n\
             # Golden checksums of larmorx-gpl's wb_command (tests/workbench_golden.rs): SHA-256 of what\n\
             # each case prints and writes on Linux x86_64. Do not edit by hand.\n",
        );
        for ((case, what), sha) in &found {
            let _ = writeln!(text, "{case}\t{what}\t{sha}");
        }
        std::fs::write(GOLDEN, text).unwrap();
        return;
    }
    let text = include_str!("workbench_golden.tsv");
    let recorded: BTreeMap<(String, String), String> = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            ((f[0].to_owned(), f[1].to_owned()), f[2].to_owned())
        })
        .collect();
    let wrong: Vec<String> = recorded
        .keys()
        .chain(found.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|k| recorded.get(*k) != found.get(*k))
        .map(|(case, what)| format!("{case} {what}"))
        .collect();
    assert!(wrong.is_empty(), "golden mismatches: {}", wrong.join(", "));
}

/// The results do not depend on the thread count, nor on where the options stand.
#[test]
fn threads_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write_inputs(dir.path());
    let file = |threads: &str| {
        let out = program()
            .args(["--n-threads", threads, "workbench", "wb_command"])
            .args(["-disable-provenance", "-metric-mask", "names.func.gii"])
            .args(["mask.shape.gii", "threads.func.gii"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(out.status.success());
        std::fs::read(dir.path().join("threads.func.gii")).unwrap()
    };
    let one = file("1");
    for threads in ["2", "3", "8"] {
        assert_eq!(file(threads), one, "{threads} threads");
    }
}

/// An output says what made it: the command line, larmorx and Workbench's version, the folder, and
/// what made its inputs.
#[test]
fn provenance() {
    let dir = tempfile::tempdir().unwrap();
    write_inputs(dir.path());
    let call = |input: &str, output: &str| {
        let out = program()
            .args(["workbench", "wb_command", "-metric-mask", input])
            .args(["mask.shape.gii", output])
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(out.status.success());
        std::fs::read_to_string(dir.path().join(output)).unwrap()
    };
    let first = call("metric.func.gii", "a b.func.gii");
    let line = "wb_command -metric-mask metric.func.gii mask.shape.gii 'a b.func.gii'";
    assert!(first.contains(&format!("<Value><![CDATA[{line}]]></Value>")));
    assert!(first.contains("a port of Connectome Workbench's wb_command\n"));
    assert!(first.contains("\nVersion: 2.2.1\n"));
    assert!(first.contains("<Name><![CDATA[WorkingDirectory]]></Name>"));
    assert!(!first.contains("ParentProvenance"));
    let second = call("a b.func.gii", "c.func.gii");
    let parent = format!("<Value><![CDATA[a b.func.gii:\n{line}\n\n]]></Value>");
    assert!(second.contains(&parent), "{second}");
}
