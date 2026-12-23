// SPDX-License-Identifier: Apache-2.0
//! Morphs written (§145): a three-frame volume as a morph (`MRIwriteType`'s type 29), a morph as its own file or as a
//! warp volume (`GCAMwrite`), and a warp volume's frames taken to displacements in RAS for a NIfTI file. FS-856 and FS-929.

use larmorx_core::defects::{FS_856, FS_929};

use super::super::format::{cstr, ftype};
use super::super::tags::tag;
use super::super::znz::ZnzFile;
use super::read::{NODE_BYTES, WARP_VERSION};
use super::*;

/// The warp-map intent.
const INTENT_WARPMAP: i32 = 3;
/// A warp volume's formats: the image's voxels, displacements from the atlas's voxels, the same two in RAS.
const VOXELS: i32 = 0;
const VOXEL_SHIFTS: i32 = 1;
const RAS: i32 = 2;
const RAS_SHIFTS: i32 = 3;
/// The nodes written at once.
const PIECE: usize = 4096;

/// `m (p, 1)` as `MatrixMultiplyD` gives it: summed in double, stored in single precision.
pub(super) fn times_double(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| {
        let mut s = 0.0f64;
        for (c, v) in [p[0], p[1], p[2], 1.0].into_iter().enumerate() {
            let e = m.at(r as i32 + 1, c as i32 + 1);
            s = add64(s, mul64(widen(e), widen(v)));
        }
        narrow(s)
    })
}

fn less(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| sub32(a[k], b[k]))
}

fn two(v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(b"%.2f", v)).into_owned()
}

impl GcaMorph {
    /// Node `i` as the file holds it.
    fn record(&self, i: usize) -> [u8; NODE_BYTES] {
        let [_, h, d] = self.size;
        let mut b = [0u8; NODE_BYTES];
        let place = [i / (h * d), i / d % h, i % d];
        let (o, n) = (self.orig[i], self.now[i].map(narrow));
        let c = self.node_coordinates(i, place);
        let words = [
            o[0].to_bits(),
            o[1].to_bits(),
            o[2].to_bits(),
            n[0].to_bits(),
            n[1].to_bits(),
            n[2].to_bits(),
            c[0] as u32,
            c[1] as u32,
            c[2] as u32,
        ];
        for (b, w) in b.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            *b = w.to_be_bytes();
        }
        b
    }

    /// The nodes' records from byte `at` on.
    fn fill(&self, at: u64, to: &mut [u8]) {
        let (mut i, mut skip) = (at as usize / NODE_BYTES, at as usize % NODE_BYTES);
        let mut to = to;
        while !to.is_empty() {
            let b = self.record(i);
            let n = (NODE_BYTES - skip).min(to.len());
            let (head, rest) = to.split_at_mut(n);
            head.copy_from_slice(&b[skip..][..n]);
            (to, skip, i) = (rest, 0, i + 1);
        }
    }
}

impl Process {
    /// `GCAMwrite(morph, name, format)` (§145, item 2): the morph's own file, or a warp volume of the format; the status
    /// (FS-856: FreeSurfer's is 0 when a warp volume could not be written).
    pub fn gcam_write(&mut self, g: &mut GcaMorph, name: &[u8], format: i32) -> Result<i32, Stop> {
        let name = cstr(name);
        self.put_out(&[b"GCAMwrite(", name, b")\n"].concat());
        match self.mri_identify(name) {
            ftype::MORPH => Ok(self.morph_file_write(g, name)),
            ftype::MGH | ftype::NII | ftype::NIFTI1 => {
                let status = self.warp_file_write(g, name, format)?;
                if status == 0 {
                    return Ok(0);
                }
                Ok(self.morph_status(status, "a warp volume that could not be written"))
            }
            _ => Ok(codes::BAD_PARM),
        }
    }

    /// FS-856: a failed writer's status, 0 with `reproduce`.
    fn morph_status(&mut self, status: i32, what: &str) -> i32 {
        if self.mode().reproduce() {
            self.note(
                &FS_856,
                format!("{what} gives the status 0, as in FreeSurfer"),
            );
            return 0;
        }
        self.note(&FS_856, format!("{what} gives its status (FreeSurfer: 0)"));
        status
    }

