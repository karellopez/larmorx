// SPDX-License-Identifier: Apache-2.0
//! Part 10's commands of the open fs.io probe (registration files' rest, labels, control points, the
//! annotation tables, point sets) with part 11's `lps` and part 12's `lcv`, and their print forms (the
//! probe's README, "Commands of part 10").

use larmorx_fs_core::io::regfile::RegisterInfo;
use larmorx_fs_core::labels::{Label, LabelPoint, Point, PointSet};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::part2::{dbits, fbits, getmat, getvg, ival, putmat, splitc, xstr};
use super::part4::make_case;
use super::part5::{FNV, fnv};
use super::part6::{putname, putxf};
use super::part9::table_of;
use super::part11::{fill, putdir};
use super::{Line, bad, hexbytes, slurp, spit, split_op, unhex};

/// The date's override variable (the creation times fixed).
const DATE: &[u8] = b"FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING";

fn here() -> String {
    std::env::current_dir()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `SUBJECTS_DIR` of the call.
fn subjects(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let t = l.tok(p)?;
    if t == "null" {
        p.env.remove(b"SUBJECTS_DIR");
        return Ok(());
    }
    let v = match t.strip_prefix("fx") {
        Some(h) => [here().as_bytes(), b"/", &unhex(h)].concat(),
        None => xstr(p, &t)?,
    };
    p.env.set(b"SUBJECTS_DIR", &v);
    Ok(())
}

pub(super) fn getlab(p: &mut Process, t: &str) -> Result<Option<Label>, Stop> {
    if t == "null" {
        return Ok(None);
    }
    let q = splitc(t.strip_prefix('L').unwrap_or_default(), ',');
    let max = q.first().map_or(-1, |n| ival(n));
    if max < 0 || q.len() != 8 + max as usize {
        return Err(bad(p, "a label's places"));
    }
    let mut label = Label {
        n_points: ival(q[1]),
        coords: ival(q[2]),
        name: xstr(p, q[3])?,
        subject: xstr(p, q[4])?,
        space: xstr(p, q[5])?,
        avg_stat: dbits(q[6]),
        ..Label::default()
    };
    if let Some(v) = q[7].strip_prefix('i') {
        label.vertex_index = Some(match max {
            0 => Vec::new(),
            _ => splitc(v, ':').iter().map(|x| ival(x)).collect(),
        });
    }
    for e in &q[8..] {
        let v = splitc(e, '/');
        if v.len() != 9 {
            return Err(bad(p, "a label place has 9 fields"));
        }
        label.places.push(LabelPoint {
            vno: ival(v[0]),
            x: fbits(v[1]),
            y: fbits(v[2]),
            z: fbits(v[3]),
            voxel: [ival(v[4]), ival(v[5]), ival(v[6])],
            deleted: ival(v[7]) as u8,
            stat: fbits(v[8]),
        });
    }
    Ok(Some(label))
}

pub(super) fn putlab(l: &mut Line, label: Option<&Label>) {
    let Some(a) = label else {
        l.out("null");
        return;
    };
    l.puti(a.places.len() as i64);
    l.puti(i64::from(a.n_points));
    l.puti(i64::from(a.coords));
    putname(l, Some(&a.name));
    putname(l, Some(&a.subject));
    l.out(&hexbytes(&a.space));
    putd(l, a.avg_stat);
    let place = |v: &LabelPoint| {
        let [x, y, z, s] = [v.x, v.y, v.z, v.stat].map(f32::to_bits);
        let [xv, yv, zv] = v.voxel;
        format!(
            "{}/{x:08x}/{y:08x}/{z:08x}/{xv}/{yv}/{zv}/{}/{s:08x}",
            v.vno, v.deleted
        )
    };
    let t = a.places.iter().map(place).collect::<Vec<_>>().join(";");
    if t.len() > 2000 {
        l.out(&format!("fnv{:016x}", fnv(t.as_bytes(), FNV)));
    } else {
        l.out(if t.is_empty() { "-" } else { &t });
    }
    match &a.vertex_index {
        None => l.out("-"),
        Some(v) if v.is_empty() => l.out("i"),
        Some(v) => {
            let t = v.iter().map(i32::to_string).collect::<Vec<_>>();
            l.out(&t.join(":"));
        }
    }
    putxf(l, a.linear.as_ref());
    putxf(l, a.inverse.as_ref());
}

/// Points: `-` or `p<x>/<y>/<z>` joined by `;`.
fn getpts(p: &mut Process, t: &str) -> Result<Vec<[f64; 3]>, Stop> {
    if t == "-" {
        return Ok(Vec::new());
    }
    let mut v = Vec::new();
    for e in splitc(t.strip_prefix('p').unwrap_or_default(), ';') {
        let q = splitc(e, '/');
        if q.len() != 3 {
            return Err(bad(p, "a point has three doubles"));
        }
        v.push([dbits(q[0]), dbits(q[1]), dbits(q[2])]);
    }
    Ok(v)
}

fn putd(l: &mut Line, v: f64) {
    l.putbits(&v.to_bits().to_le_bytes());
}

fn putpoint(l: &mut Line, p: &Point) {
    for v in [p.x, p.y, p.z, p.value] {
        putd(l, v);
    }
    l.puti(i64::from(p.index));
    l.puti(i64::from(p.count));
    l.out(&hexbytes(&p.labelname));
}

fn case(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let f = l.tok(p)?;
    make_case(p, &f)?;
    p.errno = 0;
    Ok(())
}

/// What a writer left: its value, `errno` and the folder `w`.
fn wrote(p: &Process, l: &mut Line, r: i32) {
    l.puti(i64::from(r));
    l.puti(i64::from(p.errno));
    putdir(l, "w", false);
}

/// `rpr`, `rwr`, `rrx`, `rwx`, `rrm`.
fn registers(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    let name = if c == "rpr" { None } else { l.getxn(p)? };
    let name = name.unwrap_or_default();
    let matrix = |p: &mut Process, l: &mut Line| -> Result<Matrix, Stop> {
        let t = l.tok(p)?;
        let m = getmat(p, &t)?;
        Ok(m.unwrap_or_else(|| Matrix::zeros(4, 4, MATRIX_REAL)))
    };
    match c {
        "rpr" | "rwr" => {
            let subject = l.getxn(p)?;
            let mut v = [0.0; 3];
            for v in &mut v {
                *v = fbits(&l.tok(p)?);
            }
            let m = matrix(p, l)?;
            let r = RegisterInfo {
                subject: subject.as_deref(),
                inplane: v[0],
                betplane: v[1],
                intensity: v[2],
                method: l.geti(p)? as i32,
            };
            if c == "rpr" {
                let r = p.regio_print_register(&r, &m);
                l.puti(i64::from(r));
                return Ok(());
            }
            case(p, l)?;
            let r = p.regio_write_register(&name, &r, &m);
            wrote(p, l, r);
        }
        "rrx" => {
            let want = l.geti(p)? != 0;
            case(p, l)?;
            let r = p.regio_read_mincxfm(&name, want);
            l.puti(i64::from(r.status));
            l.puti(i64::from(p.errno));
            putmat(l, r.matrix.as_ref());
            putname(l, r.info.as_deref());
        }
        "rwx" => {
            let m = matrix(p, l)?;
            let info = l.getxn(p)?;
            p.env.set(DATE, b"D");
            case(p, l)?;
            let r = p.regio_write_mincxfm(&name, &m, info.as_deref());
            wrote(p, l, r);
        }
        _ => {
            case(p, l)?;
            let m = p.regio_read_registermat(&name)?;
            putmat(l, m.as_ref());
            l.puti(i64::from(p.errno));
        }
    }
    Ok(())
}

/// `lrd`, `lwr`, `lal`, `lre`, `lcp`, `ldu`, `lhv`.
fn labels(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    match c {
        "lrd" => {
            let subject = l.getxn(p)?;
            let name = l.getxn(p)?.unwrap_or_default();
            subjects(p, l)?;
            case(p, l)?;
            let r = p.label_read(subject.as_deref(), &name)?;
            putlab(l, r.as_ref());
            l.puti(i64::from(p.errno));
            return Ok(());
        }
        "lal" => {
            let n = l.geti(p)? as i32;
            let subject = l.getxn(p)?;
            let name = l.getxn(p)?;
            subjects(p, l)?;
            p.errno = 0;
            let r = p.label_alloc(n, subject.as_deref(), name.as_deref())?;
            putlab(l, Some(&r));
            l.puti(i64::from(p.errno));
            return Ok(());
        }
        _ => {}
    }
    let t = l.tok(p)?;
    let given = getlab(p, &t)?;
    if c == "lre" {
        let n = l.geti(p)? as i32;
        p.errno = 0;
        let word = if given.is_some() { "same" } else { "other" };
        let r = p.label_realloc(given, n)?;
        l.out(word);
        putlab(l, Some(&r));
        return Ok(());
    }
    let Some(mut a) = given else {
        return Err(bad(p, "a label"));
    };
    match c {
        "lwr" => {
            let name = l.getxn(p)?.unwrap_or_default();
            subjects(p, l)?;
            case(p, l)?;
            let r = p.label_write(&a, &name)?;
            wrote(p, l, r);
        }
        "lcp" => {
            let t = l.tok(p)?;
            let d = getlab(p, &t)?;
            subjects(p, l)?;
            p.errno = 0;
            let (word, r) = match d {
                None => ("other", p.label_copy(&a)?),
                Some(mut d) => {
                    p.label_copy_into(&a, &mut d);
                    ("same", d)
                }
            };
            l.out(word);
            putlab(l, Some(&r));
        }
        "ldu" => {
            let r = p.label_remove_duplicates(&mut a);
            l.puti(i64::from(r));
            putlab(l, Some(&a));
        }
        _ => {
            while l.more() {
                let v = l.geti(p)? as i32;
                l.puti(i64::from(a.has_vertex(v)));
            }
        }
    }
    Ok(())
}

/// A volume from the line: `w h d t` (then its bytes' seed for `cfp`), the voxel sizes, axes and centre.
fn getvolume(p: &mut Process, l: &mut Line, seeded: bool) -> Result<Mri, Stop> {
    let mut e = [0i32; 4];
    for v in &mut e {
        *v = l.geti(p)? as i32;
    }
    let mut m = p.mri_alloc_sequence(e[0], e[1], e[2], e[3], 1)?;
    if seeded {
        fill(&mut m, l.geti(p)? as i32);
    }
    let mut x = [0.0f32; 15];
    for v in &mut x {
        *v = fbits(&l.tok(p)?);
    }
    let g = &mut m.geom;
    (g.xsize, g.ysize, g.zsize) = (x[0], x[1], x[2]);
    g.x.copy_from_slice(&x[3..6]);
    g.y.copy_from_slice(&x[6..9]);
    g.z.copy_from_slice(&x[9..12]);
    g.c.copy_from_slice(&x[12..15]);
    g.ras_good_flag = 1;
    p.reinit_cache(&mut m.geom)?;
    Ok(m)
}

/// `crd`, `cwr`, `cfp`.
fn points(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    match c {
        "crd" => {
            let name = l.getxn(p)?.unwrap_or_default();
            case(p, l)?;
            let r = p.mri_read_control_points(&name)?;
            match &r {
                None => {
                    l.out("null");
                    l.puti(-7);
                    // FreeSurfer sets the flag to 0 before it opens a text file
                    let label = name.to_ascii_lowercase().ends_with(b".label");
                    l.puti(if label { -7 } else { 0 });
                }
                Some(r) => {
                    l.out("pts");
                    for v in r.points.iter().take(4096).flatten() {
                        putd(l, *v);
                    }
                    l.puti(r.points.len() as i64);
                    l.puti(i64::from(r.use_real_ras));
                }
            }
            l.puti(i64::from(p.errno));
        }
        "cwr" => {
            let t = l.tok(p)?;
            let v = getpts(p, &t)?;
            let n = l.geti(p)?.max(0) as usize;
            let real = l.geti(p)? as i32;
            let name = l.getxn(p)?.unwrap_or_default();
            p.env.set(DATE, b"D");
            case(p, l)?;
            let r = p.mri_write_control_points(&v[..n], real, &name);
            l.puti(i64::from(r));
            l.puti(i64::from(p.errno));
            putfile(l, &name, true);
        }
        _ => {
            let mut m = getvolume(p, l, true)?;
            let fillval = l.geti(p)? as i32;
            let n = l.geti(p)?.max(0) as usize;
            let real = l.geti(p)? as i32;
            let t = l.tok(p)?;
            let v = getpts(p, &t)?;
            let r = p.mri_fill_points(&mut m, fillval, &v[..n], real)?;
            l.puti(i64::from(r));
            l.out(&hexbytes(m.voxels.as_deref().unwrap_or_default()));
        }
    }
    Ok(())
}

/// A written file's bytes (`nofile` without one); `user`: the user's name shown as `U`.
fn putfile(l: &mut Line, name: &[u8], user: bool) {
    let path = larmorx_fs_core::files::path_of(name);
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        l.out("nofile");
        return;
    }
    let mut b = slurp(name).unwrap_or_default();
    if user {
        // whoever runs it, an account without a name too
        let u = larmorx_fs_core::system::effective_user().unwrap_or(b"unknown user".to_vec());
        let from = [b"written by ", &u[..], b" on "].concat();
        if let Some(at) = b.windows(from.len()).position(|w| w == from) {
            b.splice(at..at + from.len(), *b"written by U on ");
        }
    }
    l.out(&hexbytes(&b));
}

