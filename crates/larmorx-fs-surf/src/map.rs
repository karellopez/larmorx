// SPDX-License-Identifier: Apache-2.0
//! Numbers of a sphere's surface on a flat map (`specs/mrisp_paint.md` §3, `specs/mris_register.md` §4): `cols` columns from the +z pole to
//! the other one, `rows` rows around z. An atlas of a folding pattern is such a map in a file; a surface's own numbers are put on one,
//! blurred there as on the sphere, and read again at any place.

use std::f64::consts::PI;

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{FS_864, FS_1582, FS_2336};
use larmorx_core::libtiff::TiffMessages;
use larmorx_core::math::Libm;
use larmorx_fs_core::atan;
use larmorx_fs_core::clib::{printf::sprintf_f64, scan_d};
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::process::{Process, Stop, codes};
use larmorx_io::tiff::{self, Tiff, Value, tag};

use crate::names::text;
use crate::real::{Exact, Real, three};
use crate::shape::{Four, Shape};
use crate::threads::{each, pieces};

type E = Exact;

/// The vertices of one job.
const PIECE: usize = 1024;

/// A map: its frames one after the other, each row after row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map {
    pub cols: usize,
    pub rows: usize,
    pub frames: Vec<Vec<f32>>,
}

/// A process's two streams as libtiff's.
struct Out<'a>(&'a mut Process);

impl Streams for Out<'_> {
    fn out(&mut self, text: &str) {
        self.0.put_out(text.as_bytes());
    }
    fn err(&mut self, text: &str) {
        self.0.put_err(text.as_bytes());
    }
}

/// A page's shape: width, height, samples, bits, orientation.
type Page = [u32; 5];

/// A page's shape as its tags say it.
fn page(t: &mut Tiff, s: &mut Out) -> Page {
    let mut of = |k| match t.get_field_defaulted(k, s) {
        Some(Value::U32(v)) => v,
        Some(Value::U16(v)) => v.into(),
        Some(Value::I32(v)) => v as u32,
        _ => 0,
    };
    [
        of(tag::IMAGEWIDTH),
        of(tag::IMAGELENGTH),
        of(tag::SAMPLESPERPIXEL),
        of(tag::BITSPERSAMPLE),
        of(tag::ORIENTATION),
    ]
}

impl Map {
    /// A map file (`MRISPread`): every page of a TIFF a frame, or a volume whose slices are the frames; none after a message.
    pub fn read(p: &mut Process, name: &[u8]) -> Result<Option<Map>, Stop> {
        if matches!(p.mri_identify(name), ftype::MGH | ftype::NII) {
            p.put_out(b"reading MRISP from mgh file\n");
            let Some(m) = p.mri_read_whole(name)? else {
                let t = text(&[b"MRISPread(", name, b"): could not read MGH file"]);
                p.error_printf(codes::NO_FILE, &t);
                return Ok(None);
            };
            let (w, h, d) = (m.geom.width, m.geom.height, m.geom.depth);
            let mut frames = Vec::new();
            for z in 0..d {
                let mut f = Vec::with_capacity((w * h).max(0) as usize);
                for y in 0..h {
                    for x in 0..w {
                        f.push(p.mri_get_vox_val(&m, x, y, z, 0, 0)?);
                    }
                }
                frames.push(f);
            }
            return Ok(Some(Map {
                cols: w as usize,
                rows: h as usize,
                frames,
            }));
        }
        let map = match ending(name) {
            // (`#n` at the name's end: from page n on, all of them below 0)
            (file, first, kind) if TIFF.contains(&&kind[..]) => {
                Map::from_tiff(p, file, first.max(0) as u32)?
            }
            other => {
                picture(p, other)?;
                None
            }
        };
        if map.is_none() {
            let t = text(&[b"MRISPread(", name, b"): could not open file"]);
            p.error_printf(codes::NO_FILE, &t);
        }
        Ok(map)
    }

