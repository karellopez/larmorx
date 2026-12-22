// SPDX-License-Identifier: Apache-2.0
//! Part 4's commands of the open fs.io probe (`sty`, `tts`, `mgvn`, `mid`, `isx`, `idf`, `dcm`)
//! and the case's files (the probe's README, "Commands of part 4").

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::GzFile;
use larmorx_fs_core::io::format::type_to_string;
use larmorx_fs_core::{Process, Stop};

use super::{Line, bad, hexbytes, unhex};

/// A string result: `null` or its bytes.
fn putstr(l: &mut Line, s: Option<Vec<u8>>) {
    match s {
        Some(s) => l.out(&hexbytes(&s)),
        None => l.out("null"),
    }
}

/// The folder `w` removed with everything in it (folders made writable first).
fn remove_w() {
    #[cfg(unix)]
    fn open_up(p: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = std::fs::symlink_metadata(p)
            && m.is_dir()
        {
            let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700));
            if let Ok(rd) = std::fs::read_dir(p) {
                for e in rd.flatten() {
                    open_up(&e.path());
                }
            }
        }
    }
    #[cfg(unix)]
    open_up(std::path::Path::new("w"));
    let _ = std::fs::remove_dir_all("w");
}

#[cfg(unix)]
fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

#[cfg(unix)]
fn mkdir(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(unix))]
fn mkdir(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir(path)
}

/// The case's files (`-`, or `F`/`U`/`G` files, `D` folders, `L` links; names as hex digits),
/// made after `w` is emptied and made again.
pub(super) fn make_case(p: &mut Process, spec: &str) -> Result<(), Stop> {
    remove_w();
    if mkdir(std::path::Path::new("w")).is_err() {
        return Err(bad(p, "cannot make w"));
    }
    if spec == "-" {
        return Ok(());
    }
    for e in spec.split(',') {
        if e.is_empty() {
            continue;
        }
        let k = e.as_bytes()[0];
        let c = e.find(':');
        let name = unhex(&e[1..c.unwrap_or(e.len())]);
        let path = path_of(&name);
        if k == b'D' {
            if mkdir(&path).is_err() {
                return Err(bad(p, "cannot make a case folder"));
            }
            continue;
        }
        let Some(mut c) = c else {
            return Err(bad(p, "a case entry needs :"));
        };
        if k == b'L' {
            #[cfg(unix)]
            {
                let target = path_of(&unhex(&e[c + 1..]));
                if std::os::unix::fs::symlink(target, &path).is_err() {
                    return Err(bad(p, "cannot make a case link"));
                }
            }
            continue;
        }
        if !matches!(k, b'F' | b'U' | b'G') {
            return Err(bad(p, "unknown case entry"));
        }
        let mut cut = 0i64;
        if k == b'G' {
            let Some(c3) = e[c + 1..].find(':').map(|i| i + c + 1) else {
                return Err(bad(p, "a G entry needs <cut>:<size>"));
            };
            cut = e[c + 1..c3].parse().unwrap_or(0);
            c = c3;
        }
        let rest = &e[c + 1..];
        let mut parts = rest.split('+');
        let size: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
        let mut b = vec![0u8; size.max(0) as usize];
        for w in parts {
            let Some((off, hex)) = w.split_once(':') else {
                return Err(bad(p, "a case write needs :"));
            };
            let off: i64 = off.parse().unwrap_or(0);
            for (i, x) in unhex(hex).into_iter().enumerate() {
                if off + (i as i64) < size {
                    b[(off as usize) + i] = x;
                }
            }
        }
        if k == b'G' {
            let _ = std::fs::remove_file(&path);
            let Ok(mut gz) = GzFile::open(&name, b"wb6") else {
                return Err(bad(p, "cannot make a compressed case file"));
            };
            if !b.is_empty() {
                gz.gzwrite(&b);
            }
            let _ = gz.close();
            if cut > 0
                && let Ok(m) = std::fs::metadata(&path)
            {
                let len = m.len() as i64;
                let keep = if cut < len { len - cut } else { 0 };
                if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&path) {
                    let _ = f.set_len(keep as u64);
                }
            }
            continue;
        }
        let _ = std::fs::remove_file(&path);
        if std::fs::write(&path, &b).is_err() {
            return Err(bad(p, "cannot write a data file"));
        }
        #[cfg(unix)]
        if k == b'U' {
            set_mode(&path, 0);
        }
    }
    Ok(())
}

