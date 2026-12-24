// SPDX-License-Identifier: Apache-2.0
//! Part 2's commands of the open fs.io probe (`tagwc`, `tagwz`, `tagrc`, `tagrz`, `cmdl`, `ctw`,
//! `ctr`, `vgw`, `vgr`, `fsw`, `fsr`, `fsl`) and their encodings of matrices, geometries, colour
//! tables and frames (the probe's README, "Encodings of part 2").

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::fstags::STRLEN;
use larmorx_fs_core::io::{CFile, FsTags, NameField, ScanParams, StoredFrame, StoredGeom, ZnzFile};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::ctab::{ColorTable, ColorTableEntry};
use larmorx_fs_core::{Process, Stop};

use super::{Line, bad, gzslurp, hexbytes, slurp, spit, strtoll, strtoull, unhex, znz_data};

pub(super) fn splitc(s: &str, c: char) -> Vec<&str> {
    s.split(c).collect()
}

pub(super) fn fbits(t: &str) -> f32 {
    f32::from_bits(strtoull(t, 16) as u32)
}

pub(super) fn dbits(t: &str) -> f64 {
    f64::from_bits(strtoull(t, 16))
}

pub(super) fn ival(t: &str) -> i32 {
    strtoll(t) as i32
}

pub(super) fn xstr(p: &mut Process, t: &str) -> Result<Vec<u8>, Stop> {
    match t.strip_prefix('x') {
        Some(h) => Ok(unhex(h)),
        None => Err(bad(p, "a string must start with x")),
    }
}

impl Line {
    fn put_f32(&mut self, f: f32) {
        self.putbits(&f.to_bits().to_le_bytes());
    }
    fn put_f64(&mut self, d: f64) {
        self.putbits(&d.to_bits().to_le_bytes());
    }
    /// A field's bytes up to its last byte other than 0.
    pub(super) fn putfield(&mut self, f: &[u8]) {
        let n = f.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        self.out(&hexbytes(&f[..n]));
    }
}

// ---- encodings ------------------------------------------------------------------------------------

/// A matrix: `null`, or `m<rows>/<cols>/<bits>...`.
pub(super) fn getmat(p: &mut Process, t: &str) -> Result<Option<Matrix>, Stop> {
    if t == "null" {
        return Ok(None);
    }
    let Some(body) = t.strip_prefix('m') else {
        return Err(bad(p, "a matrix must start with m"));
    };
    let q = splitc(body, '/');
    if q.len() < 2 {
        return Err(bad(p, "matrix size"));
    }
    let (r, c) = (ival(q[0]), ival(q[1]));
    if r < 0 || c < 1 || q.len() as i64 != 2 + i64::from(r) * i64::from(c) {
        return Err(bad(p, "matrix elements"));
    }
    let mut m = Matrix::zeros(r, c, MATRIX_REAL);
    for i in 0..r {
        for j in 0..c {
            m.set(i + 1, j + 1, fbits(q[2 + (i * c + j) as usize]));
        }
    }
    Ok(Some(m))
}

pub(super) fn putmat(l: &mut Line, m: Option<&Matrix>) {
    let Some(m) = m else {
        l.out("null");
        return;
    };
    l.puti(i64::from(m.rows));
    l.puti(i64::from(m.cols));
    for i in 1..=m.rows {
        for j in 1..=m.cols {
            l.put_f32(m.at(i, j));
        }
    }
}

/// A geometry: `g<valid>,<width>,<height>,<depth>,<18 float bits>,<name field>`.
pub(super) fn getvg(p: &mut Process, t: &str) -> Result<StoredGeom, Stop> {
    let Some(body) = t.strip_prefix('g') else {
        return Err(bad(p, "a geometry must start with g"));
    };
    let q = splitc(body, ',');
    if q.len() != 23 {
        return Err(bad(p, "a geometry has 23 fields"));
    }
    let f: Vec<f32> = q[4..22].iter().map(|x| fbits(x)).collect();
    let b = xstr(p, q[22])?;
    if b.len() > STRLEN {
        return Err(bad(p, "a name field holds 1024 bytes"));
    }
    Ok(StoredGeom {
        valid: ival(q[0]),
        width: ival(q[1]),
        height: ival(q[2]),
        depth: ival(q[3]),
        xsize: f[0],
        ysize: f[1],
        zsize: f[2],
        x: [f[3], f[4], f[5]],
        y: [f[6], f[7], f[8]],
        z: [f[9], f[10], f[11]],
        c: [f[12], f[13], f[14]],
        s: [f[15], f[16], f[17]],
        name: NameField::from_bytes(&b),
    })
}