    /// The pages of a TIFF file from page `first` on (`specs/freesurfer-io.md` §148) as frames: strips of one float a pixel. A page's rows
    /// are the map's from the last to the first when it says that its first row is the lowest one, which FreeSurfer's do.
    fn from_tiff(p: &mut Process, name: &[u8], first: u32) -> Result<Option<Map>, Stop> {
        let file = String::from_utf8_lossy(name).into_owned();
        let options = tiff::Options {
            upstream_defects: p.mode(),
            max_alloc: None,
            messages: TiffMessages::default(),
        };
        let mut map = Map::default();
        let (mut count, mut k, mut shape) = (0, 0, None);
        // (the file is opened again for every page; the first time its pages are counted)
        let mut counted = false;
        while !counted || k < count {
            let mut s = Out(p);
            let open = Tiff::open(&file, "r", options, &mut s).ok().flatten();
            let Some(mut t) = open else {
                return Ok(None);
            };
            if !counted {
                count = t.number_of_directories(&mut s);
                (k, counted) = (first as u16, true);
                if first >= u32::from(count) {
                    let [w, h, ..] = page(&mut t, &mut s);
                    t.close(&mut s);
                    return no_page(p, name, [w as usize, h as usize], [first, count.into()]);
                }
            }
            if !matches!(t.set_directory(k, &mut s), Ok(true)) {
                break;
            }
            let own = page(&mut t, &mut s);
            let [w, h, samples, bits, orientation] = own;
            let kept = *shape.get_or_insert(own);
            if (w, h) != (kept[0], kept[1]) {
                s.out("TiffReadImageDirectory():  pages have different image size. open them individually.");
                return Err(Stop::Exit(1));
            }
            if t.tiled() || samples != 1 || bits != 32 {
                t.close(&mut s);
                let what = format!(
                    "): pages of {samples} samples of {bits} bits are no map (one float a pixel)"
                );
                p.error_printf(
                    codes::UNSUPPORTED,
                    &text(&[b"MRISPread(", name, what.as_bytes()]),
                );
                return Ok(None);
            }
            s.out(&format!("TiffReadStrippedImage(): read strip image {w} x {h}, nsamples = {samples}, bits_per_sample = {bits}\n"));
            let (w, h) = (w as usize, h as usize);
            let mut frame = vec![0f32; w * h];
            let mut line = vec![0u8; (t.scanline_size().max(0) as usize).max(4 * w)];
            for r in 0..h {
                let to = match orientation {
                    4 => r,
                    1 => h - 1 - r,
                    o => {
                        t.close(&mut s);
                        let m =
                            format!("IMAGE: orientation = {o}. we support only topleft or botleft");
                        p.error_exit(codes::BAD_PARM, m.as_bytes())?;
                        return Ok(None);
                    }
                };
                if !matches!(t.read_scanline(&mut line, r as u32, 0, &mut s), Ok(n) if n > 0) {
                    s.0.error_printf(
                        codes::BAD_FILE,
                        b"TiffReadStrippedImage():  TIFFReadScanline returned error",
                    );
                    break;
                }
                for (to, b) in frame[to * w..][..w].iter_mut().zip(line.as_chunks::<4>().0) {
                    *to = f32::from_ne_bytes(*b);
                }
            }
            t.close(&mut s);
            for n in tiff::take_closed_notices() {
                p.note(n.defect, n.detail);
            }
            (map.cols, map.rows) = (w, h);
            map.frames.push(frame);
            k += 1;
        }
        Ok((!map.frames.is_empty()).then_some(map))
    }
}

/// A map from a page on that its file does not have (FS-864).
fn no_page(
    p: &mut Process,
    name: &[u8],
    [cols, rows]: [usize; 2],
    [first, count]: [u32; 2],
) -> Result<Option<Map>, Stop> {
    const NO_MEMORY: i32 = 12;
    if !p.mode().reproduce() {
        p.note(&FS_864, "refused");
        let last = i64::from(count) - 1;
        let what = format!("): frames {first} to {last} asked of a file of {count} pages");
        let t = text(&[b"TiffReadImage(", name, what.as_bytes()]);
        p.error_printf(codes::BAD_PARM, &t);
        return Ok(None);
    }
    if first == count {
        p.note(&FS_864, "an image of no page");
        let frames = Vec::new();
        return Ok(Some(Map { cols, rows, frames }));
    }
    p.note(
        &FS_864,
        "the program's end where it has no memory for fewer than no pages",
    );
    p.errno = NO_MEMORY;
    let t = format!("ImageAlloc: could not allocate {rows}x{cols} buffer\n");
    p.error_exit(codes::NONE, t.as_bytes())?;
    Err(Stop::Exit(0))
}

/// Which arctangent and which last digits; it sees whether the C library's own would have been others.
struct Maths {
    library: Libm,
    /// The C library's arctangent in place of the table.
    slow: bool,
}

impl Maths {
    fn new(p: &Process) -> Maths {
        Maths {
            library: Libm::of(p.mode().reproduce(), !p.glibc07_noted()),
            slow: p.env.is_set("FREESURFER_fastApproxAtan2f_use_atanf2"),
        }
    }

    /// The azimuth, by FreeSurfer's table.
    #[inline(always)]
    fn around(&self, y: f32, x: f32) -> f32 {
        if self.slow {
            self.library.atan2f(y, x)
        } else {
            atan::fast_atan2f(y, x).0
        }
    }

    /// GLIBC-07 named when a last digit was another.
    fn tell(&self, p: &mut Process, name: &str) {
        if self.library.differed() {
            p.note_glibc07(name);
        }
    }
}

/// A TIFF file's endings.
const TIFF: [&[u8]; 3] = [b"TIF", b"TIFF", b"SVS"];

