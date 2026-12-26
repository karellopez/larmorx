// SPDX-License-Identifier: Apache-2.0
//! How ITK 5.4.5 (and so every ANTs program) writes a NIfTI-1 file.
//!
//! ITK's `NiftiImageIO::WriteImageInformation` fills a `nifti_image` from the image's size,
//! spacing, origin and direction, and nifti_clib turns it into a header
//! (`nifti_convert_nim2nhdr`). The direction becomes a qform through
//! `nifti_make_orthog_mat44` and `nifti_mat44_to_quatern`, both computed in single precision
//! with nifti_clib's polar decomposition; the sform is the same matrix with each column
//! scaled by the spacing, in float. Both codes are `NIFTI_XFORM_SCANNER_ANAT`, the units are
//! millimetres and seconds, and `descrip` and `aux_file` come from the image's metadata
//! dictionary (the values read from the input file, when the written image is the one that
//! was read). Ported from ITK v5.4.5 (Apache-2.0) and its bundled nifti_clib (public
//! domain); see `PROVENANCE.md`. Every float step is kept in float, so the header matches
//! ITK's bit for bit.

use std::path::Path;

use larmorx_core::element::{DataType, Element};
use larmorx_core::ndarray::{ArrayViewD, IxDyn, ShapeBuilder};

use super::super::header::{NiftiHeader, NiftiVersion};
use super::super::{Error, WriteOptions};
use super::ItkGeometry;
use crate::itk_image::{Dictionary, Value};

/// The header fields ITK's NIfTI writer takes from an image's metadata dictionary.
///
/// ITK's reader stores the input's `descrip` (as `ITK_FileNotes`) and `aux_file` in the
/// dictionary of the image it returns. An ANTs program that writes that same image object
/// (after changing its voxels in place) writes them back; images made by filters start with
/// an empty dictionary. ITK's writers of other formats put the whole dictionary into their
/// headers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItkMeta {
    /// `descrip` without its terminating NUL (at most 79 bytes).
    pub descrip: Vec<u8>,
    /// `aux_file` without its terminating NUL (at most 23 bytes).
    pub aux_file: Vec<u8>,
    /// The whole dictionary (the two above included, as `ITK_FileNotes` and `aux_file`).
    pub dictionary: Dictionary,
}

impl ItkMeta {
    /// The dictionary ITK's reader builds from a header: nifti_clib keeps the first 79 bytes
    /// of `descrip` and 23 of `aux_file`, and ITK copies them up to the first NUL.
    pub fn from_header(h: &NiftiHeader) -> Self {
        Self::from_dictionary(super::dictionary::of_header(h))
    }

    /// The dictionary of an image read from any format: `descrip` is its `ITK_FileNotes`,
    /// `aux_file` its own entry.
    pub fn from_dictionary(dictionary: Dictionary) -> Self {
        let text = |key: &str, max: usize| {
            let t = dictionary.get_text(key).unwrap_or(&[]);
            t[..t.len().min(max)].to_vec()
        };
        ItkMeta {
            descrip: text("ITK_FileNotes", 79),
            aux_file: text("aux_file", 23),
            dictionary,
        }
    }
}

impl ItkMeta {
    /// With `ITK_original_spacing` and `ITK_original_direction` as the image IO holds them
    /// (`raw`: before a negative spacing is made positive), which ITK's `ImageFileReader` adds to
    /// the dictionary in the dimensions of the image it makes.
    pub(crate) fn with_original(mut self, raw: &ItkGeometry) -> Self {
        self.dictionary
            .set("ITK_original_spacing", Value::Doubles(raw.spacing.clone()));
        self.dictionary.set(
            "ITK_original_direction",
            Value::Matrix(raw.direction.clone()),
        );
        self
    }
}

/// ITK cannot write the image.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ItkWriteError {
    #[error("Dimension({axis}) = {size} is greater than maximum possible dimension 32767")]
    TooLarge { axis: usize, size: usize },
    #[error("ITK images have 1 to 7 dimensions, not {0}")]
    BadNdim(usize),
    #[error(
        "Can not store a vector image of more than 4 dimensions in a Nifti file. Dimension={0}"
    )]
    VectorDimensions(usize),
    #[error("{0}: not a NIfTI file name (ITK's NIfTI writer needs .nii, .nii.gz, .hdr or .img)")]
    BadFileName(String),
    /// `ImageFileWriter` throws for an image with an axis of no voxel: its largest possible
    /// region does not contain the region to write (`itkImageFileWriter.hxx:245`; the ANTs
    /// programs do not catch it and abort). Found by differential random testing
    /// (2026-10-25): ResampleImageBySpacing to a spacing larger than the image.
    #[error(
        "ImageFileWriter: Largest possible region does not fully contain requested paste IO region: an image of size {0:?} (ITK throws)"
    )]
    EmptyImage(Vec<usize>),
}

// ------------------------------------------------------------------------------------------------
// nifti_clib's single-precision matrix helpers (nifti1_io.c)

pub(super) type M33 = [[f32; 3]; 3];

pub(super) fn mat33_determ(r: &M33) -> f32 {
    let [[r11, r12, r13], [r21, r22, r23], [r31, r32, r33]] = r.map(|row| row.map(f64::from));
    (r11 * r22 * r33 - r11 * r32 * r23 - r21 * r12 * r33 + r21 * r32 * r13 + r31 * r12 * r23
        - r31 * r22 * r13) as f32
}