pub(super) fn putvg(l: &mut Line, g: &StoredGeom) {
    for v in [g.valid, g.width, g.height, g.depth] {
        l.puti(i64::from(v));
    }
    for v in [g.xsize, g.ysize, g.zsize]
        .iter()
        .chain(&g.x)
        .chain(&g.y)
        .chain(&g.z)
        .chain(&g.c)
        .chain(&g.s)
    {
        l.put_f32(*v);
    }
    l.putfield(&g.name.0);
}

/// A colour table: `null`, or `c<version>,<nentries>,<file name>[,<i>/<name>/<ri>/<gi>/<bi>/<ai>]`.
pub(super) fn getct(p: &mut Process, t: &str) -> Result<Option<ColorTable>, Stop> {
    if t == "null" {
        return Ok(None);
    }
    let Some(body) = t.strip_prefix('c') else {
        return Err(bad(p, "a colour table must start with c"));
    };
    let q = splitc(body, ',');
    if q.len() < 3 {
        return Err(bad(p, "a colour table has a version, a count and a name"));
    }
    let n = ival(q[1]);
    let fname = xstr(p, q[2])?;
    if fname.len() >= STRLEN || fname.contains(&0) {
        return Err(bad(p, "a table name of 1023 bytes at most, no NUL"));
    }
    let mut ct = ColorTable {
        version: ival(q[0]),
        entries: vec![None; n.max(0) as usize],
        fname,
        ..ColorTable::default()
    };
    for e in &q[3..] {
        let f = splitc(e, '/');
        if f.len() != 6 {
            return Err(bad(p, "an entry has 6 fields"));
        }
        let i = ival(f[0]);
        if i < 0 || i >= n || ct.entries[i as usize].is_some() {
            return Err(bad(p, "an entry's index"));
        }
        let name = xstr(p, f[1])?;
        if name.len() >= STRLEN || name.contains(&0) {
            return Err(bad(p, "an entry name of 1023 bytes at most, no NUL"));
        }
        ct.entries[i as usize] = Some(ColorTableEntry {
            name,
            rgbai: [ival(f[2]), ival(f[3]), ival(f[4]), ival(f[5])],
            ..ColorTableEntry::default()
        });
    }
    Ok(Some(ct))
}

pub(super) fn putct(l: &mut Line, ct: Option<&ColorTable>) {
    let Some(ct) = ct else {
        l.out("null");
        return;
    };
    l.puti(i64::from(ct.version));
    l.puti(ct.entries.len() as i64);
    l.out(&hexbytes(cstr(&ct.fname)));
    // the probe's own starting value (its source's constant: 1469598103934665603)
    let mut h: u64 = 1_469_598_103_934_665_603;
    let mut n = 0;
    for (i, e) in ct.entries.iter().enumerate() {
        let Some(e) = e else { continue };
        let mut one = format!("{i} {} ", hexbytes(cstr(&e.name)));
        for v in e.rgbai {
            one.push_str(&format!("{v} "));
        }
        for f in e.rgbaf {
            one.push_str(&format!("{:08x} ", f.to_bits()));
        }
        if n < 64 {
            l.r.push_str(&one);
        }
        one.pop();
        one.push('\n');
        for b in one.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(1_099_511_628_211);
        }
        n += 1;
    }
    l.puti(n);
    l.out(&format!("{h:016x}"));
}

fn cstr(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]
}

