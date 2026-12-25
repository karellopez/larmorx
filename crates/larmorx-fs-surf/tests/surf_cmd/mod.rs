// SPDX-License-Identifier: Apache-2.0
//! The black-box probe's commands over larmorx's clean room of FreeSurfer's surface files
//! (`specs/freesurfer-surfio.md` §170; the commands and encodings:
//! `validation/investigations/freesurfer-surfio-probe/README.md`): one command line in, the probe's result line out, each on
//! a process state of its own, the notices of the defects a line met added to its standard error.
//!
//! Shared by the golden cases (`tests/golden_surf.rs`) and the comparison's candidate program
//! (`validation/investigations/freesurfer-cleanroom-surf/candidate`, which includes this folder by path). The encodings of
//! numbers, strings, matrices and geometries are the fs.mri probe's (`larmorx-fs-core`'s `tests/mri_cmd/args.rs`).
//!
//! A command that takes files works in the folder `s` of the working folder, as the probe: one line at a time.

#[allow(dead_code)]
#[path = "../../../larmorx-fs-core/tests/mri_cmd/args.rs"]
pub mod args;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::surface::{Talairach, Values};
use larmorx_fs_surf::{Columns, Hemisphere, Mesh, Surface, names, positions, read, values, write};

use args::{Line, bad, hexbytes};

mod measures;
mod plain;

/// A stream that keeps what is written.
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

/// The files a call was given.
type Files = Vec<(Vec<u8>, Vec<u8>)>;

/// The folder a command works in.
pub(crate) struct Folder {
    back: PathBuf,
}

impl Folder {
    /// FILES: the folder `s` emptied and entered, each file written.
    fn enter(l: &mut Line) -> (Folder, Files) {
        let back = std::env::current_dir().expect("a working folder");
        let top = back.join("s");
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir(&top).expect("the folder s");
        let mut files = Files::new();
        for _ in 0..l.geti() {
            let name = l.getx();
            let bytes = if let Some(place) = l.peek_file() {
                std::fs::read(place).unwrap_or_else(|_| bad("a file of the machine is not there"))
            } else {
                l.getx()
            };
            files.push((name, bytes));
        }
        std::env::set_current_dir(&top).expect("the folder s");
        for (name, bytes) in &files {
            let path = path_of(name);
            if name.ends_with(b"/") {
                std::fs::create_dir_all(&path).expect("a folder");
            } else {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).expect("a folder");
                }
                std::fs::write(&path, bytes).expect("a file");
            }
        }
        (Folder { back }, files)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.back);
    }
}

/// Every file below a folder, by its name with `/`.
fn walk(dir: &Path, prefix: &str, names: &mut Vec<String>) {
    let Ok(list) = std::fs::read_dir(dir) else {
        return;
    };
    for e in list.flatten() {
        let n = format!("{prefix}{}", e.file_name().to_string_lossy());
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&e.path(), &format!("{n}/"), names);
        } else {
            names.push(n);
        }
    }
}

/// The printed form of arrays and files: whole, or their size and FNV-1a hash.
pub(crate) struct Bytes(bool);

impl Bytes {
    fn put(&self, l: &mut Line, b: &[u8]) {
        if !self.0 {
            l.out(hexbytes(b));
            return;
        }
        let h = b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &c| {
            (h ^ u64::from(c)).wrapping_mul(0x100_0000_01b3)
        });
        l.out(format!("h{}:{h:016x}", b.len()));
    }

    /// The files the call made or changed.
    fn files(&self, l: &mut Line, given: &Files) {
        let mut names = Vec::new();
        walk(Path::new("."), "", &mut names);
        names.sort();
        l.out("|");
        for n in names {
            let b = std::fs::read(&n).unwrap_or_default();
            if !given.iter().any(|(g, had)| g == n.as_bytes() && *had == b) {
                l.puts(Some(n.as_bytes()));
                self.put(l, &plain::contents(&n, b));
            }
        }
    }

    fn surface(&self, l: &mut Line, s: Option<&Surface>) {
        let Some(s) = s else {
            l.out("null");
            return;
        };
        for v in [
            s.kind,
            s.mesh.vertices() as i32,
            s.mesh.faces().len() as i32,
            s.hemisphere.code(),
        ] {
            l.puti(i64::from(v));
        }
        l.puts(Some(&s.name));
        l.puti(i64::from(s.real_ras));
        l.puti(i64::from(s.file_real_ras));
        let g = &s.geometry;
        for v in [g.valid, g.width, g.height, g.depth] {
            l.puti(i64::from(v));
        }
        for v in [g.xsize, g.ysize, g.zsize] {
            l.putf(v);
        }
        for v in [g.x, g.y, g.z, g.c].iter().flatten() {
            l.putf(*v);
        }
        l.puts(Some(&g.fname));
        l.putf(s.group_area);
        l.puti(s.commands.len() as i64);
        for c in &s.commands {
            l.puts(Some(c));
        }
        self.put(l, &little_endian(&s.position));
        let f: Vec<u8> = s
            .mesh
            .faces()
            .as_flattened()
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        self.put(l, &f);
    }
}

