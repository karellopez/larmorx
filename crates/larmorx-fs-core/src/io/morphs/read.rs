// SPDX-License-Identifier: Apache-2.0
//! A morph read from its own file, or from an MGH or NIfTI warp volume (§142, items 1 to 4). FS-167, FS-851, FS-854 and
//! FS-855.

use larmorx_core::defects::{FS_167, FS_851, FS_854, FS_855};

use super::super::format::{cstr, ftype};
use super::super::pargz::Convert;
use super::super::tags::tag;
use super::super::znz::ZnzFile;
use super::write::times_double;
use super::*;
use crate::clib::printf::sprintf_f64;
use crate::mri::geom::DIAG_SHOW;
use crate::mri::volume::{ENOMEM, FILLED_BOUND};
use crate::process::DIAG_VERBOSE;

/// The bytes of a node in the file and in FreeSurfer's memory.
pub(super) const NODE_BYTES: usize = 36;
const FREESURFER_NODE: i64 = 264;
/// The version of a warp volume.
pub(super) const WARP_VERSION: i32 = (3 << 8) | 1;

impl Process {
    /// `GCAMread(name)` (§142, items 1 to 7): a morph file or a warp volume, a morph in RAS left there; nothing after a
    /// message.
    pub fn gcam_read(&mut self, name: &[u8]) -> Result<Option<GcaMorph>, Stop> {
        let mut morph = self.morph_open(cstr(name))?;
        if let Some(g) = &mut morph {
            self.morph_settle(g, false);
        }
        Ok(morph)
    }

    /// A morph as its file holds it, by the name's format.
    pub(super) fn morph_open(&mut self, name: &[u8]) -> Result<Option<GcaMorph>, Stop> {
        if !self.opens(name) {
            let b = [b"ERROR: cannot find or read ", name, b"\n"].concat();
            self.put_out(&b);
            return Ok(None);
        }
        match self.mri_identify(name) {
            ftype::MORPH => self.morph_file(name),
            ftype::MGH | ftype::NII | ftype::NIFTI1 => self.warp_file(name),
            _ => Ok(None),
        }
    }

    /// The nodes' table asked for (§142 item 4), refused as FreeSurfer refuses it.
    pub(super) fn morph_sizes(&mut self, size: [i32; 3]) -> Result<(), Stop> {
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
    fn morph_nodes(&mut self, g: &mut GcaMorph, name: &[u8], fp: &mut ZnzFile, compressed: bool) {
        let n = g.size.iter().product::<usize>();
        let mut b = larmorx_core::pages::zeros::<u8>(n * NODE_BYTES);
        let run = |from: &mut [u8], to: &mut [u8]| super::super::mgh::turned(from, to, 4);
        let convert = Convert {
            from: 4,
            to: 4,
            run: &run,
        };
        let mut whole = n == 0 || fp.volume(&mut b, &convert, self.io.threads);
        if !whole {
            let (_, got, _) = fp.read_copied(&mut b, 1, usize::MAX);
            whole = got == b.len();
            super::super::mgh::reverse(&mut b, 4);
        }
        g.orig.reserve_exact(n);
        g.now.reserve_exact(n);
        // the integer coordinates of the node just read, kept from the first that is not its place in the grid
        let coordinate = |g: &mut GcaMorph, c: [i32; 3]| {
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
    fn morph_file(&mut self, name: &[u8]) -> Result<Option<GcaMorph>, Stop> {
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
        let mut g = GcaMorph::new(size, spacing);
        g.exp_k = widen(self.znzread_float(&mut fp));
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

    fn morph_tags(&mut self, g: &mut GcaMorph, fp: &mut ZnzFile) {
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
                    g.det = widen(self.matrix_determinant(&m));
                    g.affine = Some(m);
                }
                _ => {}
            }
        }
    }

    /// `Warpfield::read` (§142 item 3): a volume of displacements or positions as a morph.
    fn warp_file(&mut self, name: &[u8]) -> Result<Option<GcaMorph>, Stop> {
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
        let mut g = GcaMorph::new(size, m.gcamorph_spacing);
        g.exp_k = m.gcamorph_exp_k;
        let parts = m.morph.as_deref();
        match parts.filter(|p| p.geometries) {
            Some(p) => {
                g.image.assign(&p.image);
                g.atlas.assign(&p.atlas);
            }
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
            g.det = widen(self.matrix_determinant(a));
            g.affine = Some(a.clone());
            let (s, k) = (g.spacing, two(k));
            self.put_out(
                format!("[DEBUG] Warpfield::read() __warpmap->gcamorphAffine (spacing={s}, exp-k={k}):\n")
                    .as_bytes(),
            );
            self.matrix_print(Some(false), Some(a), 5);
            let det = two(g.det);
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
                        let at = times_double(v2r, own);
                        v = [0, 1, 2].map(|k| add32(v[k], at[k]));
                    }
                    times_double(r2v, v).map(widen)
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
}