/// A frame: `f` and 44 fields.
pub(super) fn getframe(p: &mut Process, t: &str) -> Result<StoredFrame, Stop> {
    let Some(body) = t.strip_prefix('f') else {
        return Err(bad(p, "a frame must start with f"));
    };
    let q = splitc(body, ',');
    if q.len() != 44 {
        return Err(bad(p, "a frame has 44 fields"));
    }
    let name = xstr(p, q[20])?;
    if name.len() > STRLEN {
        return Err(bad(p, "a name field holds 1024 bytes"));
    }
    let mut f = StoredFrame {
        kind: ival(q[0]),
        te: fbits(q[1]),
        tr: fbits(q[2]),
        flip: fbits(q[3]),
        ti: fbits(q[4]),
        td: fbits(q[5]),
        tm: dbits(q[6]),
        sequence_type: ival(q[7]),
        echo_spacing: fbits(q[8]),
        echo_train_len: fbits(q[9]),
        read_dir: [fbits(q[10]), fbits(q[11]), fbits(q[12])],
        pe_dir: [fbits(q[13]), fbits(q[14]), fbits(q[15])],
        slice_dir: [fbits(q[16]), fbits(q[17]), fbits(q[18])],
        label: ival(q[19]),
        name: NameField::from_bytes(&name),
        dof: ival(q[21]),
        m_ras2vox: getmat(p, q[22])?,
        thresh: fbits(q[23]),
        units: ival(q[24]),
        ..StoredFrame::default()
    };
    for k in 0..7 {
        f.d[k] = dbits(q[25 + k]);
    }
    for k in 0..4 {
        f.ramp[k] = strtoll(q[32 + 3 * k]);
        f.flat[k] = strtoll(q[33 + 3 * k]);
        f.amp[k] = dbits(q[34 + 3 * k]);
    }
    Ok(f)
}

/// A frame's 44 printed fields (the matrix one field).
pub(super) fn frame_fields(f: &StoredFrame) -> Vec<String> {
    let fb = |v: f32| format!("{:08x}", v.to_bits());
    let db = |v: f64| format!("{:016x}", v.to_bits());
    let mut o = vec![
        f.kind.to_string(),
        fb(f.te),
        fb(f.tr),
        fb(f.flip),
        fb(f.ti),
        fb(f.td),
        db(f.tm),
        f.sequence_type.to_string(),
        fb(f.echo_spacing),
        fb(f.echo_train_len),
    ];
    for v in f.read_dir.iter().chain(&f.pe_dir).chain(&f.slice_dir) {
        o.push(fb(*v));
    }
    o.push(f.label.to_string());
    let n = f.name.0.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    o.push(hexbytes(&f.name.0[..n]));
    o.push(f.dof.to_string());
    let mut ml = Line {
        toks: Vec::new(),
        p: 0,
        r: String::new(),
    };
    putmat(&mut ml, f.m_ras2vox.as_ref());
    o.push(ml.result());
    o.push(fb(f.thresh));
    o.push(f.units.to_string());
    for v in f.d {
        o.push(db(v));
    }
    for k in 0..4 {
        o.push(f.ramp[k].to_string());
        o.push(f.flat[k].to_string());
        o.push(db(f.amp[k]));
    }
    o
}

/// The probe's header-only volume of `n` frames (`MRIallocHeader(1, 1, 1, MRI_UCHAR, n)`): its
/// messages (none of its fields are used).
fn frames_mri(p: &mut Process, n: i64) -> Result<(), Stop> {
    p.mri_alloc_header(1, 1, 1, 0, n as i32).map(|_| ())
}

/// A buffer of max(n, the data's size, 1) bytes: the data, then zeros.
fn padded(data: &[u8], n: i64) -> Vec<u8> {
    let sz = data.len().max(n.max(0) as usize).max(1);
    let mut b = vec![0u8; sz];
    b[..data.len()].copy_from_slice(data);
    b
}

/// The data file of a C-stream reader: `x<hex>` written to `d.bin`, or `@<name>` as it is.
pub(super) fn cdata(p: &mut Process, l: &mut Line) -> Result<Vec<u8>, Stop> {
    let src = l.tok(p)?;
    if let Some(n) = src.strip_prefix('@') {
        return Ok(n.as_bytes().to_vec());
    }
    let d = xstr(p, &src)?;
    spit(b"d.bin", &d);
    Ok(b"d.bin".to_vec())
}

/// The data file of a znz reader (`m` and `S` as `zread`'s): the file, or the open's `errno`;
/// and the data's size.
fn zdata(p: &mut Process, l: &mut Line) -> Result<(Result<ZnzFile, i32>, i64), Stop> {
    let mode = l.tok(p)?;
    let src = l.tok(p)?;
    if let Some(n) = src.strip_prefix('@') {
        p.errno = 0;
        return Ok((ZnzFile::open(n.as_bytes(), b"rb", mode != "0"), 0));
    }
    let d = xstr(p, &src)?;
    let Some(gz) = znz_data(&mode, &d) else {
        return Err(bad(p, "unknown znz mode"));
    };
    p.errno = 0;
    Ok((ZnzFile::open(b"d.bin", b"rb", gz), d.len() as i64))
}

