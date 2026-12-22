// SPDX-License-Identifier: Apache-2.0
//! Part 9's commands of the open fs.io probe (text colour tables: `cra`, `crt`, `ctd`, `cts`,
//! `cal`, `cun`, `crn`, `ccr`, `cq`, `cpw`, `cps`, `cme`) and their print forms (the probe's README,
//! "Commands of part 9").

use larmorx_fs_core::labels::ctabops::{
    find_annotation, has_entry, rgb_to_annotation, total_entries, valid_entries,
};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{ColorTable, ColorTableEntry};
use larmorx_fs_core::{Process, Stop};

use super::part5::fnv;
use super::part6::maskfx;
use super::{Line, bad, hexbytes, slurp, spit, split_op, unhex};

fn int(t: &str) -> i32 {
    t.parse::<i64>().map_or(0, |v| v as i32)
}

fn text(t: &str) -> Vec<u8> {
    unhex(t.strip_prefix('x').unwrap_or(""))
}

fn table(p: &mut Process, l: &mut Line) -> Result<Option<ColorTable>, Stop> {
    let t = l.tok(p)?;
    table_of(p, &t)
}

/// A table given (part 9's form).
pub(super) fn table_of(p: &mut Process, t: &str) -> Result<Option<ColorTable>, Stop> {
    if t == "null" {
        return Ok(None);
    }
    let Some(rest) = t.strip_prefix('k') else {
        return Err(bad(p, "a part-9 colour table must start with k"));
    };
    let v: Vec<&str> = rest.split(',').collect();
    if v.len() < 5 {
        return Err(bad(
            p,
            "a part-9 colour table has a version, a count, an idbase, a name and a schema",
        ));
    }
    let mut ct = ColorTable {
        entries: vec![None; int(v[1]).max(0) as usize],
        fname: text(v[3]),
        version: int(v[0]),
        idbase: int(v[2]),
        schema: text(v[4]),
        tissue: None,
    };
    let bits = |s: &str| f32::from_bits(u32::from_str_radix(s, 16).unwrap_or(0));
    for e in &v[5..] {
        let q: Vec<&str> = e.split('/').collect();
        if q.len() != 12 {
            return Err(bad(p, "a part-9 entry has 12 fields"));
        }
        ct.entries[int(q[0]) as usize] = Some(ColorTableEntry {
            name: text(q[1]),
            rgbai: [int(q[2]), int(q[3]), int(q[4]), int(q[5])],
            rgbaf: [bits(q[6]), bits(q[7]), bits(q[8]), bits(q[9])],
            tissue_type: int(q[10]),
            count: int(q[11]),
        });
    }
    Ok(Some(ct))
}

fn put(l: &mut Line, ct: Option<&ColorTable>, full: bool, inner: bool, depth: i32) {
    let Some(ct) = ct else {
        l.out("null");
        return;
    };
    for v in [ct.version, ct.entries.len() as i32, ct.idbase] {
        l.puti(i64::from(v));
    }
    l.out(&hexbytes(&maskfx(&ct.fname)));
    l.out(&hexbytes(&ct.schema));
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut n = 0;
    for (i, e) in ct.entries.iter().enumerate() {
        let Some(e) = e else { continue };
        let mut one = format!("{i} {}", hexbytes(&e.name));
        for v in e.rgbai {
            one += &format!(" {v}");
        }
        for v in e.rgbaf {
            one += &format!(" {:08x}", v.to_bits());
        }
        if full {
            one += &format!(" {} {}", e.tissue_type, e.count);
        }
        if n < 64 {
            l.out(&one);
        }
        one.push('\n');
        h = fnv(one.as_bytes(), h);
        n += 1;
    }
    l.puti(n);
    l.out(&format!("{h:016x}"));
    if depth == 0 {
        l.out("tt");
        put(l, ct.tissue.as_deref(), inner, false, 1);
    } else {
        l.out(if ct.tissue.is_some() { "set" } else { "null" });
    }
}

/// A text table's file: `x<hex>` written to `t.ctab`, or `@<name>` a name as it is.
fn file(p: &mut Process, l: &mut Line) -> Result<Vec<u8>, Stop> {
    let t = l.tok(p)?;
    if let Some(name) = t.strip_prefix('@') {
        return Ok(name.as_bytes().to_vec());
    }
    spit(b"t.ctab", &text(&t));
    Ok(b"t.ctab".to_vec())
}

