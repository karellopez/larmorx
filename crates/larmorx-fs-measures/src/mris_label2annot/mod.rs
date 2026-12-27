// SPDX-License-Identifier: Apache-2.0
//! `mris_label2annot` (`specs/mris_label2annot.md`): several labels of a surface joined into one annotation.
//!
//! FreeSurfer keeps a number for every label and every vertex; here a vertex keeps what it needs, and the labels that share it are listed at the end.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{
    FS_1648, FS_1649, FS_1940, FS_1941, FS_1942, FS_1943, FS_1944, FS_1945, FS_1946,
};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::{has_folder, path_of};
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::{ColorTable, ColorTableEntry, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::names::last_part;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_volumes::formats::AnyFormat;

use crate::about;
use crate::annotation::{self, Annotation};
use crate::held::held;

const PROGRAM: &[u8] = b"mris_label2annot";
const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
/// The labels FreeSurfer has room for, and its buffers for a name, a hemisphere and a line.
const MOST: usize = 1000;
const NAME: usize = 1000;
const SIDE: usize = 15;
const LINE: usize = 1024;
/// The passes of `--dilate-into-unknown`.
const PASSES: i32 = 1001;

#[derive(Debug, Default)]
struct Options {
    subject: Option<Vec<u8>>,
    hemisphere: Option<Vec<u8>>,
    surface: Option<Vec<u8>>,
    table: Option<Vec<u8>>,
    labels: Vec<Vec<u8>>,
    folder: Option<Vec<u8>>,
    own_folder: bool,
    name: Option<Vec<u8>>,
    path: Option<Vec<u8>>,
    limited: bool,
    /// (in double precision: a value of 0.35 as a label's file has it is below)
    limit: f64,
    offset: bool,
    largest: bool,
    unknown_wins: bool,
    leave: bool,
    dilate: Option<Option<Vec<u8>>>,
    counts: Option<Vec<u8>>,
    print: Option<Vec<u8>>,
    quiet: bool,
    debug: bool,
    check: bool,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    if left.len() <= 1 {
        p.put_out(USAGE);
        return Ok(1);
    }
    held(p, |p| run(p, argv, &left[1..]))
}

fn f(v: impl Into<f64>) -> String {
    String::from_utf8_lossy(&sprintf_f64(b"%f", v.into())).into_owned()
}

/// `ERROR: ...` on standard output, and the status.
fn refuse(p: &mut Process, parts: &[&[u8]]) -> Stop {
    p.put_out(&[b"ERROR: ", &parts.concat()[..], b"\n"].concat());
    Stop::Exit(1)
}

fn readable(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    if std::fs::File::open(path_of(name)).is_ok() {
        return Ok(());
    }
    Err(refuse(p, &[b"cannot find or read ", name]))
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        if o.debug {
            p.put_out(format!("{} ", rest.len()).as_bytes());
            p.put_out(&[&arg[..], b"\n"].concat());
        }
        rest = after;
        let last = rest.is_empty();
        let mut one = |p: &mut Process| -> Result<Vec<u8>, Stop> {
            let Some((v, more)) = rest.split_first() else {
                p.put_err(&about::lacking(arg, 1));
                return Err(Stop::Exit(255));
            };
            rest = more;
            Ok(v.clone())
        };
        match &arg[..] {
            b"--help" => {
                p.put_out(USAGE);
                p.put_out(HELP);
                return Err(Stop::Exit(1));
            }
            b"--version" => {
                p.put_out(b"8.2.0\n");
                return Err(Stop::Exit(1));
            }
            b"--debug" => o.debug = true,
            b"--checkopts" => o.check = true,
            b"--nocheckopts" => o.check = false,
            b"--noverbose" => o.quiet = true,
            b"--maxstatwinner" => o.largest = true,
            b"--do-unknown-stat" => o.unknown_wins = true,
            b"--no-unknown" => o.leave = true,
            b"--ldir-default" => o.own_folder = true,
            b"--s" | b"--subject" => o.subject = Some(one(p)?),
            b"--h" | b"--hemi" => o.hemisphere = Some(one(p)?),
            b"--sd" => {
                let v = one(p)?;
                p.fsenv_set_subjects_dir(&v);
            }
            b"--surf" => o.surface = Some(one(p)?),
            b"--ctab" => {
                let v = one(p)?;
                readable(p, &v)?;
                o.table = Some(v);
            }
            b"--l" => {
                let v = one(p)?;
                readable(p, &v)?;
                o.labels.push(v);
            }
            b"--ldir" => o.folder = Some(one(p)?),
            b"--a" | b"--annot" => o.name = Some(one(p)?),
            b"--annot-path" => o.path = Some(one(p)?),
            b"--thresh" => {
                let v = one(p)?;
                (o.limited, o.limit) = (true, sscanf_f64(&v).unwrap_or(o.limit));
            }
            b"--offset" => {
                let v = one(p)?;
                let _ = sscanf_i32(&v);
                o.offset = true;
            }
            b"--nhits" => o.counts = Some(one(p)?),
            b"--prn-ctab" => o.print = Some(one(p)?),
            b"--dilate-into-unknown" => {
                let v = if last && p.mode().reproduce() {
                    p.note(&FS_1942, "no label dilated");
                    None
                } else {
                    if last {
                        p.note(&FS_1942, "the missing value's message");
                    }
                    Some(one(p)?)
                };
                let shown = v.as_deref().unwrap_or(b"(null)");
                p.put_out(
                    &[
                        b"dilating label ",
                        shown,
                        b" into bordering unknown vertices\n",
                    ]
                    .concat(),
                );
                o.dilate = Some(v);
            }
            _ => {
                p.put_err(&about::unknown_option(arg));
                return Err(Stop::Exit(255));
            }
        }
    }
    if o.offset && !o.limited {
        if p.mode().reproduce() {
            p.note(&FS_1943, "a threshold of 0");
            o.limited = true;
        } else {
            p.note(&FS_1943, "no threshold");
        }
    }
    let lacks = |p: &mut Process, what: &[u8]| refuse(p, &[b"need to specify ", what]);
    if o.subject.is_none() {
        return Err(lacks(p, b"subject"));
    }
    if o.hemisphere.is_none() {
        return Err(lacks(p, b"hemi"));
    }
    if o.table.is_none() {
        return Err(lacks(p, b"color table file"));
    }
    if o.name.is_some() && o.path.is_some() {
        return Err(refuse(p, &[b"cannot spec both --annot and --annot-path"]));
    }
    if o.name.is_none() && o.path.is_none() {
        return Err(lacks(p, b"annotation name"));
    }
    if p.env.get("SUBJECTS_DIR").is_none() {
        return Err(refuse(p, &[b"SUBJECTS_DIR not defined in environment"]));
    }
    Ok(o)
}

