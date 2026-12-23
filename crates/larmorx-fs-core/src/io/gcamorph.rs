// SPDX-License-Identifier: Apache-2.0
//! GCA morphs read as volumes (§142, `mri_read`'s type 29): a `.m3z` or `.m3d` file, or an MGH or NIfTI warp volume,
//! gives its displacements as three frames, or one field of its nodes. FS-167, FS-851 to FS-855 and GLIBC-07.
//!
//! FreeSurfer keeps 264 bytes a node and computes every node's volumes six times over; here a node takes 40 bytes,
//! and the volumes are computed once a set of positions, only when the field asked for needs them.

use std::sync::{Mutex, PoisonError};

use larmorx_core::defects::{FS_167, FS_851, FS_852, FS_853, FS_854, FS_855};

use super::format::{cstr, ftype};
use super::fstags::StoredGeom;
use super::pargz::{Convert, on_threads};
use super::tags::tag;
use super::znz::ZnzFile;
use crate::clib::printf::sprintf_f64;
use crate::maths::Returned;
use crate::maths::matrix::Matrix;
use crate::mri::geom::DIAG_SHOW;
use crate::mri::lta::init_vol_geom;
use crate::mri::volume::{ENOMEM, FILLED_BOUND};
use crate::mri::{Mri, VolGeom, types};
use crate::process::{BUILD_ROOT, DIAG_VERBOSE, Process, Stop, codes};
use crate::sse::{add32, add64, div32, div64, mul32, mul64, narrow, sub32, sub64, widen};
use crate::volume::Dst;

/// The bytes of a node in the file and in FreeSurfer's memory.
const NODE_BYTES: usize = 36;
const FREESURFER_NODE: i64 = 264;
/// The morph's types: RAS and voxels.
const TYPE_RAS: i32 = 1;
const TYPE_VOX: i32 = 2;
/// The nodes' validity.
const VALID: u8 = 0;
const AREA_INVALID: u8 = 1;
const POSITION_INVALID: u8 = 2;
/// The version of a warp volume.
const WARP_VERSION: i32 = (3 << 8) | 1;
const EPSILON: f64 = f32::EPSILON as f64;

/// What the frame asked for shows.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Displacement,
    One(i32),
}

/// A morph as its file gives it.
struct Morph {
    size: [usize; 3],
    /// The sizes as the file gives them (0 and below too).
    asked: [i32; 3],
    spacing: i32,
    det: f32,
    kind: i32,
    image: StoredGeom,
    atlas: StoredGeom,
    /// The nodes' original and current positions, x slowest.
    orig: Vec<[f32; 3]>,
    now: Vec<[f64; 3]>,
    invalid: Vec<u8>,
    labels: Option<Vec<i32>>,
    /// The nodes' integer coordinates as the file gives them, when they are not their places in the grid.
    coordinates: Option<Vec<[i32; 3]>>,
}

/// The nodes' volumes: each one's own, towards the next nodes and towards the previous ones.
struct Areas {
    area: Vec<f32>,
    next: Vec<f32>,
    previous: Vec<f32>,
}

/// `(vj x vk) . vi` in single precision, in the original's order.
fn triple(vj: [f32; 3], vk: [f32; 3], vi: [f32; 3]) -> f32 {
    let [x1, y1, z1] = vj;
    let [x2, y2, z2] = vk;
    let [x3, y3, z3] = vi;
    let v = x3 * (y1 * z2 - z1 * y2) + y3 * (z1 * x2 - x1 * z2) + z3 * (x1 * y2 - y1 * x2);
    if !v.is_nan() {
        return v;
    }
    // which NaN it is, by x86-64's rules
    let a = mul32(x3, sub32(mul32(y1, z2), mul32(z1, y2)));
    let b = mul32(y3, sub32(mul32(z1, x2), mul32(x1, z2)));
    let c = mul32(z3, sub32(mul32(x1, y2), mul32(y1, x2)));
    add32(add32(a, b), c)
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| {
        let v = (a[k] - b[k]) as f32;
        if v.is_nan() {
            narrow(sub64(a[k], b[k]))
        } else {
            v
        }
    })
}

