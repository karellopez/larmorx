// SPDX-License-Identifier: Apache-2.0
//! The commands and print forms of the open fs.io probe
//! (`validation/investigations/freesurfer-io-probe/README.md`) over the clean room
//! (`larmorx_fs_core::io`): one line in, one result line out (`<result> | x<standard output>
//! x<standard error>`), each line on a process state of its own. The names are the working
//! folder's (the candidate's fixture, or the golden cases' temporary folder). Shared by the
//! candidate (`validation/investigations/freesurfer-cleanroom-io/candidate`, by path) and the
//! golden cases (`tests/golden_io.rs`).
#![allow(dead_code)]

mod part10;
mod part11;
mod part2;
mod part3;
mod part30;
mod part32;
mod part34;
mod part4;
mod part5;
mod part6;
mod part7;
mod part8;
mod part9;

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{CFile, GzFile, Tsv, ZnzFile};
use larmorx_fs_core::{Environment, Process, Stop};

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("buffer").extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A command that the grammar does not know: the probe's own end (status 3).
fn bad(p: &mut Process, what: &str) -> Stop {
    p.put_err(format!("probe: {what}\n").as_bytes());
    Stop::Exit(3)
}

/// The bytes as `x<hex>`.
pub fn hexbytes(b: &[u8]) -> String {
    let mut s = String::with_capacity(1 + 2 * b.len());
    s.push('x');
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    s
}

pub fn unhex(t: &str) -> Vec<u8> {
    let b = t.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < b.len() {
        let s = std::str::from_utf8(&b[i..i + 2]).unwrap_or("00");
        out.push(u8::from_str_radix(s, 16).unwrap_or(0));
        i += 2;
    }
    out
}

