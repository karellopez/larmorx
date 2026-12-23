// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's binary surface files, as far as the number of their vertices, faces and edges needs them
//! (`specs/freesurfer-surfio.md` §60, §73 to §75, §85, §86, §92): the triangle and the quadrangle files.
//!
//! FreeSurfer computes neighbours, distances, normals and areas at every read, which its Euler number does
//! not use: here they are left out.

use larmorx_core::defects::{FS_126, FS_346, FS_347, FS_348, FS_352, FS_353, FS_354};
use larmorx_fs_core::clib::is_c_space;
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::maths::mfiles::CStream;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::process::{BUILD_ROOT, codes};
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};

use crate::text::{doubles, floats};

/// A surface's faces, each its vertices' numbers.
#[derive(Debug, Default)]
pub struct Surface {
    pub vertices: usize,
    pub faces: Vec<[u32; 3]>,
}

const TRIANGLES: i32 = 0xff_fffe;
const QUADRANGLES: i32 = 0xff_ffff;
const FLOAT_QUADRANGLES: i32 = 0xff_fffd;

/// What the tags after the faces say.
struct Tags {
    real_ras: i32,
    geometry: VolGeom,
}

impl Surface {
    /// `MRISread` of a file whose name has none of the endings of other formats. None after the messages
    /// of a file that cannot be read.
    pub fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
        let name = match form(p, name)? {
            Form::Plain => name,
            Form::None => return Ok(None),
            Form::Gifti => {
                p.put_err(b"larmorx does not read GIFTI surfaces yet\n");
                return Err(Stop::Exit(1));
            }
        };
        let mut file = match CFile::open(name, b"r") {
            Ok(file) => file,
            Err(errno) => {
                p.errno = errno;
                let text = [b"MRISread(", name, b"): could not open file"].concat();
                p.error_printf(codes::NO_FILE, &text);
                return Ok(None);
            }
        };
        let mut magic = [0; 3];
        if file.read_bytes(&mut magic).0 < 3 {
            p.put_out(&[b"ERROR: reading ", name, b"\nRead 0 bytes, expected 1\n"].concat());
            return Ok(None);
        }
        let read = match i32::from_be_bytes([0, magic[0], magic[1], magic[2]]) {
            TRIANGLES => triangles(p, name, &mut file)?,
            QUADRANGLES => quadrangles(p, name, &mut file, QUADRANGLES)?,
            FLOAT_QUADRANGLES => quadrangles(p, name, &mut file, FLOAT_QUADRANGLES)?,
            _ => {
                let _ = file.reposition(0, false);
                quadrangles(p, name, &mut file, 0)?
            }
        };
        let Some((surface, tags)) = read else {
            return Ok(None);
        };
        if surface
            .faces
            .iter()
            .flatten()
            .any(|&v| v as usize >= surface.vertices)
        {
            // (FS-352 with `reproduce`)
            return Err(Stop::Exit(139));
        }
        transform(p, name, &tags.geometry)?;
        if tags.real_ras != 0 && tags.geometry.valid == 0 {
            let tail = b" doesn't have valid volume geometry!\n";
            p.put_out(&[b"ERROR: Surface ", name, tail].concat());
            return Ok(None);
        }
        Ok(Some(surface))
    }

    /// The vertices less the edges plus the faces.
    pub fn euler(&self) -> i64 {
        self.vertices as i64 - self.edges() as i64 + self.faces.len() as i64
    }

    /// The pairs of vertices that a face joins.
    fn edges(&self) -> usize {
        let sides = |f: &[u32; 3]| {
            let sides = [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])];
            sides.map(|(a, b)| (a.min(b), a.max(b)))
        };
        // each side at its lower vertex: the upper ones in the order of the lower ones
        let mut from = vec![0usize; self.vertices + 1];
        for (low, _) in self.faces.iter().flat_map(sides) {
            from[low as usize + 1] += 1;
        }
        for k in 0..self.vertices {
            from[k + 1] += from[k];
        }
        let mut upper = vec![0u32; 3 * self.faces.len()];
        let mut next = from.clone();
        for (low, high) in self.faces.iter().flat_map(sides) {
            let at = &mut next[low as usize];
            upper[*at] = high;
            *at += 1;
        }
        let of_vertex = (0u32..).zip(from.windows(2));
        of_vertex
            .map(|(low, of)| {
                let upper = &mut upper[of[0]..of[1]];
                upper.sort_unstable();
                let others = upper.chunk_by(|a, b| a == b);
                others.filter(|same| same[0] != low).count()
            })
            .sum()
    }
}

