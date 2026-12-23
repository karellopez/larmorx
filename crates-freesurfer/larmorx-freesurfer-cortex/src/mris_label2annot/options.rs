// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_label2annot`'s command line (`parse_commandline`, `check_options`, `print_usage`,
//! `print_help`, `print_version`): its options in order, the checks of what was given, the colour
//! table read and, without `--l`, the label files found by the table's names.

use std::io::Write;

use larmorx_core::defects::{FS_1649, FS_1940, FS_1941, FS_1942, FS_1943, FS_1946};
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_single_dash};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::colortab::{
    CTAB_VERSION_TO_WRITE, ctab_alloc, ctab_annotation_at_index, ctab_find_name, ctab_read_ascii,
};
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_mri::ctab::{ColorTable, ColorTableEntry};

use super::main::NAME;
use crate::cmdline::{scan_d, scan_lf};
use crate::program::Run;

/// `LabelFiles[1000]`: the room for label files.
const LABEL_ROOM: usize = 1000;
/// `tmpstr[1000]`: the room of a file's name.
pub const NAME_ROOM: usize = 1000;
const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");

/// The label files (`LabelFiles`, `nlabels`).
#[derive(Default)]
pub struct Labels {
    names: Vec<String>,
}

/// The call's settings.
pub struct Options {
    pub subject: Option<String>,
    pub hemi: Option<String>,
    pub ctab_file: Option<String>,
    pub new_ctab_file: Option<String>,
    pub annot_name: Option<String>,
    pub annot_path: Option<String>,
    pub nhits_file: Option<String>,
    pub labels: Labels,
    pub label_dir: Option<String>,
    pub label_dir_default: bool,
    pub surf_name: String,
    pub sdir: String,
    pub map_unhit: bool,
    pub max_stat_winner: bool,
    pub do_unknown_stat: bool,
    pub do_label_thresh: bool,
    pub label_thresh: f64,
    pub verbose: bool,
    pub check_only: bool,
    pub dilate_name: Option<String>,
    /// `dilate_label_annot`.
    pub dilate_annot: i32,
    debug: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            subject: None,
            hemi: None,
            ctab_file: None,
            new_ctab_file: None,
            annot_name: None,
            annot_path: None,
            nhits_file: None,
            labels: Labels::default(),
            label_dir: None,
            label_dir_default: false,
            surf_name: "orig".to_owned(),
            sdir: String::new(),
            map_unhit: true,
            max_stat_winner: false,
            do_unknown_stat: false,
            do_label_thresh: false,
            label_thresh: 0.0,
            verbose: true,
            check_only: false,
            dilate_name: None,
            dilate_annot: 0,
            debug: false,
        }
    }
}

impl Options {
    /// `nlabels`.
    pub fn nlabels(&self) -> usize {
        self.labels.names.len()
    }

    /// `LabelFiles[nlabels++] = name`. FS-1649: the 1,001st name and the next two are FreeSurfer's
    /// `SUBJECTS_DIR`, `hemi` and `subject` (`reproduce`), the ones after its buffer of names.
    fn add_label(&mut self, g: &mut Globals, name: String) {
        let k = self.nlabels();
        if k == LABEL_ROOM {
            g.notices.add(
                &FS_1649,
                format!("{NAME}: more than {LABEL_ROOM} label files, FreeSurfer's room for them"),
            );
        }
        if g.notices.reproduce() {
            match k.checked_sub(LABEL_ROOM) {
                Some(0) => self.sdir.clone_from(&name),
                Some(1) => self.hemi = Some(name.clone()),
                Some(2) => self.subject = Some(name.clone()),
                _ => {}
            }
        }
        self.labels.names.push(name);
    }

    /// `LabelFiles[k]` when it is read: `None` where FreeSurfer reads an address from its buffer
    /// of names (`reproduce`).
    pub fn label(&self, g: &Globals, k: usize) -> Option<String> {
        if k >= LABEL_ROOM && g.notices.reproduce() {
            return match k - LABEL_ROOM {
                0 => Some(self.sdir.clone()),
                1 => self.hemi.clone(),
                2 => self.subject.clone(),
                _ => None,
            };
        }
        self.labels.names.get(k).cloned()
    }
}