fn mat33_inverse(r: &M33) -> M33 {
    let [[r11, r12, r13], [r21, r22, r23], [r31, r32, r33]] = r.map(|row| row.map(f64::from));
    let mut deti =
        r11 * r22 * r33 - r11 * r32 * r23 - r21 * r12 * r33 + r21 * r32 * r13 + r31 * r12 * r23
            - r31 * r22 * r13;
    if deti != 0.0 {
        deti = 1.0 / deti;
    }
    [
        [
            (deti * (r22 * r33 - r32 * r23)) as f32,
            (deti * (-r12 * r33 + r32 * r13)) as f32,
            (deti * (r12 * r23 - r22 * r13)) as f32,
        ],
        [
            (deti * (-r21 * r33 + r31 * r23)) as f32,
            (deti * (r11 * r33 - r31 * r13)) as f32,
            (deti * (-r11 * r23 + r21 * r13)) as f32,
        ],
        [
            (deti * (r21 * r32 - r31 * r22)) as f32,
            (deti * (-r11 * r32 + r31 * r12)) as f32,
            (deti * (r11 * r22 - r21 * r12)) as f32,
        ],
    ]
}

/// Max row norm; `fabs` promotes to double, the sum is rounded to float.
fn mat33_rownorm(a: &M33) -> f32 {
    let row = |i: usize| {
        (f64::from(a[i][0]).abs() + f64::from(a[i][1]).abs() + f64::from(a[i][2]).abs()) as f32
    };
    let (mut r1, r2, r3) = (row(0), row(1), row(2));
    if r1 < r2 {
        r1 = r2;
    }
    if r1 < r3 {
        r1 = r3;
    }
    r1
}

fn mat33_colnorm(a: &M33) -> f32 {
    let col = |j: usize| {
        (f64::from(a[0][j]).abs() + f64::from(a[1][j]).abs() + f64::from(a[2][j]).abs()) as f32
    };
    let (mut r1, r2, r3) = (col(0), col(1), col(2));
    if r1 < r2 {
        r1 = r2;
    }
    if r1 < r3 {
        r1 = r3;
    }
    r1
}

/// nifti_clib's polar decomposition (Higham 1986): the orthogonal matrix closest to `a`.
fn mat33_polar(a: &M33) -> M33 {
    let mut x = *a;
    let mut dif = 1.0f32;
    let mut k = 0;
    let mut gam = mat33_determ(&x);
    while gam == 0.0 {
        gam = (0.00001 * (0.001 + f64::from(mat33_rownorm(&x)))) as f32;
        x[0][0] += gam;
        x[1][1] += gam;
        x[2][2] += gam;
        gam = mat33_determ(&x);
    }
    loop {
        let y = mat33_inverse(&x);
        let gmi;
        if f64::from(dif) > 0.3 {
            let alp = f64::from(mat33_rownorm(&x) * mat33_colnorm(&x)).sqrt() as f32;
            let bet = f64::from(mat33_rownorm(&y) * mat33_colnorm(&y)).sqrt() as f32;
            gam = f64::from(bet / alp).sqrt() as f32;
            gmi = (1.0 / f64::from(gam)) as f32;
        } else {
            gam = 1.0;
            gmi = 1.0;
        }
        let z: M33 = std::array::from_fn(|i| {
            std::array::from_fn(|j| (0.5 * f64::from(gam * x[i][j] + gmi * y[j][i])) as f32)
        });
        let mut sum = 0.0f64;
        for i in 0..3 {
            for j in 0..3 {
                sum += f64::from(z[i][j] - x[i][j]).abs();
            }
        }
        dif = sum as f32;
        k += 1;
        if k > 100 || f64::from(dif) < 3.0e-6 {
            return z;
        }
        x = z;
    }
}

/// `nifti_make_orthog_mat44`: rows normalised in float (a zero third row becomes the cross
/// product of the first two), then orthogonalised. The translation is zero.
fn make_orthog(rows: [[f32; 3]; 3]) -> M33 {
    let mut q = rows;
    for (i, default) in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].iter().enumerate() {
        let val = f64::from(q[i][0] * q[i][0] + q[i][1] * q[i][1] + q[i][2] * q[i][2]);
        if val > 0.0 {
            let s = (1.0 / val.sqrt()) as f32;
            q[i] = q[i].map(|v| v * s);
        } else {
            q[i] = *default;
        }
    }
    let val = f64::from(q[2][0] * q[2][0] + q[2][1] * q[2][1] + q[2][2] * q[2][2]);
    if val > 0.0 {
        let s = (1.0 / val.sqrt()) as f32;
        q[2] = q[2].map(|v| v * s);
    } else {
        q[2] = [
            q[0][1] * q[1][2] - q[0][2] * q[1][1],
            q[0][2] * q[1][0] - q[0][0] * q[1][2],
            q[0][0] * q[1][1] - q[0][1] * q[1][0],
        ];
    }
    mat33_polar(&q)
}