/// How a surface's name is read (§60).
enum Form {
    Plain,
    Gifti,
    /// Neither file is there, said.
    None,
}

fn form(p: &mut Process, name: &[u8]) -> Result<Form, Stop> {
    let other = [name, b".gii"].concat();
    if other.len() >= 1024 {
        p.note(&FS_126, "the name is used whole");
        if p.mode().reproduce() {
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(Stop::Exit(134));
        }
    }
    let opens = |p: &mut Process, name: &[u8]| match CFile::open(name, b"r") {
        Ok(_) => true,
        Err(errno) => {
            p.errno = errno;
            false
        }
    };
    let (plain, gifti) = (opens(p, name), opens(p, &other));
    if plain && gifti {
        let head = [b"[ERROR] both ", name, b" and ", &other[..], b" exist. "].concat();
        let what = b"Check FS_GII setting, remove unused files\n";
        p.put_out(&[&head[..], what].concat());
        return Err(Stop::Exit(1));
    }
    let set = p.env.get("FS_GII") == Some(b".gii");
    if set && gifti {
        let head = [b"[INFO] read, FS_GII set, read as ", &other[..]].concat();
        p.put_out(&[&head[..], b" (", name, b")\n"].concat());
        return Ok(Form::Gifti);
    }
    if set {
        let head = [b"[INFO] read, FS_GII set, cannot find ", &other[..]].concat();
        p.put_out(&[&head[..], b", trying ", name, b" ...\n"].concat());
        return Ok(Form::Plain);
    }
    if plain {
        return Ok(Form::Plain);
    }
    let head = [b"[INFO] read, cannot find ", name, b", trying "].concat();
    p.put_out(&[&head[..], &other, b" ...\n"].concat());
    if gifti {
        return Ok(Form::Gifti);
    }
    let first = [b"** failed to open GIFTI XML file '", &other[..], b"'\n"].concat();
    let second = [
        b"mrisReadGIFTIdanum: ERROR reading gifti ",
        &other[..],
        b"\n",
    ]
    .concat();
    p.put_err(&[first, second].concat());
    Ok(Form::None)
}

/// `count` numbers of `N` bytes: read together, or by `one` where the file does not hold them all.
fn numbers<const N: usize, T>(
    p: &mut Process,
    file: &mut CFile,
    count: usize,
    whole: impl Fn([u8; N]) -> T,
    one: impl Fn(&mut Process, &mut CFile) -> T,
) -> Vec<T> {
    let start = file.ftell();
    let mut bytes = Vec::new();
    // (a count that is not true asks for no more memory than the file holds)
    let mut part = vec![0; (count * N).min(1 << 20)];
    while bytes.len() < count * N {
        let n = part.len().min(count * N - bytes.len());
        let (got, _) = file.read_bytes(&mut part[..n]);
        bytes.extend_from_slice(&part[..got]);
        if got < n {
            break;
        }
    }
    if bytes.len() == count * N {
        return bytes.as_chunks().0.iter().map(|b| whole(*b)).collect();
    }
    let _ = file.reposition(start.max(0) as u64, false);
    (0..count).map(|_| one(p, file)).collect()
}

/// §74.
fn triangles(
    p: &mut Process,
    name: &[u8],
    file: &mut CFile,
) -> Result<Option<(Surface, Tags)>, Stop> {
    if !p.env.is_set("TRIANGULARSURFACE_NOEXTRA_READ") {
        let mut line = file.fgets(200).ok().flatten().unwrap_or_default();
        if line.len() == 199 && line.last() != Some(&b'\n') {
            p.note(&FS_354, "the first line read to its end");
            while p.mode().fix() && line.last().is_some_and(|&c| c != b'\n') {
                line = file.fgets(200).ok().flatten().unwrap_or_default();
            }
        }
        while let Ok(Some(c)) = file.peek() {
            if !is_c_space(c) {
                break;
            }
            file.advance();
        }
    }
    let (vertices, faces) = (p.fread_int(file), p.fread_int(file));
    if vertices < 0 || faces < 0 {
        for (line, what, n) in [(5520, "nvertices", vertices), (5521, "nfaces", faces)] {
            let head = format!("{BUILD_ROOT}/utils/mrisurf_io.cpp:{line} ");
            let tail = format!(" freadInt returned {what}:{n} \n");
            p.put_err(&[head.as_bytes(), name, tail.as_bytes()].concat());
        }
        return Err(Stop::Exit(1));
    }
    let (vertices, faces) = (vertices as usize, faces as usize);
    coordinates(p, file, vertices)?;
    let mut all = Vec::with_capacity(faces.min(1 << 24));
    let numbers = numbers(p, file, 3 * faces, i32::from_be_bytes, Process::fread_int);
    for (f, face) in numbers.as_chunks::<3>().0.iter().enumerate() {
        if let Some(k) = face.iter().position(|&v| v < 0 || v as usize >= vertices) {
            let text = format!("f[{f}]->v[{k}] = {} - out of range!\n", face[k]);
            p.error_exit(codes::BAD_FILE, text.as_bytes())?;
        }
        all.push(face.map(|v| v as u32));
    }
    let tags = tags(p, name, file, "MRISread")?;
    let surface = Surface {
        vertices,
        faces: all,
    };
    Ok(Some((surface, tags)))
}