/// `print_usage()`.
fn print_usage(g: &Globals, r: &mut Run) {
    let _ = r
        .out
        .write_all(USAGE.replace("{progname}", &g.progname).as_bytes());
    let _ = writeln!(r.out, "{}", get_version());
    let _ = r.out.flush();
    let _ = writeln!(r.out);
}

/// `usage_exit()`: the usage, status 1.
pub fn usage_exit(g: &Globals, r: &mut Run) -> Fatal {
    print_usage(g, r);
    Fatal::Exit(1)
}

/// A line on standard output, then status 1.
pub fn fail(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.out, "{text}");
    Fatal::Exit(1)
}

/// `parse_commandline(argc, argv)`: every option in turn (`--debug` prints each one after it, with
/// the number of arguments left); an option that lacks its value ends with status 255, an unknown
/// one too.
pub fn parse(
    g: &mut Globals,
    r: &mut Run,
    env: &mut Environment,
    args: &[String],
) -> Result<Options, Fatal> {
    let mut o = Options::default();
    let mut k = 0;
    while k < args.len() {
        let option = args[k].as_str();
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", args.len() - k);
        }
        k += 1;
        let next = args.get(k).cloned();
        let mut value = |r: &mut Run| match &next {
            Some(v) => {
                k += 1;
                Ok(v.clone())
            }
            None => Err(cmd_arg_n_err(r.err, option, 1)),
        };
        match option {
            "--help" => {
                print_usage(g, r);
                let _ = r.out.write_all(HELP.as_bytes());
                return Err(Fatal::Exit(1));
            }
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                return Err(Fatal::Exit(1));
            }
            "--debug" => o.debug = true,
            "--checkopts" => o.check_only = true,
            "--nocheckopts" => o.check_only = false,
            "--no-unknown" => o.map_unhit = false,
            "--ldir-default" => o.label_dir_default = true,
            "--noverbose" => o.verbose = false,
            "--maxstatwinner" => o.max_stat_winner = true,
            "--do-unknown-stat" => o.do_unknown_stat = true,
            "--dilate-into-unknown" => {
                if next.is_none() {
                    // FS-1942: the label's name is a NULL: "(null)", and no dilation
                    g.notices.add(
                        &FS_1942,
                        format!("{NAME}: option '{option}' without its value"),
                    );
                    if !g.notices.reproduce() {
                        return Err(cmd_arg_n_err(r.err, option, 1));
                    }
                }
                let _ = writeln!(
                    r.out,
                    "dilating label {} into bordering unknown vertices",
                    next.as_deref().unwrap_or("(null)")
                );
                o.dilate_name.clone_from(&next);
                k += 1;
            }
            "--s" | "--subject" => o.subject = Some(value(r)?),
            "--h" | "--hemi" => o.hemi = Some(value(r)?),
            "--ctab" | "--l" => {
                let name = value(r)?;
                if fio_file_exists_readable(g, r.dir, &name) == 0 {
                    return Err(fail(r, &format!("ERROR: cannot find or read {name}")));
                }
                if option == "--l" {
                    o.add_label(g, name);
                } else {
                    o.ctab_file = Some(name);
                }
            }
            "--prn-ctab" => o.new_ctab_file = Some(value(r)?),
            "--thresh" => {
                let text = value(r)?;
                o.label_thresh = scan_lf(g, &text).unwrap_or(o.label_thresh);
                o.do_label_thresh = true;
            }
            "--offset" => {
                let text = value(r)?;
                let _ = scan_d(g, &text);
                offset(g, &mut o);
            }
            "--sd" => env.set("SUBJECTS_DIR", value(r)?),
            "--ldir" => o.label_dir = Some(value(r)?),
            "--surf" => o.surf_name = value(r)?,
            "--a" | "--annot" => o.annot_name = Some(value(r)?),
            "--annot-path" => o.annot_path = Some(value(r)?),
            "--nhits" => o.nhits_file = Some(value(r)?),
            _ => {
                let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                if cmd_single_dash(option) {
                    let _ = writeln!(r.err, "       Did you really mean -{option} ?");
                }
                return Err(Fatal::Exit(255));
            }
        }
    }
    Ok(o)
}