fn atr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    const FILE: &[u8] = b"Simple_surface_labels2009.txt";
    let _ = std::fs::remove_file("h/Simple_surface_labels2009.txt");
    let _ = std::fs::remove_file("Simple_surface_labels2009.txt");
    let a = l.tok(p)?;
    match a.as_bytes()[0] {
        b'-' | b'h' => {
            let _ = std::fs::create_dir("h");
            if let Some(x) = a.strip_prefix("hx") {
                spit(&[b"h/", FILE].concat(), &unhex(x));
            }
            p.env
                .set(b"FREESURFER_HOME", format!("{}/h", here()).as_bytes());
        }
        k => {
            p.env.remove(b"FREESURFER_HOME");
            if k == b'c' {
                spit(FILE, &unhex(&a[2..]));
            }
        }
    }
    let file = l.getxn(p)?;
    p.set_annotation_table_file(file.as_deref());
    while l.more() {
        let (op, v) = split_op(&l.tok(p)?);
        l.out(&op);
        let n = ival(&v);
        let r = match op.as_str() {
            "rd" => p.read_annotation_table(),
            "rn" => {
                let name = xstr(p, &v)?;
                p.read_named_annotation_table(&name)
            }
            "ai" => p.annotation_to_index(n),
            "ia" => p.index_to_annotation(n),
            "in" => {
                l.out(&hexbytes(&p.index_to_name(n)));
                l.puti(i64::from(p.gerror));
                continue;
            }
            "an" => {
                let (name, i) = p.annotation_to_name(n);
                l.out(&hexbytes(&name));
                i
            }
            "pt" | "pc" => {
                let b = if op == "pt" {
                    p.annotation_table_text()
                } else {
                    p.annotation_colortable_text()
                };
                p.put_out(&b);
                0
            }
            "sc" => {
                let ct = table_of(p, &v)?;
                p.set_atable_from_ctable(ct.as_ref())
            }
            _ => return Err(bad(p, "unknown atr operation")),
        };
        l.puti(i64::from(r));
        l.puti(i64::from(p.gerror));
    }
    Ok(())
}