/// Three `float`s for each vertex: numbers that are no places end the program.
fn coordinates(p: &mut Process, file: &mut CFile, vertices: usize) -> Result<(), Stop> {
    let all = numbers(
        p,
        file,
        3 * vertices,
        f32::from_be_bytes,
        Process::fread_float,
    );
    let far = |v: &f32| v.abs() > 10_000.0 || !v.is_finite();
    let Some(k) = all.iter().position(far) else {
        return Ok(());
    };
    let axis = ["x", "y", "z"][k % 3];
    let head = [&p.progname[..], b": vertex "].concat();
    let text = floats(&format!("{} {axis} coordinate %f!", k / 3), &all[k..k + 1]);
    p.error_exit(codes::BAD_FILE, &[head, text].concat())
}

/// §75, of the magic number `kind` (0: the old format).
fn quadrangles(
    p: &mut Process,
    name: &[u8],
    file: &mut CFile,
    kind: i32,
) -> Result<Option<(Surface, Tags)>, Stop> {
    let three = |p: &mut Process, file: &mut CFile| {
        let mut v = 0;
        p.fread3(&mut v, file);
        v
    };
    let (vertices, quadrangles) = (three(p, file), three(p, file));
    let head = [b"ERROR: MRISread: file '", name, b"' has "].concat();
    let tail = b"!\nProbably trying to use a scalar data file as a surface!\n";
    if vertices == 0 {
        let text = [&head[..], b"0 vertices", tail].concat();
        p.error_exit(codes::BAD_FILE, &text)?;
    }
    if quadrangles > 4 * vertices {
        p.put_err(format!("nquads={quadrangles},  nvertices={vertices}\n").as_bytes());
        let text = [&head[..], b"many more faces than vertices", tail].concat();
        p.error_exit(codes::BAD_FILE, &text)?;
    }
    let vertices = vertices.max(0) as usize;
    match kind {
        QUADRANGLES => {
            numbers(
                p,
                file,
                3 * vertices,
                i16::from_be_bytes,
                Process::fread_short,
            );
        }
        FLOAT_QUADRANGLES => {
            numbers(
                p,
                file,
                3 * vertices,
                f32::from_be_bytes,
                Process::fread_float,
            );
        }
        _ => {
            for _ in 0..vertices {
                numbers(p, file, 3, i16::from_be_bytes, Process::fread_short);
                let mut faces = 0;
                p.fread1(&mut faces, file);
                numbers(
                    p,
                    file,
                    faces.max(0) as usize,
                    |b: [u8; 3]| b,
                    |_, _| [0; 3],
                );
            }
        }
    }
    let count = 4 * quadrangles.max(0) as usize;
    let number = |[a, b, c]: [u8; 3]| u32::from_be_bytes([0, a, b, c]);
    let numbers = numbers(p, file, count, number, |p, file| three(p, file) as u32);
    let mut faces = Vec::with_capacity(numbers.len() / 2);
    for q in numbers.as_chunks::<4>().0 {
        let split = (1.9 * f64::from(q[0])).sqrt() + (3.5 * f64::from(q[1])).sqrt();
        let split = p.nint(split);
        let [a, b, c, d] = *q;
        let two = if split % 2 == 0 {
            [[a, b, d], [c, d, b]]
        } else {
            [[a, b, c], [a, c, d]]
        };
        for (k, face) in two.into_iter().enumerate() {
            if face[0] == face[1] || face[1] == face[2] || face[2] == face[0] {
                if k == 0 {
                    p.note(&FS_353, "the second triangle made");
                    if p.mode().reproduce() {
                        break;
                    }
                }
                continue;
            }
            if let Some(&v) = face.iter().find(|&&v| v as usize >= vertices) {
                p.note(&FS_352, "the file refused");
                if p.mode().fix() {
                    let text = format!("): face {} vertex {v} out of range", faces.len());
                    let head = [b"__MRISreadQuadrangleFile(", name].concat();
                    p.error_printf(codes::BAD_FILE, &[&head[..], text.as_bytes()].concat());
                    return Ok(None);
                }
            }
            faces.push(face);
        }
    }
    let tags = tags(p, name, file, "__MRISreadQuadrangleFile")?;
    Ok(Some((Surface { vertices, faces }, tags)))
}

