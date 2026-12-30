// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gray/white statistics' input side (`utils/mrisurf_mri.cpp` 7976-7993 and 8056-8106):
//! `AutoDetGWStats::Read` and `ReadStream`, and `AutoDetectStats(subject, hemi)`, on the class
//! [`crate::autodet`] holds.
//!
//! Defects: FS-1478 (a statistics file without all its values).

use std::io::BufReader;

use larmorx_core::defects::FS_1478;
use larmorx_freesurfer_core::cscan::{Reader, Scanf};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::readwrite;

use super::main::{NAME, Run, buffer_name};
use crate::autodet::{AdSurfaces, AutoDetGwStats};

/// `AutoDetGWStats::Read(fname)`: 1 when the file cannot be opened; else its 40 lines, `<name>
/// <value>` in the order `Print` writes them, each value into its member (the names are not
/// looked at), 0. FS-1478: a line without a number leaves its member (and the ones after it, as
/// the reading stays there) as it was, 0 for the limits; FreeSurfer goes on; by default
/// `ERROR: <file>: <n> of the 40 statistics read` on standard error and 1.
pub fn read(g: &mut Globals, r: &mut Run, a: &mut AutoDetGwStats, fname: &str) -> i32 {
    let Ok(f) = std::fs::File::open(resolve(r.dir, fname)) else {
        return 1;
    };
    let mut b = BufReader::new(f);
    let mut st = Reader(&mut b);
    let mut n = 0;
    let mut errno = g.errno;
    // `fscanf(fp, "%*s %d", &x)`, `%lf`, `%f`
    macro_rules! get {
        ($kind:ident, $to:expr) => {{
            let mut sc = Scanf::new(&mut st);
            sc.s(&mut errno, usize::MAX, false);
            sc.text(&mut errno, b" ");
            let v = sc.$kind(&mut errno, true);
            sc.finish(&mut errno);
            if let Some(v) = v {
                $to = v;
                n += 1;
            }
        }};
    }
    get!(d, a.hemicode);
    get!(lf, a.white_border_hi);
    get!(lf, a.white_border_low);
    get!(lf, a.white_outside_low);
    get!(lf, a.white_inside_hi);
    get!(lf, a.white_outside_hi);
    get!(lf, a.pial_border_hi);
    get!(lf, a.pial_border_low);
    get!(lf, a.pial_outside_low);
    get!(lf, a.pial_inside_hi);
    get!(lf, a.pial_outside_hi);
    get!(d, a.use_mode);
    get!(f, a.variablesigma);
    get!(lf, a.std_scale);
    get!(f, a.ad_white_matter_mean);
    get!(f, a.max_white_const);
    get!(f, a.min_border_white_const);
    get!(f, a.max_border_white_const);
    get!(f, a.max_gray_const);
    get!(f, a.mid_gray);
    get!(f, a.min_gray_at_csf_border_const);
    get!(f, a.max_gray_at_csf_border_const);
    get!(f, a.min_csf_const);
    get!(f, a.ad_max_csf);
    get!(f, a.white_mean);
    get!(f, a.white_mode);
    get!(f, a.white_std);
    get!(f, a.gray_mean);
    get!(f, a.gray_mode);
    get!(f, a.gray_std);
    get!(f, a.min_border_white);
    get!(f, a.max_border_white);
    get!(f, a.min_gray_at_white_border);
    get!(f, a.max_gray);
    get!(f, a.min_gray_at_csf_border);
    get!(f, a.max_gray_at_csf_border);
    get!(f, a.min_csf);
    get!(f, a.max_csf);
    get!(lf, a.max_gray_scale);
    get!(lf, a.max_scale_down);
    g.errno = errno;
    if n < 40 {
        g.notices.add(
            &FS_1478,
            format!("{NAME}: {fname} gives {n} of the 40 statistics: FreeSurfer goes on with the others as they were (0 for the surfaces' limits)"),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(r.err, "ERROR: {fname}: {n} of the 40 statistics read");
            return 1;
        }
    }
    0
}

/// `AutoDetGWStats::AutoDetectStats(subject, hemistr)`: the subject's `brain.finalsurfs.mgz`,
/// `wm.mgz` and `<hemi>.orig` read (1 when one does not) and the statistics detected from them.
pub fn auto_detect_subject(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    a: &mut AutoDetGwStats,
    subject: Option<&str>,
    hemi: Option<&str>,
) -> Result<i32, Fatal> {
    let sd = r.subjects_dir();
    let subject = subject.unwrap_or("(null)");
    let env = r.env.clone();
    let mut vols = Vec::with_capacity(2);
    for name in ["brain.finalsurfs", "wm"] {
        let fname = buffer_name(g, r, format!("{sd}/{subject}/mri/{name}.mgz"), 1000)?;
        let Some(m) = mri_read_volume(g, r.out, r.err, &env, r.dir, &fname)? else {
            return Ok(1);
        };
        vols.push(m);
    }
    let fname = buffer_name(
        g,
        r,
        format!("{sd}/{subject}/surf/{}.orig", hemi.unwrap_or("(null)")),
        1000,
    )?;
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let Some(mut surf) = readwrite::read(g, sg, &mut io, r.dir, &fname, true)? else {
        return Ok(1);
    };
    match hemi {
        Some("lh") => a.hemicode = 1,
        Some("rh") => a.hemicode = 2,
        _ => {}
    }
    let (t1, wm) = vols.split_at_mut(1);
    let e = a.auto_detect_stats(
        g,
        sg,
        &mut io,
        &mut t1[0],
        &wm[0],
        AdSurfaces::One(&mut surf),
    );
    larmorx_freesurfer_core::leave::leave(surf);
    e
}