/// The default table's environment.
fn environment(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let _ = std::fs::remove_file("h/FreeSurferColorLUT.txt");
    let here = std::env::current_dir()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    let t = l.tok(p)?;
    if t == "null" {
        p.env.remove(b"FREESURFER_HOME");
    } else {
        let _ = std::fs::create_dir("h");
        if t != "-" {
            spit(b"h/FreeSurferColorLUT.txt", &text(&t));
        }
        p.env
            .set(b"FREESURFER_HOME", format!("{here}/h").as_bytes());
    }
    if l.geti(p)? != 0 {
        p.env.set(b"SUBJECTS_DIR", here.as_bytes());
    } else {
        p.env.remove(b"SUBJECTS_DIR");
    }
    match l.getxn(p)? {
        Some(v) => p.env.set(b"FS_DESIRED_BVEC_SPACE", &v),
        None => p.env.remove(b"FS_DESIRED_BVEC_SPACE"),
    }
    Ok(())
}

fn seed(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let t = l.tok(p)?;
    if t != "n" {
        p.set_random_seed(t.parse().unwrap_or(0));
    }
    Ok(())
}

fn need(p: &mut Process, ct: Option<ColorTable>) -> Result<ColorTable, Stop> {
    ct.ok_or_else(|| bad(p, "a table is needed"))
}

/// A result code and its answer: the answer, or -7 (the caller's) after an error.
fn answer(l: &mut Line, r: Result<i32, i32>) {
    let (code, v) = match r {
        Ok(v) => (0, v),
        Err(c) => (c, -7),
    };
    l.puti(i64::from(code));
    l.puti(i64::from(v));
}

fn lookups(p: &mut Process, l: &mut Line, ct: &ColorTable) -> Result<(), Stop> {
    while l.more() {
        let (op, v) = split_op(&l.tok(p)?);
        let a: Vec<&str> = v.split(':').collect();
        let n = |k: usize| int(a.get(k).unwrap_or(&""));
        l.out(&op);
        match op.as_str() {
            "nv" => answer(l, Ok(valid_entries(ct))),
            "nt" => answer(l, Ok(total_entries(ct))),
            "iv" => {
                let r = p.ctab_is_entry_valid(ct, n(0)).map(i32::from);
                answer(l, r);
            }
            "he" => l.puti(i64::from(has_entry(ct, n(0)))),
            "rgb" => {
                let r = p.ctab_rgb_at_index(ct, n(0));
                l.puti(i64::from(r.err().unwrap_or(0)));
                for v in r.unwrap_or([-7; 3]) {
                    l.puti(i64::from(v));
                }
            }
            "cn" => {
                let len = n(1).max(0) as usize;
                let r = p.ctab_copy_name(ct, n(0), len);
                l.puti(i64::from(r.as_ref().err().copied().unwrap_or(0)));
                l.out(&hexbytes(&r.unwrap_or_else(|_| vec![b'~'; len])));
            }
            "ra" => l.puti(i64::from(rgb_to_annotation(n(0), n(1), n(2)))),
            "ni" => {
                let r = p.ctab_name_to_index(ct, &text(&v));
                l.puti(i64::from(r));
            }
            "na" => {
                let r = p.ctab_name_to_annotation(ct, &text(&v));
                l.puti(i64::from(r));
            }
            "ai" => {
                let r = p.ctab_annotation_at_index(ct, n(0));
                answer(l, r);
            }
            "fa" | "fi" => answer(l, Ok(find_annotation(ct, n(0)))),
            "fr" => {
                let r = p.ctab_find_rgb(ct, [n(0), n(1), n(2)]);
                answer(l, r);
            }
            "fn" => {
                let r = p.ctab_name_to_index(ct, &text(&v));
                answer(l, Ok(r));
            }
            "fd" => {
                let r = p.ctab_find_duplicate_names(ct);
                l.puti(i64::from(r));
            }
            _ => return Err(bad(p, "unknown cq operation")),
        }
        l.puti(i64::from(p.gerror));
    }
    Ok(())
}