/// FS-1940: a text longer than FreeSurfer's buffer for it.
fn long(p: &mut Process, is: bool) -> Result<(), Stop> {
    if !is {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1940, "FreeSurfer's abort");
        p.put_err(b"*** buffer overflow detected ***: terminated\n");
        return Err(Stop::Exit(134));
    }
    p.note(&FS_1940, "a long text kept whole");
    Ok(())
}

/// The first entry of a name, letter case aside.
fn named(t: &ColorTable, name: &[u8]) -> Option<usize> {
    t.entries.iter().position(|e| {
        e.as_ref()
            .is_some_and(|e| e.name.eq_ignore_ascii_case(name))
    })
}

/// An entry's colour as an annotation's number.
fn colour(e: &ColorTableEntry) -> i32 {
    e.rgbai[0] | e.rgbai[1] << 8 | e.rgbai[2] << 16
}

/// What each vertex got.
struct Vertices {
    annotation: Vec<i32>,
    /// The labels that gave it theirs, those that hold it, the one chosen.
    hits: Vec<i32>,
    mapped: Vec<i32>,
    chosen: Vec<i32>,
    best: Vec<f32>,
    rest: Vec<f32>,
    /// Every point: its vertex and its label.
    points: Vec<(u32, u32)>,
    /// The vertices that "unknown" won.
    winners: usize,
}