fn isx(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let t = l.tok(p)?;
    let s = l.getx(p)?;
    let case = l.tok(p)?;
    make_case(p, &case)?;
    p.errno = 0;
    let r = match t.as_str() {
        "cor" => p.is_cor(&s),
        "brik" => p.is_brik(&s),
        "siemens" => p.is_siemens(&s),
        "genesis" => p.is_genesis(&s),
        "gelx" => p.is_ge_lx(&s),
        "analyze" => p.is_analyze(&s),
        "mnc" => p.is_mnc(&s),
        "mgh" => p.is_mgh(&s),
        "bshort" => p.is_bshort(&s),
        "bfloat" => p.is_bfloat(&s),
        "bhdr" => p.is_bhdr(&s),
        "sdt" => p.is_sdt(&s),
        "gdf" => p.is_gdf(&s),
        "otl" => p.is_otl(&s),
        "ximg" => p.is_ximg(&s),
        "nifti1" => p.is_nifti1(&s),
        "nii" => p.is_nii(&s),
        "nrrd" => p.is_nrrd(&s),
        "curv" => p.id_is_curv(&s),
        "signa" => p.is_signa(&s),
        "bruker" => p.is_bruker(&s),
        _ => return Err(bad(p, "unknown format test")),
    };
    l.puti(i64::from(r));
    l.puti(i64::from(p.errno));
    Ok(())
}

fn idf(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let h = l.tok(p)?;
    let s = l.getx(p)?;
    let case = l.tok(p)?;
    make_case(p, &case)?;
    p.errno = 0;
    match h.as_str() {
        "stem" => {
            let r = p.id_stem_from_name(&s);
            putstr(l, r);
        }
        "ext" => {
            let r = p.id_extension_from_name(&s);
            putstr(l, r);
        }
        "name" => {
            let r = p.id_name_from_stem(&s);
            putstr(l, r);
        }
        "bstem" => {
            let r = p.bhdr_stem(&s);
            putstr(l, r);
        }
        "bfirst" => {
            let r = p.bhdr_firstslicefname(&s);
            putstr(l, r);
        }
        "bprecs" => {
            let r = p.bhdr_precisionstring(&s);
            putstr(l, r);
        }
        "type" => {
            let r = p.id_type_from_stem(&s);
            l.puti(i64::from(r));
        }
        "bprec" => {
            let r = p.bhdr_precision(&s);
            l.puti(i64::from(r));
        }
        "bruk0" | "bruk1" => {
            let (r, names) = p.check_bruker_files(&s, h == "bruk1");
            l.puti(i64::from(r));
            for n in names {
                l.out(&hexbytes(&n));
            }
        }
        _ => return Err(bad(p, "unknown stem helper")),
    }
    l.puti(i64::from(p.errno));
    Ok(())
}

pub(super) fn call4(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    Some(match c {
        "sty" => (|| {
            let s = l.getx(p)?;
            let r = p.string_to_type(&s);
            l.puti(i64::from(r));
            Ok(())
        })(),
        "tts" => (|| {
            let t = l.geti(p)? as i32;
            l.out(&hexbytes(type_to_string(t)));
            Ok(())
        })(),
        "mgvn" => (|| {
            let k = l.geti(p)?;
            p.set_strip_pound(k as i32 != 0);
            let s = l.getx(p)?;
            let r = p.mri_get_volume_name(&s);
            l.out(&hexbytes(&r));
            Ok(())
        })(),
        "mid" => (|| {
            let s = l.getx(p)?;
            let case = l.tok(p)?;
            make_case(p, &case)?;
            p.ctn_stack().stderr_oriented = true;
            p.errno = 0;
            let r = p.mri_identify(&s);
            l.puti(i64::from(r));
            l.puti(i64::from(p.errno));
            p.cond_dump_conditions();
            Ok(())
        })(),
        "isx" => isx(p, l),
        "idf" => idf(p, l),
        "dcm" => (|| {
            let q = l.tok(p)?;
            let s = l.getx(p)?;
            let case = l.tok(p)?;
            make_case(p, &case)?;
            p.ctn_stack().stderr_oriented = true;
            for k in q.chars() {
                p.errno = 0;
                let r = match k {
                    'd' => p.is_dicom(&s),
                    's' => p.is_siemens_dicom_checked(&s)?,
                    'm' => p.mri_identify(&s),
                    _ => return Err(bad(p, "unknown dcm call")),
                };
                l.puti(i64::from(r));
                l.puti(i64::from(p.errno));
            }
            p.cond_dump_conditions();
            Ok(())
        })(),
        _ => return None,
    })
}