    /// A morph's own file (item 3).
    fn morph_file_write(&mut self, g: &GcaMorph, name: &[u8]) -> i32 {
        let compressed = name.windows(4).any(|w| w == b".m3z");
        let mut fp = match ZnzFile::open(name, b"wb", compressed) {
            Ok(fp) => fp,
            Err(_) => {
                self.errno = 0;
                let b = [b"GCAMwrite(", name, b"): could not open file"].concat();
                self.error_printf(codes::BAD_PARM, &b);
                return codes::BAD_PARM;
            }
        };
        let bytes = g.len() * NODE_BYTES;
        if !self.mode().reproduce() {
            fp.expect(bytes as u64, self.io.threads);
        }
        self.znzwrite_float(1.0, &mut fp);
        for v in g.asked {
            self.znzwrite_int(v, &mut fp);
        }
        self.znzwrite_int(g.spacing, &mut fp);
        self.znzwrite_float(narrow(g.exp_k), &mut fp);
        let fill = |at: u64, to: &mut [u8]| g.fill(at, to);
        match fp.write_volume(bytes as u64, &fill) {
            Some(Ok(())) => {}
            Some(Err(e)) => self.errno = e,
            None => {
                let mut b = vec![0u8; PIECE * NODE_BYTES];
                for at in (0..bytes).step_by(b.len()) {
                    let n = b.len().min(bytes - at);
                    g.fill(at as u64, &mut b[..n]);
                    self.morph_put(&mut fp, &b[..n]);
                }
            }
        }
        self.znzwrite_int(tag::GCAMORPH_GEOM, &mut fp);
        self.vg_write(&mut fp, &g.image, false, true);
        self.vg_write(&mut fp, &g.atlas, false, true);
        self.znzwrite_int(tag::GCAMORPH_TYPE, &mut fp);
        self.znzwrite_int(g.kind, &mut fp);
        self.znzwrite_int(tag::GCAMORPH_LABELS, &mut fp);
        let labels: Vec<u8> = match &g.labels {
            Some(l) => l.iter().flat_map(|v| v.to_be_bytes()).collect(),
            None => vec![0; g.len() * 4],
        };
        self.morph_put(&mut fp, &labels);
        if let Some(m) = &g.affine {
            self.znzwrite_int(tag::MGH_XFORM, &mut fp);
            self.znz_write_matrix(&mut fp, m, 0);
        }
        if let Err(e) = fp.close() {
            self.errno = e;
        }
        codes::NONE
    }

    fn morph_put(&mut self, fp: &mut ZnzFile, b: &[u8]) {
        if let (_, Some(e)) = fp.write(b, 1, b.len()) {
            self.errno = e;
        }
    }