fn file_bytes(l: &mut Line) {
    l.out("|");
    match gzslurp(b"o.bin") {
        Some(b) => l.out(&hexbytes(&b)),
        None => l.out("nofile"),
    }
}

// ---- the commands ---------------------------------------------------------------------------------

fn tagwc(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let Ok(mut fp) = CFile::open(b"o.bin", b"wb") else {
        return Err(bad(p, "cannot open o.bin"));
    };
    p.errno = 0;
    while l.more() {
        let op = l.tok(p)?;
        l.out(&op);
        match op.as_str() {
            "s" => {
                let t = l.geti(p)? as i32;
                let len = l.geti(p)?;
                let mut here = -7777;
                let r = p.tag_write_start(&mut fp, t, &mut here, len);
                l.puti(i64::from(r));
                l.puti(here);
            }
            "e" => {
                let there = l.geti(p)?;
                let r = p.tag_write_end(&mut fp, there);
                l.puti(i64::from(r));
            }
            "w" => {
                let t = l.geti(p)? as i32;
                let len = l.geti(p)?;
                if len < 0 {
                    return Err(bad(p, "a writer's length is not negative"));
                }
                let d = l.getx(p)?;
                let b = padded(&d, len);
                let r = p.tag_write(&mut fp, t, &b, len);
                l.puti(i64::from(r));
            }
            "m" => {
                let t = l.geti(p)? as i32;
                let tk = l.tok(p)?;
                let m = getmat(p, &tk)?.unwrap_or_else(|| Matrix::zeros(0, 0, MATRIX_REAL));
                let r = p.tag_write_matrix(&mut fp, &m, t);
                l.puti(i64::from(r));
            }
            _ => return Err(bad(p, "unknown tag writer")),
        }
    }
    let _ = fp.close();
    l.out("|");
    let b = slurp(b"o.bin").unwrap_or_default();
    l.out(&hexbytes(&b));
    Ok(())
}

fn tagwz(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let gz = l.geti(p)?;
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let Ok(mut fp) = ZnzFile::open(b"o.bin", b"wb", gz != 0) else {
        return Err(bad(p, "cannot open o.bin"));
    };
    p.errno = 0;
    while l.more() {
        let op = l.tok(p)?;
        l.out(&op);
        match op.as_str() {
            "s" => {
                let t = l.geti(p)? as i32;
                let len = l.geti(p)?;
                let mut here = -7777;
                let r = p.znz_tag_write_start(&mut fp, t, &mut here, len);
                l.puti(i64::from(r));
                l.puti(here);
            }
            "e" => {
                let there = l.geti(p)?;
                let r = p.znz_tag_write_end(&mut fp, there);
                l.puti(i64::from(r));
            }
            "m" => {
                let t = l.geti(p)? as i32;
                let tk = l.tok(p)?;
                let m = getmat(p, &tk)?.unwrap_or_else(|| Matrix::zeros(0, 0, MATRIX_REAL));
                let r = p.znz_write_matrix(&mut fp, &m, t);
                l.puti(i64::from(r));
            }
            _ => return Err(bad(p, "unknown znz tag writer")),
        }
    }
    let _ = fp.close();
    file_bytes(l);
    Ok(())
}