fn pss(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut set = PointSet::default();
    while l.more() {
        let (op, v) = split_op(&l.tok(p)?);
        let a = splitc(&v, ':');
        l.out(&op);
        let d = |k: usize| dbits(a.get(k).unwrap_or(&""));
        let r = match op.as_str() {
            "ad" => set.add(Point::new(d(0), d(1), d(2), d(3))),
            "ap" | "sp" => {
                let o = usize::from(op == "sp");
                let q = Point {
                    index: ival(a[o + 4]),
                    count: ival(a[o + 5]),
                    labelname: xstr(p, a[o + 6])?,
                    ..Point::new(d(o), d(o + 1), d(o + 2), d(o + 3))
                };
                if o == 0 {
                    set.add(q)
                } else {
                    set.set_point(ival(a[0]), &q)
                }
            }
            "st" => set.set_values(ival(a[0]), d(1), d(2), d(3), d(4)),
            "np" => set.points.len() as i32,
            "pr" | "pc" => {
                let b = if op == "pr" {
                    set.print_text()
                } else {
                    set.coords_text()
                };
                p.put_out(&b);
                0
            }
            "sv" | "sc" | "wc" | "wt" => {
                let f = if a[0].is_empty() {
                    b"w/o.txt".to_vec()
                } else {
                    xstr(p, a[0])?
                };
                let _ = std::fs::create_dir("w");
                let _ = std::fs::remove_file("w/o.txt");
                let r = match op.as_str() {
                    "sv" => i32::from(set.save(&f)),
                    "sc" => i32::from(set.save_as_ctrlpoint(&f)),
                    "wc" => set.write_coords(&f),
                    _ => {
                        let lta = xstr(p, a[1])?;
                        i32::from(p.point_set_write_centroid_table(&set, &f, &lta))
                    }
                };
                l.puti(i64::from(r));
                putfile(l, &f, false);
                continue;
            }
            _ => {
                match op.as_str() {
                    "gt" => putpoint(l, &set.get(ival(&v))),
                    "cl" => set.points.clear(),
                    "rm" => p.point_set_remove(&mut set, ival(&v)),
                    "zc" => set.include_zero_count = ival(&v) != 0,
                    "zi" => set.include_zero_index = ival(&v) != 0,
                    "vs" => set.vox2ras = xstr(p, &v)?,
                    _ => return Err(bad(p, "unknown pss operation")),
                }
                continue;
            }
        };
        l.puti(i64::from(r));
    }
    Ok(())
}