fn run(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    p.gerror = l.geti(p)? as i32;
    match c {
        "cra" | "crt" => {
            let name = file(p, l)?;
            let k = if c == "cra" { l.tok(p)? } else { String::new() };
            p.ctab_duplicates = -7;
            p.errno = 0;
            let ct = match (c, k.as_str()) {
                ("crt", _) => p.ctab_read_ascii_tt_header(&name),
                (_, "a") => p.ctab_read_ascii(&name),
                _ => p.ctab_read_ascii2(&name, int(&k) != 0),
            };
            put(l, ct.as_ref(), true, true, 0);
            if c == "cra" {
                l.puti(i64::from(p.ctab_duplicates));
            }
            l.puti(i64::from(p.errno));
        }
        "ctd" => {
            environment(p, l)?;
            p.errno = 0;
            let ct = p.ctab_read_default();
            put(l, ct.as_ref(), true, true, 0);
        }
        "cts" => {
            seed(p, l)?;
            let mut t = table(p, l)?;
            let schema = l.getx(p)?;
            environment(p, l)?;
            p.errno = 0;
            let r = p.tissue_type_schema(t.as_mut(), &schema)?;
            let same = r == Returned::Output;
            let ct = match r {
                Returned::New(t) => Some(t),
                Returned::Output => t,
                Returned::Nothing => None,
            };
            put(l, ct.as_ref(), true, false, 0);
            l.out(if same { "same" } else { "other" });
        }
        "cal" => {
            seed(p, l)?;
            let n = l.geti(p)? as i32;
            p.errno = 0;
            let ct = p.ctab_alloc(n)?;
            put(l, ct.as_ref(), false, false, 0);
            l.puti(i64::from(p.errno));
        }
        "cun" | "crn" => {
            seed(p, l)?;
            let t = table(p, l)?;
            let mut t = need(p, t)?;
            let r = if c == "cun" {
                let nmax = l.geti(p)? as i32;
                p.ctab_unique(&mut t, nmax)?
            } else {
                p.ctab_random(&mut t)?
            };
            l.puti(i64::from(r));
            put(l, Some(&t), true, true, 0);
        }
        "ccr" => {
            let t = table(p, l)?;
            let t = need(p, t)?;
            let stop = l.geti(p)? != 0;
            let r = p.ctab_count_repeats(&t, stop);
            l.puti(i64::from(r));
        }
        "cq" => {
            let t = table(p, l)?;
            let t = need(p, t)?;
            lookups(p, l, &t)?;
        }
        "cpw" => {
            let t = table(p, l)?;
            let t = need(p, t)?;
            let w = l.tok(p)?;
            let name = match (w.as_str(), w.strip_prefix('@')) {
                ("-", _) => b"o.ctab".to_vec(),
                (_, Some(n)) => n.as_bytes().to_vec(),
                _ => text(&w),
            };
            if w == "-" {
                let _ = std::fs::remove_file("o.ctab");
            }
            p.errno = 0;
            let r = p.ctab_write_file_ascii(&t, &name);
            l.puti(i64::from(r));
            l.puti(i64::from(p.errno));
            if w == "-" {
                match slurp(b"o.ctab") {
                    Some(b) => l.out(&hexbytes(&b)),
                    None => l.out("nofile"),
                }
                let _ = std::fs::remove_file("o.ctab");
            }
        }
        "cps" => {
            let t = table(p, l)?;
            let t = need(p, t)?;
            let r = p.ctab_print_ascii(&t);
            l.puti(i64::from(r));
        }
        _ => {
            let t = table(p, l)?;
            let mut t = need(p, t)?;
            let m = table(p, l)?;
            let m = need(p, m)?;
            let r = p.ctab_merge(&mut t, &m);
            l.puti(i64::from(r));
            put(l, Some(&t), true, true, 0);
        }
    }
    l.puti(i64::from(p.gerror));
    Ok(())
}

pub(super) fn call9(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    matches!(
        c,
        "cra"
            | "crt"
            | "ctd"
            | "cts"
            | "cal"
            | "cun"
            | "crn"
            | "ccr"
            | "cq"
            | "cpw"
            | "cps"
            | "cme"
    )
    .then(|| run(p, l, c))
}
