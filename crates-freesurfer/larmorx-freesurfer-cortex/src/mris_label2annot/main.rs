// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_label2annot`'s program (`mris_label2annot/mris_label2annot.cpp`): the entry point [`run`]
//! (registered as `mris_label2annot` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mris_label2annot --s <subject> --h <hemi> --ctab <table> (--a <name> | --annot-path <file>)
//! [--l <label file> ...]`: the options (`options`), what the run is (`dump_options`), the subject's
//! `surf/<hemi>.orig` (`--surf`), then each label file in turn: its name in the table (the file's
//! name without the hemisphere and its last extension, any case) gives the annotation of its
//! vertices, the later label over the earlier one or, with `--maxstatwinner`, the larger value; the
//! vertices of more than one label listed; the vertices without a label given the table's entry 0
//! (unless `--no-unknown`); one label grown into its unknown neighbours (`--dilate-into-unknown`);
//! the annotation and the number of labels at each vertex (`--nhits`) written.
//!
//! FreeSurfer keeps a volume of one row per label and vertex for its report; the port keeps the
//! labels' vertices only.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1648, FS_1940, FS_1944, FS_1945};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::sub;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_io::annotation::{
    AnnotationTables, index_to_annotation, set_atable_from_ctable,
};
use larmorx_freesurfer_io::colortab::{
    ctab_annotation_at_index, ctab_find_name, ctab_write_file_ascii,
};
use larmorx_freesurfer_io::fio::{fio_file_exists_readable, fio_is_directory};
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::ctab::ColorTable;
use larmorx_freesurfer_mri::mri::{MRI_INT, mri_alloc};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::write_annotation;
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mris::Mris;

use super::options::{Options, check, fail, fits, parse, usage_exit};
use crate::cmdline::{command_line, dump_run};
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_label2annot";
/// `getcwd(cwd, 2000)`'s buffer.
const CWD_ROOM: usize = 2000;
/// `hemistr[16]`, `report[1024]`.
const HEMI_ROOM: usize = 16;
const REPORT_ROOM: usize = 1024;
/// `dilate_label_into_unknown`'s passes after the first.
const PASSES: i32 = 1000;

/// `mris_label2annot`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `mris_label2annot`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = program::start(g, r, NAME, args)?;
    let cmdline = command_line(g, &args);
    if args.is_empty() {
        return Err(usage_exit(g, r));
    }
    let mut env = r.env.clone();
    let mut o = parse(g, r, &mut env, &args)?;
    let mut own = Run {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
        dir: r.dir,
        lost: false,
    };
    let done = whole(g, &mut own, &mut o, &cmdline);
    let lost = own.lost;
    r.lost |= lost;
    done
}