/// `--offset`: the number is used by nothing (the labels are found in the table by their names);
/// FS-1943: FreeSurfer turns the threshold on with it (`DoLabelThresh`), at 0 unless `--thresh`
/// gives another.
fn offset(g: &mut Globals, o: &mut Options) {
    if !o.do_label_thresh {
        g.notices.add(
            &FS_1943,
            format!("{NAME}: --offset also turns the threshold of the labels' values on"),
        );
        o.do_label_thresh = g.notices.reproduce();
    }
}

/// `check_options()`: what must be given, `SUBJECTS_DIR`, the colour table (`Reading ctab <file>`),
/// `--dilate-into-unknown`'s label in it, and without `--l` the label files of the table's names
/// with the table of only these ([`from_table`]).
pub fn check(
    g: &mut Globals,
    r: &mut Run,
    env: &Environment,
    o: &mut Options,
) -> Result<ColorTable, Fatal> {
    let dir = r.dir;
    if o.subject.is_none() {
        return Err(fail(r, "ERROR: need to specify subject"));
    }
    if o.hemi.is_none() {
        return Err(fail(r, "ERROR: need to specify hemi"));
    }
    let Some(file) = o.ctab_file.clone() else {
        return Err(fail(r, "ERROR: need to specify color table file"));
    };
    if o.annot_name.is_some() && o.annot_path.is_some() {
        return Err(fail(r, "ERROR: cannot spec both --annot and --annot-path"));
    }
    if o.annot_name.is_none() && o.annot_path.is_none() {
        return Err(fail(r, "ERROR: need to specify annotation name"));
    }
    let Some(sdir) = env.get("SUBJECTS_DIR") else {
        return Err(fail(r, "ERROR: SUBJECTS_DIR not defined in environment"));
    };
    o.sdir = sdir.to_string_lossy().into_owned();
    let _ = writeln!(r.out, "Reading ctab {file}");
    let Some(ctab) = ctab_read_ascii(g, r.out, r.err, dir, &file) else {
        return Err(fail(r, &format!("ERROR: reading {file}")));
    };
    if let Some(name) = o.dilate_name.clone() {
        let index = ctab_find_name(g, &ctab, name.as_bytes());
        if index < 0 {
            // FS-1942: FreeSurfer goes on with annotation 0, unknown grown into unknown, 1,001 times
            g.notices.add(
                &FS_1942,
                format!("{NAME}: --dilate-into-unknown {name}: not in the colour table {file}"),
            );
            if !g.notices.reproduce() {
                return Err(fail(r, &format!("ERROR: {name} not found in CTAB {file}")));
            }
        }
        o.dilate_annot = ctab_annotation_at_index(g, r.err, &ctab, index).unwrap_or(0);
        let _ = writeln!(
            r.out,
            "label {name} maps to index {index}, annot {:x}",
            o.dilate_annot
        );
    }
    let _ = writeln!(r.out, "Number of ctab entries {}", ctab.nentries());
    if o.nlabels() != 0 {
        return Ok(ctab);
    }
    from_table(g, r, env, o, &ctab)
}