/// C's `strtoll(s, NULL, 10)`: the leading decimal number (clamped), 0 for none.
fn strtoll(s: &str) -> i64 {
    let t = s.trim_start();
    let (neg, digits) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let mut v: i128 = 0;
    for c in digits.bytes().take_while(u8::is_ascii_digit) {
        v = (v * 10 + i128::from(c - b'0')).min(i128::from(u64::MAX) + 1);
    }
    let v = if neg { -v } else { v };
    v.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

/// C's `strtoull(s, NULL, base)` for the probe's unsigned numbers (a minus sign negates, wrapping).
fn strtoull(s: &str, base: u32) -> u64 {
    let t = s.trim_start();
    let (neg, digits) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let mut v: u64 = 0;
    let mut over = false;
    for c in digits.chars() {
        let Some(d) = c.to_digit(base) else { break };
        match v
            .checked_mul(u64::from(base))
            .and_then(|x| x.checked_add(u64::from(d)))
        {
            Some(x) => v = x,
            None => over = true,
        }
    }
    if over {
        return u64::MAX;
    }
    if neg { v.wrapping_neg() } else { v }
}

/// One line's tokens and its result.
struct Line {
    toks: Vec<String>,
    p: usize,
    r: String,
}

impl Line {
    fn tok(&mut self, p: &mut Process) -> Result<String, Stop> {
        let Some(t) = self.toks.get(self.p) else {
            return Err(bad(p, "missing argument"));
        };
        self.p += 1;
        Ok(t.clone())
    }
    fn more(&self) -> bool {
        self.p < self.toks.len()
    }
    fn take(&mut self, s: &str) -> bool {
        if self.toks.get(self.p).is_some_and(|t| t == s) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn geti(&mut self, p: &mut Process) -> Result<i64, Stop> {
        Ok(strtoll(&self.tok(p)?))
    }
    fn getu(&mut self, p: &mut Process) -> Result<u64, Stop> {
        Ok(strtoull(&self.tok(p)?, 10))
    }
    fn getx(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        let t = self.tok(p)?;
        match t.strip_prefix('x') {
            Some(h) => Ok(unhex(h)),
            None => Err(bad(p, "a string must start with x")),
        }
    }
    fn getxn(&mut self, p: &mut Process) -> Result<Option<Vec<u8>>, Stop> {
        if self.take("null") {
            return Ok(None);
        }
        self.getx(p).map(Some)
    }
    fn getd(&mut self, p: &mut Process) -> Result<f64, Stop> {
        Ok(f64::from_bits(strtoull(&self.tok(p)?, 16)))
    }
    fn out(&mut self, s: &str) {
        self.r.push_str(s);
        self.r.push(' ');
    }
    fn puti(&mut self, v: i64) {
        self.out(&v.to_string());
    }
    /// A value's bits, most significant first (`bytes` little-endian, as in memory).
    fn putbits(&mut self, bytes: &[u8]) {
        let s: String = bytes.iter().rev().map(|b| format!("{b:02x}")).collect();
        self.out(&s);
    }
    fn result(&self) -> String {
        self.r.strip_suffix(' ').unwrap_or(&self.r).to_owned()
    }
}

/// An operation token: `<name>` or `<name>:<value>`.
fn split_op(t: &str) -> (String, String) {
    match t.split_once(':') {
        Some((a, b)) => (a.to_owned(), b.to_owned()),
        None => (t.to_owned(), String::new()),
    }
}

/// A data file written afresh (the probe's `spit`).
fn spit(name: &[u8], bytes: &[u8]) {
    let path = path_of(name);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::write(&path, bytes);
}

/// A file's bytes (`None` when it cannot be opened).
fn slurp(name: &[u8]) -> Option<Vec<u8>> {
    std::fs::read(path_of(name)).ok()
}

/// A file's bytes as zlib's `gzread` gives them (a plain file as it is).
fn gzslurp(name: &[u8]) -> Option<Vec<u8>> {
    let mut g = GzFile::open(name, b"rb").ok()?;
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let k = g.gzread(&mut buf);
        if k <= 0 {
            break;
        }
        out.extend_from_slice(&buf[..k as usize]);
    }
    Some(out)
}

fn regular(name: &[u8]) -> bool {
    std::fs::symlink_metadata(path_of(name)).is_ok_and(|m| m.file_type().is_file())
}

fn cread(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let src = l.tok(p)?;
    let name: Vec<u8> = match src.strip_prefix('@') {
        Some(n) => n.as_bytes().to_vec(),
        None => {
            l.p -= 1;
            let data = l.getx(p)?;
            spit(b"d.bin", &data);
            b"d.bin".to_vec()
        }
    };
    p.errno = 0;
    let mut fp = match CFile::open(&name, b"rb") {
        Ok(fp) => fp,
        Err(e) => {
            l.out("nofile");
            l.puti(i64::from(e));
            l.p = l.toks.len();
            return Ok(());
        }
    };
    while l.more() {
        let (op, v) = split_op(&l.tok(p)?);
        l.out(&op);
        match op.as_str() {
            "r1" | "r2" | "r3" => {
                let mut x = 0x7e7e_7e7e;
                let n = match op.as_str() {
                    "r1" => p.fread1(&mut x, &mut fp),
                    "r2" => p.fread2(&mut x, &mut fp),
                    _ => p.fread3(&mut x, &mut fp),
                };
                l.puti(i64::from(n));
                l.puti(i64::from(x));
            }
            "r4" => {
                let mut f = 7.0f32;
                let n = p.fread4(&mut f, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&f.to_bits().to_le_bytes());
            }
            "ri" => {
                let v = p.fread_int(&mut fp);
                l.puti(i64::from(v));
            }
            "rl" => {
                let v = p.fread_long(&mut fp);
                l.puti(v);
            }
            "rd" => {
                let v = p.fread_double(&mut fp);
                l.putbits(&v.to_bits().to_le_bytes());
            }
            "rf" => {
                let v = p.fread_float(&mut fp);
                l.putbits(&v.to_bits().to_le_bytes());
            }
            "rs" => {
                let v = p.fread_short(&mut fp);
                l.puti(i64::from(v));
            }
            "gf" => {
                let v = p.getf(&mut fp);
                l.putbits(&v.to_bits().to_le_bytes());
            }
            "xi" => {
                let mut x = strtoull(&v, 16) as u32 as i32;
                let n = p.fread_int_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_le_bytes());
            }
            "xf" => {
                let mut x = f32::from_bits(strtoull(&v, 16) as u32);
                let n = p.fread_float_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_bits().to_le_bytes());
            }
            "xd" => {
                let mut x = f64::from_bits(strtoull(&v, 16));
                let n = p.fread_double_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_bits().to_le_bytes());
            }
            "xs" => {
                let mut x = strtoull(&v, 16) as u16 as i16;
                let n = p.fread_short_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_le_bytes());
            }
            _ => return Err(bad(p, "unknown read operation")),
        }
    }
    l.out("|");
    l.puti(fp.ftell());
    l.puti(i64::from(fp.feof()));
    l.puti(i64::from(fp.ferror()));
    l.puti(i64::from(p.errno));
    let _ = fp.close();
    Ok(())
}