/// `nifti_mat44_to_quatern` for the rotation part `r` (single precision in and out; the
/// arithmetic in between is double, where nifti_clib mixes in `long double` constants whose
/// effect does not survive the final rounding to float).
fn mat33_to_quatern(r: &M33) -> ([f32; 3], f32) {
    let [
        [mut r11, mut r12, mut r13],
        [mut r21, mut r22, mut r23],
        [mut r31, mut r32, mut r33],
    ] = r.map(|row| row.map(f64::from));
    let mut xd = (r11 * r11 + r21 * r21 + r31 * r31).sqrt();
    let mut yd = (r12 * r12 + r22 * r22 + r32 * r32).sqrt();
    let mut zd = (r13 * r13 + r23 * r23 + r33 * r33).sqrt();
    if xd == 0.0 {
        r11 = 1.0;
        r21 = 0.0;
        r31 = 0.0;
        xd = 1.0;
    }
    if yd == 0.0 {
        r22 = 1.0;
        r12 = 0.0;
        r32 = 0.0;
        yd = 1.0;
    }
    if zd == 0.0 {
        r33 = 1.0;
        r13 = 0.0;
        r23 = 0.0;
        zd = 1.0;
    }
    r11 /= xd;
    r21 /= xd;
    r31 /= xd;
    r12 /= yd;
    r22 /= yd;
    r32 /= yd;
    r13 /= zd;
    r23 /= zd;
    r33 /= zd;
    let q: M33 = [
        [r11 as f32, r12 as f32, r13 as f32],
        [r21 as f32, r22 as f32, r23 as f32],
        [r31 as f32, r32 as f32, r33 as f32],
    ];
    let p = mat33_polar(&q).map(|row| row.map(f64::from));
    let [
        [r11, r12, mut r13],
        [r21, r22, mut r23],
        [r31, r32, mut r33],
    ] = p;
    let det =
        r11 * r22 * r33 - r11 * r32 * r23 - r21 * r12 * r33 + r21 * r32 * r13 + r31 * r12 * r23
            - r31 * r22 * r13;
    let qfac = if det > 0.0 {
        1.0
    } else {
        r13 = -r13;
        r23 = -r23;
        r33 = -r33;
        -1.0
    };
    let mut a = r11 + r22 + r33 + 1.0;
    let (b, c, d);
    if a > 0.5 {
        a = 0.5 * a.sqrt();
        b = 0.25 * (r32 - r23) / a;
        c = 0.25 * (r13 - r31) / a;
        d = 0.25 * (r21 - r12) / a;
    } else {
        let xd = 1.0 + r11 - (r22 + r33);
        let yd = 1.0 + r22 - (r11 + r33);
        let zd = 1.0 + r33 - (r11 + r22);
        let (mut bb, mut cc, mut dd);
        if xd > 1.0 {
            bb = 0.5 * xd.sqrt();
            cc = 0.25 * (r12 + r21) / bb;
            dd = 0.25 * (r13 + r31) / bb;
            a = 0.25 * (r32 - r23) / bb;
        } else if yd > 1.0 {
            cc = 0.5 * yd.sqrt();
            bb = 0.25 * (r12 + r21) / cc;
            dd = 0.25 * (r23 + r32) / cc;
            a = 0.25 * (r13 - r31) / cc;
        } else {
            dd = 0.5 * zd.sqrt();
            bb = 0.25 * (r13 + r31) / dd;
            cc = 0.25 * (r23 + r32) / dd;
            a = 0.25 * (r21 - r12) / dd;
        }
        if a < 0.0 {
            bb = -bb;
            cc = -cc;
            dd = -dd;
        }
        (b, c, d) = (bb, cc, dd);
    }
    ([b as f32, c as f32, d as f32], qfac)
}

// ------------------------------------------------------------------------------------------------
// The header

/// The NIfTI-1 header ITK 5.4.5 writes for a scalar image with `geometry`, pixels of
/// `data_type` and dictionary `meta` (`WriteImageInformation`,
/// `SetNIfTIOrientationFromImageIO`, `nifti_convert_nim2nhdr`).
///
/// The magic string and `vox_offset` are set when the file is written (see
/// [`write_itk_image`]).
pub fn itk_header(
    geometry: &ItkGeometry,
    data_type: DataType,
    meta: &ItkMeta,
) -> Result<NiftiHeader, ItkWriteError> {
    header_and_matrix(geometry, data_type, meta).map(|(h, _, _)| h)
}