/// A picture's name as FreeSurfer takes it apart (`specs/freesurfer-io.md` §122): the file, the frame a `#` asks for (-1: none), the
/// ending in capitals that says what the file is.
fn ending(name: &[u8]) -> (&[u8], i32, Vec<u8>) {
    let hash = name.iter().rposition(|&c| c == b'#');
    let file = &name[..hash.unwrap_or(name.len())];
    let frame = hash.and_then(|i| scan_d(&name[i + 1..]).1);
    let dot = name
        .iter()
        .rposition(|&c| c == b'.')
        .map_or(name.len(), |i| i + 1);
    let kind = file.get(dot..).or_else(|| Some(&name[dot..]));
    let kind = kind.unwrap_or_default().to_ascii_uppercase();
    (file, frame.unwrap_or(-1), kind)
}

/// Whether FreeSurfer would look for a map in a file of this name: a volume, or a TIFF by its ending.
pub fn may_be_a_map(p: &mut Process, name: &[u8]) -> bool {
    matches!(p.mri_identify(name), ftype::MGH | ftype::NII)
        || TIFF.contains(&&ending(name).2[..])
        || matches!(&ending(name).2[..], b"PGM" | b"PPM" | b"PBM")
}

/// What is said of a file that is no TIFF by its name's ending: no map comes of it.
fn picture(p: &mut Process, (file, frame, kind): (&[u8], i32, Vec<u8>)) -> Result<(), Stop> {
    let there = CFile::open_whole(file);
    if let Err(e) = &there {
        p.errno = *e;
    }
    match &kind[..] {
        b"PGM" | b"PPM" | b"PBM" => {
            let kind = kind.to_ascii_lowercase();
            p.error_printf(codes::UNSUPPORTED, &text(&[&kind, b" not supported"]));
        }
        b"JPG" | b"JPEG" if there.is_err() => {
            let t = b"JPEGReadImage:  Input file does not exist\n";
            p.error_exit(codes::NO_FILE, t)?;
        }
        b"RGB" if there.is_err() && p.mode().reproduce() => {
            p.note(&FS_2336, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        _ if there.is_err() => {
            let t = match &kind[..] {
                b"MAT" => ") failed\n".to_owned(),
                _ => format!(", {frame}) failed\n"),
            };
            p.error_printf(codes::NO_FILE, &text(&[b"ImageRead(", file, t.as_bytes()]));
        }
        _ => {}
    }
    Ok(())
}

/// Where a surface's vertices lie on a map (`theta` around z, `phi` from its +z end).
struct Angles(Vec<[f32; 2]>);

/// Whether a sphere's box is not around the origin, which a warning tells: a map is then made of the sphere moved there.
pub fn warn_off_centre(p: &mut Process, s: &mut Shape) -> bool {
    s.measure_bounds();
    let c = s.bounds.centre;
    let far = E::sqrt(E::add(
        E::add(E::mul(c[0], c[0]), E::mul(c[1], c[1])),
        E::mul(c[2], c[2]),
    ));
    if f64::from(far) <= 0.1 {
        return false;
    }
    let d = String::from_utf8_lossy(&sprintf_f64(b"%g", far.into())).into_owned();
    p.flush();
    p.put_err(format!("warning: Sphere is not centered (distance = {d}). Moving center to origin - this might be unstable.\n").as_bytes());
    true
}

impl Angles {
    /// The vertices' own ("sampling A").
    fn of(p: &mut Process, s: &mut Shape) -> Angles {
        let moved = warn_off_centre(p, s);
        let c = s.bounds.centre;
        let at = |v: usize| -> [f32; 3] {
            let q = three(&s.at[v]);
            if moved {
                std::array::from_fn(|k| E::sub(q[k], c[k]))
            } else {
                q
            }
        };
        let r = if moved {
            let mut t = Shape::bare(
                s.mesh.clone(),
                (0..s.vertices())
                    .map(|v| {
                        let q = at(v);
                        [q[0], q[1], q[2], 0.0]
                    })
                    .collect(),
            );
            t.measure_bounds();
            t.mean_radius() as f32
        } else {
            s.mean_radius() as f32
        };
        let maths = Maths::new(p);
        let m = &maths.library;
        let mut angles = vec![[0f32; 2]; s.vertices()];
        each(s.threads, pieces(&mut angles, PIECE), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                let q = at(first + k);
                let mut theta = m.atan2f(E::div(q[1], r), E::div(q[0], r));
                if theta < 0.0 {
                    theta = E::narrow(E::add64(2.0 * PI, E::wide(theta)));
                }
                let d = E::sub(E::mul(r, r), E::mul(q[2], q[2]));
                let d = if d < 0.0 { 0.0 } else { d };
                *to = [theta, m.atan2f(E::sqrt(d), q[2])];
            }
        });
        maths.tell(p, "atan2f");
        Angles(angles)
    }
}