/// The run after its options.
fn whole(g: &mut Globals, r: &mut Run, o: &mut Options, cmdline: &str) -> Result<(), Fatal> {
    let dir = r.dir;
    let env = r.env;
    let ctab = check(g, r, env, o)?;
    if o.check_only {
        return Ok(());
    }
    dump_options(g, r, o, cmdline);
    let subject = o.subject.clone().unwrap_or_default();
    let hemi = o.hemi.clone().unwrap_or_default();
    let base = fits(g, r, format!("{}/{subject}", o.sdir))?;
    if fio_is_directory(g, dir, &base) == 0 {
        return Err(fail(r, &format!("ERROR: cannot find {base}")));
    }
    let annot = match (&o.annot_path, &o.annot_name) {
        (Some(path), _) => path.clone(),
        (None, name) => {
            let name = name.as_deref().unwrap_or("");
            let path = fits(g, r, format!("{base}/label/{hemi}.{name}.annot"))?;
            if fio_file_exists_readable(g, dir, &path) != 0 {
                return Err(fail(r, &format!("ERROR: {path} already exists")));
            }
            path
        }
    };
    let name = fits(g, r, format!("{base}/surf/{hemi}.{}", o.surf_name))?;
    let _ = writeln!(r.out, "Loading {name}");
    let mut sg = SurfGlobals::default();
    let mut mris =
        read_to_look(g, &mut sg, &mut r.io(), dir, &name, true)?.ok_or(Fatal::Exit(1))?;
    let mut table = AnnotationTables::default();
    set_atable_from_ctable(g, r.out, r.err, &mut table, Some(&ctab));
    let unknown = index_to_annotation(g, r.env, r.out, r.err, dir, &mut table, 0);
    let mut unwritten = Vec::new();
    let nhits = label_to_annotation(
        g,
        r,
        o,
        &subject,
        &hemi,
        &ctab,
        &mut mris,
        unknown,
        &mut unwritten,
    )?;
    mris.ct = Some(ctab);
    if o.map_unhit {
        let _ = writeln!(r.out, "Mapping unhit to unknown");
        let mut unhit = 0;
        for (vno, &n) in nhits.iter().enumerate() {
            if n == 0 {
                mris.vertex_mut(vno).annotation = unknown;
                unhit += 1;
            }
        }
        let _ = writeln!(r.out, "Found {unhit} unhit vertices");
    }
    if o.dilate_name.is_some() {
        dilate(g, r, &mut mris, o.dilate_annot, unknown);
    }
    let _ = writeln!(r.out, "Writing annot to {annot}");
    if write_annotation(g, &mut sg, &mut r.io(), dir, &mut mris, &annot, true)? != NO_ERROR {
        unwritten.push(annot);
    }
    if let Some(name) = &o.nhits_file {
        let mut m = mri_alloc(g, r.out, r.err, mris.nvertices, 1, 1, MRI_INT)?;
        for (vno, &n) in nhits.iter().enumerate() {
            mri_set_vox_val(g, r.err, &mut m, vno as i32, 0, 0, 0, n as f32, 0)?;
        }
        if mri_write(g, r.out, r.err, r.env, dir, &mut m, name, None, 0)? != NO_ERROR {
            unwritten.push(name.clone());
        }
    }
    if unwritten.is_empty() {
        return Ok(());
    }
    // FS-1945: FreeSurfer ends with status 0
    g.notices.add(
        &FS_1945,
        format!("{NAME}: could not write {}", unwritten.join(", ")),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    Err(Fatal::Exit(1))
}

/// `dump_options(stdout)`.
fn dump_options(g: &mut Globals, r: &mut Run, o: &Options, cmdline: &str) {
    let mut cwd = system::cwd(r.dir).unwrap_or_default();
    if cwd.len() >= CWD_ROOM {
        g.notices.add(
            &FS_1940,
            format!(
                "{NAME}: a working folder of {} bytes, {CWD_ROOM} or more, does not fit FreeSurfer's buffer (it prints none)",
                cwd.len()
            ),
        );
        if g.notices.reproduce() {
            cwd.clear();
        }
    }
    dump_run(g, r, &cwd, cmdline);
    let some = |x: &Option<String>| x.clone().unwrap_or_default();
    let _ = write!(
        r.out,
        "\nsubject {}\nhemi    {}\nSUBJECTS_DIR {}\nColorTable {}\n",
        some(&o.subject),
        some(&o.hemi),
        o.sdir,
        some(&o.ctab_file)
    );
    for (what, x) in [
        ("AnnotName  ", &o.annot_name),
        ("AnnotPath  ", &o.annot_path),
        ("NHitsFile ", &o.nhits_file),
    ] {
        if let Some(x) = x {
            let _ = writeln!(r.out, "{what}{x}");
        }
    }
    let _ = write!(
        r.out,
        "nlables {}\nLabelThresh {} {}\n",
        o.nlabels(),
        i32::from(o.do_label_thresh),
        cfmt::f(o.label_thresh, 6)
    );
}

/// The name a label file gives its label: the file's name without its last extension and without
/// `<hemi>.` before it (`basename`, `strrchr`, `strncmp`); and the file's name as FreeSurfer prints
/// it from then on (`basename` and the cut change the name itself).
fn label_name<'a>(file: &'a str, hemi: &str) -> (&'a str, &'a str) {
    let whole = pathsep::trim_end_seps_str(file);
    let start = pathsep::rfind_sep_str(whole).map_or(0, |k| k + 1);
    let end = whole[start..].rfind('.').map_or(whole.len(), |k| start + k);
    let name = &whole[start..end];
    let own = name
        .strip_prefix(hemi)
        .and_then(|x| x.strip_prefix('.'))
        .unwrap_or(name);
    (own, &whole[..end])
}