/// [`itk_header`] with the qform's rotation and offsets as nifti_clib holds them.
fn header_and_matrix(
    geometry: &ItkGeometry,
    data_type: DataType,
    meta: &ItkMeta,
) -> Result<(NiftiHeader, M33, [f32; 3]), ItkWriteError> {
    let n = geometry.ndim;
    if !(1..=7).contains(&n) {
        return Err(ItkWriteError::BadNdim(n));
    }
    if geometry.size.contains(&0) {
        return Err(ItkWriteError::EmptyImage(geometry.size.clone()));
    }
    for (axis, &size) in geometry.size.iter().enumerate() {
        if size > i16::MAX as usize {
            return Err(ItkWriteError::TooLarge { axis, size });
        }
    }
    let mut h =
        NiftiHeader::new(NiftiVersion::V1, &geometry.size, data_type).expect("sizes checked above");
    // nifti_clib starts from `nifti_simple_init_nim`: dim 1, pixdim 1 for the first three
    // axes and 0 beyond; ITK then sets the image's axes.
    h.dim = [n as i64, 1, 1, 1, 1, 1, 1, 1];
    h.pixdim = [0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    for i in 0..n {
        h.dim[i + 1] = geometry.size[i] as i64;
        h.pixdim[i + 1] = f64::from((geometry.spacing[i] as f32).abs());
    }
    h.analyze = Default::default();
    h.analyze.regular = b'r';
    h.scl_slope = 1.0;
    h.scl_inter = 0.0;
    h.xyzt_units = 2 | 8; // NIFTI_UNITS_MM | NIFTI_UNITS_SEC
    let written = written_origin(geometry);
    h.toffset = if n >= 4 {
        f64::from(written[3] as f32)
    } else {
        0.0
    };

    // The direction: each axis as a row, LPS → RAS (x and y negated), orthogonalised; the
    // matrix is transposed so the axes become columns.
    let dir = |axis: usize, i: usize| -> f32 {
        if axis < n && i < n {
            geometry.direction[i][axis] as f32
        } else {
            0.0
        }
    };
    // (ITK's vectors start as +0 and only the image's own axes are negated into them: the
    // second element of a 1D image's axis stays +0.)
    let mut dirx = [-dir(0, 0), if n > 1 { -dir(0, 1) } else { 0.0 }, -dir(0, 2)];
    if n < 3 {
        dirx[2] = 0.0;
    }
    let mut diry = [0.0f32; 3];
    if n > 1 {
        diry = [-dir(1, 0), -dir(1, 1), -dir(1, 2)];
        if n < 3 {
            diry[2] = 0.0;
        }
    }
    let dirz;
    if n > 2 {
        dirz = [-dir(2, 0), -dir(2, 1), dir(2, 2)];
        dirx[2] = -dirx[2];
        diry[2] = -diry[2];
    } else {
        dirz = [0.0, 0.0, 1.0];
    }
    let rows = make_orthog([dirx, diry, dirz]);
    if !orthogonal_in_float(geometry) {
        crate::itk_output::warning(
            "Modules/IO/NIFTI/src/itkNiftiImageIO.cxx",
            2314,
            "NiftiImageIO",
            "Non-orthogonal direction matrix coerced to orthogonal",
        );
    }
    let m: M33 = std::array::from_fn(|i| std::array::from_fn(|j| rows[j][i]));
    let origin = |i: usize| written.get(i).copied().unwrap_or(0.0);
    let offset = [
        -origin(0) as f32,
        if n > 1 { -origin(1) as f32 } else { 0.0 },
        if n > 2 { origin(2) as f32 } else { 0.0 },
    ];

    let ([b, c, d], qfac) = mat33_to_quatern(&m);
    h.qform_code = 1;
    h.sform_code = 1;
    h.quatern_b = f64::from(b);
    h.quatern_c = f64::from(c);
    h.quatern_d = f64::from(d);
    h.qoffset_x = f64::from(offset[0]);
    h.qoffset_y = f64::from(offset[1]);
    h.qoffset_z = f64::from(offset[2]);
    h.pixdim[0] = if qfac >= 0.0 { 1.0 } else { -1.0 };
    let limit = n.min(3);
    let srow = |i: usize| -> [f64; 4] {
        let mut row = [0.0; 4];
        for (j, v) in row.iter_mut().take(3).enumerate() {
            let s = if i < limit && j < limit {
                geometry.spacing[j] as f32 * m[i][j]
            } else {
                m[i][j]
            };
            *v = f64::from(s);
        }
        row[3] = f64::from(offset[i]);
        row
    };
    h.srow_x = srow(0);
    h.srow_y = srow(1);
    h.srow_z = srow(2);

    h.descrip = [0; 80];
    let k = meta.descrip.len().min(79);
    h.descrip[..k].copy_from_slice(&meta.descrip[..k]);
    h.aux_file = [0; 24];
    let k = meta.aux_file.len().min(23);
    h.aux_file[..k].copy_from_slice(&meta.aux_file[..k]);
    Ok((h, m, offset))
}

/// Whether `SetNIfTIOrientationFromImageIO` finds the direction orthogonal: the direction (its
/// `n × n` block, `n` the image's dimensions) as a `vnl_matrix<float>` times its transpose,
/// summed in float, within 1e-4 of the identity (`is_identity(1.0e-4)`); otherwise ITK warns
/// that it coerced it (found by differential random testing, 2026-10-25: a 2D image read from
/// an oblique file has the top-left 2 × 2 block of a rotation).
fn orthogonal_in_float(geometry: &ItkGeometry) -> bool {
    let n = geometry.ndim;
    let m = |r: usize, c: usize| geometry.direction[r][c] as f32;
    for i in 0..n {
        for j in 0..n {
            let mut sum = 0.0f32;
            for k in 0..n {
                sum += m(i, k) * m(j, k);
            }
            let dev = if i == j { (sum - 1.0).abs() } else { sum.abs() };
            if f64::from(dev) > 1.0e-4 {
                return false;
            }
        }
    }
    true
}

/// The origin `ImageFileWriter` gives the image IO: the physical point of the largest
/// region's first index (`TransformIndexToPhysicalPoint(startIndex)`, index 0 here), that is
/// `origin[i] + Σ_j M[i][j]·0` in that order with `M = Direction · diag(spacing)` (vnl's
/// product, zeros included). Only the sign of a zero changes: a `−0.0` component becomes
/// `+0.0` unless every `M[i][j]` is negative or `−0.0` (found by differential random testing,
/// 2026-10-25: an origin of RAS x = 0 with other components non-zero, which `SetOrigin` keeps
/// as `−0.0`, was written with the other sign).
pub(crate) fn written_origin(geometry: &ItkGeometry) -> Vec<f64> {
    let n = geometry.ndim;
    (0..geometry.origin.len())
        .map(|i| {
            let mut point = geometry.origin[i];
            if i >= n {
                return point;
            }
            for j in 0..n {
                let scale = |k: usize| if k == j { geometry.spacing[j] } else { 0.0 };
                let mut m = geometry.direction[i][0] * scale(0);
                for k in 1..n {
                    m += geometry.direction[i][k] * scale(k);
                }
                point += m * 0.0;
            }
            point
        })
        .collect()
}

/// Whether ITK's NIfTI writer accepts `path` (`nifti_find_file_extension`: `.nii`, `.nii.gz`,
/// `.hdr`, `.img`, `.hdr.gz`, `.img.gz`, and `.nia`, the text header).
pub fn is_itk_nifti_name(path: &Path) -> bool {
    super::super::paths::NiftiPaths::from_path(path).is_some() || is_text_name(path)
}

/// `.nia`.
fn is_text_name(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "nia" || e == "NIA") && path.file_stem().is_some()
}