/// `n x / whole`, the product in float.
#[inline(always)]
fn place(n: usize, x: f32, whole: f64) -> f32 {
    E::narrow(E::div64(E::wide(E::mul(n as f32, x)), whole))
}

/// The four pixels around a place, and how far it is from the first ones.
#[derive(Clone, Copy)]
struct Corners {
    /// `(u0, v0)`, `(u1, v0)`, `(u0, v1)`, `(u1, v1)`.
    at: [usize; 4],
    du: f32,
    dv: f32,
}

impl Corners {
    /// `turned`: a column behind a pole lies half a turn further (sampling B).
    #[inline(always)]
    fn new(cols: usize, rows: usize, [theta, phi]: [f32; 2], turned: bool) -> Corners {
        let uf = place(cols, phi, PI);
        let vf = place(rows, theta, 2.0 * PI);
        let (u0, u1) = (uf.floor(), uf.ceil());
        let (v0, v1) = (vf.floor(), vf.ceil());
        let pixel = |u: f32, v: f32| {
            let (mut u, mut v) = (u as i64, v as i64);
            let (c, r) = (cols as i64, rows as i64);
            if u >= c {
                u = c - (u - c + 1);
                v += if turned { r / 2 } else { 0 };
            }
            if v >= r {
                v -= r;
            }
            (v.clamp(0, r - 1) * c + u.clamp(0, c - 1)) as usize
        };
        Corners {
            at: [pixel(u0, v0), pixel(u1, v0), pixel(u0, v1), pixel(u1, v1)],
            du: E::sub(uf, u0),
            dv: E::sub(vf, v0),
        }
    }

    #[inline(always)]
    fn parts(&self, f: &[f32]) -> [f32; 4] {
        let (du, dv) = (self.du, self.dv);
        let (eu, ev) = (E::sub(1.0, du), E::sub(1.0, dv));
        [
            E::mul(E::mul(eu, ev), f[self.at[0]]),
            E::mul(E::mul(du, ev), f[self.at[1]]),
            E::mul(E::mul(eu, dv), f[self.at[2]]),
            E::mul(E::mul(du, dv), f[self.at[3]]),
        ]
    }
}

/// One number per vertex read off a frame at the vertices' places ("sampling A": `MRISfromParameterization`).
pub fn sample(p: &mut Process, s: &mut Shape, m: &Map, f: usize) -> Vec<f32> {
    let angles = Angles::of(p, s);
    let frame = &m.frames[f];
    let mut out = vec![0f32; s.vertices()];
    each(s.threads, pieces(&mut out, PIECE), |(first, to)| {
        for (to, &a) in to.iter_mut().zip(&angles.0[first..]) {
            let [a, b, c, d] = Corners::new(m.cols, m.rows, a, false).parts(frame);
            *to = E::add(E::add(E::add(c, d), a), b);
        }
    });
    out
}

/// A place as sampling B sees it: moved along its ray onto the sphere of `radius` mm.
#[inline(always)]
fn on_the_sphere(q: [f32; 3], radius: f32) -> [f32; 3] {
    let r = f64::from(radius);
    let square = |c: f32| E::mul(c, c);
    let [x, y, z] = q.map(square);
    let far = E::sqrt(E::add(E::add(x, y), z));
    if E::sub(far, radius).abs() < f32::EPSILON {
        return q;
    }
    let [xx, yy, zz] = [x, y, z].map(E::wide);
    let (r2, r4, r6) = (r * r, r * r * r * r, r * r * r * r * r * r);
    let sum = |by: f64| {
        E::add64(
            E::add64(E::div64(xx, by), E::div64(yy, by)),
            E::div64(zz, by),
        )
    };
    let f = sum(r6);
    let g = E::mul64(2.0, sum(r4));
    let h = E::sub64(sum(r2), 1.0);
    let root = E::sqrt64(E::sub64(E::mul64(g, g), E::mul64(E::mul64(4.0, f), h)));
    let d = E::div64(E::add64(-g, E::wide(E::narrow(root))), E::mul64(2.0, f));
    q.map(|c| {
        let c = E::wide(c);
        E::narrow(E::add64(c, E::div64(E::mul64(d, c), r2)))
    })
}

/// The angles of a place on that sphere (sampling B).
#[inline(always)]
fn angles_there(m: &Maths, q: [f32; 3], radius: f32) -> [f32; 2] {
    let d = E::sub(E::mul(radius, radius), E::mul(q[2], q[2]));
    let d = if d < 0.0 { 0.0 } else { d };
    let phi = m.library.atan2f(E::sqrt(d), q[2]);
    let mut theta = m.around(q[1], q[0]);
    if theta < 0.0 {
        theta = E::narrow(E::add64(2.0 * PI, E::wide(theta)));
    }
    [theta, phi]
}