/// The labels without `--l`: for each named entry of the table, the file
/// `<folder>/<hemi>.<name>.label` (`--ldir`'s folder, the working one by default, the subject's
/// `label` with `--ldir-default`) when it is readable, printed with the entry's number. The table
/// returned holds entry 0 (`unknown`, no colour) and these entries from 1 on; its other places are
/// FreeSurfer's random colours (FS-1946: left out by default), and it has no place for the last
/// when every entry has a file (FS-1941: a crash).
fn from_table(
    g: &mut Globals,
    r: &mut Run,
    env: &Environment,
    o: &mut Options,
    ctab: &ColorTable,
) -> Result<ColorTable, Fatal> {
    let dir = r.dir;
    let _ = writeln!(r.out, "INFO: no labels specified, generating from ctab");
    let folder = if o.label_dir_default {
        let name = format!("{}/{}/label", o.sdir, o.subject.as_deref().unwrap_or(""));
        fits(g, r, name)?
    } else {
        o.label_dir.clone().unwrap_or_else(|| ".".to_owned())
    };
    let mut short = if g.notices.reproduce() {
        ctab_alloc(g, env, r.out, r.err, ctab.nentries())?.unwrap_or_default()
    } else {
        unknown_only()
    };
    for (n, e) in ctab.entries.iter().enumerate() {
        let Some(e) = e else { continue };
        if e.name.is_empty() {
            continue;
        }
        let name = format!(
            "{folder}/{}.{}.label",
            o.hemi.as_deref().unwrap_or(""),
            String::from_utf8_lossy(&e.name)
        );
        let name = cut(g, r, name);
        if fio_file_exists_readable(g, dir, &name) == 0 {
            continue;
        }
        let _ = writeln!(r.out, "{n:2} {name}");
        o.add_label(g, name);
        let k = o.nlabels();
        if k >= ctab.entries.len() {
            // FS-1941: FreeSurfer writes the entry through an address past its table
            g.notices.add(
                &FS_1941,
                format!("{NAME}: every entry of the colour table has its label file: the table of the labels has no place for the last"),
            );
            if g.notices.reproduce() {
                return Err(r.crash());
            }
        }
        let mut entry = e.clone();
        entry.count = 0;
        if k < short.entries.len() {
            entry.tissue_type = short.entries[k].as_ref().map_or(0, |s| s.tissue_type);
            short.entries[k] = Some(entry);
        } else {
            short.entries.push(Some(entry));
        }
    }
    let used = o.nlabels() + 1;
    if ctab.entries.len() > used {
        g.notices.add(
            &FS_1946,
            format!(
                "{NAME}: {} places of the labels' colour table have no label: FreeSurfer writes random colours there (another file in every run)",
                ctab.entries.len() - used
            ),
        );
    }
    Ok(short)
}

/// The labels' table before its labels: `unknown`, without a colour, at place 0.
fn unknown_only() -> ColorTable {
    let unknown = ColorTableEntry {
        name: b"unknown".to_vec(),
        ri: 0,
        gi: 0,
        bi: 0,
        ai: 0,
        rf: 0.0,
        gf: 0.0,
        bf: 0.0,
        af: 0.0,
        tissue_type: 0,
        count: 0,
    };
    ColorTable {
        entries: vec![Some(Box::new(unknown))],
        fname: b"none".to_vec(),
        version: CTAB_VERSION_TO_WRITE,
        ..ColorTable::default()
    }
}

/// `sprintf(tmpstr, ...)`: FS-1940, a name of 1,000 bytes or more ends FreeSurfer (its checked
/// buffer); larmorx keeps the whole name by default.
pub fn fits(g: &mut Globals, r: &mut Run, name: String) -> Result<String, Fatal> {
    if name.len() < NAME_ROOM {
        return Ok(name);
    }
    note_length(g, name.len());
    if g.notices.reproduce() {
        return Err(r.overflow());
    }
    Ok(name)
}

/// `snprintf(tmpstr, 1000, ...)`: `check_options: Truncation on line 626` on standard error and the
/// name cut to 999 bytes (`reproduce`); whole by default (FS-1940).
fn cut(g: &mut Globals, r: &mut Run, name: String) -> String {
    if name.len() < NAME_ROOM {
        return name;
    }
    note_length(g, name.len());
    if !g.notices.reproduce() {
        return name;
    }
    // (`std::cerr`: the standard output flushed first)
    let _ = r.out.flush();
    let _ = writeln!(r.err, "check_options: Truncation on line 626");
    String::from_utf8_lossy(&name.as_bytes()[..NAME_ROOM - 1]).into_owned()
}

/// FS-1940's notice.
fn note_length(g: &mut Globals, len: usize) {
    g.notices.add(
        &FS_1940,
        format!("{NAME}: a file's name of {len} bytes, {NAME_ROOM} or more, does not fit FreeSurfer's buffer"),
    );
}