/// Writes `data`, in the order of the file, after a text header ([`super::text`]).
fn write_text<T: Element>(
    path: &Path,
    parts: &(NiftiHeader, M33, [f32; 3]),
    data: &[T],
) -> Result<(), Error> {
    use std::io::Write;
    let (h, m, offset) = parts;
    let head = super::text::header(&path.to_string_lossy(), h, m, *offset);
    let run = || -> std::io::Result<()> {
        let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
        f.write_all(&head)?;
        // The "no extensions" bytes, which nifti_clib's own reader does not expect.
        f.write_all(&[0; 4])?;
        f.write_all(bytemuck::cast_slice(data))?;
        f.flush()
    };
    run().map_err(|e| super::super::format_err(path, e.to_string()))
}

impl ItkGeometry {
    /// The origin an image IO is given to write ([`written_origin`]).
    pub(crate) fn written_origin(&self) -> Vec<f64> {
        written_origin(self)
    }
}

/// `is_nifti_file(path) >= 0` (`NiftiImageIO::CanReadFile`): a name nifti_clib knows, a header
/// file of at least 348 bytes, and in it a NIfTI-1 magic or Analyze's `sizeof_hdr`.
pub fn is_itk_nifti_file(path: &Path) -> bool {
    let Some(paths) = super::super::paths::NiftiPaths::from_path(path) else {
        return false;
    };
    let Ok(head) = crate::itk_image::gz_head(paths.header_path(), 348) else {
        return false;
    };
    if head.len() < 348 {
        return false;
    }
    let magic: [u8; 4] = head[344..348].try_into().expect("four bytes");
    super::is_nifti(&magic) || matches!(head[..4], [92, 1, 0, 0] | [0, 0, 1, 92])
}

/// Writes `data` (Fortran order) as ITK 5.4.5 writes an image with `geometry` and `meta`.
pub fn write_itk_image<T: Element>(
    path: impl AsRef<Path>,
    geometry: &ItkGeometry,
    meta: &ItkMeta,
    data: &[T],
    options: &WriteOptions,
) -> Result<(), Error> {
    let path = path.as_ref();
    if !is_itk_nifti_name(path) {
        return Err(Error::InvalidArgument(
            ItkWriteError::BadFileName(path.display().to_string()).to_string(),
        ));
    }
    let parts = header_and_matrix(geometry, T::DATA_TYPE, meta)
        .map_err(|e| super::super::format_err(path, e.to_string()))?;
    if is_text_name(path) {
        return write_text(path, &parts, data);
    }
    let header = parts.0;
    let view = ArrayViewD::from_shape(IxDyn(&geometry.size).f(), data)
        .map_err(|e| Error::InvalidArgument(format!("{}: {e}", path.display())))?;
    super::super::write_with_extender(path, &header, view, options)
}

/// The NIfTI-1 header ITK 5.4.5 writes for an image of vectors with `components` values per
/// voxel (`itk::Image<itk::Vector<T, N>, D>`, a displacement field): the scalar header of
/// [`itk_header`], with five dimensions, `dim[4] = 1`, the components as `dim[5]` and the intent
/// `NIFTI_INTENT_VECTOR` (`NiftiImageIO::WriteImageInformation`: vector components are the
/// slowest axis in NIfTI). Images of more than four dimensions are refused, as ITK refuses them.
pub fn itk_vector_header(
    geometry: &ItkGeometry,
    components: usize,
    data_type: DataType,
    meta: &ItkMeta,
) -> Result<NiftiHeader, ItkWriteError> {
    let n = geometry.ndim;
    if n > 4 {
        return Err(ItkWriteError::VectorDimensions(n));
    }
    let mut h = itk_header(geometry, data_type, meta)?;
    h.dim[0] = 5;
    for d in n + 1..=4 {
        h.dim[d] = 1;
    }
    h.dim[5] = components as i64;
    h.intent_code = INTENT_VECTOR;
    Ok(h)
}

const INTENT_VECTOR: i32 = 1007;

const INTENT_SYMMATRIX: i32 = 1005;
const INTENT_DISPVECT: i32 = 1006;
const RGB24: i16 = 128;