/// The same angles by the double arctangent (the squares as floats, their difference a double).
#[inline(always)]
fn exact_angles(q: [f32; 3], radius: f32) -> [f32; 2] {
    use larmorx_core::math::atan2;
    let r = E::wide(radius);
    let [x, y, z] = q.map(E::wide);
    let mut theta = E::narrow(atan2(E::div64(y, r), E::div64(x, r)));
    if theta < 0.0 {
        theta = E::narrow(E::add64(2.0 * PI, E::wide(theta)));
    }
    let d = E::sub64(E::wide(E::mul(radius, radius)), E::wide(E::mul(q[2], q[2])));
    let d = if d < 0.0 { 0.0 } else { d };
    [theta, E::narrow(atan2(E::sqrt64(d), z))]
}

/// A map being compared with: a frame of means and one of variances.
#[derive(Clone, Debug, Default)]
pub struct Target {
    /// The sphere the surface lies on, mm.
    pub radius: f32,
    /// The angles by the double arctangent (`mris_register`'s several fields).
    pub exact: bool,
    /// The least deviation that counts (0: any).
    pub least: f64,
    pub cols: usize,
    pub rows: usize,
    pub mean: Vec<f32>,
    pub variance: Vec<f32>,
}

impl Target {
    #[inline(always)]
    fn corners(&self, m: &Maths, q: [f32; 3]) -> Corners {
        let q = on_the_sphere(q, self.radius);
        let angles = if self.exact {
            exact_angles(q, self.radius)
        } else {
            angles_there(m, q, self.radius)
        };
        Corners::new(self.cols, self.rows, angles, true)
    }

    /// Sampling B's sum.
    #[inline(always)]
    fn read(c: &Corners, f: &[f32]) -> f32 {
        let [a, b, c, d] = c.parts(f);
        E::add(E::add(E::add(d, c), a), b)
    }

    /// The mean and the variance at a place.
    #[inline(always)]
    fn at(&self, m: &Maths, q: [f32; 3]) -> [f32; 2] {
        let c = self.corners(m, q);
        [
            Target::read(&c, &self.mean),
            Target::read(&c, &self.variance),
        ]
    }

    /// The means at the vertices; a ripped one keeps its own number.
    pub fn numbers(&self, p: &mut Process, s: &Shape, own: &[f32]) -> Vec<f32> {
        let m = Maths::new(p);
        let at = (0..s.vertices()).map(|v| {
            if s.is_ripped(v) {
                return own[v];
            }
            Target::read(&self.corners(&m, three(&s.at[v])), &self.mean)
        });
        let numbers = at.collect();
        m.tell(p, "atan2f");
        numbers
    }

    /// The sum of the squared differences between the vertices' own numbers and the target's means, over the deviations.
    pub fn error(&self, p: &mut Process, s: &Shape, own: &[f32]) -> f64 {
        let parts = self.errors(p, s, own);
        let there = s.in_file_order().filter(|&v| !s.is_ripped(v));
        there.fold(0.0, |sum, v| E::add64(sum, parts[v]))
    }

    /// The sum of the differences' sizes over the deviations, whatever their sign.
    pub fn sizes(&self, p: &mut Process, s: &Shape, own: &[f32]) -> f64 {
        let parts = self.errors(p, s, own);
        let there = s.in_file_order().filter(|&v| !s.is_ripped(v));
        there.fold(0.0, |sum, v| E::add64(sum, E::sqrt64(parts[v])))
    }