/// §73: what the tags of `who`'s file say of its coordinates.
fn tags(p: &mut Process, name: &[u8], file: &mut CFile, who: &str) -> Result<Tags, Stop> {
    let mut out = Tags {
        real_ras: 0,
        geometry: VolGeom::default(),
    };
    if p.env.is_set("FS_SKIP_TAGS") {
        return Ok(out);
    }
    let triangles = who == "MRISread";
    let failed = |p: &mut Process, code: i32, text: String| {
        let head = [who.as_bytes(), b"(", name, b"): "].concat();
        p.error_exit(code, &[&head[..], text.as_bytes()].concat())
    };
    let mut commands = 0;
    loop {
        let mut length = 0;
        match p.tag_read_start(file, &mut length) {
            0 => return Ok(out),
            32 => {
                let area = f64::from(p.fread_float(file));
                if !triangles {
                    let text = "reading group avg surface area %2.0f cm^2 from file\n";
                    p.put_out(&doubles(text, &[area / 100.0]));
                }
            }
            20 => {
                let start = file.ftell().max(0) as u64;
                let mut text = CStream::new(file.read_rest().0);
                p.read_vol_geom(&mut text, &mut out.geometry);
                let _ = file.reposition(start + text.pos as u64, false);
            }
            2 => {
                let mut flag = 0;
                p.fread_int_ex(&mut flag, file);
                out.real_ras = flag;
            }
            3 => {
                if commands >= 1000 {
                    p.note(&FS_347, "an error");
                    let text = format!("too many commands ({commands}) in file");
                    failed(p, codes::NO_MEMORY, text)?;
                }
                commands += 1;
                if length == -1 {
                    p.note(&FS_346, "an error");
                    if p.mode().fix() {
                        failed(p, codes::BAD_FILE, "a command line of length -1".into())?;
                    }
                    length = i64::MAX - 1;
                } else if !(0..1 << 40).contains(&length) {
                    p.errno = 12;
                    if !triangles {
                        p.note(&FS_348, "an error");
                        if p.mode().reproduce() {
                            return Err(Stop::Exit(139));
                        }
                    }
                    failed(
                        p,
                        codes::NO_MEMORY,
                        format!("could not allocate {length} byte cmdline"),
                    )?;
                }
                let mut left = u64::try_from(length).unwrap_or(0);
                let mut part = vec![0; 1 << 12];
                while left > 0 {
                    let n = left.min(1 << 12) as usize;
                    let (got, _) = file.read_bytes(&mut part[..n]);
                    left -= got as u64;
                    if got < n {
                        break;
                    }
                }
            }
            tag => {
                p.tag_skip(file, tag, length)?;
            }
        }
    }
}

/// §92, as far as it says something: the Talairach transform beside the surface.
fn transform(p: &mut Process, name: &[u8], geometry: &VolGeom) -> Result<(), Stop> {
    let folder = name
        .iter()
        .rposition(|&c| c == b'/')
        .map_or(&b"."[..], |k| &name[..k]);
    let file = [folder, b"/../mri/transforms/talairach.xfm"].concat();
    if let Err(errno) = CFile::open(&file, b"r") {
        p.errno = errno;
        return Ok(());
    }
    let Some(lta) = p.lta_read_ex(&file, &mut FileSystem)? else {
        let head = b"mrisReadTransform: could not read xform file '";
        p.error_printf(codes::NO_FILE, &[&head[..], &file, b"'"].concat());
        return Ok(());
    };
    let Some(source) = lta.xforms.first().map(|t| &t.src) else {
        return Ok(());
    };
    // (FLT_EPSILON; a difference that is no number counts)
    let near = |a: f32, b: f32| f64::from((a - b).abs()) < f64::from(f32::EPSILON);
    let same = geometry.c.iter().zip(&source.c).all(|(&a, &b)| near(a, b));
    if source.valid != 0 && geometry.valid != 0 && !same {
        let head = "WARNING: the source volume info is not consistent between the info contained\nWARNING: in the surface data (%f,%f,%f) and that of the transform (%f,%f,%f).\n";
        let centres = [geometry.c, source.c].concat();
        p.put_err(&floats(head, &centres));
    }
    Ok(())
}