    /// `Warpfield::convert` and `Warpfield::write` (item 4): the morph as a warp volume; the write's status.
    fn warp_file_write(&mut self, g: &mut GcaMorph, name: &[u8], format: i32) -> Result<i32, Stop> {
        if format == -1 {
            self.put_out(b"[ERROR] unknown dataformat\n");
            return Err(Stop::Exit(1));
        }
        if g.kind == TYPE_RAS {
            self.put_out(b"converting GCAM from GCAM_RAS to GCAM_VOX\n");
            self.morph_volumes(g);
            self.morph_to_voxels(g);
        }
        let [w, h, d] = g.asked;
        let grid = [w, h, d];
        let image = [g.image.width, g.image.height, g.image.depth];
        let atlas = [g.atlas.width, g.atlas.height, g.atlas.depth];
        let mut t = String::from("[INFO] Warpfield::convert(): converting GCAM ...\n");
        for (what, [w, h, d]) in [
            ("gcam      ", grid),
            ("gcam image", image),
            ("gcam atlas", atlas),
        ] {
            t += &format!("[INFO] Warpfield::convert(): {what} [{w} x {h} x {d}]\n");
        }
        self.put_out(t.as_bytes());
        let mut m = self.mri_alloc_sequence(w, h, d, types::FLOAT, 3)?;
        let (image, atlas) = (g.image.to_vol_geom(), g.atlas.to_vol_geom());
        self.copy_vol_geom_to_mri(&mut m, &atlas);
        m.intent = INTENT_WARPMAP;
        m.version = WARP_VERSION;
        m.warp_field_format = format;
        m.gcamorph_spacing = g.spacing;
        m.gcamorph_exp_k = g.exp_k;
        let parts = m.morph_mut();
        parts.image.assign(&g.image);
        parts.atlas.assign(&g.atlas);
        parts.geometries = true;
        parts.affine = g.affine.clone();
        parts.labels = Some(match &g.labels {
            Some(l) => l.clone(),
            None => vec![0; g.len()],
        });
        if let Some(a) = &g.affine {
            let (s, k, det) = (g.spacing, two(g.exp_k), two(g.det));
            self.put_out(
                format!("[DEBUG] Warpfield::convert() gcam->m_affine (spacing={s}, exp-k={k}, det={det}):\n")
                    .as_bytes(),
            );
            self.matrix_print(Some(false), Some(a), 5);
            self.put_out(
                format!("[DEBUG] Warpfield::convert() __warpmap->gcamorphAffine (spacing={s}, exp-k={k})\n")
                    .as_bytes(),
            );
            self.matrix_print(Some(false), Some(a), 5);
        }
        let to_ras = if format == RAS || format == RAS_SHIFTS {
            Some((
                self.vox2ras_scanner(&image, 0, false)?,
                self.vox2ras_scanner(&atlas, 0, false)?,
            ))
        } else {
            None
        };
        let value = |i: usize, own: [f32; 3]| {
            let p = g.now[i].map(narrow);
            match (format, &to_ras) {
                (VOXELS, _) => p,
                (VOXEL_SHIFTS, _) => less(p, own),
                (RAS, Some((image, _))) => times_double(image, p),
                (RAS_SHIFTS, Some((image, atlas))) => {
                    less(times_double(image, p), times_double(atlas, own))
                }
                _ => [0.0; 3],
            }
        };
        if !g.is_empty()
            && let Some(v) = m.voxels.as_deref_mut()
        {
            frames_of(v, g.size, self.io.threads, &|x, y, z| {
                value(g.at(x, y, z), [x, y, z].map(|v| v as f32))
            });
        }
        self.put_out(b"[INFO] Warpfield::convert(): total out of range voxel count: 0\n");
        let status = self.mri_write(&mut m, name, -1)?;
        if status != 0 {
            self.put_out(&[b"ERROR: Warpfield::write(", name, b")\n"].concat());
        }
        Ok(status)
    }

    /// `MRIwriteType(volume, name, 29)` (item 1): three frames of displacements as a morph; the status.
    pub(in crate::io) fn morph_of_volume_write(
        &mut self,
        m: &Mri,
        name: &[u8],
    ) -> Result<i32, Stop> {
        let geometry = &m.geom;
        let asked = [geometry.width, geometry.height, geometry.depth];
        self.morph_sizes(asked)?;
        let mut g = GcaMorph::new(asked, 1);
        // the identity, centred on the volume's bright voxels, and what reading it off gives: every node at its own place
        let identity = self.lta_alloc(1, Some(m))?;
        let affine = identity.xforms.first().and_then(|t| t.m_l.clone());
        if let Some(a) = &affine {
            g.det = widen(self.matrix_determinant(a));
        }
        g.affine = affine;
        g.image.take(geometry, 1);
        g.atlas.take(geometry, 1);
        if (0..3).all(|k| (0..asked[k]).contains(&self.gvoxel[k])) {
            let [x, y, z] = self.gvoxel;
            let [a, b, c] = self.gvoxel.map(|v| {
                String::from_utf8_lossy(&sprintf_f64(b"%2.1f", f64::from(v))).into_owned()
            });
            self.put_out(format!("node({x},{y},{z}) --> MRI ({a}, {b}, {c})\n").as_bytes());
        }
        let n = g.size.iter().product::<usize>();
        g.invalid = vec![VALID; n];
        self.morph_metric(&mut g, false, false, false);
        self.put_out(b"GCAMreadWarpFromMRI(): warp and gcam have the same dims\n");
        g.orig.reserve_exact(n);
        g.now.reserve_exact(n);
        let frames = m
            .voxels
            .as_deref()
            .filter(|v| m.kind == types::FLOAT && v.len() == n * 12);
        for (_, p) in g.walk() {
            let own = p.map(|v| v as f32);
            let v: [f32; 3] = match frames {
                Some(b) => {
                    let i = (p[2] * g.size[1] + p[1]) * g.size[0] + p[0];
                    std::array::from_fn(|f| f32::from_le_bytes(b.as_chunks::<4>().0[f * n + i]))
                }
                None => {
                    let [x, y, z] = p.map(|v| v as i32);
                    let mut v = [0.0; 3];
                    for (f, v) in v.iter_mut().enumerate() {
                        *v = self.mri_get_vox_val(m, x, y, z, f as i32, 0)?;
                    }
                    v
                }
            };
            g.orig.push(own);
            g.now
                .push(std::array::from_fn(|k| add64(p[k] as f64, widen(v[k]))));
        }
        let status = self.gcam_write(&mut g, name, VOXELS)?;
        if status == 0 {
            return Ok(0);
        }
        let kind = self.mri_identify(name);
        if self.mode().fix()
            && !matches!(kind, ftype::MORPH | ftype::MGH | ftype::NII | ftype::NIFTI1)
        {
            let t = [
                b"MRIwriteType(): GCAMwrite(",
                name,
                b") wrote nothing: the name is not .m3z, .m3d, .mgz or .nii",
            ]
            .concat();
            self.errno = 0;
            self.error_printf(codes::BAD_PARM, &t);
        }
        Ok(self.morph_status(status, "a morph that could not be written"))
    }