fn tagrc(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let name = cdata(p, l)?;
    let fsize = std::fs::metadata(path_of(&name)).map_or(0, |m| m.len() as i64);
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
        let op = l.tok(p)?;
        l.out(&op);
        match op.as_str() {
            "t" => {
                let mut len = -7777;
                let r = p.tag_read_start(&mut fp, &mut len);
                l.puti(i64::from(r));
                l.puti(len);
            }
            "k" => {
                let t = l.geti(p)? as i32;
                let len = l.geti(p)?;
                let r = p.tag_skip(&mut fp, t, len)?;
                l.puti(i64::from(r));
            }
            "d" => {
                let len = l.geti(p)?;
                let n = if len >= 0 { len } else { fsize };
                let mut b = vec![0xeeu8; n.max(fsize) as usize + 16];
                let r = p.tag_read(&mut fp, &mut b, len);
                l.puti(i64::from(r));
                l.out(&hexbytes(&b[..n as usize]));
            }
            "m" => {
                p.errno = 0;
                let m = p.tag_read_matrix(&mut fp);
                let e = p.errno;
                putmat(l, Some(&m));
                l.puti(i64::from(e));
            }
            _ => return Err(bad(p, "unknown tag reader")),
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

fn tagrz(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let (opened, _) = zdata(p, l)?;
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
        let op = l.tok(p)?;
        l.out(&op);
        match op.as_str() {
            "t" => {
                let zl = l.geti(p)? as i32;
                let mut len = -7777;
                let r = p.znz_tag_read_start(&mut fp, &mut len, zl);
                l.puti(i64::from(r));
                l.puti(len);
            }
            "k" => {
                let t = l.geti(p)? as i32;
                let len = l.geti(p)?;
                let r = p.znz_tag_skip(&mut fp, t, len)?;
                l.puti(i64::from(r));
            }
            "m" => {
                p.errno = 0;
                let m = p.znz_read_matrix(&mut fp);
                let e = p.errno;
                putmat(l, Some(&m));
                l.puti(i64::from(e));
            }
            _ => return Err(bad(p, "unknown znz tag reader")),
        }
    }
    l.out("|");
    l.puti(i64::from(fp.eof()));
    l.puti(fp.tell());
    l.puti(i64::from(p.errno));
    let _ = fp.close();
    Ok(())
}

fn cmdl(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut args = Vec::new();
    while l.more() {
        let t = l.tok(p)?;
        args.push(xstr(p, &t)?);
    }
    let (r, line) = p.tag_make_command_line_string(&args, 1 << 20);
    l.puti(i64::from(r));
    let n = line.len().min(1 << 20);
    l.out(&hexbytes(&line[..n]));
    Ok(())
}

fn ctw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let s = l.tok(p)?;
    let tk = l.tok(p)?;
    let ct = getct(p, &tk)?;
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let r = match s.as_str() {
        "0" | "0n" => {
            let mut fp = if s == "0" {
                CFile::open(b"o.bin", b"wb").ok()
            } else {
                None
            };
            p.errno = 0;
            let r = p.ctab_write_into_binary(ct.as_ref(), fp.as_mut().map(Stream::C));
            if let Some(fp) = fp {
                let _ = fp.close();
            }
            r
        }
        "1" | "2" | "1n" => {
            let mut z = if s == "1n" {
                None
            } else {
                ZnzFile::open(b"o.bin", b"wb", s == "2").ok()
            };
            p.errno = 0;
            let r = p.ctab_write_into_binary(ct.as_ref(), z.as_mut().map(Stream::Znz));
            if let Some(z) = z {
                let _ = z.close();
            }
            r
        }
        _ => return Err(bad(p, "unknown stream")),
    };
    l.puti(i64::from(r));
    file_bytes(l);
    Ok(())
}

fn ctr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let s = l.tok(p)?;
    match s.as_str() {
        "0n" | "1n" => {
            let ct = p.ctab_read_from_binary(None);
            putct(l, ct.as_ref());
            Ok(())
        }
        "0" => {
            let name = cdata(p, l)?;
            p.errno = 0;
            let mut fp = match CFile::open(&name, b"rb") {
                Ok(fp) => fp,
                Err(e) => {
                    l.out("nofile");
                    l.puti(i64::from(e));
                    return Ok(());
                }
            };
            let ct = p.ctab_read_from_binary(Some(Stream::C(&mut fp)));
            putct(l, ct.as_ref());
            l.out("|");
            l.puti(fp.ftell());
            l.puti(i64::from(fp.feof()));
            l.puti(i64::from(p.errno));
            let _ = fp.close();
            Ok(())
        }
        "1" => {
            let (opened, _) = zdata(p, l)?;
            let mut fp = match opened {
                Ok(fp) => fp,
                Err(e) => {
                    l.out("nofile");
                    l.puti(i64::from(e));
                    return Ok(());
                }
            };
            let ct = p.ctab_read_from_binary(Some(Stream::Znz(&mut fp)));
            putct(l, ct.as_ref());
            l.out("|");
            l.puti(i64::from(fp.eof()));
            l.puti(fp.tell());
            l.puti(i64::from(p.errno));
            let _ = fp.close();
            Ok(())
        }
        _ => Err(bad(p, "unknown stream")),
    }
}

fn vgw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let gz = l.geti(p)?;
    let nifti = l.geti(p)? != 0;
    let sl = l.geti(p)? != 0;
    let tk = l.tok(p)?;
    let g = getvg(p, &tk)?;
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let Ok(mut z) = ZnzFile::open(b"o.bin", b"wb", gz != 0) else {
        return Err(bad(p, "cannot open o.bin"));
    };
    p.errno = 0;
    p.vg_write(&mut z, &g, nifti, sl);
    let _ = z.close();
    match gzslurp(b"o.bin") {
        Some(b) => l.out(&hexbytes(&b)),
        None => l.out("nofile"),
    }
    Ok(())
}