impl Morph {
    fn new(asked: [i32; 3], spacing: i32) -> Morph {
        let own = StoredGeom::from_vol_geom(&init_vol_geom());
        // a size of 0 or below makes no node
        let size = asked.map(|n| n.max(0) as usize);
        Morph {
            size,
            asked,
            spacing,
            det: 1.0,
            kind: TYPE_VOX,
            image: own.clone(),
            atlas: own,
            orig: Vec::new(),
            now: Vec::new(),
            invalid: Vec::new(),
            coordinates: None,
            labels: None,
        }
    }

    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.size[1] + y) * self.size[2] + z
    }

    /// Node `i`'s integer coordinates, `p` its place.
    fn node_coordinates(&self, i: usize, p: [usize; 3]) -> [i32; 3] {
        self.coordinates
            .as_ref()
            .map_or(p.map(|c| c as i32), |c| c[i])
    }

    fn border(&self, p: [usize; 3]) -> bool {
        (0..3).any(|k| p[k] == 0 || p[k] + 1 == self.size[k])
    }

    /// Each node's number and place, in the file's order.
    fn walk(&self) -> impl Iterator<Item = (usize, [usize; 3])> + use<> {
        let [w, h, d] = self.size;
        (0..w * h * d).map(move |i| (i, [i / (h * d), i / d % h, i % d]))
    }

    /// The nodes' volumes at the positions `pos` (§142 item 7), over what `a` holds of them: one plane of x at a
    /// time, on any thread (a node reads its neighbours' positions only).
    fn areas(&mut self, pos: &(dyn Fn(usize) -> [f64; 3] + Sync), a: &mut Areas, threads: usize) {
        let [_, h, d] = self.size;
        let plane = h * d;
        if plane == 0 {
            return;
        }
        let mut alone = vec![false; self.invalid.len()];
        let planes = a
            .area
            .chunks_exact_mut(plane)
            .zip(a.next.chunks_exact_mut(plane))
            .zip(a.previous.chunks_exact_mut(plane))
            .zip(alone.chunks_exact_mut(plane))
            .enumerate();
        let left = Mutex::new(planes);
        let invalid = &self.invalid;
        on_threads(threads, &|| {
            loop {
                let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some((x, (((area, next), previous), alone))) = next else {
                    return;
                };
                for k in 0..plane {
                    let i = x * plane + k;
                    if invalid[i] == POSITION_INVALID {
                        continue;
                    }
                    let v = self.node(pos, i, [x, k / d, k % d]);
                    let (mut sum, mut count) = (0.0f32, 0);
                    for (v, to) in v.into_iter().zip([&mut next[k], &mut previous[k]]) {
                        match v {
                            Side::Border => *to = 0.0,
                            Side::Left => {}
                            Side::Volume(v) => {
                                *to = v;
                                sum = narrow(add64(widen(sum), widen(v)));
                                count += 1;
                            }
                        }
                    }
                    alone[k] = count == 0;
                    area[k] = if count == 0 {
                        0.0
                    } else {
                        div32(sum, count as f32)
                    };
                }
            }
        });
        for (v, alone) in self.invalid.iter_mut().zip(alone) {
            if alone {
                *v = AREA_INVALID;
            }
        }
    }

    /// A node's volumes towards the next nodes and towards the previous ones.
    fn node(&self, pos: &dyn Fn(usize) -> [f64; 3], i: usize, p: [usize; 3]) -> [Side; 2] {
        let [_, h, d] = self.size;
        let steps = [h * d, d, 1];
        let usable = |n: usize| self.invalid[n] != POSITION_INVALID;
        let own = pos(i);
        let next = if (0..3).any(|k| p[k] + 1 == self.size[k]) {
            Side::Border
        } else if steps.iter().all(|s| usable(i + s)) {
            let [vi, vj, vk] = steps.map(|s| minus(pos(i + s), own));
            Side::Volume(triple(vj, vk, vi))
        } else {
            Side::Left
        };
        let previous = if p.contains(&0) {
            Side::Border
        } else if steps.iter().all(|s| usable(i - s)) {
            let vi = minus(own, pos(i - steps[0]));
            let vj = minus(pos(i - steps[1]), own);
            let vk = minus(pos(i - steps[2]), own);
            Side::Volume(triple(vj, vk, vi))
        } else {
            Side::Left
        };
        [next, previous]
    }
}

/// What one side of a node gives.
enum Side {
    /// The grid's border: 0.
    Border,
    /// A neighbour without a position: what was there stays.
    Left,
    Volume(f32),
}