/// The data file of a znz reader (`m`: 0 plain, 1 compressed by `gzwrite` at level 6, `1c<k>`
/// its last k bytes cut, `1x<k>` its k-th byte from the end inverted, 2 plain opened
/// compressed); `None` for a mode the probe does not know.
fn znz_data(mode: &str, data: &[u8]) -> Option<bool> {
    let b = mode.as_bytes();
    if mode == "0" {
        spit(b"d.bin", data);
        return Some(false);
    }
    if mode == "2" {
        spit(b"d.bin", data);
        return Some(true);
    }
    if b.first() != Some(&b'1') {
        return None;
    }
    let _ = std::fs::remove_file(path_of(b"d.bin"));
    let mut w = GzFile::open(b"d.bin", b"wb6").ok()?;
    if !data.is_empty() {
        w.gzwrite(data);
    }
    let _ = w.close();
    if b.len() > 2 {
        let k = strtoll(&mode[2..]);
        let mut c = slurp(b"d.bin").unwrap_or_default();
        if b[1] == b'c' {
            let n = c.len().saturating_sub(k.max(0) as usize);
            c.truncate(n);
        } else if b[1] == b'x' && k >= 1 && (k as usize) <= c.len() {
            let i = c.len() - k as usize;
            c[i] ^= 0xff;
        }
        spit(b"d.bin", &c);
    }
    Some(true)
}

fn zread(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mode = l.tok(p)?;
    let src = l.tok(p)?;
    let opened = match src.strip_prefix('@') {
        Some(n) => {
            p.errno = 0;
            ZnzFile::open(n.as_bytes(), b"rb", mode != "0")
        }
        None => {
            l.p -= 1;
            let data = l.getx(p)?;
            let Some(gz) = znz_data(&mode, &data) else {
                return Err(bad(p, "unknown znz mode"));
            };
            p.errno = 0;
            ZnzFile::open(b"d.bin", b"rb", gz)
        }
    };
    let mut fp = match opened {
        Ok(fp) => fp,
        Err(e) => {
            l.out("nofile");
            l.puti(i64::from(e));
            l.p = l.toks.len();
            return Ok(());
        }
    };
    while l.more() {
        let (op, v) = split_op(&l.tok(p)?);
        l.out(&op);
        match op.as_str() {
            "z1" | "z2" | "z3" => {
                let mut x = 0x7e7e_7e7e;
                let n = match op.as_str() {
                    "z1" => p.znzread1(&mut x, &mut fp),
                    "z2" => p.znzread2(&mut x, &mut fp),
                    _ => p.znzread3(&mut x, &mut fp),
                };
                l.puti(i64::from(n));
                l.puti(i64::from(x));
            }
            "z4" => {
                let mut f = 7.0f32;
                let n = p.znzread4(&mut f, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&f.to_bits().to_le_bytes());
            }
            "zs" => {
                let v = p.znzread_short(&mut fp);
                l.puti(i64::from(v));
            }
            "zi" => {
                let v = p.znzread_int(&mut fp);
                l.puti(i64::from(v));
            }
            "zl" => {
                let v = p.znzread_long(&mut fp);
                l.puti(v);
            }
            "zd" => {
                let v = p.znzread_double(&mut fp);
                l.putbits(&v.to_bits().to_le_bytes());
            }
            "zf" => {
                let v = p.znzread_float(&mut fp);
                l.putbits(&v.to_bits().to_le_bytes());
            }
            "zxi" => {
                let mut x = strtoull(&v, 16) as u32 as i32;
                let n = p.znzread_int_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_le_bytes());
            }
            "zxf" => {
                let mut x = f32::from_bits(strtoull(&v, 16) as u32);
                let n = p.znzread_float_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_bits().to_le_bytes());
            }
            "zxd" => {
                let mut x = f64::from_bits(strtoull(&v, 16));
                let n = p.znzread_double_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_bits().to_le_bytes());
            }
            "zxs" => {
                let mut x = strtoull(&v, 16) as u16 as i16;
                let n = p.znzread_short_ex(&mut x, &mut fp);
                l.puti(i64::from(n));
                l.putbits(&x.to_le_bytes());
            }
            _ => return Err(bad(p, "unknown znz read operation")),
        }
    }
    l.out("|");
    l.puti(i64::from(fp.eof()));
    l.puti(i64::from(p.errno));
    let _ = fp.close();
    Ok(())
}