impl Bytes {
    /// CURV and ANNOT: what the file held beside the surface.
    fn beside(&self, l: &mut Line, s: &Surface) {
        let v = s
            .values
            .as_deref()
            .cloned()
            .unwrap_or_else(|| Values::none(s.mesh.vertices()));
        for x in v.range {
            l.putf(x);
        }
        for c in [&v.curvature, &v.value] {
            self.put(
                l,
                &c.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(),
            );
        }
        let a: Vec<u8> = v.annotation.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.put(l, &a);
        let Some(t) = &v.table else {
            l.out("null");
            return;
        };
        l.puti(t.entries.len() as i64);
        l.puts(Some(&t.fname));
        l.puti(i64::from(t.version));
        for e in &t.entries {
            let Some(e) = e else {
                l.out("0");
                continue;
            };
            l.out("1");
            l.puts(Some(&e.name));
            for k in e.rgbai {
                l.puti(i64::from(k));
            }
            for f in e.rgbaf {
                l.putf(f);
            }
        }
    }
}

fn little_endian(c: &Columns) -> Vec<u8> {
    c.triples()
        .flat_map(|t| t.into_iter().flat_map(f32::to_le_bytes))
        .collect()
}

/// SURF, a surface to write.
fn surface(p: &mut Process, l: &mut Line) -> Result<Surface, Stop> {
    let (kind, nv, _) = (l.geti(), l.geti(), l.geti());
    let word = |b: &[u8]| [b[0], b[1], b[2], b[3]];
    let position = Columns::from_triples(
        l.getx()
            .as_chunks::<12>()
            .0
            .iter()
            .map(|t| [0, 4, 8].map(|i| f32::from_le_bytes(word(&t[i..])))),
    );
    let faces = l
        .getx()
        .as_chunks::<12>()
        .0
        .iter()
        .map(|t| [0, 4, 8].map(|i| u32::from_le_bytes(word(&t[i..]))))
        .collect();
    let mut s = Surface::new(Arc::new(Mesh::new(nv as usize, faces)), position);
    s.kind = kind;
    s.real_ras = l.geti();
    let mut g = VolGeom::default();
    l.getg(&mut g, true);
    s.geometry = g;
    s.group_area = l.getf();
    s.commands = (0..l.geti()).map(|_| l.getx()).collect();
    if let Some(m) = l.getm(p)? {
        s.talairach = Some(Talairach {
            transform: p.lta_alloc(1, None)?,
            to: Some(m),
            from: None,
        });
    }
    s.hemisphere = Hemisphere::of_code(l.geti());
    s.name = l.getx();
    Ok(s)
}