impl Process {
    /// A GCA morph's file as a volume (§142): its displacements, or the field `frame` of its nodes.
    pub(super) fn morph_read(
        &mut self,
        name: &[u8],
        frame: Option<i32>,
    ) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let field = frame.map_or(Field::Displacement, Field::One);
        let mut morph = None;
        if self.opens(name) {
            morph = match self.mri_identify(name) {
                ftype::MORPH => self.morph_file(name)?,
                ftype::MGH | ftype::NII | ftype::NIFTI1 => self.warp_file(name)?,
                _ => None,
            };
        } else {
            let b = [b"ERROR: cannot find or read ", name, b"\n"].concat();
            self.put_out(&b);
        }
        let Some(mut g) = morph else {
            let b = [b"MRIread(", name, b"): could not read .m3z\n"].concat();
            self.error_printf(codes::BAD_PARM, &b);
            return Ok(None);
        };
        let (areas, original) = self.morph_properties(&mut g, field)?;
        self.morph_volume(&g, field, &areas, &original).map(Some)
    }

    /// The nodes' table asked for (§142 item 4), refused as FreeSurfer refuses it.
    fn morph_sizes(&mut self, size: [i32; 3]) -> Result<(), Stop> {
        let [w, h, d] = size.map(i64::from);
        let refused = if w < 0 {
            Some("nodes".to_owned())
        } else if w > 0 && h < 0 {
            Some("0th **".to_owned())
        } else if w > 0 && h > 0 && d < 0 {
            Some("0,0th *".to_owned())
        } else {
            // the allocation past 16 GiB: the table, then for each x its rows' and each row's nodes
            let row = d * FREESURFER_NODE;
            let column = h * 8 + h * row;
            let left = FILLED_BOUND - w * 8;
            let past =
                i128::from(w) * i128::from(h * 8) + i128::from(w) * i128::from(h) * i128::from(row);
            if past <= i128::from(left) {
                None
            } else {
                self.note(
                    &FS_851,
                    format!("a morph of {w} x {h} x {d} nodes, whose memory passes 16 GiB, refused (FreeSurfer's outcome depends on the machine's memory)"),
                );
                let x = left / column;
                let inside = left - x * column - h * 8;
                Some(if inside < 0 {
                    format!("{x}th **")
                } else {
                    format!("{x},{}th *", inside / row.max(1))
                })
            }
        };
        if let Some(what) = refused {
            self.errno = ENOMEM;
            let t = format!("GCAMalloc: could not allocate {what}");
            self.error_exit(codes::NO_MEMORY, t.as_bytes())?;
        }
        Ok(())
    }

    /// The nodes as big-endian numbers of the file: whole and at once, or number by number where the
    /// file ends among them.
    fn morph_nodes(&mut self, g: &mut Morph, name: &[u8], fp: &mut ZnzFile, compressed: bool) {
        let n = g.size.iter().product::<usize>();
        let mut b = larmorx_core::pages::zeros::<u8>(n * NODE_BYTES);
        let run = |from: &mut [u8], to: &mut [u8]| super::mgh::turned(from, to, 4);
        let convert = Convert {
            from: 4,
            to: 4,
            run: &run,
        };
        let mut whole = n == 0 || fp.volume(&mut b, &convert, self.io.threads);
        if !whole {
            let (_, got, _) = fp.read_copied(&mut b, 1, usize::MAX);
            whole = got == b.len();
            super::mgh::reverse(&mut b, 4);
        }
        g.orig.reserve_exact(n);
        g.now.reserve_exact(n);
        // the integer coordinates of the node just read, kept from the first that is not its place in the grid
        let coordinate = |g: &mut Morph, c: [i32; 3]| {
            let i = g.now.len() - 1;
            let place = |i: usize| {
                [
                    i / (g.size[1] * g.size[2]),
                    i / g.size[2] % g.size[1],
                    i % g.size[2],
                ]
                .map(|c| c as i32)
            };
            if g.coordinates.is_none() && c != place(i) {
                let mut all = Vec::with_capacity(n);
                all.extend((0..i).map(place));
                g.coordinates = Some(all);
            }
            if let Some(all) = &mut g.coordinates {
                all.push(c);
            }
        };
        if whole {
            for r in b.as_chunks::<NODE_BYTES>().0 {
                let f = |k: usize| {
                    f32::from_le_bytes([r[4 * k], r[4 * k + 1], r[4 * k + 2], r[4 * k + 3]])
                };
                g.orig.push([f(0), f(1), f(2)]);
                g.now.push([f(3), f(4), f(5)].map(widen));
                let c = [6, 7, 8].map(|k| f(k).to_bits() as i32);
                coordinate(g, c);
            }
        } else if let Ok(again) = ZnzFile::open(name, b"rb", compressed) {
            // read again as FreeSurfer reads it, with a message for each number that is not there
            *fp = again;
            let mut head = [0u8; 24];
            fp.read_copied(&mut head, 1, 24);
            for _ in 0..n {
                let mut v = [0f32; 6];
                for v in &mut v {
                    *v = self.znzread_float(fp);
                }
                let c = std::array::from_fn(|_| self.znzread_int(fp));
                g.orig.push([v[0], v[1], v[2]]);
                g.now.push([v[3], v[4], v[5]].map(widen));
                coordinate(g, c);
            }
        }
        g.invalid = vec![VALID; n];
        for (i, p) in g.walk() {
            let near = |v: f64| v.abs() < EPSILON;
            let origin =
                g.orig[i].iter().all(|&v| near(widen(v))) && g.now[i].iter().all(|&v| near(v));
            if origin {
                g.invalid[i] = POSITION_INVALID;
            } else if g.border(p) {
                g.invalid[i] = AREA_INVALID;
            }
        }
    }

    /// `GCAMread` of a morph's own file (§142 item 2).
    fn morph_file(&mut self, name: &[u8]) -> Result<Option<Morph>, Stop> {
        let compressed = name.windows(4).any(|w| w == b".m3z");
        let fail = |p: &mut Process, code: i32, after: &[u8]| {
            let b = [b"GCAMread(", name, b"): ", after].concat();
            p.error_printf(code, &b);
        };
        let mut fp = match ZnzFile::open(name, b"rb", compressed) {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                fail(self, codes::BAD_FILE, b"could not open file");
                return Ok(None);
            }
        };
        // a number the file does not hold is 0 (FreeSurfer: memory contents)
        let version = self.znzread_float(&mut fp);
        if version != 1.0 {
            let v = sprintf_f64(b"%2.3f", widen(version));
            fail(
                self,
                codes::BAD_FILE,
                &[b"invalid version # ", &v[..], b"\n"].concat(),
            );
            return Ok(None);
        }
        let mut size = [0; 3];
        for n in &mut size {
            *n = self.znzread_int(&mut fp);
        }
        self.morph_sizes(size)?;
        let spacing = self.znzread_int(&mut fp);
        self.znzread_float(&mut fp);
        let mut g = Morph::new(size, spacing);
        self.morph_nodes(&mut g, name, &mut fp, compressed);
        if !self.env.is_set("FS_SKIP_TAGS") {
            self.morph_tags(&mut g, &mut fp);
            if compressed && fp.failed() {
                if self.mode().fix() {
                    self.note(
                        &FS_854,
                        "a morph's compressed data damaged after its nodes: refused (FreeSurfer reads its tags for ever, or as memory contents decide)",
                    );
                    fail(self, codes::BAD_FILE, b"the compressed data is damaged");
                    return Ok(None);
                }
                self.note(
                    &FS_854,
                    "a morph's compressed data damaged after its nodes: its tags end there",
                );
            }
        }
        Ok(Some(g))
    }

    fn morph_tags(&mut self, g: &mut Morph, fp: &mut ZnzFile) {
        let told = self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0;
        loop {
            let mut len = 0;
            match self.znz_tag_read_start(fp, &mut len, tag::MGH_XFORM) {
                0 => return,
                tag::GCAMORPH_LABELS => {
                    if told {
                        self.put_out(b"reading labels out of gcam file...\n");
                    }
                    let n = g.orig.len();
                    let mut b = vec![0u8; n * 4];
                    let (_, got, _) = fp.read_copied(&mut b, 1, usize::MAX);
                    let whole = b[..got].as_chunks::<4>().0;
                    let mut labels: Vec<i32> =
                        whole.iter().map(|v| i32::from_be_bytes(*v)).collect();
                    if got < b.len() {
                        // the numbers the file does not hold
                        self.note(
                            &FS_167,
                            "a morph's labels cut by the end of the file: 0 (FreeSurfer: memory contents)",
                        );
                        labels.resize(n, 0);
                    }
                    g.labels = Some(labels);
                }
                tag::GCAMORPH_GEOM => {
                    if told {
                        self.put_err(
                            b"GCAMORPH_GEOM tag found.  Reading src and dst information.\n",
                        );
                    }
                    for (which, title) in [(0, "src"), (1, "dst")] {
                        let to = if which == 0 {
                            &mut g.image
                        } else {
                            &mut g.atlas
                        };
                        self.vg_read(fp, to, false, true);
                        let v = to.to_vol_geom();
                        if told {
                            let mut b = format!("{title} geometry:\n").into_bytes();
                            b.extend(self.write_vol_geom(&v));
                            self.put_err(&b);
                        }
                    }
                }
                tag::GCAMORPH_TYPE => {
                    g.kind = self.znzread_int(fp);
                    if told {
                        let t = if g.kind == TYPE_VOX { "vox" } else { "ras" };
                        self.put_out(format!("gcam->type = {t}\n").as_bytes());
                    }
                }
                tag::MGH_XFORM => {
                    let m = self.znz_read_matrix(fp);
                    g.det = self.matrix_determinant(&m);
                }
                _ => {}
            }
        }
    }

    /// `Warpfield::read` (§142 item 3): a volume of displacements or positions as a morph.
    fn warp_file(&mut self, name: &[u8]) -> Result<Option<Morph>, Stop> {
        let Some(m) = self.mri_read_whole(name)? else {
            let b = [b"[ERROR] Warpfield::read() failed reading ", name, b"\n"].concat();
            self.put_out(&b);
            return Ok(None);
        };
        if m.version != WARP_VERSION {
            let b = [b"[ERROR] ", name, b" is not mgz warp file\n"].concat();
            self.put_out(&b);
            return Ok(None);
        }
        let size = [m.geom.width, m.geom.height, m.geom.depth];
        self.morph_sizes(size)?;
        let mut g = Morph::new(size, m.gcamorph_spacing);
        let parts = m.morph.as_deref();
        match parts.filter(|p| p.geometries) {
            Some(p) => (g.image, g.atlas) = (p.image.clone(), p.atlas.clone()),
            None => {
                self.note(
                    &FS_855,
                    "a warp volume without its geometries: their sizes 0 (FreeSurfer: memory contents)",
                );
                for v in [&mut g.image, &mut g.atlas] {
                    (v.width, v.height, v.depth) = (0, 0, 0);
                }
            }
        }
        if let Some(a) = parts.and_then(|p| p.affine.as_ref()) {
            let k = m.gcamorph_exp_k;
            let two = |v: f64| String::from_utf8_lossy(&sprintf_f64(b"%.2f", v)).into_owned();
            g.det = self.matrix_determinant(a);
            let (s, k) = (g.spacing, two(k));
            self.put_out(
                format!("[DEBUG] Warpfield::read() __warpmap->gcamorphAffine (spacing={s}, exp-k={k}):\n")
                    .as_bytes(),
            );
            self.matrix_print(Some(false), Some(a), 5);
            let det = two(widen(g.det));
            self.put_out(
                format!("[DEBUG] Warpfield::read() gcam->m_affine (spacing={s}, exp-k={k}, det={det}):\n")
                    .as_bytes(),
            );
            self.matrix_print(Some(false), Some(a), 5);
        }
        if let Some(l) = parts.and_then(|p| p.labels.as_ref()) {
            self.put_out(b"[DEBUG] Warpfield::read() gcam->status = GCAM_LABELED\n");
            g.labels = Some(l.clone());
        }
        g.invalid = vec![VALID; g.size.iter().product()];
        let format = m.warp_field_format;
        // the two RAS forms' matrices: the atlas's voxels to RAS, RAS to the image's voxels
        let mut ras = None;
        if format == 2 || format == 3 {
            let v2r = self.vox2ras_scanner(&g.atlas.to_vol_geom(), 0, true)?;
            let image = self.vox2ras_scanner(&g.image.to_vol_geom(), 0, true)?;
            ras = match self.matrix_inverse(Some(&image), None)? {
                Returned::New(r2v) => Some((v2r, r2v)),
                _ => {
                    // an image without an inverse: the product's own end, at the first node
                    if !g.invalid.is_empty() {
                        self.matrix_multiply_d(None, Some(&v2r), None)?;
                    }
                    None
                }
            };
        }
        let point = |m: &Matrix, p: [f32; 3]| {
            let mut o = [0f32; 3];
            for (r, o) in o.iter_mut().enumerate() {
                let mut s = 0.0f64;
                for (c, v) in [p[0], p[1], p[2], 1.0].into_iter().enumerate() {
                    let e = m.at(r as i32 + 1, c as i32 + 1);
                    s = add64(s, mul64(widen(e), widen(v)));
                }
                *o = narrow(s);
            }
            o
        };
        for (_, p) in g.walk() {
            let own = p.map(|v| v as f32);
            let mut v = [0f32; 3];
            for (f, v) in v.iter_mut().enumerate() {
                *v =
                    self.mri_get_vox_val(&m, p[0] as i32, p[1] as i32, p[2] as i32, f as i32, 0)?;
            }
            let now = match (format, &ras) {
                (0, _) => v.map(widen),
                (1, _) => [0, 1, 2].map(|k| add64(widen(v[k]), p[k] as f64)),
                (2 | 3, Some((v2r, r2v))) => {
                    if format == 3 {
                        let at = point(v2r, own);
                        v = [0, 1, 2].map(|k| add32(v[k], at[k]));
                    }
                    point(r2v, v).map(widen)
                }
                _ => own.map(widen),
            };
            g.orig.push(own);
            g.now.push(now);
        }
        if g.spacing == 0 {
            g.spacing = 1;
        }
        Ok(Some(g))
    }

    /// The original volumes and the nodes' volumes at their current positions (§142 items 5 to 8), as far as the
    /// field needs them: the original ones (each node's own, the next side's, the previous side's), then the current.
    fn morph_properties(
        &mut self,
        g: &mut Morph,
        field: Field,
    ) -> Result<(Areas, [Vec<f32>; 3]), Stop> {
        let n = g.orig.len();
        let shown = self.env.is_set("SHOW_NEG");
        let needed = shown || matches!(field, Field::One(16..=22 | 24));
        let zero = || vec![0f32; if needed { n } else { 0 }];
        let mut a = Areas {
            area: zero(),
            next: zero(),
            previous: zero(),
        };
        let mut original = [zero(), zero(), zero()];
        if g.det > 0.0 {
            let own = i64::from(g.spacing).pow(3) as f64;
            let wrapped = f64::from(g.spacing.wrapping_mul(g.spacing).wrapping_mul(g.spacing));
            let mut cube = own;
            if own != wrapped {
                if self.mode().reproduce() {
                    self.note(
                        &FS_853,
                        "the spacing's cube computed in 32 bits, which wrap, as in FreeSurfer",
                    );
                    cube = wrapped;
                } else {
                    self.note(
                        &FS_853,
                        "the spacing's cube exact (FreeSurfer's wraps in 32 bits)",
                    );
                }
            }
            let area = div64(cube, widen(g.det));
            let mut b = b"setting orig areas to linear transform determinant scaled ".to_vec();
            b.extend_from_slice(&sprintf_f64(b"%2.2f", area));
            b.push(b'\n');
            self.put_out(&b);
            for o in &mut original {
                o.fill(narrow(area));
            }
        }
        self.morph_original(g, &mut a, &mut original, needed, shown);
        // once more at the same positions, which gives the same volumes: only its lines are wanted
        self.morph_metric(g, false, &mut a, &original[0], needed && shown, shown);
        if g.kind == TYPE_RAS {
            self.morph_to_voxels(g)?;
            for v in g.invalid.iter_mut().filter(|v| **v == AREA_INVALID) {
                *v = VALID;
            }
            self.morph_original(g, &mut a, &mut original, needed, shown);
        }
        Ok((a, original))
    }

    /// The metric properties (item 7) at the original or the current positions.
    fn morph_metric(
        &mut self,
        g: &mut Morph,
        at_original: bool,
        a: &mut Areas,
        original: &[f32],
        needed: bool,
        shown: bool,
    ) {
        if g.size[0] < 4 && !self.io.morph_said {
            self.io.morph_said = true;
            let t = format!(
                "{BUILD_ROOT}/utils/gcamorph.cpp:3513 width:{} too small for parallelism\n",
                g.size[0]
            );
            self.put_err(t.as_bytes());
        }
        if !needed {
            return;
        }
        let (orig, now) = (std::mem::take(&mut g.orig), std::mem::take(&mut g.now));
        if at_original {
            g.areas(&|i| orig[i].map(widen), a, self.io.threads);
        } else {
            g.areas(&|i| now[i], a, self.io.threads);
        }
        (g.orig, g.now) = (orig, now);
        if shown {
            self.morph_negatives(g, a, original);
        }
    }

    /// `SHOW_NEG`'s lines: the valid nodes whose volume turned negative (FS-852: in the nodes' order).
    fn morph_negatives(&mut self, g: &Morph, a: &Areas, original: &[f32]) {
        let mut b = Vec::new();
        let [_, h, d] = g.size;
        let steps = [h * d, d, 1];
        for (i, p) in g.walk() {
            if g.invalid[i] != VALID
                || original[i].partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            {
                continue;
            }
            let usable = |n: usize| g.invalid[n] != POSITION_INVALID;
            let next = (0..3).all(|k| p[k] + 1 < g.size[k]) && steps.iter().all(|s| usable(i + s));
            let previous = !p.contains(&0) && steps.iter().all(|s| usable(i - s));
            if (next && a.next[i] <= 0.0) || (previous && a.previous[i] <= 0.0) {
                let label = g.labels.as_ref().map_or(0, |l| l[i]);
                let name = crate::volume::cma_names::cma_label_to_name(label);
                b.extend_from_slice(
                    format!(
                        "node ({}, {}, {}), label {name} ({label}) - NEGATIVE!\n",
                        p[0], p[1], p[2]
                    )
                    .as_bytes(),
                );
            }
        }
        if !b.is_empty() {
            self.note(
                &FS_852,
                "the nodes turned negative named in the order x, y, z (FreeSurfer: its threads' order)",
            );
            self.put_out(&b);
        }
    }

    /// The original properties (item 6).
    fn morph_original(
        &mut self,
        g: &mut Morph,
        a: &mut Areas,
        original: &mut [Vec<f32>; 3],
        needed: bool,
        shown: bool,
    ) {
        // the volumes at the original positions stay only where the determinant is 0, or beside a node without
        // a position
        let singular = widen(g.det).abs() < EPSILON;
        let kept = shown || singular || g.invalid.contains(&POSITION_INVALID);
        for _ in 0..if shown { 2 } else { 1 } {
            self.morph_metric(g, true, a, &original[0], needed && kept, shown);
        }
        if needed {
            if singular {
                for (o, v) in original.iter_mut().zip([&a.area, &a.next, &a.previous]) {
                    o.copy_from_slice(v);
                }
            }
            for (v, &o) in g.invalid.iter_mut().zip(&original[0]) {
                if *v == VALID && (widen(o).abs() < EPSILON || o < 0.0) {
                    *v = AREA_INVALID;
                }
            }
        }
        self.morph_metric(g, false, a, &original[0], needed, shown);
    }

    /// A RAS morph's positions taken to the image's voxels (item 8).
    fn morph_to_voxels(&mut self, g: &mut Morph) -> Result<(), Stop> {
        let m = self.vg_vox2ras_base(&g.image.to_vol_geom(), 0);
        if self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
            self.put_out(b"ras 2 vox matrix:\n");
            self.matrix_print(Some(false), Some(&m), 5);
        }
        let e: [[f32; 4]; 3] = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
        let point = |p: [f32; 3]| {
            e.map(|r| {
                // the float product's order of operands (`specs/freesurfer-maths.md` §16)
                let t = mul32(p[0], r[0]);
                let t = add32(mul32(p[1], r[1]), add32(0.0, t));
                let t = add32(mul32(p[2], r[2]), t);
                add32(t, mul32(1.0, r[3]))
            })
        };
        for p in &mut g.now {
            *p = point(p.map(narrow)).map(widen);
        }
        for p in &mut g.orig {
            *p = point(*p);
        }
        g.kind = TYPE_VOX;
        Ok(())
    }

    /// The volume of a morph (item 9).
    fn morph_volume(
        &mut self,
        g: &Morph,
        field: Field,
        a: &Areas,
        original: &[Vec<f32>; 3],
    ) -> Result<Mri, Stop> {
        let [w, h, _] = g.size;
        let frames = match field {
            Field::Displacement => 3,
            Field::One(f) => {
                self.put_out(
                    format!("reading 'frame' # {f} from gcam (see gcamorph.h for definitions)\n")
                        .as_bytes(),
                );
                1
            }
        };
        let mut m =
            self.mri_alloc_sequence(g.asked[0], g.asked[1], g.asked[2], types::FLOAT, frames)?;
        let atlas: VolGeom = g.atlas.to_vol_geom();
        let v = &mut m.geom;
        (v.x, v.y, v.z, v.c) = (atlas.x, atlas.y, atlas.z, atlas.c);
        let s = g.spacing as f32;
        // with the ends, the thickness and the pixel size that follow (observed)
        self.mri_set_resolution(
            &mut m,
            mul32(atlas.xsize, s),
            mul32(atlas.ysize, s),
            mul32(atlas.zsize, s),
        )?;
        let mut voxels = m.voxels.take().unwrap_or_default();
        match field {
            Field::Displacement => {
                self.morph_displacements(g, &mut voxels);
            }
            Field::One(f @ (7..=9)) => return self.morph_node_coordinates(g, f),
            Field::One(f) => {
                let to = voxels.as_chunks_mut::<4>().0;
                for (i, [x, y, z]) in g.walk() {
                    let v = self.morph_field(g, f, i, a, original)?;
                    to[(z * h + y) * w + x] = v.to_bits().to_le_bytes();
                }
            }
        }
        m.voxels = Some(voxels);
        Ok(m)
    }

    /// The node coordinates (frames 7, 8 and 9) on the image's grid, through the morph's inverse: each node's place in the
    /// grid added around its position in the image, the rest filled from there (`specs/freesurfer-filter.md` §24).
    fn morph_node_coordinates(&mut self, g: &Morph, f: i32) -> Result<Mri, Stop> {
        let image: VolGeom = g.image.to_vol_geom();
        let n = [image.width, image.height, image.depth];
        if n.iter().any(|&e| e <= 0) {
            let [w, h, d] = n;
            let t = format!(
                "GCAMmorphFieldFromAtlas: the image ({w} x {h} x {d}) has no voxels (FreeSurfer crashes here)"
            );
            self.error_exit(codes::BAD_PARM, t.as_bytes())?;
        }
        let mut out = self.mri_alloc_sequence(n[0], n[1], n[2], types::FLOAT, 1)?;
        let v = &mut out.geom;
        (v.x, v.y, v.z, v.c) = (image.x, image.y, image.z, image.c);
        self.mri_set_resolution(&mut out, image.xsize, image.ysize, image.zsize)?;
        let mut count = self.new_with_header(&out, types::FLOAT, 1)?;
        let mut index = Vec::with_capacity(3);
        for _ in 0..3 {
            index.push(self.new_with_header(&out, types::FLOAT, 1)?);
        }
        // (the sums' order: slices outermost)
        let [w, h, d] = g.size;
        for k in 0..w * h * d {
            let node = [k % w, k / w % h, k / w / h];
            let i = g.at(node[0], node[1], node[2]);
            if g.invalid[i] == POSITION_INVALID {
                continue;
            }
            let at: [f64; 3] = std::array::from_fn(|k| {
                let (c, e) = (g.now[i][k], f64::from(n[k]));
                if c < 0.0 {
                    0.0
                } else if c >= e {
                    e - 1.0
                } else {
                    c
                }
            });
            for (k, m) in index.iter_mut().enumerate() {
                self.mri_interpolate_into_volume(m, at[0], at[1], at[2], node[k] as f64)?;
            }
            self.mri_interpolate_into_volume(&mut count, at[0], at[1], at[2], 1.0)?;
        }
        let mut control = self.new_with_header(&out, types::UCHAR, 1)?;
        let counts = count.voxels.take().unwrap_or_default();
        let marks = control.voxels.as_deref_mut().unwrap_or(&mut []);
        for (c, mark) in counts.as_chunks::<4>().0.iter().zip(marks) {
            // (a count of 0.1 or more, or a NaN)
            let c = f32::from_le_bytes(*c);
            *mark = u8::from(c >= 0.1 || c.is_nan());
        }
        let threads = self.io.threads;
        for (m, name) in index.iter_mut().zip(["x", "y", "z"]) {
            let v = m.voxels.as_deref_mut().unwrap_or(&mut []);
            for (v, c) in v
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(counts.as_chunks::<4>().0)
            {
                let c = f32::from_le_bytes(*c);
                if c != 0.0 {
                    *v = div32(f32::from_le_bytes(*v), c).to_le_bytes();
                }
            }
            if self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
                self.put_out(format!("performing soap bubble of {name} indices...\n").as_bytes());
            }
            self.mri_voronoi_diagram(m, &mut control, Dst::Src, threads)?;
            self.mri_soap_bubble(m, &mut control, Dst::Src, 50, 1.0, threads)?;
        }
        let field = (f - 7) as usize;
        let voxels = out.voxels.as_deref_mut().unwrap_or(&mut []);
        let index: Vec<&[[u8; 4]]> = index
            .iter()
            .map(|m| m.voxels.as_deref().unwrap_or(&[]).as_chunks::<4>().0)
            .collect();
        for (i, v) in voxels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let node: [i32; 3] =
                std::array::from_fn(|k| self.nint(widen(f32::from_le_bytes(index[k][i]))));
            if (0..3).all(|k| node[k] >= 0 && (node[k] as usize) < g.size[k]) {
                let [x, y, z] = node.map(|c| c as usize);
                *v = (g.node_coordinates(g.at(x, y, z), [x, y, z])[field] as f32).to_le_bytes();
            }
        }
        Ok(out)
    }

    /// The three frames of displacements, eight slices at a time.
    fn morph_displacements(&mut self, g: &Morph, voxels: &mut [u8]) {
        const SLICES: usize = 8;
        let [w, h, d] = g.size;
        if w * h * d == 0 {
            return;
        }
        let slab = SLICES * w * h * 4;
        let mut frames = Vec::new();
        for (f, v) in voxels.chunks_exact_mut(w * h * d * 4).enumerate() {
            frames.extend(
                v.chunks_mut(slab)
                    .enumerate()
                    .map(|(k, v)| (f, k * SLICES, v)),
            );
        }
        let left = Mutex::new(frames.into_iter());
        on_threads(self.io.threads, &|| {
            loop {
                let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some((f, first, to)) = next else { return };
                let to = to.as_chunks_mut::<4>().0;
                let count = to.len() / (w * h);
                for y in 0..h {
                    for x in 0..w {
                        let i = g.at(x, y, first);
                        let (now, orig) = (&g.now[i..i + count], &g.orig[i..i + count]);
                        for (k, (now, orig)) in now.iter().zip(orig).enumerate() {
                            let v = narrow(sub64(now[f], widen(orig[f])));
                            to[(k * h + y) * w + x] = v.to_bits().to_le_bytes();
                        }
                    }
                }
            }
        });
    }

    /// One field of a node (item 9).
    fn morph_field(
        &mut self,
        g: &Morph,
        f: i32,
        i: usize,
        a: &Areas,
        original: &[Vec<f32>; 3],
    ) -> Result<f32, Stop> {
        let state = g.invalid[i];
        let smaller = |a: &Areas| {
            let (n, p) = (a.next[i], a.previous[i]);
            if n < p { n } else { p }
        };
        let jacobian = || {
            let o = original[0][i];
            if widen(o).abs() < EPSILON {
                1.0
            } else {
                div32(a.area[i], o)
            }
        };
        Ok(match f {
            0..=2 | 10 | 23 => 0.0,
            3 => g.labels.as_ref().map_or(0, |l| l[i]) as f32,
            4..=6 => g.orig[i][f as usize - 4],
            13..=15 => narrow(g.now[i][f as usize - 13]),
            16 => jacobian(),
            17 => a.area[i],
            18 => original[0][i],
            19 => {
                let turned = |o: f32, v: f32| o > 0.0 && v <= 0.0;
                let negative = state != POSITION_INVALID
                    && (turned(original[1][i], a.next[i]) || turned(original[2][i], a.previous[i]));
                f32::from(u8::from(negative))
            }
            20 if state == VALID => smaller(a),
            21 if state == VALID => {
                let v = smaller(a);
                if v > 1.0 {
                    0.0
                } else {
                    use larmorx_core::math::{log10f, log10f_glibc};
                    let l = self.libmf("log10f", v.abs(), log10f, log10f_glibc);
                    if v > 0.0 { -l } else { l }
                }
            }
            20 | 21 => 0.0,
            22 => {
                let j = jacobian();
                if j < 0.0 {
                    -100.0
                } else {
                    use larmorx_core::math::{logf, logf_glibc};
                    self.libmf("logf", j, logf, logf_glibc)
                }
            }
            24 => f32::from(state),
            _ => {
                let t = format!("GCAMwriteMRI({f}): unknown which parameter");
                self.error_exit(codes::BAD_PARM, t.as_bytes())?;
                0.0
            }
        })
    }
}