    /// Each vertex's part of it.
    pub fn errors(&self, p: &mut Process, s: &Shape, own: &[f32]) -> Vec<f64> {
        let m = Maths::new(p);
        let mut parts = vec![0f64; s.vertices()];
        each(s.threads, pieces(&mut parts, PIECE), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                let v = first + k;
                let [t, variance] = self.at(&m, three(&s.at[v]));
                let deviation = deviation(E::sqrt64(E::wide(variance))).max(self.least);
                let d = E::div64(E::sub64(E::wide(own[v]), E::wide(t)), deviation);
                *to = E::mul64(d, d);
            }
        });
        m.tell(p, "atan2f");
        parts
    }

    /// The movement that lowers that sum, added to `steps`; each vertex's weighs `1 + more` (`mris_register -vsmooth`).
    pub fn pull(
        &self,
        p: &mut Process,
        s: &Shape,
        own: &[f32],
        weight: f32,
        more: Option<&[f32]>,
        steps: &mut [Four],
    ) -> Result<(), Stop> {
        if f64::from(weight).abs() < f64::from(f32::EPSILON) {
            return Ok(());
        }
        let m = Maths::new(p);
        let planes = s.tangent_planes();
        let tenth = E::div64(s.totals.distance, 10.0);
        let odd = std::sync::atomic::AtomicUsize::new(usize::MAX);
        each(s.threads, pieces(steps, PIECE), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                let v = first + k;
                if s.is_ripped(v) {
                    continue;
                }
                let q = three(&s.at[v]);
                let [t, variance] = self.at(&m, q);
                let deviation = deviation(E::wide(E::sqrt(variance))).max(self.least) as f32;
                let off = E::sub64(E::wide(t), E::wide(own[v]));
                let mut a = E::mul64(off, E::wide(weight));
                if let Some(more) = more {
                    a = E::mul64(a, E::wide(E::add(1.0, more[v])));
                }
                let a = E::div64(a, E::wide(deviation));
                let a = if self.exact { a } else { E::wide(E::narrow(a)) };
                let slope = |e: [f32; 3]| {
                    let by = e.map(|c| E::narrow(E::mul64(E::wide(c), tenth)));
                    let there =
                        |q: [f32; 3]| E::wide(Target::read(&self.corners(&m, q), &self.mean));
                    let on = there(std::array::from_fn(|k| E::add(q[k], by[k])));
                    let back = there(std::array::from_fn(|k| E::sub(q[k], by[k])));
                    E::div64(E::sub64(on, back), E::mul64(2.0, tenth))
                };
                let [e1, e2] = planes[v];
                let (du, dv) = (slope(e1), slope(e2));
                for k in 0..3 {
                    let d = E::add64(E::mul64(du, E::wide(e1[k])), E::mul64(dv, E::wide(e2[k])));
                    to[k] = E::narrow(E::sub64(E::wide(to[k]), E::mul64(a, d)));
                }
                if to[..3].iter().any(|c| !c.is_finite()) {
                    odd.fetch_min(v, std::sync::atomic::Ordering::Relaxed);
                }
            }
        });
        m.tell(p, "atan2f");
        let odd = odd.into_inner();
        if odd != usize::MAX {
            let of = if self.exact { "Vector" } else { "" };
            let t = format!("mrisCompute{of}CorrelationTerm: delta is not finite at vno {odd}");
            p.error_exit(codes::BAD_PARM, t.as_bytes())?;
        }
        Ok(())
    }

    /// The sums over the vertices of the differences over the deviations times the means' slopes about z, y and x, by a turn of a quarter of
    /// a degree each way.
    pub fn turns(&self, p: &mut Process, s: &Shape, own: &[f32]) -> [f64; 3] {
        let m = Maths::new(p);
        let by = 2.0 * PI * 0.25 / 360.0;
        let mut sums = [0f64; 3];
        for v in s.in_file_order().filter(|&v| !s.is_ripped(v)) {
            let q = three(&s.at[v]);
            let [t, variance] = self.at(&m, q);
            let deviation = deviation(E::wide(E::sqrt(variance))).max(self.least) as f32;
            let off = E::div64(E::sub64(E::wide(t), E::wide(own[v])), E::wide(deviation));
            let [x, y, z] = q.map(E::wide);
            let about = [[y, -x, 0.0], [-z, 0.0, x], [0.0, -z, y]];
            for (sum, about) in sums.iter_mut().zip(about) {
                let to = about.map(|c| E::narrow(E::mul64(c, by)));
                let there = |q: [f32; 3]| E::wide(Target::read(&self.corners(&m, q), &self.mean));
                let on = there(std::array::from_fn(|k| E::add(q[k], to[k])));
                let back = there(std::array::from_fn(|k| E::sub(q[k], to[k])));
                let slope = E::div64(E::sub64(on, back), E::mul64(2.0, by));
                *sum = E::add64(*sum, E::mul64(off, slope));
            }
        }
        m.tell(p, "atan2f");
        sums
    }

    /// The sum of the differences' sizes over the deviations when the vertices are turned by `-g` about x, `-b` about y and `a` about z,
    /// for every angle of `a` that is asked for (`specs/mris_register.md` §4c). `at`: the vertices on the sphere of 100 mm, in the file's order.
    pub fn turned_errors(
        &self,
        p: &mut Process,
        at: &[[f32; 3]],
        own: &[f32],
        [b, g]: [f32; 2],
        a: &[f32],
        threads: usize,
    ) -> Vec<f64> {
        let m = Maths::new(p);
        let lib = &m.library;
        let (sg, cg) = (lib.sinf(-g), lib.cosf(-g));
        let (sb, cb) = (lib.sinf(-b), lib.cosf(-b));
        const RANGES: usize = 16;
        let mut parts = vec![vec![0f64; a.len()]; RANGES];
        let n = at.len();
        let jobs: Vec<_> = parts.iter_mut().enumerate().collect();
        each(threads, jobs, |(k, to): (usize, &mut Vec<f64>)| {
            for v in k * n / RANGES..(k + 1) * n / RANGES {
                let [x, y, z] = at[v];
                let y1 = E::add(E::mul(y, cg), E::mul(z, sg));
                let z1 = E::add(E::mul(-y, sg), E::mul(z, cg));
                let x2 = E::add(E::mul(x, cb), E::mul(z1, sb));
                let z2 = E::add(E::mul(-x, sb), E::mul(z1, cb));
                let d = E::sub(100.0 * 100.0, E::mul(z2, z2));
                let d = if d < 0.0 { 0.0 } else { d };
                let phi = lib.atan2f(E::sqrt(d), z2);
                let around = m.around(y1, x2);
                for (to, &a) in to.iter_mut().zip(a) {
                    let mut theta = E::sub(around, a);
                    if theta < 0.0 {
                        theta = E::narrow(E::add64(2.0 * PI, E::wide(theta)));
                    }
                    let c = Corners::new(self.cols, self.rows, [theta, phi], true);
                    let (t, variance) = (
                        Target::read(&c, &self.mean),
                        Target::read(&c, &self.variance),
                    );
                    let deviation = deviation(E::sqrt64(E::wide(variance)));
                    let d = E::div64(E::sub64(E::wide(own[v]), E::wide(t)), deviation);
                    *to = E::add64(*to, d.abs());
                }
            }
        });
        m.tell(p, "atan2f");
        let mut sums = vec![0f64; a.len()];
        for part in parts {
            for (s, x) in sums.iter_mut().zip(part) {
                *s = E::add64(*s, x);
            }
        }
        sums
    }
}