fn run(p: &mut Process, argv: &[Vec<u8>], args: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut o = parse(p, args)?;
    if o.labels.len() > MOST {
        if p.mode().reproduce() {
            p.note(&FS_1649, "FreeSurfer's settings written over");
            let more = o.labels.split_off(MOST);
            let mut more = more.into_iter();
            if let Some(v) = more.next() {
                p.fsenv_set_subjects_dir(&v);
            }
            o.hemisphere = more.next().or(o.hemisphere);
            o.subject = more.next().or(o.subject);
        } else {
            p.note(&FS_1649, "every label read");
        }
    }
    let side = o.hemisphere.clone().unwrap_or_default();
    long(p, side.len() >= SIDE)?;
    let file = o.table.clone().unwrap_or_default();
    p.put_out(&[b"Reading ctab ", &file[..], b"\n"].concat());
    let Some(mut table) = p.ctab_read_ascii(&file) else {
        return Err(refuse(p, &[b"reading ", &file]));
    };
    let mut dilated = None;
    if let Some(Some(name)) = &o.dilate {
        let k = named(&table, name);
        let number = k.and_then(|k| table.entries[k].as_ref()).map_or(0, colour);
        if k.is_none() {
            if !p.mode().reproduce() {
                p.note(&FS_1942, "an error");
                return Err(refuse(p, &[name, b" not found in CTAB ", &file]));
            }
            p.note(&FS_1942, "passes that change nothing");
            p.error_printf(codes::BAD_PARM, b"CTABannotationAtIndex: index -1 was OOB");
        }
        p.put_out(&[b"label ", &name[..]].concat());
        let k = k.map_or(-1, |k| k as i32);
        p.put_out(format!(" maps to index {k}, annot {number:x}\n").as_bytes());
        dilated = Some(number);
    }
    p.put_out(format!("Number of ctab entries {}\n", table.entries.len()).as_bytes());
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    let subject = o.subject.clone().unwrap_or_default();
    let home = [&subjects[..], b"/", &subject].concat();
    if o.labels.is_empty() {
        table = from_table(p, &mut o, &table, &home, &side)?;
    }
    for l in &o.labels {
        long(p, l.len() >= NAME)?;
    }
    if o.check {
        return Ok(0);
    }
    describe(p, &o, argv, &subjects, &file);
    if !path_of(&home).is_dir() {
        return Err(refuse(p, &[b"cannot find ", &home]));
    }
    let to = match (&o.path, &o.name) {
        (Some(path), _) => path.clone(),
        (_, name) => {
            let name = name.clone().unwrap_or_default();
            let to = [&home[..], b"/label/", &side, b".", &name, b".annot"].concat();
            if path_of(&to).exists() {
                return Err(refuse(p, &[&to, b" already exists"]));
            }
            to
        }
    };
    let name = o.surface.clone().unwrap_or_else(|| b"orig".to_vec());
    let from = [&home[..], b"/surf/", &side, b".", &name].concat();
    p.put_out(&[b"Loading ", &from[..], b"\n"].concat());
    let Some(s) = mris_read(p, &from, true)? else {
        return Ok(1);
    };
    p.set_atable_from_ctable(Some(&table));
    p.put_out(b"convert labels to annotation with label2annotationV2() ...\n");
    let n = s.position.len();
    let mut on = Vertices {
        annotation: vec![0; n],
        hits: vec![0; n],
        mapped: vec![0; n],
        chosen: vec![-1; n],
        best: vec![0.0; n],
        rest: vec![1.0; n],
        points: Vec::new(),
        winners: 0,
    };
    for (k, l) in o.labels.iter().enumerate() {
        give(p, &o, &mut on, &table, k, l, &subject, &side)?;
    }
    let mut status = 0;
    let mut wrote = |p: &mut Process, done: bool| {
        if !done {
            if p.mode().reproduce() {
                p.note(&FS_1945, "status 0");
            } else {
                p.note(&FS_1945, "status 1");
                status = 1;
            }
        }
    };
    if let Some(file) = &o.print {
        let done = p.ctab_write_file_ascii(&table, file) == 0;
        wrote(p, done);
    }
    let zero = table
        .entries
        .first()
        .and_then(Option::as_ref)
        .map_or(-1, colour);
    if o.largest && o.unknown_wins && !o.limited {
        p.put_out(format!("\nApply unknown stat ... (annot_unknown={zero} (0))\n").as_bytes());
        let mut lines = String::new();
        for v in 0..n {
            if on.mapped[v] > 0 && on.rest[v] > on.best[v] {
                if !o.quiet {
                    lines.push_str(&format!(
                        "unknown-stat-winner: vtxno={v}, unknown-stat={}, maxlabel-stat={}\n",
                        f(on.rest[v]),
                        f(on.best[v])
                    ));
                }
                (on.annotation[v], on.hits[v], on.chosen[v]) = (zero, 0, -1);
                on.winners += 1;
            }
        }
        p.put_out(lines.as_bytes());
    }
    report(p, &o, &mut on)?;
    if !o.leave {
        p.put_out(b"Mapping unhit to unknown\n");
        let mut count = 0;
        for (a, _) in on
            .annotation
            .iter_mut()
            .zip(&on.hits)
            .filter(|(_, h)| **h == 0)
        {
            *a = zero;
            count += 1;
        }
        p.put_out(format!("Found {count} unhit vertices\n").as_bytes());
    }
    if let Some(number) = dilated {
        dilate(p, &s.mesh, &mut on.annotation, number, zero);
    }
    p.put_out(&[b"Writing annot to ", &to[..], b"\n"].concat());
    let a = Annotation {
        of: on.annotation,
        table: Some(table),
    };
    let done = annotation::write(p, &s, &a, &to)? == 0;
    wrote(p, done);
    if let Some(file) = &o.counts {
        let mut m = p.mri_alloc_sequence(n as i32, 1, 1, types::INT, 1)?;
        m.voxels = Some(on.hits.iter().flat_map(|v| v.to_le_bytes()).collect());
        let done = p.write_named(&mut m, file)? == 0;
        wrote(p, done);
    }
    Ok(status)
}