/// What the components of a multi-component image are, for ITK's NIfTI writer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItkComponents {
    /// A vector (`itk::Vector`): intent `NIFTI_INTENT_VECTOR`.
    Vector,
    /// The channels of an `itk::VectorImage`: as a vector in NIfTI, told apart by other formats.
    Channels,
    /// A symmetric matrix held as its upper triangle row by row (`DiffusionTensor3D`,
    /// `SymmetricSecondRankTensor`): intent `NIFTI_INTENT_SYMMATRIX`, stored as the lower
    /// triangle row by row, as NIfTI defines it (ITK's `UpperToLowerOrder`).
    SymmetricMatrix,
    /// The same for `SymmetricSecondRankTensor`, which other formats tell apart.
    SecondRankTensor,
    /// A vector image read with the intent `NIFTI_INTENT_DISPVECT` and written again with the
    /// dictionary it was read with: the intent is kept, and the vectors, which the reader turned
    /// from RAS+ to LPS+, are turned back: x and y, or as ITK turns them (ITK-168), which in two and
    /// four dimensions is the first two thirds of all values.
    Displacement { as_itk: bool },
    /// Red, green and blue in unsigned bytes (`RGBPixel<unsigned char>`): `NIFTI_TYPE_RGB24`.
    Rgb,
}

impl ItkComponents {
    /// Whether the components are a symmetric matrix's upper triangle.
    pub fn is_symmetric(self) -> bool {
        matches!(self, Self::SymmetricMatrix | Self::SecondRankTensor)
    }
}

/// ITK's `UpperToLowerOrder(dim)` for `components = dim·(dim + 1)/2`: the position in the
/// upper triangle (row by row) of each element of the lower triangle (row by row). `None` when
/// no symmetric matrix has that many elements.
pub fn upper_to_lower_order(components: usize) -> Option<Vec<usize>> {
    let dim = (1..=components).find(|d| d * (d + 1) / 2 >= components)?;
    if dim * (dim + 1) / 2 != components {
        return None;
    }
    // Element (row, column), column >= row, of the upper triangle: the rows before it first.
    let upper =
        |row: usize, column: usize| row * dim - row * row.saturating_sub(1) / 2 + column - row;
    Some(
        (0..dim)
            .flat_map(|i| (0..=i).map(move |j| upper(j, i)))
            .collect(),
    )
}

/// Writes an image of several components per voxel as ITK 5.4.5 writes it. `data` holds the
/// components one after the other (the first component of every voxel, then the second), as the
/// file does; a symmetric matrix's in ITK's order, its upper triangle row by row. An image of
/// one component is written as a scalar image, as ITK writes a `VectorImage` of length 1.
#[allow(clippy::too_many_arguments)]
pub fn write_itk_components<T: Element>(
    path: impl AsRef<Path>,
    geometry: &ItkGeometry,
    components: usize,
    kind: ItkComponents,
    meta: &ItkMeta,
    data: &[T],
    options: &WriteOptions,
) -> Result<(), Error> {
    let path = path.as_ref();
    if components == 1 {
        return write_itk_image(path, geometry, meta, data, options);
    }
    if !is_itk_nifti_name(path) {
        return Err(Error::InvalidArgument(
            ItkWriteError::BadFileName(path.display().to_string()).to_string(),
        ));
    }
    let mut header = itk_vector_header(geometry, components, T::DATA_TYPE, meta)
        .map_err(|e| super::super::format_err(path, e.to_string()))?;
    let voxels: usize = geometry.size.iter().product();
    if data.len() != voxels * components {
        return Err(Error::InvalidArgument(format!(
            "{}: {} values for {voxels} voxels of {components} components",
            path.display(),
            data.len()
        )));
    }
    let shape: Vec<usize> = (1..=5).map(|d| header.dim[d] as usize).collect();
    let text = is_text_name(path)
        .then(|| header_and_matrix(geometry, T::DATA_TYPE, meta))
        .transpose()
        .map_err(|e| super::super::format_err(path, e.to_string()))?
        .map(|(_, m, offset)| (m, offset));
    let invalid = |e: larmorx_core::ndarray::ShapeError| {
        Error::InvalidArgument(format!("{}: {e}", path.display()))
    };
    if kind == ItkComponents::Rgb {
        if T::DATA_TYPE != DataType::U8 || components != 3 {
            return Err(Error::InvalidArgument(format!(
                "{}: colours are three unsigned bytes per voxel",
                path.display()
            )));
        }
        let (mut header, m, offset) = header_and_matrix(geometry, T::DATA_TYPE, meta)
            .map_err(|e| super::super::format_err(path, e.to_string()))?;
        (header.datatype, header.bitpix) = (RGB24, 24);
        let interleaved: Vec<T> = (0..data.len())
            .map(|k| data[k / 3 + (k % 3) * voxels])
            .collect();
        if text.is_some() {
            return write_text(path, &(header, m, offset), &interleaved);
        }
        return super::super::write_raw(path, &header, bytemuck::cast_slice(&interleaved), options);
    }
    let mut turned = Vec::new();
    let data = if let ItkComponents::Displacement { as_itk } = kind {
        header.intent_code = INTENT_DISPVECT;
        turned.extend_from_slice(data);
        // `ConvertRASToFromLPS_XYZTC`: the first two thirds of the values, whatever the number of
        // components.
        let end = if as_itk {
            data.len() / 3 * 2
        } else {
            data.len() / components * 2
        };
        let values = &mut turned[..end];
        match T::DATA_TYPE {
            DataType::F32 => {
                for v in bytemuck::cast_slice_mut::<T, f32>(values) {
                    *v *= -1.0;
                }
            }
            DataType::F64 => {
                for v in bytemuck::cast_slice_mut::<T, f64>(values) {
                    *v *= -1.0;
                }
            }
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "{}: a displacement field holds floats or doubles",
                    path.display()
                )));
            }
        }
        &turned
    } else {
        data
    };
    if kind.is_symmetric() {
        header.intent_code = INTENT_SYMMATRIX;
        let order = upper_to_lower_order(components).ok_or_else(|| {
            Error::InvalidArgument(format!(
                "{}: no symmetric matrix has {components} elements",
                path.display()
            ))
        })?;
        let mut stored = Vec::with_capacity(data.len());
        for c in order {
            stored.extend_from_slice(&data[c * voxels..(c + 1) * voxels]);
        }
        if let Some((m, offset)) = text {
            return write_text(path, &(header, m, offset), &stored);
        }
        let view = ArrayViewD::from_shape(IxDyn(&shape).f(), &stored).map_err(invalid)?;
        return super::super::write_with_extender(path, &header, view, options);
    }
    if let Some((m, offset)) = text {
        return write_text(path, &(header, m, offset), data);
    }
    let view = ArrayViewD::from_shape(IxDyn(&shape).f(), data).map_err(invalid)?;
    super::super::write_with_extender(path, &header, view, options)
}

