// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature_stats`' program (`mris_curvature_stats/mris_curvature_stats.cpp`): the entry
//! point [`run`] (registered as `mris_curvature_stats` in the crate's `PROGRAMS`), [`main`] and
//! the output files (`outputFileNames_create`, `outputFiles_open`, `outputFiles_close`).
//!
//! `mris_curvature_stats [options] <subject> <hemi> [<curvature file> ...]`: the version options,
//! `SUBJECTS_DIR` (required), the options (`options`), then the surface
//! `$SUBJECTS_DIR/<subject>/surf/<hemi>.<surface>` read, everything outside `-l`'s label left out,
//! the metric properties; each curvature file read (one that cannot be read ends the files, with a
//! warning), averaged, scaled, filtered, normalized and analysed; with `-G` the principal
//! curvatures computed and the Gaussian and mean curvatures, `k1`, `k2` and the functions of them
//! analysed and written; the mean over all the maps. The report goes to the log `-o` names (added
//! at its end) or to standard output, the histograms' tables always to standard output, the steps
//! to standard error.
//!
//! FreeSurfer's loops here run on one thread; the library's (the surface read, the metric
//! properties) on several, the port's on the settings' threads, one answer for any count.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1626, FS_1627, FS_1630, FS_1632};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADPARM, ERROR_NOFILE, ERROR_SIZE, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::basemisc::cprints;
use larmorx_freesurfer_surf::curvfile::{read_curvature_file, write_curvature};
use larmorx_freesurfer_surf::discrete::compute_second_fundamental_form_discrete;
use larmorx_freesurfer_surf::metric::{NORM_MEAN, normalize_curvature, scale_curvatures};
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::props::scale_curvature;
use larmorx_freesurfer_surf::props6::compute_second_fundamental_form;
use larmorx_freesurfer_surf::props8;
use larmorx_freesurfer_surf::props10::mris_average_curvatures;
use larmorx_freesurfer_surf::readwrite;

use super::filters::{Filters, nverts, rip_all_but_label};
use super::options::{Options, get_option, print_usage};
use super::stats::{MapKind, Totals, analyze, not_written};
use crate::program::{self, OutFile, Run};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_curvature_stats";
/// `STRBUF`: the room of a name.
pub const STRBUF: usize = 65536;
/// `pch_surface`'s room.
const SURFACE_ROOM: usize = 16384;
/// `MAX_FILES`: the places of the maps' means (which nothing reads).
const MAX_FILES: usize = 1000;
/// `G_nbrs`: the neighbourhood of the principal curvatures.
const NBRS: i32 = 2;

/// `-G`'s maps in their order, each with its histogram file's and curvature file's suffix.
const MAPS: [(MapKind, &str); 9] = [
    (MapKind::Gaussian, "K"),
    (MapKind::Mean, "H"),
    (MapKind::K1, "K1"),
    (MapKind::K2, "K2"),
    (MapKind::S, "S"),
    (MapKind::C, "C"),
    (MapKind::BE, "BE"),
    (MapKind::FI, "FI"),
    (MapKind::SI, "SI"),
];

/// `mris_curvature_stats`' entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// The run's open files.
#[derive(Default)]
pub struct Files {
    /// `GpFILE_log`: `-o`'s.
    log: Option<OutFile>,
    /// The histograms' files, each for a map.
    histograms: Vec<(MapKind, OutFile)>,
}

impl Files {
    /// `fprintf(GpSTDOUT, ...)`: the log, or standard output.
    pub fn say(&mut self, r: &mut Run, text: &str) {
        let to: &mut dyn Write = match &mut self.log {
            Some(f) => &mut f.text,
            None => r.out,
        };
        let _ = to.write_all(text.as_bytes());
    }

    /// A line of a map's histogram file, when it has one.
    pub fn histogram_line(&mut self, kind: MapKind, line: &str) {
        if let Some((_, f)) = self.histograms.iter_mut().find(|(k, _)| *k == kind) {
            let _ = f.text.write_all(line.as_bytes());
        }
    }