/// A deviation of 0 counts as 4.
#[inline(always)]
fn deviation(d: f64) -> f64 {
    if d.abs() < f64::from(f32::EPSILON) {
        4.0
    } else {
        d
    }
}

impl Map {
    /// The numbers of a surface's vertices as a frame of a map (`MRIStoParameterization`, `specs/mris_register.md` §4): the mean of the
    /// vertices nearest to each pixel, and where there are none the mean of the pixels around that have one, pass after pass.
    pub fn of_surface(
        p: &mut Process,
        s: &mut Shape,
        own: &[f32],
        cols: usize,
        rows: usize,
    ) -> Vec<f32> {
        Map::of_surface_onto(p, s, own, cols, vec![0.0; cols * rows])
    }

    /// The same added to what a frame holds already, but where no vertex lies.
    pub fn of_surface_onto(
        p: &mut Process,
        s: &mut Shape,
        own: &[f32],
        cols: usize,
        mut frame: Vec<f32>,
    ) -> Vec<f32> {
        let rows = frame.len() / cols;
        let angles = Angles::of(p, s);
        let near = |x: f32| {
            let x = E::wide(x);
            (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i64
        };
        let pixels: Vec<u32> = (angles.0.iter())
            .map(|&[theta, phi]| {
                let (c, r) = (cols as i64, rows as i64);
                let (mut u, mut v) = (
                    near(place(cols, phi, PI)),
                    near(place(rows, theta, 2.0 * PI)),
                );
                if u >= c {
                    u = c - (u - c + 1);
                }
                if v >= r {
                    v -= r;
                }
                (v.clamp(0, r - 1) * c + u.clamp(0, c - 1)) as u32
            })
            .collect();
        let mut count = vec![0u32; cols * rows];
        for &q in &pixels {
            count[q as usize] += 1;
        }
        for v in s.in_file_order() {
            let q = pixels[v] as usize;
            frame[q] = E::add(frame[q], E::div(own[v], count[q] as f32));
        }
        let mut filled: Vec<bool> = count.iter().map(|&n| n > 0).collect();
        let mut open: Vec<u32> = (0..frame.len() as u32)
            .filter(|&q| !filled[q as usize])
            .collect();
        while !open.is_empty() {
            let mut found: Vec<(u32, f32)> = Vec::new();
            for &q in &open {
                let (u, v) = ((q as usize % cols) as i64, (q as usize / cols) as i64);
                let (mut sum, mut n) = (0f32, 0u32);
                for i in -1..=1 {
                    let mut c = (u + i).abs();
                    if c >= cols as i64 {
                        c = cols as i64 - (c - cols as i64 + 1);
                    }
                    for j in -1..=1 {
                        let r = (v + j).rem_euclid(rows as i64);
                        let q = (r * cols as i64 + c) as usize;
                        if filled[q] {
                            sum = E::add(sum, frame[q]);
                            n += 1;
                        }
                    }
                }
                if n > 0 {
                    found.push((q, E::div(sum, n as f32)));
                }
            }
            if found.is_empty() {
                break;
            }
            for &(q, x) in &found {
                frame[q as usize] = x;
                filled[q as usize] = true;
            }
            open.retain(|&q| !filled[q as usize]);
        }
        frame
    }
}

/// The weights of a blur, kept from one frame to the next as FreeSurfer keeps them (FS-1582).
#[derive(Default)]
pub struct Blur {
    kept: Option<(usize, usize, i32, f32, Vec<Kernel>)>,
}

/// A column's weights: `-half..=half` columns and, in each, as many rows.
#[derive(Clone)]
struct Kernel {
    half: i64,
    weights: Vec<f64>,
    sum: f64,
}

impl Blur {
    /// A frame of `cols` columns blurred by `sigma` pixels along the sphere (`MRISPblur`).
    pub fn blur(
        &mut self,
        p: &mut Process,
        frame: &[f32],
        cols: usize,
        sigma: f32,
        threads: usize,
    ) -> Vec<f32> {
        let rows = frame.len() / cols;
        let flat = p.env.is_set("NO_SPHERE");
        if flat {
            p.put_err(b"disabling spherical geometry\n");
        }
        let long = p.nint(6.0 * f64::from(sigma)) + 1;
        let long = if long % 2 == 0 { long + 1 } else { long };
        let own = |k: &(usize, usize, i32, f32, Vec<Kernel>)| (k.0, k.1, k.2) == (cols, rows, long);
        let again = !p.env.is_set("FREESUREFER_MRISPblur_old");
        let same = self.kept.as_ref().is_some_and(|k| own(k) && k.3 == sigma);
        if !same {
            let other = again && self.kept.as_ref().is_some_and(own);
            if other {
                p.note(
                    &FS_1582,
                    if p.mode().reproduce() {
                        "a map blurred with the weights of the width before"
                    } else {
                        "a map blurred with the weights of its own width (FreeSurfer takes those of the width before)"
                    },
                );
            }
            if !(other && p.mode().reproduce()) {
                let m = Maths::new(p);
                let one = |u| kernel(&m.library, u, cols, rows, long, sigma, flat);
                self.kept = Some((cols, rows, long, sigma, (0..cols).map(one).collect()));
                m.tell(p, "exp");
            }
        }
        let kernels = &self.kept.as_ref().expect("the weights").4;
        // a column of the result is a sum of columns of the frame, each moved by some rows
        let columns: Vec<Vec<f64>> = (0..cols)
            .map(|u| {
                let once = (0..rows).map(|v| f64::from(frame[v * cols + u]));
                let c: Vec<f64> = once.collect();
                [&c[..], &c, &c].concat()
            })
            .collect();
        let mut out = vec![Vec::new(); cols];
        let jobs = out.iter_mut().zip(kernels).enumerate().collect();
        type Job<'a> = (usize, (&'a mut Vec<f32>, &'a Kernel));
        each(threads, jobs, |(u, (to, k)): Job| {
            let mut sum = vec![0f64; rows];
            let c = cols as i64;
            for (row, i) in k
                .weights
                .chunks((2 * k.half + 1) as usize)
                .zip(-k.half..=k.half)
            {
                let mut w = u as i64 + i;
                let mut turn = 0;
                if w < 0 {
                    (w, turn) = (-w, rows / 2);
                } else if w >= c {
                    (w, turn) = (c - (w - c + 1), rows / 2);
                }
                let from = &columns[w as usize];
                for (&weight, j) in row.iter().zip(-k.half..) {
                    let first = (rows as i64 + turn as i64 + j) as usize;
                    for (s, x) in sum.iter_mut().zip(&from[first..]) {
                        *s += weight * x;
                    }
                }
            }
            *to = sum.iter().map(|s| (s / k.sum) as f32).collect();
        });
        let mut blurred = vec![0f32; frame.len()];
        for (u, c) in out.iter().enumerate() {
            for (v, &x) in c.iter().enumerate() {
                blurred[v * cols + u] = x;
            }
        }
        blurred
    }
}

fn kernel(
    m: &Libm,
    u: usize,
    cols: usize,
    rows: usize,
    long: i32,
    sigma: f32,
    flat: bool,
) -> Kernel {
    let small = |x: f64| x.abs() < f64::from(f32::EPSILON);
    let by = if small(sigma.into()) {
        100_000.0
    } else {
        f64::from(E::div(1.0, E::mul(sigma, sigma)))
    };
    let sine = m.sin(u as f64 * PI / cols as f64);
    let (q, length) = if flat {
        (1.0, long)
    } else {
        let q = sine * sine;
        let l2 = f64::from(long * long);
        let length = if small(q) {
            4 * long
        } else {
            ((l2 + l2 / q).sqrt() as i32).min(4 * long)
        };
        (q, length)
    };
    let length = length.min(cols as i32 - 1).min(rows as i32 - 1);
    let half = i64::from(length / 2);
    let (mut weights, mut sum) = (Vec::new(), 0.0);
    for i in -half..=half {
        for j in -half..=half {
            let far = (i * i) as f64 + q * (j * j) as f64;
            let w = m.exp(-(far * by));
            weights.push(w);
            sum += w;
        }
    }
    Kernel { half, weights, sum }
}