/// Writes an image of vectors as ITK 5.4.5 writes it ([`itk_vector_header`]). `data` holds the
/// vectors interleaved, as ITK's buffer does (the components of the first voxel, then of the
/// next, voxels in Fortran order); the file stores them component by component.
pub fn write_itk_vector_image<T: Element>(
    path: impl AsRef<Path>,
    geometry: &ItkGeometry,
    components: usize,
    meta: &ItkMeta,
    data: &[T],
    options: &WriteOptions,
) -> Result<(), Error> {
    let path = path.as_ref();
    if !is_itk_nifti_name(path) {
        return Err(Error::InvalidArgument(
            ItkWriteError::BadFileName(path.display().to_string()).to_string(),
        ));
    }
    let header = itk_vector_header(geometry, components, T::DATA_TYPE, meta)
        .map_err(|e| super::super::format_err(path, e.to_string()))?;
    let voxels: usize = geometry.size.iter().product();
    if data.len() != voxels * components {
        return Err(Error::InvalidArgument(format!(
            "{}: {} values for {voxels} voxels of {components} components",
            path.display(),
            data.len()
        )));
    }
    let mut planar = Vec::with_capacity(data.len());
    for c in 0..components {
        planar.extend((0..voxels).map(|v| data[v * components + c]));
    }
    let shape: Vec<usize> = (1..=5).map(|d| header.dim[d] as usize).collect();
    let view = ArrayViewD::from_shape(IxDyn(&shape).f(), &planar)
        .map_err(|e| Error::InvalidArgument(format!("{}: {e}", path.display())))?;
    super::super::write_with_extender(path, &header, view, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nifti::itk::{GeometrySource, itk_geometry};

    /// ITK warns when it writes a direction that is not orthogonal in float (a 2D image read
    /// from an oblique file keeps the top-left block of a rotation).
    #[test]
    fn a_non_orthogonal_direction_is_warned_about() {
        let _ = crate::itk_output::take();
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let g = geometry(identity, [1.0; 3], [0.0; 3]);
        itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
        assert!(crate::itk_output::take().is_empty());
        let (c, s) = (0.8, 0.6);
        let mut g = geometry(
            [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
            [1.0; 3],
            [0.0; 3],
        );
        g.ndim = 2;
        g.size.truncate(2);
        g.spacing.truncate(2);
        g.origin.truncate(2);
        g.direction = vec![vec![c, -s * 0.5], vec![s, c]];
        itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
        let w = crate::itk_output::take();
        assert_eq!(w.len(), 1);
        assert!(w[0].contains("Non-orthogonal direction matrix coerced to orthogonal"));
    }

    /// A 1D image (ImageMath's `ExtractSlice` of a 2D one): the directions of the axes it does
    /// not have are +0 off the diagonal, never −0 (random testing, 2026-12-23).
    #[test]
    fn a_1d_image_has_no_negative_zero_in_its_directions() {
        for d in [1.0, -1.0] {
            let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            let mut g = geometry(identity, [2.0; 3], [0.0; 3]);
            g.ndim = 1;
            g.size.truncate(1);
            g.spacing.truncate(1);
            g.origin.truncate(1);
            g.direction = vec![vec![d]];
            let h = itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
            assert_eq!(h.srow_x[0], -2.0 * d);
            assert_eq!(h.srow_y[0].to_bits(), 0, "{d}: {:?}", h.srow_y);
        }
    }

    #[test]
    fn the_lower_triangle_of_a_symmetric_matrix() {
        // ITK stores a b c / b d e / c e f as a b c d e f, NIfTI as a b d c e f.
        assert_eq!(upper_to_lower_order(6), Some(vec![0, 1, 3, 2, 4, 5]));
        assert_eq!(upper_to_lower_order(3), Some(vec![0, 1, 2]));
        assert_eq!(upper_to_lower_order(5), None);
    }

    /// ITK's header file of a pair is 352 bytes long: nifti_clib writes the empty extender after
    /// the header, which nibabel does not.
    #[test]
    fn a_pair_has_an_extender() {
        let dir = tempfile::tempdir().unwrap();
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let g = geometry(identity, [1.0; 3], [0.0; 3]);
        let n: usize = g.size.iter().product();
        let data = vec![1.0f32; n];
        for name in ["x.hdr", "y.img"] {
            let path = dir.path().join(name);
            write_itk_image(
                &path,
                &g,
                &ItkMeta::default(),
                &data,
                &WriteOptions::default(),
            )
            .unwrap();
            let header = std::fs::read(path.with_extension("hdr")).unwrap();
            assert_eq!((header.len(), &header[348..]), (352, &[0u8; 4][..]));
            assert_eq!(
                std::fs::read(path.with_extension("img")).unwrap().len(),
                4 * n
            );
        }
    }

    #[test]
    fn an_empty_image_is_refused() {
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut g = geometry(identity, [1.0; 3], [0.0; 3]);
        g.size = vec![0, 0, 0];
        let e = itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap_err();
        assert!(e.to_string().contains("Largest possible region"), "{e}");
    }

    /// The sign of a zero origin component, as ImageFileWriter passes it on (its
    /// `TransformIndexToPhysicalPoint` of index 0): `−0.0` becomes `+0.0` with the identity
    /// direction, and stays `−0.0` when the axis's row of `Direction · diag(spacing)` is all
    /// negative or `−0.0`.
    #[test]
    fn a_negative_zero_origin_is_written_as_itk_writes_it() {
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let g = geometry(identity, [1.0; 3], [-0.0, 5.25, -11.0]);
        let h = itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
        assert!(h.qoffset_x == 0.0 && h.qoffset_x.is_sign_negative());
        assert!(h.srow_x[3] == 0.0 && h.srow_x[3].is_sign_negative());
        let flipped = [[-1.0, -0.0, -0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let g = geometry(flipped, [1.0; 3], [-0.0, 5.25, -11.0]);
        let h = itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
        assert!(h.qoffset_x == 0.0 && h.qoffset_x.is_sign_positive());
    }

    fn geometry(direction: [[f64; 3]; 3], spacing: [f64; 3], origin: [f64; 3]) -> ItkGeometry {
        ItkGeometry {
            ndim: 3,
            size: vec![4, 5, 6],
            spacing: spacing.to_vec(),
            origin: origin.to_vec(),
            direction: direction.iter().map(|r| r.to_vec()).collect(),
            source: GeometrySource::Sform,
            flipped: vec![false; 3],
        }
    }

    #[test]
    fn lps_identity_is_written_as_ras() {
        let g = geometry(
            [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
            [2.0, 3.0, 4.0],
            [10.0, -20.0, 30.0],
        );
        let h = itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
        assert_eq!(h.srow_x, [2.0, 0.0, 0.0, -10.0]);
        assert_eq!(h.srow_y, [0.0, 3.0, 0.0, 20.0]);
        assert_eq!(h.srow_z, [0.0, 0.0, 4.0, 30.0]);
        assert_eq!((h.quatern_b, h.quatern_c, h.quatern_d), (0.0, 0.0, 0.0));
        assert_eq!(h.pixdim[..5], [1.0, 2.0, 3.0, 4.0, 0.0]);
        assert_eq!((h.qform_code, h.sform_code, h.xyzt_units), (1, 1, 10));
        // Read back as ITK reads it.
        let back = itk_geometry(&h).unwrap();
        assert_eq!(back.origin, g.origin);
        assert_eq!(back.direction, g.direction);
    }

    #[test]
    fn flipped_axes_give_qfac_and_quaternions() {
        // LPS identity direction: RAS x and y flipped, a proper rotation by pi about z.
        let g = geometry(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [1.0; 3],
            [0.0; 3],
        );
        let h = itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
        assert_eq!(h.pixdim[0], 1.0);
        assert_eq!((h.quatern_b, h.quatern_c, h.quatern_d), (0.0, 0.0, 1.0));
        // An improper direction (one axis flipped) has qfac -1.
        let g = geometry(
            [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]],
            [1.0; 3],
            [0.0; 3],
        );
        let h = itk_header(&g, DataType::F32, &ItkMeta::default()).unwrap();
        assert_eq!(h.pixdim[0], -1.0);
        assert_eq!(h.srow_z, [0.0, 0.0, -1.0, 0.0]);
    }

    #[test]
    fn oblique_directions_round_trip_through_itk_reading() {
        let (s, c) = (0.3f64.sin(), 0.3f64.cos());
        let g = geometry(
            [[-c, s, 0.0], [-s, -c, 0.0], [0.0, 0.0, 1.0]],
            [1.5, 1.5, 3.0],
            [-5.0, 7.0, 2.0],
        );
        let h = itk_header(&g, DataType::I16, &ItkMeta::default()).unwrap();
        let back = itk_geometry(&h).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                assert!((back.direction[i][j] - g.direction[i][j]).abs() < 1e-6);
            }
            assert!((back.origin[i] - g.origin[i]).abs() < 1e-5);
        }
    }

    #[test]
    fn meta_strings_are_cut_at_nul_and_length() {
        let mut h = NiftiHeader::new(NiftiVersion::V1, &[1, 1, 1], DataType::U8).unwrap();
        h.descrip[..5].copy_from_slice(b"hello");
        h.aux_file = [b'a'; 24];
        let meta = ItkMeta::from_header(&h);
        assert_eq!(meta.descrip, b"hello");
        assert_eq!(meta.aux_file.len(), 23);
    }
}