    /// `outputFiles_open`: with `-o` the log (opened to add to it) and, for the histograms, one
    /// file a map, `<stem>.<hemi>.<surface>.<suffix>`. FS-1630: FreeSurfer opens the curvature
    /// files' `raw.hist` only for a curvature file already set, which none is yet, and writes to
    /// neither it nor the `norm.hist` and `scaled.hist` it creates; the default opens `raw.hist`,
    /// and fills the last step's.
    fn open(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        o: &Options,
        hemi: &str,
        with_files: bool,
    ) -> Result<(), Fatal> {
        let Some(stem) = o.output.as_deref() else {
            return Ok(());
        };
        self.log = OutFile::open(g, r.dir, stem, true);
        if self.log.is_none() {
            let m = format!(
                "{}: Could not open file '{stem}' for appending.\n",
                g.progname
            );
            log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        }
        if o.histogram.is_none() {
            return Ok(());
        }
        let scaled = o.scale.is_some() || (o.scale_min.is_some() && o.scale_max.is_some());
        let mut files: Vec<(Option<MapKind>, &str, bool)> = Vec::new();
        let raw = Some(MapKind::Raw);
        if with_files {
            g.notices.add(
                &FS_1630,
                format!("{NAME}: the curvature files' histogram goes to {stem}.{hemi}.{}.{}.hist (FreeSurfer writes it to no file)", o.surf_name(), if o.normalize { "norm" } else if scaled { "scaled" } else { "raw" }),
            );
        }
        let fix = with_files && !g.notices.reproduce();
        if fix && !o.normalize && !scaled {
            files.push((raw, "raw", true));
        }
        if o.normalize {
            files.push((raw.filter(|_| fix), "norm", true));
        }
        if o.gaussian {
            // (`FI` after `SI`: the order they are opened in)
            for k in [0, 1, 2, 3, 4, 5, 6, 8, 7] {
                let (kind, suffix) = MAPS[k];
                let must = kind != MapKind::SI || o.shape_index;
                files.push((Some(kind), suffix, must));
            }
        }
        if scaled {
            files.push((raw.filter(|_| fix && !o.normalize), "scaled", true));
        }
        for (kind, suffix, must) in files {
            let name = format!("{stem}.{hemi}.{}.{suffix}.hist", o.surf_name());
            match (OutFile::open(g, r.dir, &name, false), kind) {
                (Some(f), Some(kind)) => self.histograms.push((kind, f)),
                (Some(_), None) => {}
                (None, _) if must => {
                    let m = format!(
                        "{}: Could not open file '{name}' for writing.\n",
                        g.progname
                    );
                    log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// `outputFiles_close`, or what a crash leaves of the files.
    fn close(self, crashed: bool) {
        for f in self
            .log
            .into_iter()
            .chain(self.histograms.into_iter().map(|(_, f)| f))
        {
            f.close(crashed);
        }
    }
}

/// `snprintf(buffer, room, ...)`: the name cut to `room - 1` bytes; from `STRBUF` bytes on with
/// `main: Truncation on line <line>` on standard error (FreeSurfer's behaviour, kept).
fn cut(r: &mut Run, name: String, room: usize, line: u32) -> String {
    if name.len() >= STRBUF {
        // (`std::cerr`: the standard output flushed first)
        let _ = r.out.flush();
        let _ = writeln!(r.err, "main: Truncation on line {line}");
    }
    if name.len() < room {
        return name;
    }
    let mut n = room - 1;
    while !name.is_char_boundary(n) {
        n -= 1;
    }
    name[..n].to_owned()
}

/// `MRISvertexCurvature_set(mris, index, 0)`: the vertex's curvature, Gaussian and mean curvature
/// set to 0 and the surface's extremes of the three searched again. A vertex past the last ends
/// the program (`ERROR_SIZE`); FS-1627: the number of vertices itself and a negative one, which
/// FreeSurfer lets through to memory that is not the surface's (a crash for a negative one).
fn zero_vertex(g: &mut Globals, r: &mut Run, mris: &mut Mris, index: i32) -> Result<(), Fatal> {
    let outside = index == mris.nvertices || index < 0;
    if outside {
        g.notices.add(
            &FS_1627,
            format!("{NAME}: -z {index}: the surface has the vertices 0 to {}; FreeSurfer writes outside them", mris.nvertices - 1),
        );
    }
    if index < 0 && g.notices.reproduce() {
        // (measured: the vertices' memory starts a mapping of its own)
        return Err(r.crash());
    }
    if index > mris.nvertices || (outside && !g.notices.reproduce()) {
        let m = format!("{}: target vertex is out of range.", g.progname);
        log::error_exit(g, r.err, ERROR_SIZE, &m)?;
    }
    if !outside {
        let v = mris.vertex_mut(index as usize);
        (v.curv, v.K, v.H) = (0.0, 0.0, 0.0);
    }
    let v = mris.vertex(0);
    let (mut c, mut k, mut h) = ((v.curv, v.curv), (v.K, v.K), (v.H, v.H));
    let grow = |r: &mut (f32, f32), x: f32| {
        if x > r.1 {
            r.1 = x;
        }
        if x < r.0 {
            r.0 = x;
        }
    };
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        grow(&mut c, v.curv);
        grow(&mut k, v.K);
        grow(&mut h, v.H);
    }
    (mris.min_curv, mris.max_curv) = c;
    (mris.Kmin, mris.Kmax) = k;
    (mris.Hmin, mris.Hmax) = h;
    Ok(())
}

/// `MRISsetNeighborhoodSizeAndDist(mris, 2)` and the principal curvatures, by `--continuous`'s
/// second fundamental form or the discrete form.
fn principal_curvatures(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    o: &Options,
) -> Result<(), Fatal> {
    set_neighborhood_size_and_dist(g, sg, &mut r.io(), mris, NBRS)?;
    if o.continuous {
        cprints(
            g,
            r.err,
            b"Calculating Continuous Principal Curvatures...",
            b"",
        )?;
        let dir = r.dir;
        compute_second_fundamental_form(g, sg, &mut r.io(), dir, mris)?;
        cprints(g, r.err, b"", b"ok")?;
    } else {
        cprints(
            g,
            r.err,
            b"Calculating Discrete Principal Curvatures...",
            b"",
        )?;
        let signed = o.signed_principals;
        compute_second_fundamental_form_discrete(g, sg, &mut r.io(), mris, signed)?;
    }
    Ok(())
}

/// The default's Gaussian curvatures for the filters of the curvature files (FS-1625): computed as
/// `-G` computes them on a copy of the surface, without a line of output.
fn gaussian_for_filters(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    o: &Options,
) -> Result<(), Fatal> {
    let mut quiet_out = crate::stdout::Stdout::default();
    let mut quiet_err = std::io::sink();
    let mut quiet = Run {
        out: &mut quiet_out,
        err: &mut quiet_err,
        env: r.env,
        dir: r.dir,
        lost: false,
    };
    let mut copy = props8::clone(g, sg, &mut quiet.io(), mris)?;
    principal_curvatures(g, sg, &mut quiet, &mut copy, o)?;
    for vno in 0..nverts(mris) {
        mris.vertex_mut(vno).K = copy.vertex(vno).K;
    }
    Ok(())
}

/// `mris_curvature_stats`' `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let mut files = Files::default();
    let done = whole(g, r, args, &mut files);
    let crashed = match &done {
        Ok(()) => false,
        Err(f) => r.lost || program::is_signal(f.status()),
    };
    files.close(crashed && g.notices.reproduce());
    done
}

fn whole(g: &mut Globals, r: &mut Run, args: &[String], files: &mut Files) -> Result<(), Fatal> {
    let mut rest = program::start(g, r, NAME, args)?;
    let Some(sdir) = r.env.get("SUBJECTS_DIR") else {
        let m = format!("{}: no SUBJECTS_DIR in environment.\n", g.progname);
        log::error_exit(g, r.err, ERROR_BADPARM, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let sdir = sdir.to_string_lossy().into_owned();
    let mut o = Options::default();
    while !rest.is_empty() && rest[0].starts_with('-') {
        let n = get_option(g, r, &mut o, &rest)?;
        let take = (1 + n).min(rest.len());
        rest.drain(..take);
    }
    if rest.len() < 2 {
        return Err(print_usage(r));
    }
    let (subject, hemi) = (rest[0].clone(), rest[1].clone());
    let textures = &rest[2..];
    let surf_name = o.surf_name().to_owned();
    let fname = cut(
        r,
        format!("{sdir}/{subject}/surf/{hemi}.{surf_name}"),
        STRBUF,
        560,
    );
    let shown = cut(
        r,
        format!("{subject}/{hemi}.{surf_name}"),
        SURFACE_ROOM,
        564,
    );
    cprints(g, r.err, b"Setting surface", shown.as_bytes())?;
    cprints(g, r.err, b"Reading surface...", b"")?;
    let mut sg = SurfGlobals::default();
    let dir = r.dir;
    let read = readwrite::read(g, &mut sg, &mut r.io(), dir, &fname, true)?;
    cprints(g, r.err, b"", b"ok")?;
    let Some(mut mris) = read else {
        let m = format!("{}: could not read surface file {fname}", g.progname);
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    if let Some(label) = o.label.as_deref() {
        cprints(g, r.err, b"Reading label...", b"")?;
        let area = label_read(g, r.env, r.out, r.err, dir, Some(subject.as_bytes()), label)?;
        cprints(g, r.err, b"", b"ok")?;
        let Some(mut area) = area else {
            let m = format!("{}: could not read label file {label}", g.progname);
            log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        rip_all_but_label(g, r, &mut mris, &mut area)?;
    }
    files.open(g, r, &o, &hemi, !textures.is_empty())?;
    compute_metric_properties(g, &mut sg, &mut r.io(), &mut mris)?;

    let mut t = Totals::new();
    let mut filters = Filters::new(&mris);
    let filtered = o.filter() || o.label.is_some();
    let mut means: Vec<f64> = Vec::new();
    let crv = |suffix: &str| format!("{hemi}.{surf_name}.{suffix}.crv");
    let fix = !g.notices.reproduce();
    if fix && !textures.is_empty() && (o.low_k.is_some() || o.high_k.is_some()) {
        gaussian_for_filters(g, &mut sg, r, &mut mris, &o)?;
    }
    for name in textures {
        cprints(g, r.err, b"Setting texture", name.as_bytes())?;
        cprints(g, r.err, b"Reading texture...", b"")?;
        let read = read_curvature_file(g, &mut sg, &mut r.io(), dir, &mut mris, name, None, None)?;
        if read != NO_ERROR {
            let _ = r.err.write_all(warning(&hemi, name, &surf_name).as_bytes());
            break;
        }
        cprints(g, r.err, b"", b"ok")?;
        if let Some(v) = o.zero_vertex {
            zero_vertex(g, r, &mut mris, v)?;
        }
        mris_average_curvatures(&mut mris, o.navgs);
        if let Some(s) = o.scale {
            scale_curvature(&mut mris, s as f32);
            write_map(g, r, &mut mris, &o, &mut t, &crv("scaled"))?;
        }
        let _ = writeln!(r.out, "Gb_filter = {}", i32::from(o.filter()));
        if filtered {
            filters.for_file(g, r, &mut mris, &o)?;
        }
        if let (Some(lo), Some(hi)) = (o.scale_min, o.scale_max) {
            scale_curvatures(&mut mris, lo as f32, hi as f32);
            write_map(g, r, &mut mris, &o, &mut t, &crv("scaled"))?;
        }
        if o.normalize {
            normalize_curvature(&mut r.io(), &mut mris, NORM_MEAN);
            write_map(g, r, &mut mris, &o, &mut t, &crv("norm"))?;
        }
        analyze(
            g,
            &mut sg,
            r,
            &mut mris,
            &o,
            &mut filters,
            files,
            &mut t,
            MapKind::Raw,
            &format!("{hemi}.{name}"),
        )?;
        means.push(t.mean);
    }
    if o.gaussian {
        principal_curvatures(g, &mut sg, r, &mut mris, &o)?;
        if let Some(v) = o.zero_vertex {
            g.notices.add(
                &FS_1626,
                format!("{NAME}: -z {v}: the vertex's Gaussian and mean curvatures are set to 0 after they are computed (FreeSurfer's -z is lost)"),
            );
            if fix {
                zero_vertex(g, r, &mut mris, v)?;
            }
        }
        if filtered {
            filters.before_maps(g, r, &mut mris, &o)?;
        }
        let source = format!("{hemi}.{surf_name}");
        for (kind, suffix) in MAPS {
            if kind == MapKind::SI && !o.shape_index {
                continue;
            }
            analyze(
                g,
                &mut sg,
                r,
                &mut mris,
                &o,
                &mut filters,
                files,
                &mut t,
                kind,
                &source,
            )?;
            means.push(t.mean);
            write_map(g, r, &mut mris, &o, &mut t, &crv(suffix))?;
        }
        let mut text = format!(
            "\n{:<55}{:>10}\n",
            "curv -- calculation type:",
            o.calculation()
        );
        for (what, v) in [
            ("curv -- Folding Index (FI):", t.folding),
            (
                "curv -- Intrinsic Curvature Index - positive (ICIp):",
                t.intrinsic_pos,
            ),
            (
                "curv -- Intrinsic Curvature Index - negative (ICIn):",
                t.intrinsic_neg,
            ),
            (
                "curv -- Intrinsic Curvature Index - natural  (ICIt):",
                t.intrinsic_nat,
            ),
        ] {
            text.push_str(&format!(
                "{what:<55}{}\n",
                cfmt::pad(&cfmt::f(f64::from(v), 5), 10)
            ));
        }
        files.say(r, &text);
    }
    if means.len() > MAX_FILES {
        g.notices.add(
            &FS_1632,
            format!("{NAME}: {} maps: FreeSurfer writes the means after the first {MAX_FILES} past its array", means.len()),
        );
    }
    if means.len() > 1 {
        let (mut total, mut total_sq, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for &m in &means {
            total = sse::add64(total, m);
            total_sq = sse::add64(total_sq, sse::mul64(m, m));
            n += 1.0;
        }
        let mean = sse::div64(total, n);
        let sigma = sse::sqrt64(sse::sub64(sse::div64(total_sq, n), sse::mul64(mean, mean)));
        files.say(
            r,
            &format!(
                "\nMean across {} curvatures: {} +- {}\n",
                means.len(),
                cfmt::pad(&cfmt::e(mean, 4), 8),
                cfmt::pad(&cfmt::e(sigma, 4), 8)
            ),
        );
    }
    larmorx_freesurfer_core::leave::leave(mris);
    files.say(r, "\n\n");
    not_written(g, &t)
}

/// `MRISwriteCurvature(mris, <hemi>.<surface>.<suffix>.crv)` in the surface's folder, with
/// `--writeCurvatureFiles` (or `-o`); a failure is kept for the end (FS-1631).
fn write_map(
    g: &mut Globals,
    r: &mut Run,
    mris: &mut Mris,
    o: &Options,
    t: &mut Totals,
    name: &str,
) -> Result<(), Fatal> {
    if !o.write_curvatures {
        return Ok(());
    }
    let dir = r.dir;
    if write_curvature(g, &mut r.io(), dir, mris, name, None)? != NO_ERROR {
        t.unwritten.push(name.to_owned());
    }
    Ok(())
}

/// The warning for a curvature file that cannot be read, which ends the curvature files.
fn warning(hemi: &str, curv: &str, surf: &str) -> String {
    format!(
        "\n\t\t***WARNING!***\n\
         \tSome error has occurred while reading '{hemi}.{curv}'.\n\
         \tThis might be due a vertex incompatibility\n\
         \tbetween the surface '{hemi}.{surf}' and curv '{hemi}.{curv}'.\n\
         \n\tYou might be able to correct this by re-running\n\
         \t'mris_make_surfaces' on this dataset.\n\n\
         \tSkipping this (and any remaining) curvature files.\n\
         \tAny measurements / calcuations that depend on the\n\
         \tcurvature file will be skipped.\n\
         \t\t*************\n\n"
    )
}