/// `label2annotationV2()`: the labels read in turn and their vertices' annotations set, the table
/// written (`--prn-ctab`), the vertices whose unknown value wins (`--do-unknown-stat`), the report
/// of the vertices of more than one label. Gives each vertex's number of labels (`nhits`).
#[allow(clippy::too_many_arguments)]
fn label_to_annotation(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    subject: &str,
    hemi: &str,
    ctab: &ColorTable,
    mris: &mut Mris,
    annot_unknown: i32,
    unwritten: &mut Vec<String>,
) -> Result<Vec<i32>, Fatal> {
    let dir = r.dir;
    let _ = writeln!(
        r.out,
        "convert labels to annotation with label2annotationV2() ..."
    );
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut nhits = vec![0i32; n];
    // the labels at each vertex before the threshold and the largest value; the label chosen
    let mut mapped = vec![0i32; n];
    let mut selected = vec![-1i32; n];
    let mut max_stat = vec![0.0f32; if o.max_stat_winner { n } else { 0 }];
    let unknown_stat = o.max_stat_winner && o.do_unknown_stat;
    let mut left = vec![1.0f32; if unknown_stat { n } else { 0 }];
    // (vertex, label), for the report
    let mut points: Vec<(i32, i32)> = Vec::new();
    for k in 0..o.nlabels() {
        let Some(file) = o.label(g, k) else {
            return Err(r.crash());
        };
        let _ = writeln!(r.out, "{k:2} reading {file}");
        let Some(label) = label_read(g, r.env, r.out, r.err, dir, Some(subject.as_bytes()), &file)?
        else {
            return Err(fail(r, &format!("ERROR: reading {file}")));
        };
        if hemi.len() + 1 >= HEMI_ROOM {
            g.notices.add(
                &FS_1940,
                format!("{NAME}: a hemisphere's name of {} bytes, 15 or more, does not fit FreeSurfer's buffer", hemi.len()),
            );
            if g.notices.reproduce() {
                return Err(r.overflow());
            }
        }
        let (name, file) = label_name(&file, hemi);
        let index = ctab_find_name(g, ctab, name.as_bytes());
        let entry = usize::try_from(index)
            .ok()
            .and_then(|k| ctab.entries.get(k))
            .and_then(Option::as_ref);
        let Some(entry) = entry else {
            let table = String::from_utf8_lossy(&ctab.fname).into_owned();
            return Err(fail(r, &format!("ERROR: {name} not found in CTAB {table}")));
        };
        let annot = ctab_annotation_at_index(g, r.err, ctab, index).unwrap_or(0);
        let _ = writeln!(
            r.out,
            "   {index} {annot} {} ({} {} {} {})",
            String::from_utf8_lossy(&entry.name),
            entry.ri,
            entry.gi,
            entry.bi,
            entry.ai
        );
        let count = usize::try_from(label.n_points).unwrap_or(0);
        for (p, lv) in label.lv.iter().take(count).enumerate() {
            let v = match usize::try_from(lv.vno) {
                Ok(v) if v < n => v,
                Ok(v) if v == n => {
                    // FS-1648: FreeSurfer's check lets it pass and writes past its arrays (an
                    // abort, or vertex 0's record changed, as its memory falls): left out
                    g.notices.add(
                        &FS_1648,
                        format!("{NAME}: {file}: vertex {v} of a surface of {n} vertices"),
                    );
                    if g.notices.reproduce() {
                        continue;
                    }
                    return Err(out_of_range(r, file, p, lv.vno));
                }
                _ => return Err(out_of_range(r, file, p, lv.vno)),
            };
            mapped[v] += 1;
            if o.verbose && points.last() != Some(&(lv.vno, k as i32)) {
                points.push((lv.vno, k as i32));
            }
            if o.do_label_thresh && !o.do_unknown_stat && f64::from(lv.stat) < o.label_thresh {
                continue;
            }
            if o.max_stat_winner {
                if unknown_stat {
                    left[v] = sub(left[v], lv.stat);
                }
                let stat = max_stat[v];
                if lv.stat < stat {
                    if o.verbose {
                        let _ = writeln!(
                            r.out,
                            "Keeping prior label for vtxno {v} (old_stat={} > this_stat={})",
                            cfmt::f(f64::from(stat), 6),
                            cfmt::f(f64::from(lv.stat), 6)
                        );
                    }
                    continue;
                }
                max_stat[v] = lv.stat;
            }
            selected[v] = k as i32;
            nhits[v] += 1;
            mris.vertex_mut(v).annotation = annot;
        }
    }
    if let Some(name) = &o.new_ctab_file
        && ctab_write_file_ascii(g, r.out, r.err, dir, ctab, name) != NO_ERROR
    {
        unwritten.push(name.clone());
    }
    let mut winners = 0;
    if unknown_stat && !o.do_label_thresh {
        let _ = writeln!(
            r.out,
            "\nApply unknown stat ... (annot_unknown={annot_unknown} (0))"
        );
        for v in 0..n {
            let wins = left[v] > max_stat[v];
            if mapped[v] == 0 || !wins {
                continue;
            }
            if o.verbose {
                let _ = writeln!(
                    r.out,
                    "unknown-stat-winner: vtxno={v}, unknown-stat={}, maxlabel-stat={}",
                    cfmt::f(f64::from(left[v]), 6),
                    cfmt::f(f64::from(max_stat[v]), 6)
                );
            }
            mris.vertex_mut(v).annotation = annot_unknown;
            winners += 1;
            nhits[v] = 0;
            selected[v] = -1;
        }
    }
    report(g, r, &mapped, &selected, points)?;
    if winners > 0 {
        let _ = writeln!(r.out, "Found {winners} unknown stat winners!!!");
    }
    let _ = write!(r.out, "**********************************************\n\n");
    Ok(nhits)
}