fn cwrite(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mode = l.geti(p)?;
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let opened = if mode == 1 {
        spit(b"o.bin", b"");
        CFile::open(b"o.bin", b"rb")
    } else {
        CFile::open(b"o.bin", b"wb")
    };
    let Ok(mut fp) = opened else {
        return Err(bad(p, "cannot open o.bin"));
    };
    while l.more() {
        let (op, v) = split_op(&l.tok(p)?);
        l.out(&op);
        let i = strtoll(&v);
        let n = match op.as_str() {
            "w1" => p.fwrite1(i as i32, &mut fp),
            "w2" => p.fwrite2(i as i32, &mut fp),
            "w3" => p.fwrite3(i as i32, &mut fp),
            "w4" => p.fwrite4(i as i32, &mut fp),
            "wi" => p.fwrite_int(i as i32, &mut fp),
            "wl" => p.fwrite_long(i, &mut fp),
            "ws" => p.fwrite_short(i as i16, &mut fp),
            "wf" => p.fwrite_float(f32::from_bits(strtoull(&v, 16) as u32), &mut fp),
            "pf" => p.putf(f32::from_bits(strtoull(&v, 16) as u32), &mut fp),
            "wd" => p.fwrite_double(f64::from_bits(strtoull(&v, 16)), &mut fp),
            _ => return Err(bad(p, "unknown write operation")),
        };
        l.puti(i64::from(n));
    }
    let _ = fp.close();
    l.out("|");
    let b = slurp(b"o.bin").unwrap_or_default();
    l.out(&hexbytes(&b));
    Ok(())
}

fn zwrite(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let gz = l.geti(p)?;
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let Ok(mut fp) = ZnzFile::open(b"o.bin", b"wb", gz != 0) else {
        return Err(bad(p, "cannot open o.bin"));
    };
    while l.more() {
        let (op, v) = split_op(&l.tok(p)?);
        l.out(&op);
        let i = strtoll(&v);
        let n = match op.as_str() {
            "zw1" => p.znzwrite1(i as i32, &mut fp),
            "zw2" => p.znzwrite2(i as i32, &mut fp),
            "zw3" => p.znzwrite3(i as i32, &mut fp),
            "zw4" => p.znzwrite4(i as i32, &mut fp),
            "zwi" => p.znzwrite_int(i as i32, &mut fp),
            "zwl" => p.znzwrite_long(i, &mut fp),
            "zws" => p.znzwrite_short(i as i16, &mut fp),
            "zwu" => p.znzwrite_ushort(i as u16, &mut fp),
            "zwf" => p.znzwrite_float(f32::from_bits(strtoull(&v, 16) as u32), &mut fp),
            "zwd" => p.znzwrite_double(f64::from_bits(strtoull(&v, 16)), &mut fp),
            _ => return Err(bad(p, "unknown znz write operation")),
        };
        l.puti(i64::from(n));
    }
    let _ = fp.close();
    l.out("|");
    match gzslurp(b"o.bin") {
        Some(b) => l.out(&hexbytes(&b)),
        None => l.out("nofile"),
    }
    Ok(())
}

/// A table: `<n>` names, `<r>` rows of n doubles (their bits).
fn gettable(p: &mut Process, l: &mut Line, t: &mut Tsv) -> Result<(), Stop> {
    let n = l.geti(p)?;
    for _ in 0..n {
        t.headers.push(l.getx(p)?);
    }
    let r = l.geti(p)?;
    for _ in 0..r {
        let mut row = Vec::new();
        for _ in 0..n {
            row.push(l.getd(p)?);
        }
        t.data.push(row);
    }
    Ok(())
}

fn puttable(l: &mut Line, t: &Tsv) {
    l.puti(t.headers.len() as i64);
    for h in &t.headers {
        l.out(&hexbytes(h));
    }
    l.puti(t.data.len() as i64);
    for row in &t.data {
        l.puti(row.len() as i64);
        for d in row {
            l.putbits(&d.to_bits().to_le_bytes());
        }
    }
}