/// §1, without `--l`: the labels that the table names, and the table of them.
fn from_table(
    p: &mut Process,
    o: &mut Options,
    table: &ColorTable,
    home: &[u8],
    side: &[u8],
) -> Result<ColorTable, Stop> {
    p.put_out(b"INFO: no labels specified, generating from ctab\n");
    let folder = match &o.folder {
        _ if o.own_folder => [home, b"/label"].concat(),
        Some(d) => d.clone(),
        None => b".".to_vec(),
    };
    let count = table.entries.len();
    let theirs = if p.mode().reproduce() {
        p.ctab_alloc(count as i32)?
    } else {
        None
    };
    let mut lines = Vec::new();
    let unknown = ColorTableEntry {
        name: b"unknown".to_vec(),
        ..ColorTableEntry::default()
    };
    let mut entries = vec![Some(unknown)];
    for (k, e) in table.entries.iter().enumerate() {
        let Some(e) = e else {
            continue;
        };
        let file = [&folder[..], b"/", side, b".", &e.name, b".label"].concat();
        if std::fs::File::open(path_of(&file)).is_err() {
            continue;
        }
        if p.mode().reproduce() && file.len() >= NAME {
            p.note(&FS_1940, "a long name skipped");
            continue;
        }
        lines.extend_from_slice(format!("{k:2} ").as_bytes());
        lines.extend_from_slice(&[&file[..], b"\n"].concat());
        o.labels.push(file);
        entries.push(Some(e.clone()));
    }
    p.put_out(&lines);
    if entries.len() > count {
        p.note(
            &FS_1941,
            if p.mode().reproduce() {
                "FreeSurfer's crash"
            } else {
                "room made"
            },
        );
        if p.mode().reproduce() {
            return Err(Stop::Exit(139));
        }
    }
    let mut out = theirs.unwrap_or(ColorTable {
        fname: b"none".to_vec(),
        version: 2,
        ..ColorTable::default()
    });
    if entries.len() < count {
        let how = if p.mode().reproduce() {
            "entries of random colours"
        } else {
            "the labels' entries alone"
        };
        p.note(&FS_1946, how);
    }
    let kept = entries.len().min(out.entries.len());
    out.entries.splice(..kept, entries);
    Ok(out)
}

/// §2.1: the run described.
fn describe(p: &mut Process, o: &Options, argv: &[Vec<u8>], subjects: &[u8], table: &[u8]) {
    about::run(p, argv);
    let mut t = b"\n".to_vec();
    for (name, v) in [
        ("subject ", o.subject.as_deref()),
        ("hemi    ", o.hemisphere.as_deref()),
        ("SUBJECTS_DIR ", Some(subjects)),
        ("ColorTable ", Some(table)),
        ("AnnotName  ", o.name.as_deref()),
        ("AnnotPath  ", o.path.as_deref()),
        ("NHitsFile ", o.counts.as_deref()),
    ] {
        if let Some(v) = v {
            t.extend_from_slice(&[name.as_bytes(), v, b"\n"].concat());
        }
    }
    p.put_out(&t);
    p.put_out(
        format!(
            "nlables {}\nLabelThresh {} {}\n",
            o.labels.len(),
            i32::from(o.limited),
            f(o.limit)
        )
        .as_bytes(),
    );
}