fn vgr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let (opened, _) = zdata(p, l)?;
    let nifti = l.geti(p)? != 0;
    let sl = l.geti(p)? != 0;
    let tk = l.tok(p)?;
    let mut g = getvg(p, &tk)?;
    let mut fp = match opened {
        Ok(fp) => fp,
        Err(e) => {
            l.out("nofile");
            l.puti(i64::from(e));
            return Ok(());
        }
    };
    p.vg_read(&mut fp, &mut g, nifti, sl);
    putvg(l, &g);
    l.out("|");
    l.puti(i64::from(fp.eof()));
    l.puti(fp.tell());
    l.puti(i64::from(p.errno));
    let _ = fp.close();
    Ok(())
}

fn fsw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let gz = l.geti(p)?;
    let nifti = l.geti(p)? != 0;
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let Ok(mut z) = ZnzFile::open(b"o.bin", b"wb", gz != 0) else {
        return Err(bad(p, "cannot open o.bin"));
    };
    p.errno = 0;
    {
        let mut io = FsTags { fp: &mut z, nifti };
        while l.more() {
            let w = l.tok(p)?;
            l.out(&w);
            let r = match w.as_str() {
                "tag" => {
                    let t = l.geti(p)? as i32;
                    let len = l.geti(p)?;
                    if len < 0 {
                        return Err(bad(p, "a writer's length is not negative"));
                    }
                    let d = l.getx(p)?;
                    let b = padded(&d, len);
                    p.fst_write_tag(&mut io, t, &b, len)
                }
                "mat" => {
                    let t = l.geti(p)? as i32;
                    let tk = l.tok(p)?;
                    let m = getmat(p, &tk)?.unwrap_or_else(|| Matrix::zeros(0, 0, MATRIX_REAL));
                    p.fst_write_matrix(&mut io, &m, t)
                }
                "ctab" => {
                    let tk = l.tok(p)?;
                    let ct = getct(p, &tk)?;
                    p.fst_write_old_colortable(&mut io, ct.as_ref())
                }
                "frames" => {
                    let n = l.geti(p)?;
                    frames_mri(p, n)?;
                    let mut frames = Vec::new();
                    for _ in 0..n {
                        let tk = l.tok(p)?;
                        frames.push(getframe(p, &tk)?);
                    }
                    p.fst_write_mri_frames(&mut io, &frames)
                }
                "geom" => {
                    let sl = l.geti(p)? != 0;
                    let ta = l.tok(p)?;
                    let a = getvg(p, &ta)?;
                    let tb = l.tok(p)?;
                    let b = getvg(p, &tb)?;
                    p.fst_write_gcamorph_geom(&mut io, &a, &b, sl)?
                }
                "meta" => {
                    let a = l.geti(p)? as i32;
                    let b = l.geti(p)? as i32;
                    let k = dbits(&l.tok(p)?);
                    p.fst_write_gcamorph_meta(&mut io, a, b, k)
                }
                "labels" => {
                    let x = l.geti(p)? as i32;
                    let y = l.geti(p)? as i32;
                    let zz = l.geti(p)? as i32;
                    let n = i64::from(x.max(0)) * i64::from(y.max(0)) * i64::from(zz.max(0));
                    let mut labels = Vec::new();
                    for _ in 0..n {
                        labels.push(l.geti(p)? as i32);
                    }
                    p.fst_write_gcamorph_labels(&mut io, x, y, zz, &labels)
                }
                "dof" => {
                    let d = l.geti(p)? as i32;
                    p.fst_write_dof(&mut io, d)
                }
                "scan" => {
                    let sp = ScanParams {
                        te: fbits(&l.tok(p)?),
                        ti: fbits(&l.tok(p)?),
                        flip_angle: dbits(&l.tok(p)?),
                        field_strength: fbits(&l.tok(p)?),
                        pedir: l.getxn(p)?,
                    };
                    p.fst_write_scan_parameters(&mut io, &sp)
                }
                "ras" | "rasx" => {
                    let tk = l.tok(p)?;
                    let g = getvg(p, &tk)?;
                    if w == "ras" {
                        p.fst_write_ras_xform(&mut io, &g)
                    } else {
                        p.fst_write_ras_xform_extra(&mut io, &g)
                    }
                }
                "end" => p.fst_write_endtag(&mut io),
                _ => return Err(bad(p, "unknown FStagsIO writer")),
            };
            l.puti(i64::from(r));
        }
    }
    let _ = z.close();
    file_bytes(l);
    Ok(())
}