/// A label's point outside the surface: status 1.
fn out_of_range(r: &mut Run, file: &str, p: usize, vno: i32) -> Fatal {
    fail(
        r,
        &format!("ERROR: {file}, n={p}, vertex {vno} out of range"),
    )
}

/// The report of the vertices of more than one label: each one's labels (by their places on the
/// command line) and the one chosen; the number of vertices without a label. A line of 1,024 bytes
/// or more ends FreeSurfer (FS-1940).
fn report(
    g: &mut Globals,
    r: &mut Run,
    mapped: &[i32],
    selected: &[i32],
    mut points: Vec<(i32, i32)>,
) -> Result<(), Fatal> {
    let _ = write!(
        r.out,
        "\n\n****** Vertices Mapped To Multiple Labels ******\n"
    );
    // (each vertex's labels in their order; without `--noverbose`'s report none are kept)
    points.retain(|&(v, _)| mapped[v as usize] > 1);
    points.sort_unstable();
    points.dedup();
    for labels in points.chunk_by(|a, b| a.0 == b.0) {
        let v = labels[0].0;
        let mut line = format!("vertex #{v:8} mapped to {} labels: ", mapped[v as usize]);
        for (k, (_, label)) in labels.iter().enumerate() {
            line += if k > 0 { ", " } else { " " };
            line += &label.to_string();
        }
        if line.len() >= REPORT_ROOM {
            g.notices.add(
                &FS_1940,
                format!("{NAME}: the report's line of a vertex of {} labels does not fit FreeSurfer's buffer of {REPORT_ROOM} bytes", labels.len()),
            );
            if g.notices.reproduce() {
                return Err(r.overflow());
            }
        }
        let _ = writeln!(r.out, "{line} (label {} selected)", selected[v as usize]);
    }
    let unmapped = mapped.iter().filter(|&&m| m == 0).count();
    let _ = writeln!(
        r.out,
        "Found {unmapped} unmapped vertices out of {}",
        mapped.len()
    );
    Ok(())
}

/// `dilate_label_into_unknown(mris, annot)`: passes over the vertices, each vertex of `annot` giving
/// it to its neighbours without an annotation (0), those met later in the pass growing on, until a
/// pass changes none (at most 1,001). FS-1944: the table's entry 0, given to the vertices without a
/// label, is unknown too, whatever its colour, by default.
fn dilate(g: &mut Globals, r: &mut Run, mris: &mut Mris, annot: i32, unknown: i32) {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let fix = !g.notices.reproduce();
    let mut coloured = false;
    let mut iter = 0;
    loop {
        let mut changed = 0;
        for vno in 0..n {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || v.annotation != annot {
                continue;
            }
            for k in 0..usize::try_from(mris.topology(vno).vnum).unwrap_or(0) {
                let w = mris.topology(vno).v.as_deref().map_or(0, |v| v[k]) as usize;
                let vn = mris.vertex(w);
                if vn.ripflag != 0 {
                    continue;
                }
                if vn.annotation != 0 {
                    if vn.annotation != unknown || annot == unknown {
                        continue;
                    }
                    coloured = true;
                    if !fix {
                        continue;
                    }
                }
                changed += 1;
                mris.vertex_mut(w).annotation = annot;
            }
        }
        let _ = writeln!(r.out, "iter {}: {changed} annots changed", iter + 1);
        if changed == 0 {
            break;
        }
        iter += 1;
        if iter > PASSES {
            break;
        }
    }
    if coloured {
        g.notices.add(
            &FS_1944,
            format!("{NAME}: --dilate-into-unknown with a colour table whose entry 0 has a colour (annotation {unknown}): FreeSurfer grows the label only into vertices without an annotation (0)"),
        );
    }
}