/// §2.4: label `k` given to its vertices.
#[allow(clippy::too_many_arguments)]
fn give(
    p: &mut Process,
    o: &Options,
    on: &mut Vertices,
    table: &ColorTable,
    k: usize,
    file: &[u8],
    subject: &[u8],
    side: &[u8],
) -> Result<(), Stop> {
    p.put_out(&[format!("{k:2} reading ").as_bytes(), file, b"\n"].concat());
    let subject = (!has_folder(file)).then_some(subject);
    let read: Option<Label> = p.label_read(subject, file)?;
    let Some(label) = read else {
        return Err(refuse(p, &[b"reading ", file]));
    };
    let last = last_part(file);
    let whole = last
        .iter()
        .rposition(|&b| b == b'.')
        .map_or(last, |k| &last[..k]);
    let name = whole
        .strip_prefix(side)
        .and_then(|n| n.strip_prefix(b"."))
        .unwrap_or(whole);
    let Some((place, e)) = named(table, name).and_then(|k| Some((k, table.entries[k].as_ref()?)))
    else {
        return Err(refuse(p, &[name, b" not found in CTAB ", &table.fname]));
    };
    let number = colour(e);
    let [r, g, b, a] = e.rgbai;
    p.put_out(format!("{place:4} {number} ").as_bytes());
    p.put_out(&e.name);
    p.put_out(format!(" ({r} {g} {b} {a})\n").as_bytes());
    let n = on.annotation.len();
    let mut lines = String::new();
    for (i, q) in label.points().iter().enumerate() {
        let Some(v) = usize::try_from(q.vno).ok().filter(|&v| v < n) else {
            if q.vno == n as i32 {
                if p.mode().reproduce() {
                    p.note(&FS_1648, "the point left out");
                    continue;
                }
                p.note(&FS_1648, "an error");
            }
            p.put_out(lines.as_bytes());
            let base = file
                .iter()
                .rposition(|&b| b == b'.')
                .map_or(file, |k| &file[..k]);
            let what = format!(", n={i}, vertex {} out of range", q.vno);
            return Err(refuse(p, &[base, what.as_bytes()]));
        };
        on.mapped[v] += 1;
        on.points.push((v as u32, k as u32));
        if o.limited && !o.unknown_wins && f64::from(q.stat) < o.limit {
            continue;
        }
        if o.largest {
            if o.unknown_wins {
                on.rest[v] -= q.stat;
            }
            if q.stat < on.best[v] {
                if !o.quiet {
                    lines.push_str(&format!(
                        "Keeping prior label for vtxno {v} (old_stat={} > this_stat={})\n",
                        f(on.best[v]),
                        f(q.stat)
                    ));
                }
                continue;
            }
            on.best[v] = q.stat;
        }
        on.annotation[v] = number;
        on.hits[v] += 1;
        on.chosen[v] = k as i32;
    }
    p.put_out(lines.as_bytes());
    Ok(())
}

/// §2.7: the vertices of several labels.
fn report(p: &mut Process, o: &Options, on: &mut Vertices) -> Result<(), Stop> {
    p.put_out(b"\n\n****** Vertices Mapped To Multiple Labels ******\n");
    if !o.quiet {
        // (the labels of a vertex in their order, each once)
        on.points.sort_unstable();
        on.points.dedup();
        for list in on.points.chunk_by(|a, b| a.0 == b.0) {
            let v = list[0].0 as usize;
            if on.mapped[v] < 2 {
                continue;
            }
            let labels: Vec<String> = list.iter().map(|q| q.1.to_string()).collect();
            let line = format!(
                "vertex #{v:8} mapped to {} labels:  {} (label {} selected)\n",
                on.mapped[v],
                labels.join(", "),
                on.chosen[v]
            );
            long(p, line.len() > LINE)?;
            p.put_out(line.as_bytes());
        }
    }
    let n = on.mapped.len();
    let none = on.mapped.iter().filter(|&&m| m == 0).count();
    p.put_out(format!("Found {none} unmapped vertices out of {n}\n").as_bytes());
    let winners = on.winners;
    if winners > 0 {
        p.put_out(format!("Found {winners} unknown stat winners!!!\n").as_bytes());
    }
    p.put_out(&[&[b'*'; 46][..], b"\n\n"].concat());
    Ok(())
}

/// §2.9: a label's vertices give their annotation to the unknown ones beside them.
fn dilate(p: &mut Process, mesh: &Mesh, of: &mut [i32], number: i32, zero: i32) {
    let unknown = |a: i32, theirs: bool| a == 0 || (!theirs && a == zero);
    let theirs = p.mode().reproduce();
    let differs = zero != 0 && of.contains(&zero);
    if differs {
        p.note(
            &FS_1944,
            if theirs {
                "vertices of no annotation alone"
            } else {
                "the table's unknown vertices too"
            },
        );
    }
    for pass in 1..=PASSES {
        let mut changed = 0;
        for v in 0..of.len() {
            if of[v] != number {
                continue;
            }
            for &u in mesh.neighbours().of(v) {
                if unknown(of[u as usize], theirs) && of[u as usize] != number {
                    of[u as usize] = number;
                    changed += 1;
                }
            }
        }
        p.put_out(format!("iter {pass}: {changed} annots changed\n").as_bytes());
        if changed == 0 {
            break;
        }
    }
}
