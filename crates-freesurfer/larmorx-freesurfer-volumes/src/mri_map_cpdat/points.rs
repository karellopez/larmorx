// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Control points mapped to another space (`utils/ctrpoints.cpp`): through a linear transform
//! ([`map_control_points`], `MRImapControlPoints`), and a list of subjects' points brought to
//! `fsaverage`'s space ([`tal_control_points`], `GetTalControlPointsSFile` with
//! `GetTalControlPoints`, `ControlPoints2TalMatrix` and `ControlPointsApplyMatrix`).

use larmorx_core::defects::{FS_2091, FS_2092};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_copy, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::ctrpoints::{ControlInfo, MPoint, mri_read_control_points};
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_io::identify::MRI_VOLUME_TYPE_UNKNOWN;
use larmorx_freesurfer_io::mriio::mri_read_header;
use larmorx_freesurfer_mri::lta::{LINEAR_VOX_TO_VOX, Lta};
use larmorx_freesurfer_mri::tkreg::xfm_crs2xyz_tkreg;
use larmorx_freesurfer_mri::vol_geom::{VolGeom, extract_i_to_r, extract_r_to_i, xfm_crs2xyz};
use larmorx_freesurfer_volume::ltaops::lta_change_type;
use larmorx_freesurfer_volume::ltaread::lta_read_ex;

use super::main::NAME;
use crate::program::{Run, print_matrix};

/// The room FreeSurfer gives a file name or a word of the list (`char tmpstr[2000]`).
const ROOM: usize = 2000;

fn product(
    g: &mut Globals,
    r: &mut Run,
    a: Option<&Matrix>,
    b: Option<&Matrix>,
) -> Result<Option<Matrix>, Fatal> {
    Ok(matrix_multiply(g, r.out, r.err, a, b, None)?.into_new())
}

/// Each point times `m`, in `float` (`VECTOR_ELT(p, k) = point`, `MatrixMultiply`).
fn through(
    g: &mut Globals,
    r: &mut Run,
    points: &[MPoint],
    m: Option<&Matrix>,
) -> Result<Vec<MPoint>, Fatal> {
    let mut p = Matrix::real(4, 1);
    p.set_relt(4, 1, 1.0);
    let mut to = Vec::with_capacity(points.len());
    for q in points {
        #[allow(clippy::cast_possible_truncation)]
        for (row, v) in [(1, q.x), (2, q.y), (3, q.z)] {
            p.set_relt(row, 1, v as f32);
        }
        let Some(v) = product(g, r, m, Some(&p))? else {
            return Err(r.crash());
        };
        to.push(MPoint {
            x: f64::from(v.relt(1, 1)),
            y: f64::from(v.relt(2, 1)),
            z: f64::from(v.relt(3, 1)),
        });
    }
    Ok(to)
}