fn putstr(l: &mut Line, s: Option<Vec<u8>>) {
    match s {
        Some(s) => l.out(&hexbytes(&s)),
        None => l.out("null"),
    }
}

/// One call: the command's printed values, or the end of the program.
fn call(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let c = l.tok(p)?;
    match c.as_str() {
        "cread" => cread(p, l)?,
        "zread" => zread(p, l)?,
        "cwrite" => cwrite(p, l)?,
        "zwrite" => zwrite(p, l)?,
        "dirname" | "extension" => {
            let s = l.getxn(p)?;
            let r = if c == "dirname" {
                p.fio_dirname(s.as_deref())
            } else {
                p.fio_extension(s.as_deref())
            };
            putstr(l, r);
        }
        "basename" => {
            let s = l.getxn(p)?;
            let e = l.getxn(p)?;
            let r = p.fio_basename(s.as_deref(), e.as_deref());
            putstr(l, r);
        }
        "exists" | "isdir" => {
            let s = l.getx(p)?;
            p.errno = 0;
            let r = if c == "exists" {
                p.fio_file_exists_readable(&s)
            } else {
                p.fio_is_directory(&s)
            };
            l.puti(i64::from(r));
            l.puti(i64::from(p.errno));
        }
        "dirwritable" => {
            let s = l.getx(p)?;
            let f = l.geti(p)? as i32;
            let mut junk = s.clone();
            if f == 0 {
                junk.push(b'/');
            }
            junk.extend_from_slice(larmorx_fs_core::io::names::JUNK);
            p.errno = 0;
            let r = p.fio_dir_is_writable(&s, f);
            let e = p.errno;
            l.puti(i64::from(r));
            l.puti(i64::from(e));
            l.puti(i64::from(std::fs::symlink_metadata(path_of(&junk)).is_ok()));
        }
        "tsvread" => {
            let name = l.getx(p)?;
            if let Some(content) = l.getxn(p)? {
                spit(&name, &content);
            }
            let debug = l.geti(p)? != 0;
            let mut t = Tsv {
                debug,
                ..Tsv::default()
            };
            p.errno = 0;
            let r = p.tsv_read(&mut t, &name);
            let e = p.errno;
            l.puti(i64::from(r));
            l.puti(i64::from(e));
            puttable(l, &t);
        }
        "tsvprint" => {
            let mut t = Tsv::default();
            gettable(p, l, &mut t)?;
            let fmt = l.getx(p)?;
            let r = p.tsv_print(&t, &fmt);
            l.puti(i64::from(r));
        }
        "tsvwrite" => {
            let name = l.getx(p)?;
            let mut t = Tsv::default();
            gettable(p, l, &mut t)?;
            let fmt = l.getx(p)?;
            if regular(&name) {
                let _ = std::fs::remove_file(path_of(&name));
            }
            p.errno = 0;
            let r = p.tsv_write(&t, &name, &fmt);
            let e = p.errno;
            l.puti(i64::from(r));
            l.puti(i64::from(e));
            match slurp(&name) {
                Some(b) if regular(&name) => l.out(&hexbytes(&b)),
                _ => l.out("nofile"),
            }
        }
        "bswap" => {
            let k = l.geti(p)?;
            let n = l.geti(p)?;
            let b = l.getx(p)?;
            // the buffer of exactly the string's bytes (one byte for an empty one)
            let mut buf = if b.is_empty() {
                vec![0u8; 1]
            } else {
                b.clone()
            };
            let r = match k {
                2 => p.byteswapbufshort(&mut buf, n),
                4 => p.byteswapbuffloat(&mut buf, n),
                8 => p.byteswapbufdouble(&mut buf, n),
                _ => return Err(bad(p, "unknown swap size")),
            };
            l.puti(i64::from(r));
            l.out(&hexbytes(&buf[..b.len()]));
        }
        "lcalloc" => {
            let a = l.getu(p)?;
            let b = l.getu(p)?;
            let v = p.lcalloc(a, b)?;
            l.out("ok");
            let m = v.len().min(64 << 20);
            l.puti(i64::from(v[..m].iter().all(|&x| x == 0)));
        }
        _ => match part2::call2(p, l, &c)
            .or_else(|| part3::call3(p, l, &c))
            .or_else(|| part4::call4(p, l, &c))
            .or_else(|| part5::call5(p, l, &c))
            .or_else(|| part6::call6(p, l, &c))
            .or_else(|| part7::call7(p, l, &c))
            .or_else(|| part8::call8(p, l, &c))
            .or_else(|| part9::call9(p, l, &c))
            .or_else(|| part10::call10(p, l, &c))
            .or_else(|| part11::call11(p, l, &c))
            .or_else(|| part30::call30(p, l, &c))
            .or_else(|| part32::call32(p, l, &c))
            .or_else(|| part34::call34(p, l, &c))
        {
            Some(r) => r?,
            None => return Err(bad(p, "unknown command")),
        },
    }
    if l.more() {
        return Err(bad(p, "extra arguments"));
    }
    Ok(())
}