    /// A warp volume's frames taken to displacements in RAS (item 5), as `niiWrite` takes them.
    pub(in crate::io) fn warp_to_ras(&mut self, m: &mut Mri) -> Result<(), Stop> {
        let from = m.warp_field_format;
        m.warp_field_format = RAS_SHIFTS;
        if !(VOXELS..=RAS).contains(&from) {
            return Ok(());
        }
        let parts = m.morph.as_deref().cloned().unwrap_or_default();
        if !parts.geometries {
            self.note(
                &FS_929,
                "a warp volume's conversion through geometries it never had: their sizes 0 (FreeSurfer: memory contents)",
            );
        }
        let image = self.vox2ras_scanner(&parts.image.to_vol_geom(), 0, true)?;
        let atlas = self.vox2ras_scanner(&parts.atlas.to_vol_geom(), 0, true)?;
        let convert = |v: [f32; 3], own: [f32; 3]| {
            let at = match from {
                VOXELS => times_double(&image, v),
                VOXEL_SHIFTS => times_double(&image, std::array::from_fn(|k| add32(v[k], own[k]))),
                _ => v,
            };
            less(at, times_double(&atlas, own))
        };
        let g = &m.geom;
        let n = [g.width, g.height, g.depth];
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let mut v = [0f32; 3];
                    for (f, v) in v.iter_mut().enumerate() {
                        *v = self.mri_get_vox_val(m, x, y, z, f as i32, 0)?;
                    }
                    let v = convert(v, [x as f32, y as f32, z as f32]);
                    for (f, v) in v.into_iter().enumerate() {
                        self.mri_set_vox_val(m, x, y, z, f as i32, v, 0)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Three frames of floats over a grid of `n`, x fastest, `value` giving each voxel's three: a slice at a time, on any
/// thread.
fn frames_of(
    to: &mut [u8],
    n: [usize; 3],
    threads: usize,
    value: &(dyn Fn(usize, usize, usize) -> [f32; 3] + Sync),
) {
    let [w, h, d] = n;
    let (a, rest) = to.split_at_mut(w * h * d * 4);
    let (b, c) = rest.split_at_mut(w * h * d * 4);
    let slice = w * h * 4;
    let slices = a
        .chunks_exact_mut(slice)
        .zip(b.chunks_exact_mut(slice))
        .zip(c.chunks_exact_mut(slice))
        .enumerate();
    let left = Mutex::new(slices);
    on_threads(threads.min(d), &|| {
        loop {
            let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
            let Some((z, ((a, b), c))) = next else { return };
            let (a, b, c) = (
                a.as_chunks_mut::<4>().0,
                b.as_chunks_mut::<4>().0,
                c.as_chunks_mut::<4>().0,
            );
            for i in 0..w * h {
                let v = value(i % w, i / w, z);
                (a[i], b[i], c[i]) = (v[0].to_le_bytes(), v[1].to_le_bytes(), v[2].to_le_bytes());
            }
        }
    });
}