fn fsr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let (opened, fsize) = zdata(p, l)?;
    let nifti = l.geti(p)? != 0;
    let mut z = match opened {
        Ok(fp) => fp,
        Err(e) => {
            l.out("nofile");
            l.puti(i64::from(e));
            l.p = l.toks.len();
            return Ok(());
        }
    };
    {
        let mut io = FsTags { fp: &mut z, nifti };
        while l.more() {
            let op = l.tok(p)?;
            l.out(&op);
            match op.as_str() {
                "t" => {
                    let zl = l.geti(p)? as i32;
                    let mut len = -7777;
                    let r = p.fst_read_tagid_len(&mut io, &mut len, zl);
                    l.puti(i64::from(r));
                    l.puti(len);
                }
                "d" => {
                    let len = l.geti(p)?;
                    if len < 0 {
                        return Err(bad(p, "a reader's length is not negative here"));
                    }
                    let mut b = vec![0xeeu8; len.max(fsize) as usize + 16];
                    let r = p.fst_read_data(&mut io, &mut b, len);
                    l.puti(i64::from(r));
                    l.out(&hexbytes(&b[..len as usize]));
                }
                "m" => {
                    p.errno = 0;
                    let m = p.fst_read_matrix(&mut io);
                    let e = p.errno;
                    putmat(l, Some(&m));
                    l.puti(i64::from(e));
                }
                "c" => {
                    let ct = p.fst_read_old_colortable(&mut io);
                    putct(l, ct.as_ref());
                }
                "f" | "F" => {
                    let n = l.geti(p)?;
                    let len = l.geti(p)?;
                    let (first, last) = if op == "F" {
                        (l.geti(p)?, l.geti(p)?)
                    } else {
                        (0, 43)
                    };
                    frames_mri(p, n)?;
                    let mut frames = vec![StoredFrame::default(); n.max(0) as usize];
                    let r = p.fst_read_mri_frames(&mut io, &mut frames, len);
                    l.puti(i64::from(r));
                    for f in &frames {
                        let fields = frame_fields(f);
                        for j in first.max(0)..=last.min(43) {
                            l.out(&fields[j as usize]);
                        }
                    }
                }
                "g" | "G" => {
                    let sl = l.geti(p)? != 0;
                    let ta = l.tok(p)?;
                    let mut a = getvg(p, &ta)?;
                    let tb = l.tok(p)?;
                    let mut b = getvg(p, &tb)?;
                    let r = p.fst_read_gcamorph_geom(&mut io, &mut a, &mut b, sl);
                    l.puti(i64::from(r));
                    putvg(l, &a);
                    if op == "g" {
                        putvg(l, &b);
                    }
                }
                "e" => {
                    let (r, a, b, k) = p.fst_read_gcamorph_meta(&mut io);
                    l.puti(i64::from(r));
                    l.puti(i64::from(a));
                    l.puti(i64::from(b));
                    l.put_f64(k);
                }
                "l" => {
                    let x = l.geti(p)?;
                    let y = l.geti(p)?;
                    let zz = l.geti(p)?;
                    let mut labels = vec![-7777i32; (x.max(0) * y.max(0) * zz.max(0)) as usize];
                    let r = p.fst_read_gcamorph_labels(&mut io, &mut labels);
                    l.puti(i64::from(r));
                    for v in labels {
                        l.puti(i64::from(v));
                    }
                }
                "o" => {
                    let (r, d) = p.fst_read_dof(&mut io);
                    l.puti(i64::from(r));
                    l.puti(i64::from(d));
                }
                "s" => {
                    let dlen = l.geti(p)?;
                    let mut sp = ScanParams::default();
                    let r = p.fst_read_scan_parameters(&mut io, &mut sp, dlen);
                    l.puti(i64::from(r));
                    l.put_f32(sp.te);
                    l.put_f32(sp.ti);
                    l.put_f64(sp.flip_angle);
                    l.put_f32(sp.field_strength);
                    let room = dlen - 19;
                    match &sp.pedir {
                        None => l.out("null"),
                        Some(d) => {
                            let n = if room > 0 {
                                cstr(d).len().min(room as usize)
                            } else {
                                0
                            };
                            l.out(&hexbytes(&d[..n]));
                        }
                    }
                }
                "r" | "x" => {
                    let tk = l.tok(p)?;
                    let mut g = getvg(p, &tk)?;
                    let r = if op == "r" {
                        p.fst_read_ras_xform(&mut io, &mut g)
                    } else {
                        p.fst_read_ras_xform_extra(&mut io, &mut g)
                    };
                    l.puti(i64::from(r));
                    putvg(l, &g);
                }
                "k" => {
                    let t = l.geti(p)? as i32;
                    let len = l.geti(p)?;
                    let r = p.fst_skip_tag(&mut io, t, len)?;
                    l.puti(i64::from(r));
                }
                _ => return Err(bad(p, "unknown FStagsIO reader")),
            }
        }
    }
    l.out("|");
    l.puti(i64::from(z.eof()));
    l.puti(z.tell());
    l.puti(i64::from(p.errno));
    let _ = z.close();
    Ok(())
}