/// A stream's text as the probe shows it (`bigtext<bytes>` beyond 1 MiB).
fn text(b: &[u8]) -> String {
    if b.len() > 1 << 20 {
        format!("bigtext{}", b.len())
    } else {
        hexbytes(b)
    }
}

/// One line of a batch (its prefixes `@<seconds>`, `+gdiagno=`, `+gdiag=`, `+env=`, `+zpi=`, `+zpo=`, then the
/// command) in `mode`: its result line.
pub fn run_line(toks: &[String], mode: UpstreamDefects, env: &Environment) -> String {
    let mut first = 0;
    let mut gdiag = 0u64;
    let mut gdiag_no = None;
    let (mut zpi, mut zpo) = (None, None);
    let mut envs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    while first < toks.len() {
        let t = &toks[first];
        if t.starts_with('@') {
        } else if let Some(h) = t.strip_prefix("+gdiag=") {
            gdiag = u64::from_str_radix(h, 16).unwrap_or(0);
        } else if let Some(n) = t.strip_prefix("+gdiagno=") {
            gdiag_no = Some(strtoll(n) as i32);
        } else if let Some(n) = t.strip_prefix("+zpi=") {
            zpi = Some(strtoll(n) as i32);
        } else if let Some(n) = t.strip_prefix("+zpo=") {
            zpo = Some(strtoll(n) as i32);
        } else if let Some(e) = t.strip_prefix("+env=") {
            if let Some((name, value)) = e.split_once('=') {
                envs.push((name.as_bytes().to_vec(), value.as_bytes().to_vec()));
            }
        } else {
            break;
        }
        first += 1;
    }
    let (o, e) = (Buf::default(), Buf::default());
    let mut p = Process::new(env.clone(), mode, Box::new(o.clone()), Box::new(e.clone()));
    p.progname = b"fs_io_probe".to_vec();
    // the threads a volume's voxels are read and written on: the lines are the same for every count
    if let Some(n) = std::env::var("LARMORX_IO_THREADS")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        p.set_io_threads(n);
    }
    p.gdiag = gdiag;
    if let Some(n) = gdiag_no {
        p.gdiag_no = n;
    }
    for (name, value) in &envs {
        p.env.set(name, value);
    }
    if let Some(n) = zpi {
        p.set_zero_pad_input(n);
    }
    if let Some(n) = zpo {
        p.set_zero_pad_output(n);
    }
    p.errno = 0;
    let mut l = Line {
        toks: toks[first..].to_vec(),
        p: 0,
        r: String::new(),
    };
    let r = call(&mut p, &mut l);
    if zpo.is_some() && r.is_ok() {
        l.puti(i64::from(p.zero_pad_output()));
    }
    p.flush();
    let res = match r {
        Ok(()) if !l.r.is_empty() => l.result(),
        Ok(()) => "EXIT 0".to_owned(),
        // an abort, which the candidate cannot make for one line of many
        Err(s) if s.status() == 134 => "CRASH 6".to_owned(),
        Err(s) => format!("EXIT {}", s.status()),
    };
    let notices = p.take_notices();
    let mut err = e.0.lock().expect("buffer").clone();
    for n in notices.as_slice() {
        err.extend_from_slice(n.line().as_bytes());
        err.push(b'\n');
    }
    let mut out = o.0.lock().expect("buffer").clone();
    if toks.get(first).is_some_and(|c| part6::masked(c)) {
        out = part6::maskfx(&out);
        err = part6::maskfx(&err);
    }
    format!("{res} | {} {}", text(&out), text(&err))
}