/// `MRImapControlPoints(points, count, useRealRAS, NULL, lta)`: both geometries must be valid
/// (`MRImapControlPoints LTA src geometry not valid!`, `... dst ...`), `useRealRAS` 0 (the points in
/// tkregister's coordinates) or 1 (scanner coordinates; anything else `MRImapControlPoints has bad
/// useRealRAS flag <n>`); the array changed to voxel to voxel; each point times the destination's
/// voxel-to-RAS times the transform times the source's RAS-to-voxel (`float` products).
pub fn map_control_points(
    g: &mut Globals,
    r: &mut Run,
    points: &[MPoint],
    use_real_ras: i32,
    lta: &mut Lta,
) -> Result<Vec<MPoint>, Fatal> {
    for (vg, what) in [(&lta.xforms[0].src, "src"), (&lta.xforms[0].dst, "dst")] {
        if vg.valid == 0 {
            let m = format!("MRImapControlPoints LTA {what} geometry not valid!\n");
            log::error_exit(g, r.err, ERROR_BADPARM, &m)?;
        }
    }
    let (src, dst) = (&lta.xforms[0].src, &lta.xforms[0].dst);
    let (to_vox, to_ras) = match use_real_ras {
        0 => {
            let m = xfm_crs2xyz_tkreg(g, r.out, r.err, src)?;
            let inv = matrix_inverse(g, r.out, r.err, Some(&m), None)?.into_new();
            (inv, xfm_crs2xyz_tkreg(g, r.out, r.err, dst)?)
        }
        1 => (
            extract_r_to_i(g, r.out, r.err, src)?,
            extract_i_to_r(g, r.out, r.err, dst)?,
        ),
        n => {
            let m = format!("MRImapControlPoints has bad useRealRAS flag {n}\n");
            log::error_exit(g, r.err, ERROR_BADPARM, &m)?;
            return Ok(Vec::new());
        }
    };
    lta_change_type(g, r.out, r.err, r.env, lta, LINEAR_VOX_TO_VOX)?;
    let m = product(g, r, lta.xforms[0].m_l.as_ref(), to_vox.as_ref())?;
    let m = product(g, r, Some(&to_ras), m.as_ref())?;
    if g.gdiag_no > 0 {
        let _ = r
            .out
            .write_all(b"MRImapControlPoints(): M -------------------\n");
        print_matrix(g, r, m.as_ref(), 5);
        let _ = r.out.write_all(b"------------------\n");
    }
    through(g, r, points, m.as_ref())
}

/// A name FreeSurfer builds in 2,000 bytes (FS-2091: a longer one overflows them; kept whole).
fn fits(g: &mut Globals, name: String) -> String {
    if name.len() >= ROOM {
        g.notices.add(
            &FS_2091,
            format!("{NAME}: a name of {} bytes, past FreeSurfer's room of {ROOM} (memory corruption there): kept whole", name.len()),
        );
    }
    name
}

/// `MRIreadHeader(name)`'s geometry, its name printed first.
fn header(g: &mut Globals, r: &mut Run, name: String) -> Result<Option<VolGeom>, Fatal> {
    let name = fits(g, name);
    let _ = writeln!(r.out, "{name}");
    Ok(mri_read_header(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        &name,
        MRI_VOLUME_TYPE_UNKNOWN,
    )?
    .map(|m| m.vg))
}

/// `getenv("SUBJECTS_DIR")` as `sprintf`'s `%s` prints it.
pub fn subjects_dir(r: &Run) -> String {
    r.env
        .get("SUBJECTS_DIR")
        .map_or_else(|| "(null)".to_owned(), |v| v.to_string_lossy().into_owned())
}

/// `ControlPoints2TalMatrix(subject)`: from the subject's coordinates to `fsaverage`'s
/// tkregister ones, through its `talairach.xfm`; from tkregister's coordinates, or with `scanner`
/// (FS-2092's correction) from scanner ones. `None` when a file does not read.
fn to_tal(
    g: &mut Globals,
    r: &mut Run,
    subject: &str,
    scanner: bool,
) -> Result<Option<Matrix>, Fatal> {
    let sd = subjects_dir(r);
    let Some(fsa) = header(g, r, format!("{sd}/fsaverage/mri/orig.mgz"))? else {
        return Ok(None);
    };
    let na = xfm_crs2xyz(g, r.out, r.err, &fsa, 0, false)?;
    let ta = xfm_crs2xyz_tkreg(g, r.out, r.err, &fsa)?;
    let inv_na = matrix_inverse(g, r.out, r.err, Some(&na), None)?.into_new();
    let Some(vol) = header(g, r, format!("{sd}/{subject}/mri/orig.mgz"))? else {
        return Ok(None);
    };
    let nv = xfm_crs2xyz(g, r.out, r.err, &vol, 0, false)?;
    let tv = xfm_crs2xyz_tkreg(g, r.out, r.err, &vol)?;
    let inv_tv = matrix_inverse(g, r.out, r.err, Some(&tv), None)?.into_new();
    let name = fits(g, format!("{sd}/{subject}/mri/transforms/talairach.xfm"));
    let _ = writeln!(r.out, "{name}");
    let mut io = GcaLtaIo { env: r.env };
    let Some(lta) = lta_read_ex(g, r.out, r.err, r.dir, &name, &mut io)? else {
        let _ = writeln!(r.out, "ERROR: reading {name}");
        return Ok(None);
    };
    let xfm = matrix_copy(g, r.out, r.err, lta.xforms[0].m_l.as_ref(), None)?.into_new();
    let m = product(g, r, Some(&ta), inv_na.as_ref())?;
    let m = product(g, r, m.as_ref(), xfm.as_ref())?;
    if scanner {
        return Ok(m);
    }
    let m = product(g, r, m.as_ref(), Some(&nv))?;
    product(g, r, m.as_ref(), inv_tv.as_ref())
}