fn call(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let c = l.tok().to_owned();
    let bytes = Bytes(l.take("hash"));
    match c.as_str() {
        "snt" => {
            let n = l.getx();
            let t = names::file_name_type(p, &n);
            l.puti(i64::from(t));
        }
        "srd" | "srf" => {
            let _folder = Folder::enter(l);
            let n = l.getx();
            let tkregister = c == "srf" || l.geti() != 0;
            p.errno = 0;
            let s = read::mris_read(p, &n, tkregister)?;
            l.puti(i64::from(p.gerror));
            bytes.surface(l, s.as_ref());
        }
        "svo" => {
            let _folder = Folder::enter(l);
            let n = l.getx();
            let c = positions::read_vertices_only(p, &n)?;
            l.puti(i64::from(p.gerror));
            match c {
                None => l.out("null"),
                Some(c) => {
                    l.puti(c.len() as i64);
                    bytes.put(l, &little_endian(&c));
                }
            }
        }
        "spo" => {
            let _folder = Folder::enter(l);
            let (n, m) = (l.getx(), l.getx());
            let Some(mut s) = read::mris_read(p, &n, true)? else {
                bad("spo: the first surface cannot be read");
            };
            let r = positions::read_vertex_positions(p, &mut s, &m)?;
            l.puti(i64::from(r));
            l.puti(i64::from(p.gerror));
            bytes.surface(l, Some(&s));
        }
        "swr" => {
            let (_folder, given) = Folder::enter(l);
            let s = surface(p, l)?;
            let n = l.getx();
            p.errno = 0;
            let r = write::mris_write(p, &s, &n)?;
            l.puti(i64::from(r));
            l.puti(i64::from(p.gerror));
            bytes.files(l, &given);
        }
        "srr" => {
            let _folder = Folder::enter(l);
            let n = l.getx();
            let tkregister = l.geti() != 0;
            let s = read::mris_read(p, &n, tkregister)?;
            let m = l.getx();
            match s {
                None => l.out("null"),
                Some(s) => {
                    let r = write::mris_write(p, &s, &m)?;
                    l.puti(i64::from(r));
                    p.errno = 0;
                    let t = read::mris_read(p, &m, tkregister)?;
                    l.puti(i64::from(p.gerror));
                    bytes.surface(l, t.as_ref());
                    if let Some(t) = t {
                        bytes.beside(l, &t);
                    }
                }
            }
        }
        "cwr" => {
            let (_folder, given) = Folder::enter(l);
            let n = l.getx();
            let Some(s) = read::mris_read(p, &n, true)? else {
                bad("the surface cannot be read");
            };
            let v: Vec<f32> = l
                .getx()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            let n = l.getx();
            let called = (!l.take("null")).then(|| l.getx());
            (p.gerror, p.errno) = (0, 0);
            let r = values::write_values_called(p, &s, &v, &n, called.as_deref())?;
            l.puti(i64::from(r));
            l.puti(i64::from(p.gerror));
            bytes.files(l, &given);
        }
        "crd" => {
            let _folder = Folder::enter(l);
            let n = l.getx();
            let Some(s) = read::mris_read(p, &n, true)? else {
                bad("the surface cannot be read");
            };
            let n = l.getx();
            p.set_values_frame(l.geti());
            let mut v = Values::none(s.mesh.vertices());
            for (i, c) in v.curvature.iter_mut().enumerate() {
                *c = 0.25 * i as f32;
            }
            (p.gerror, p.errno) = (0, 0);
            let r = values::read_values(p, &s, &n, &mut v)?;
            l.puti(i64::from(r));
            l.puti(i64::from(p.gerror));
            v.range.into_iter().for_each(|x| l.putf(x));
            for list in [&v.curvature, &v.value] {
                let b: Vec<u8> = list.iter().flat_map(|x| x.to_le_bytes()).collect();
                bytes.put(l, &b);
            }
        }
        "smp" => measures::smp(p, l, &bytes)?,
        "srw" => {
            let (_folder, given) = Folder::enter(l);
            let n = l.getx();
            let tkregister = l.geti() != 0;
            let s = read::mris_read(p, &n, tkregister)?;
            let m = l.getx();
            match s {
                None => l.out("null"),
                Some(s) => {
                    let r = write::mris_write(p, &s, &m)?;
                    l.puti(i64::from(r));
                    bytes.files(l, &given);
                }
            }
        }
        // larmorx's own: a surface's vertices, faces and edges
        "count" => {
            let _folder = Folder::enter(l);
            let n = l.getx();
            match read::counts(p, &n)? {
                None => l.out("null"),
                Some(c) => {
                    for v in [c.vertices, c.faces, c.edges] {
                        l.puti(v as i64);
                    }
                    l.puti(c.euler());
                }
            }
        }
        _ => bad(&format!("unknown command {c}")),
    }
    Ok(())
}

/// One line: its prefixes, its command, its result.
pub fn run_line(toks: &[String], mode: UpstreamDefects, env: &Environment) -> String {
    let (o, e) = (Buf::default(), Buf::default());
    let mut p = Process::new(env.clone(), mode, Box::new(o.clone()), Box::new(e.clone()));
    p.progname = b"fs_volume_probe".to_vec();
    let mut first = 0;
    for t in toks {
        if let Some(h) = t.strip_prefix("+gdiag=") {
            p.gdiag = u64::from_str_radix(h, 16).unwrap_or(0);
        } else if let Some(n) = t.strip_prefix("+gdiagno=") {
            p.gdiag_no = n.parse().unwrap_or(0);
        } else if let Some((name, value)) = t.strip_prefix("+env=").and_then(|e| e.split_once('='))
        {
            p.env.set(name.as_bytes(), value.as_bytes());
        } else if !t.starts_with('@') {
            break;
        }
        first += 1;
    }
    let mut l = Line::new(toks[first..].to_vec());
    let r = call(&mut p, &mut l);
    p.flush();
    let res = match r {
        Ok(()) => l.result(),
        Err(s) if s.status() == 0 => l.result(),
        Err(s) => format!("EXIT {}", s.status()),
    };
    let notices = p.take_notices();
    let mut err = e.0.lock().expect("buffer").clone();
    for n in notices.as_slice() {
        err.extend_from_slice(n.line().as_bytes());
        err.push(b'\n');
    }
    let out = o.0.lock().expect("buffer").clone();
    let [out, err] = [out, err].map(|b| plain::without_folder(&b));
    format!("{res} | {} {}", hexbytes(&out), hexbytes(&err))
}