fn lps(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let name = l.getx(p)?;
    case(p, l)?;
    let set = p.load_fs_point_set(&name)?;
    l.out(&hexbytes(&set.vox2ras));
    l.puti(set.points.len() as i64);
    for q in &set.points {
        putpoint(l, q);
    }
    l.puti(i64::from(set.include_zero_count));
    l.puti(i64::from(set.include_zero_index));
    l.puti(i64::from(p.errno));
    Ok(())
}

fn lcv(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let f = l.tok(p)?;
    let t = l.tok(p)?;
    let Some(mut a) = getlab(p, &t)? else {
        return Err(bad(p, "lcv: a label"));
    };
    let to = l.tok(p)?;
    let given = match to.as_str() {
        "new" | "same" => None,
        t => getlab(p, t)?,
    };
    subjects(p, l)?;
    let mut m = getvolume(p, l, false)?;
    let s = l.tok(p)?;
    if s != "null" {
        a.surface = Some(Box::new(getvg(p, &s)?.to_vol_geom()));
    }
    let (word, d) = match to.as_str() {
        "new" => ("other", None),
        "same" => ("same", Some(a.clone())),
        _ => ("given", given),
    };
    p.errno = 0;
    let r = match f.as_str() {
        "s" => p.label_to_scanner_ras(&a, &mut m, d)?,
        "t" => p.label_to_surface_ras(&a, &mut m, d)?,
        "v" => p.label_to_voxel(&a, &mut m, d)?,
        _ => p.label_voxel_to_surface_ras(&a, &mut m, d)?,
    };
    l.out(word);
    putlab(l, Some(&r));
    Ok(())
}

pub(super) fn call10(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    let r = match c {
        "rpr" | "rwr" | "rrx" | "rwx" | "rrm" => registers(p, l, c),
        "lrd" | "lwr" | "lal" | "lre" | "lcp" | "ldu" | "lhv" => labels(p, l, c),
        "crd" | "cwr" | "cfp" => points(p, l, c),
        "atr" => atr(p, l),
        "pss" => pss(p, l),
        "lps" => lps(p, l),
        "lcv" => lcv(p, l),
        _ => return None,
    };
    // the probe prints `Gerror` last
    Some(r.map(|()| l.puti(i64::from(p.gerror))))
}