/// `fscanf(fp, "%s", ...)` until the end of the file: the list's words.
fn list(g: &mut Globals, r: &mut Run, name: &str) -> Option<Vec<String>> {
    let mut fp = match CFile::open(r.dir, name, "r") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            let _ = writeln!(r.out, "ERROR: cannot open {name}");
            return None;
        }
    };
    let mut text = Vec::new();
    while let Ok(c) = u8::try_from(fp.getc()) {
        text.push(c);
    }
    fp.close();
    // (`isspace` in the C locale)
    let words = text
        .split(|c| matches!(c, b' ' | b'\t'..=b'\r'))
        .filter(|w| !w.is_empty());
    let words: Vec<String> = words
        .map(|w| String::from_utf8_lossy(w).into_owned())
        .collect();
    let _ = writeln!(
        r.out,
        "   GetTalControlPointsSFile(): Found {} subjects",
        words.len()
    );
    if words.is_empty() {
        let _ = writeln!(r.out, " ERROR: no subjects found in {name}");
        return None;
    }
    Some(words.into_iter().map(|w| fits(g, w)).collect())
}

/// `GetTalControlPointsSFile(subjectlistfile, &n)`: every subject's `tmp/control.dat` (one without
/// is skipped) in `fsaverage`'s space, one after the other; `None` when the list does not open or
/// is empty. FS-2092: points in scanner coordinates (`useRealRAS 1`) are taken for tkregister's.
pub fn tal_control_points(
    g: &mut Globals,
    r: &mut Run,
    name: &str,
) -> Result<Option<Vec<MPoint>>, Fatal> {
    let _ = writeln!(r.out, "  GetTalControlPointsSFile(): opening {name}");
    let Some(subjects) = list(g, r, name) else {
        return Ok(None);
    };
    let sd = subjects_dir(r);
    // the first pass counts the points, the second converts them
    let mut total = 0i32;
    let mut points = Vec::new();
    for pass in 0..2 {
        for s in &subjects {
            let file = fits(g, format!("{sd}/{s}/tmp/control.dat"));
            if fio_file_exists_readable(g, r.dir, &file) == 0 {
                continue;
            }
            let mut info = ControlInfo::default();
            let read = mri_read_control_points(g, r.env, r.out, r.err, r.dir, &file, &mut info)?;
            let Some(own) = read else {
                return Err(r.crash());
            };
            if pass == 0 {
                total = total.wrapping_add(info.count);
                continue;
            }
            let scanner = info.use_real_ras != 0;
            if scanner {
                g.notices.add(
                    &FS_2092,
                    if g.notices.reproduce() {
                        format!("{NAME}: {s}'s control points are in scanner coordinates and are mapped as if they were the surfaces', as in FreeSurfer")
                    } else {
                        format!("{NAME}: {s}'s control points are in scanner coordinates (useRealRAS 1): mapped as such (FreeSurfer takes them for the surfaces' coordinates)")
                    },
                );
            }
            let m = to_tal(g, r, s, scanner && g.notices.fix())?;
            points.extend(through(g, r, &own, m.as_ref())?);
        }
        if pass == 0 {
            let _ = writeln!(
                r.out,
                "  GetTalControlPoints(): nsubjects = {}, nctot = {total}",
                subjects.len()
            );
        }
    }
    Ok(Some(points))
}