fn fsl(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let w = l.tok(p)?;
    let r = match w.as_str() {
        "tag" => {
            let t = l.geti(p)? as i32;
            let len = l.geti(p)?;
            let n = l.geti(p)? as i32 != 0;
            let a = l.geti(p)? as i32 != 0;
            p.getlen_tag(t, len, n, a)
        }
        "mat" => {
            let n = l.geti(p)? as i32 != 0;
            let a = l.geti(p)? as i32 != 0;
            p.getlen_matrix(n, a)
        }
        "ctab" => {
            let tk = l.tok(p)?;
            let ct = getct(p, &tk)?;
            let n = l.geti(p)? as i32 != 0;
            let a = l.geti(p)? as i32 != 0;
            p.getlen_old_colortable(ct.as_ref(), n, a)
        }
        "frames" => {
            let k = l.geti(p)? as i32;
            let n = l.geti(p)? as i32 != 0;
            let a = l.geti(p)? as i32 != 0;
            frames_mri(p, i64::from(k))?;
            p.getlen_mri_frames(k, n, a)
        }
        "geom" => {
            let ts = l.tok(p)?;
            let s = xstr(p, &ts)?;
            let tt = l.tok(p)?;
            let t = xstr(p, &tt)?;
            let n = l.geti(p)? as i32 != 0;
            let a = l.geti(p)? as i32 != 0;
            let sl = l.geti(p)? as i32 != 0;
            p.getlen_gcamorph_geom(&s, &t, n, a, sl)
        }
        "meta" => {
            let a = l.geti(p)? as i32 != 0;
            p.getlen_gcamorph_meta(a)
        }
        "labels" => {
            let x = l.geti(p)? as i32;
            let y = l.geti(p)? as i32;
            let zz = l.geti(p)? as i32;
            let len = l.geti(p)? as i32;
            let n = l.geti(p)? as i32 != 0;
            let a = l.geti(p)? as i32 != 0;
            p.getlen_gcamorph_labels(x, y, zz, len, n, a)
        }
        "dof" => {
            let _d = l.geti(p)?;
            let a = l.geti(p)? as i32 != 0;
            p.getlen_dof(a)
        }
        "scan" => {
            let pe = l.getxn(p)?;
            let a = l.geti(p)? as i32 != 0;
            p.getlen_scan_parameters(pe.as_deref(), a)
        }
        "ras" => {
            let a = l.geti(p)? as i32 != 0;
            p.getlen_ras_xform(a)
        }
        "rasx" => {
            let a = l.geti(p)? as i32 != 0;
            p.getlen_ras_xform_extra(a)
        }
        "end" => {
            let a = l.geti(p)? as i32 != 0;
            p.getlen_endtag(a)
        }
        _ => return Err(bad(p, "unknown length")),
    };
    l.puti(r);
    Ok(())
}

/// Part 2's commands: `None` for a command that is not one of them.
pub(super) fn call2(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    Some(match c {
        "tagwc" => tagwc(p, l),
        "tagwz" => tagwz(p, l),
        "tagrc" => tagrc(p, l),
        "tagrz" => tagrz(p, l),
        "cmdl" => cmdl(p, l),
        "ctw" => ctw(p, l),
        "ctr" => ctr(p, l),
        "vgw" => vgw(p, l),
        "vgr" => vgr(p, l),
        "fsw" => fsw(p, l),
        "fsr" => fsr(p, l),
        "fsl" => fsl(p, l),
        _ => return None,
    })
}
