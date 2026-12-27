// SPDX-License-Identifier: Apache-2.0
//! The atlas (spec §3.3): a GCA file read as `specs/freesurfer-io.md` §132 items 2 to 7 lay it
//! out, into flat arrays (structure of arrays): the node grid's classes and the prior grid's
//! labels and priors, each grid point's entries contiguous and indexed by a start table.
//!
//! The six-neighbour label statistics are skipped unread unless they are asked for
//! ([`Atlas::read_with_neighbours`]: `mri_ca_label`'s Markov field needs them, the registrations do
//! not).

use std::io::Read;

use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::mri::ctab::{ColorTable, ColorTableEntry};

use crate::mgh::{Geometry, Place};

/// How the message ends of an atlas of the layout before version 4.0, which FreeSurfer's programs crash on.
pub const NO_PRIORS: &[u8] = b"holds no prior points";

/// The atlas's grids, classes and priors.
#[derive(Clone, Debug)]
pub struct Atlas {
    pub version: f32,
    pub prior_spacing: f32,
    pub node_spacing: f32,
    /// The node grid's extents (x, y, z).
    pub node_dims: [usize; 3],
    /// The prior grid's extents.
    pub prior_dims: [usize; 3],
    pub ninputs: usize,
    pub flags: i32,
    /// The atlas volume's geometry (its extents, voxel sizes, cosines and centre).
    pub geometry: Geometry,
    /// The atlas's type (0 normal, 1 FLASH, 2 T1/PD, 99 unknown).
    pub kind: i32,
    /// Per input: TR, flip angle (radians), TE.
    pub mr: Vec<[f32; 3]>,
    /// Node `n`'s classes are `class_start[n]..class_start[n + 1]` (nodes x outermost, z innermost).
    pub class_start: Vec<u32>,
    pub class_label: Vec<u16>,
    /// `ninputs` means per class.
    pub class_mean: Vec<f32>,
    /// `ninputs (ninputs + 1) / 2` covariances per class (upper triangle, row by row).
    pub class_cov: Vec<f32>,
    /// Each class's training count (§132 item 6).
    pub class_ntrain: Vec<i32>,
    /// Each node's total training count.
    pub node_total: Vec<i32>,
    /// Prior point `p`'s labels are `prior_start[p]..prior_start[p + 1]`.
    pub prior_start: Vec<u32>,
    pub prior_label: Vec<u16>,
    pub prior_value: Vec<f32>,
    pub prior_total: Vec<i32>,
    /// The labels seen beside each class, where they were asked for and the atlas has them.
    pub neighbours: Option<Neighbours>,
    /// The colour table the file holds, and its bytes there.
    pub table: Option<(ColorTable, Vec<u8>)>,
    /// What FreeSurfer prints while it reads the file.
    pub said: Vec<String>,
}

/// The labels seen beside each class with their priors: class `c`'s on side `s` (x + 1, x - 1,
/// y + 1, y - 1, z + 1, z - 1) are `start[6 c + s]..start[6 c + s + 1]`.
#[derive(Clone, Debug, Default)]
pub struct Neighbours {
    pub start: Vec<u32>,
    pub label: Vec<u16>,
    pub prior: Vec<f32>,
}

/// Why the atlas did not read: the reader's message and whether `errno` (ENOENT) is set with it.
#[derive(Clone, Debug)]
pub struct ReadError {
    pub message: Vec<u8>,
    pub errno: i32,
}

/// x86-64's float-to-int conversion: truncation, `i32::MIN` for NaN and values outside `int`.
pub fn c_int(v: f64) -> i32 {
    if v.is_nan() || v >= 2_147_483_648.0 || v <= -2_147_483_649.0 {
        i32::MIN
    } else {
        v as i32
    }
}

struct Cursor<'a> {
    b: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn i32(&mut self) -> Option<i32> {
        let s = self.b.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f32(&mut self) -> Option<f32> {
        self.i32().map(|v| f32::from_bits(v as u32))
    }
    fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }
}

/// A binary colour table (`specs/freesurfer-io.md` §13): `Ok(None)` where the file ends inside it.
fn colour_table(c: &mut Cursor<'_>) -> Result<Option<ColorTable>, String> {
    let first = match c.i32() {
        None => return Ok(None),
        Some(v) if v > 0 || v == -2 => v,
        Some(_) => return Err("CTABreadFromBinary: unknown version".to_owned()),
    };
    let version = if first > 0 { 1 } else { 2 };
    let what = format!("CTABreadFromBinaryV{version}");
    // a text: its length, then its bytes up to the first NUL, at most 1,023
    let text = |c: &mut Cursor<'_>, of: &str| -> Result<Option<Vec<u8>>, String> {
        let Some(n) = c.i32() else { return Ok(None) };
        let Ok(n) = usize::try_from(n) else {
            return Err(format!("{what}: {of} length was {n}"));
        };
        let Some(raw) = c.b.get(c.pos..c.pos + n) else {
            return Ok(None);
        };
        c.pos += n;
        let end = raw.iter().position(|&b| b == 0).unwrap_or(n);
        Ok(Some(raw[..end.min(1023)].to_vec()))
    };
    let places = if version == 1 {
        first
    } else {
        let Some(n) = c.i32() else { return Ok(None) };
        if n < 0 {
            return Err(format!("{what}: nentries was {n}"));
        }
        n
    };
    let Some(fname) = text(c, "file name")? else {
        return Ok(None);
    };
    let stored = if version == 1 {
        places
    } else {
        let Some(n) = c.i32() else { return Ok(None) };
        n
    };
    let mut entries: Vec<Option<ColorTableEntry>> = Vec::new();
    for k in 0..stored.max(0) {
        let place = if version == 1 {
            k
        } else {
            let Some(n) = c.i32() else { return Ok(None) };
            if n < 0 {
                return Err(format!("{what}: read entry index {n}"));
            }
            n
        } as usize;
        if entries.get(place).is_some_and(Option::is_some) {
            return Err(format!("{what}: Duplicate structure {place}"));
        }
        let Some(name) = text(c, &format!("structure {place} name"))? else {
            return Ok(None);
        };
        let mut v = [0i32; 4];
        for v in &mut v {
            let Some(n) = c.i32() else { return Ok(None) };
            *v = n;
        }
        v[3] = 255i32.wrapping_sub(v[3]);
        if entries.len() <= place {
            entries.resize(place + 1, None);
        }
        entries[place] = Some(ColorTableEntry {
            name,
            rgbai: v,
            rgbaf: v.map(|v| (f64::from(v as f32) / 255.0) as f32),
            ..ColorTableEntry::default()
        });
    }
    if entries.len() < places as usize {
        // (a count is no promise: at most as many places as the file could hold)
        entries.resize((places as usize).min(c.b.len()), None);
    }
    Ok(Some(ColorTable {
        entries,
        fname,
        version,
        ..ColorTable::default()
    }))
}

impl Atlas {
    /// The node count.
    pub fn nodes(&self) -> usize {
        self.node_dims[0] * self.node_dims[1] * self.node_dims[2]
    }

    /// The prior point count.
    pub fn priors(&self) -> usize {
        self.prior_dims[0] * self.prior_dims[1] * self.prior_dims[2]
    }

    /// The index of node-grid point `(x, y, z)`.
    pub fn node_index(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.node_dims[1] + y) * self.node_dims[2] + z
    }

    /// The index of prior point `(x, y, z)`.
    pub fn prior_index(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.prior_dims[1] + y) * self.prior_dims[2] + z
    }

    /// The node-grid point holding prior point coordinate `p` on an axis (spec §3.3:
    /// `floor(s_p p / s_n)`), clamped to the grid.
    pub fn node_of_prior(&self, p: usize, axis: usize) -> usize {
        let v =
            ((p as f64 * self.prior_spacing as f64) / self.node_spacing as f64).floor() as usize;
        v.min(self.node_dims[axis] - 1)
    }

    /// A node-grid point's own prior point coordinate on an axis (`floor(s_n n / s_p)`), clamped.
    pub fn prior_of_node(&self, n: usize, axis: usize) -> usize {
        let v =
            ((n as f64 * self.node_spacing as f64) / self.prior_spacing as f64).floor() as usize;
        v.min(self.prior_dims[axis] - 1)
    }

    /// The stored prior of `label` at prior point `p`, 0 when absent (spec §3.3).
    pub fn prior_of(&self, p: usize, label: u16) -> f32 {
        let (a, b) = (
            self.prior_start[p] as usize,
            self.prior_start[p + 1] as usize,
        );
        (a..b)
            .find(|&i| self.prior_label[i] == label)
            .map_or(0.0, |i| self.prior_value[i])
    }

    /// The prior of `label` at prior point `p` as the program weighs classes with it (spec §3.3 with
    /// `specs/freesurfer-io.md` §132 item 6's rule, observed on the recorded head: the mean
    /// regularisation's and the renormalisation's atlas histograms equal FreeSurfer's printed values
    /// only with it): the stored prior (within `1e-15` of 0: `1e-10`), or for a label the point has
    /// not seen `0.1 / total`, or `1e-10` without training.
    pub fn prior_weight(&self, p: usize, label: u16) -> f32 {
        let (a, b) = (
            self.prior_start[p] as usize,
            self.prior_start[p + 1] as usize,
        );
        match (a..b).find(|&i| self.prior_label[i] == label) {
            Some(i) => {
                let v = self.prior_value[i];
                if (v as f64).abs() < 1e-15 { 1e-10 } else { v }
            }
            None => {
                let t = self.prior_total[p];
                if t > 0 { 0.1f32 / t as f32 } else { 1e-10 }
            }
        }
    }

    /// The class of `label` at node `n`, if any: the first such class in the stored order (spec
    /// §4.11; a node holds several classes of one label only after `-LH`/`-RH`'s removals).
    pub fn class_of(&self, n: usize, label: u16) -> Option<usize> {
        let (a, b) = (
            self.class_start[n] as usize,
            self.class_start[n + 1] as usize,
        );
        (a..b).find(|&c| self.class_label[c] == label)
    }

    /// The place of input `f`'s variance among a class's covariances.
    pub fn variance_of(&self, f: usize) -> usize {
        (0..f).map(|r| self.ninputs - r).sum()
    }

    /// Runs `work` on the atlas as if input `f` were its only one; the means it leaves are that input's.
    pub fn with_input<T>(&mut self, f: usize, work: impl FnOnce(&mut Atlas) -> T) -> T {
        if self.ninputs == 1 {
            return work(self);
        }
        let (n, ncov) = (self.ninputs, self.ncov());
        let own = self.variance_of(f);
        let one = |v: &[f32], every: usize, at: usize| -> Vec<f32> {
            v.iter().skip(at).step_by(every).copied().collect()
        };
        let mean = one(&self.class_mean, n, f);
        let var = one(&self.class_cov, ncov, own);
        let means = std::mem::replace(&mut self.class_mean, mean);
        let covs = std::mem::replace(&mut self.class_cov, var);
        self.ninputs = 1;
        let out = work(self);
        self.ninputs = n;
        self.class_cov = covs;
        let new = std::mem::replace(&mut self.class_mean, means);
        for (m, v) in self.class_mean.chunks_exact_mut(n).zip(new) {
            m[f] = v;
        }
        out
    }

    /// The covariance count per class.
    pub fn ncov(&self) -> usize {
        self.ninputs * (self.ninputs + 1) / 2
    }

    /// Reads the atlas `name` (`.gcz` names through zlib) without the labels beside each class.
    pub fn read(name: &[u8], place: &Place) -> Result<Atlas, ReadError> {
        Atlas::read_parts(name, place, false)
    }

    /// Reads the atlas `name` with the labels beside each class ([`Atlas::neighbours`]).
    pub fn read_with_neighbours(name: &[u8], place: &Place) -> Result<Atlas, ReadError> {
        Atlas::read_parts(name, place, true)
    }

    fn read_parts(name: &[u8], place: &Place, beside: bool) -> Result<Atlas, ReadError> {
        let msg = |tail: &str, errno: i32| {
            let mut m = b"GCAread(".to_vec();
            m.extend_from_slice(name);
            m.extend_from_slice(tail.as_bytes());
            ReadError { message: m, errno }
        };
        let raw = match std::fs::read(place.path(name)) {
            Ok(r) => r,
            Err(e) => {
                let errno = e.raw_os_error().unwrap_or(2);
                let tail = if errno == 21 {
                    "): could not read file"
                } else {
                    "): could not open file"
                };
                return Err(msg(tail, errno));
            }
        };
        // a `.gcz` name is read through zlib's gzip streams, which read plain data as it is
        // (relay 32: FreeSurfer's `-write_gca` writes gzip there, observed)
        let bytes = if name.windows(4).any(|w| w == b".gcz") && raw.starts_with(&[0x1f, 0x8b]) {
            let mut out = Vec::new();
            match flate2::read::MultiGzDecoder::new(&raw[..]).read_to_end(&mut out) {
                Ok(_) => out,
                Err(_) => raw,
            }
        } else {
            raw
        };
        let ends = |what: &str| msg(&format!("): the file ends inside the atlas's {what}"), 0);
        let mut c = Cursor { b: &bytes, pos: 0 };
        let version = c.f32().ok_or_else(|| msg("): could not read file", 0))?;
        if version < 4.0 {
            return Err(msg(
                &format!(
                    "): a version {version:.1} atlas (the layout before 4.0) {}",
                    String::from_utf8_lossy(NO_PRIORS)
                ),
                0,
            ));
        }
        if (version - 4.0).abs() >= f32::EPSILON && (version - 5.0).abs() >= f32::EPSILON {
            let mut m = b"GCAread(".to_vec();
            m.extend_from_slice(name);
            m.extend_from_slice(format!("), version #{version:.1} found, 5.0 expected").as_bytes());
            return Err(ReadError {
                message: m,
                errno: 0,
            });
        }
        let header = (|| {
            let ps = c.f32()?;
            let ns = c.f32()?;
            let pd = [c.i32()?, c.i32()?, c.i32()?];
            let nd = [c.i32()?, c.i32()?, c.i32()?];
            let ninputs = c.i32()?;
            let flags = c.i32()?;
            Some((ps, ns, pd, nd, ninputs, flags))
        })()
        .ok_or_else(|| ends("header"))?;
        let (prior_spacing, node_spacing, pd, nd, ninputs, flags) = header;
        if pd.iter().chain(nd.iter()).any(|&v| v <= 0) || ninputs <= 0 {
            return Err(msg(
                "): the atlas's grid sizes or input count are not positive",
                0,
            ));
        }
        let node_dims = nd.map(|v| v as usize);
        let prior_dims = pd.map(|v| v as usize);
        let ninputs = ninputs as usize;
        let ncov = ninputs * (ninputs + 1) / 2;
        let w = [0, 1, 2].map(|a| c_int((node_spacing * nd[a] as f32) as f64));
        let byte_labels = (version - 4.0).abs() < f32::EPSILON;
        let nnodes = node_dims.iter().product::<usize>();
        let mut class_start = Vec::with_capacity(nnodes + 1);
        let mut class_label = Vec::new();
        let mut class_mean = Vec::new();
        let mut class_cov = Vec::new();
        let mut node_total = Vec::with_capacity(nnodes);
        let mut neighbours = (beside && flags & 1 == 0).then(|| Neighbours {
            start: vec![0],
            ..Default::default()
        });
        class_start.push(0u32);
        for _ in 0..nnodes {
            let nlabels = c.i32().ok_or_else(|| ends("nodes"))?;
            let total = c.i32().ok_or_else(|| ends("nodes"))?;
            if nlabels < 0 {
                return Err(msg(
                    &format!("): a class count of {nlabels} is negative"),
                    0,
                ));
            }
            node_total.push(total);
            for _ in 0..nlabels {
                let label = if byte_labels {
                    c.u8().map(|v| v as i32)
                } else {
                    c.i32()
                }
                .ok_or_else(|| ends("nodes"))?;
                if !(0..=65535).contains(&label) {
                    return Err(msg(
                        &format!("): a label of {label} does not fit 16 bits"),
                        0,
                    ));
                }
                class_label.push(label as u16);
                for _ in 0..ninputs {
                    class_mean.push(c.f32().ok_or_else(|| ends("nodes"))?);
                }
                for _ in 0..ncov {
                    class_cov.push(c.f32().ok_or_else(|| ends("nodes"))?);
                }
                if flags & 1 == 0 {
                    for _ in 0..6 {
                        let n = c.i32().ok_or_else(|| ends("nodes"))?;
                        if !(0..=32767).contains(&n) {
                            return Err(msg(
                                &format!("): a neighbour label count of {n} does not fit 16 bits"),
                                0,
                            ));
                        }
                        let skip = 8 * n as usize;
                        let Some(pairs) = bytes.get(c.pos..c.pos + skip) else {
                            return Err(ends("nodes"));
                        };
                        c.pos += skip;
                        let Some(nb) = &mut neighbours else {
                            continue;
                        };
                        for pair in pairs.as_chunks::<8>().0 {
                            let v = |o: usize| {
                                u32::from_be_bytes([pair[o], pair[o + 1], pair[o + 2], pair[o + 3]])
                            };
                            let Ok(l) = u16::try_from(v(0)) else {
                                return Err(msg(
                                    &format!(
                                        "): a neighbour label of {} does not fit 16 bits",
                                        v(0) as i32
                                    ),
                                    0,
                                ));
                            };
                            nb.label.push(l);
                            nb.prior.push(f32::from_bits(v(4)));
                        }
                        nb.start.push(nb.label.len() as u32);
                    }
                }
            }
            class_start.push(class_label.len() as u32);
        }
        let npriors = prior_dims.iter().product::<usize>();
        let mut prior_start = Vec::with_capacity(npriors + 1);
        let mut prior_label = Vec::new();
        let mut prior_value = Vec::new();
        let mut prior_total = Vec::with_capacity(npriors);
        prior_start.push(0u32);
        for _ in 0..npriors {
            let nlabels = c.i32().ok_or_else(|| ends("priors"))?;
            let total = c.i32().ok_or_else(|| ends("priors"))?;
            if !(0..=32767).contains(&nlabels) {
                return Err(msg(
                    &format!("): a prior label count of {nlabels} does not fit 16 bits"),
                    0,
                ));
            }
            prior_total.push(total);
            for _ in 0..nlabels {
                let label = if byte_labels {
                    c.u8().map(|v| v as i32)
                } else {
                    c.i32()
                }
                .ok_or_else(|| ends("priors"))?;
                if !(0..=65535).contains(&label) {
                    return Err(msg(
                        &format!("): a label of {label} does not fit 16 bits"),
                        0,
                    ));
                }
                prior_label.push(label as u16);
                prior_value.push(c.f32().ok_or_else(|| ends("priors"))?);
            }
            prior_start.push(prior_label.len() as u32);
        }
        let mut atlas = Atlas {
            version,
            prior_spacing,
            node_spacing,
            node_dims,
            prior_dims,
            ninputs,
            flags,
            geometry: Geometry {
                width: w[0],
                height: w[1],
                depth: w[2],
                sizes: [1.0; 3],
                cosines: [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
                centre: [0.0; 3],
            },
            kind: 99,
            mr: vec![[0.0; 3]; ninputs],
            class_start,
            class_label,
            class_mean,
            class_cov,
            class_ntrain: Vec::new(),
            node_total,
            prior_start,
            prior_label,
            prior_value,
            prior_total,
            neighbours,
            table: None,
            said: Vec::new(),
        };
        // the tagged section (item 7)
        let mut tagged = false;
        while let Some(v) = c.i32() {
            if !tagged {
                tagged = v == 0xab2c;
                continue;
            }
            match v {
                2 => {
                    let t = (|| {
                        c.i32()?;
                        c.i32()
                    })()
                    .ok_or_else(|| ends("tagged parameters"))?;
                    atlas.kind = if matches!(t, 0..=2) { t } else { 99 };
                }
                1 => {
                    let count = c.i32().ok_or_else(|| ends("tagged parameters"))?;
                    let f =
                        |v: f64| String::from_utf8_lossy(&sprintf_f64(b"%2.1f", v)).into_owned();
                    atlas.said.push(format!(
                        "reading {count} MR parameters out of GCA header..."
                    ));
                    for i in 0..ninputs {
                        let p = (|| Some([c.f32()?, c.f32()?, c.f32()?]))()
                            .ok_or_else(|| ends("tagged parameters"))?;
                        atlas.mr[i] = p;
                        let [tr, angle, te] = p.map(f64::from);
                        let degrees = 360.0 * angle / (2.0 * std::f64::consts::PI);
                        atlas.said.push(format!(
                            "input {i}: TR={} msec, FA={} deg, TE={} msec",
                            f(tr),
                            f(degrees),
                            f(te)
                        ));
                    }
                }
                3 => {
                    let g = (|| {
                        let mut f = [0f32; 12];
                        for v in f.iter_mut() {
                            *v = c.f32()?;
                        }
                        let d = [c.i32()?, c.i32()?, c.i32()?];
                        let s = [c.f32()?, c.f32()?, c.f32()?];
                        Some((f, d, s))
                    })()
                    .ok_or_else(|| ends("tagged parameters"))?;
                    let (f, d, s) = g;
                    // x_r x_a x_s y_r y_a y_s z_r z_a z_s c_r c_a c_s
                    atlas.geometry.cosines =
                        [[f[0], f[1], f[2]], [f[3], f[4], f[5]], [f[6], f[7], f[8]]];
                    atlas.geometry.centre = [f[9], f[10], f[11]];
                    atlas.geometry.width = d[0];
                    atlas.geometry.height = d[1];
                    atlas.geometry.depth = d[2];
                    atlas.geometry.sizes = s;
                }
                4 => {
                    let from = c.pos;
                    let table = colour_table(&mut c)
                        .map_err(|text| ReadError {
                            message: text.into_bytes(),
                            errno: 0,
                        })?
                        .ok_or_else(|| ends("colour table"))?;
                    atlas
                        .said
                        .push("reading colortable from GCA file...".to_owned());
                    atlas.said.push(format!(
                        "colortable with {} entries read (originally {})",
                        table.entries.len(),
                        String::from_utf8_lossy(&table.fname)
                    ));
                    atlas.table = Some((table, bytes[from..c.pos].to_vec()));
                }
                other => {
                    return Err(msg(&format!("): unknown tag {other:x}\n"), 0));
                }
            }
        }
        atlas.class_ntrain = atlas.training_counts();
        Ok(atlas)
    }

    /// Each class's training count (§132 item 6): `(int)(total x prior)`, the prior of the class's
    /// label at the node's prior point by §132's rule (an unseen label `0.1 / total`, or `1e-10`
    /// without training; a stored prior within `1e-15` of 0 is `1e-10`).
    fn training_counts(&self) -> Vec<i32> {
        let mut out = vec![0i32; self.class_label.len()];
        let [nx, ny, nz] = self.node_dims;
        for x in 0..nx {
            for y in 0..ny {
                for z in 0..nz {
                    let n = self.node_index(x, y, z);
                    let p = [x, y, z]
                        .map(|v| v as f64 * self.node_spacing as f64 / self.prior_spacing as f64);
                    let pi = p.map(|v| v as i64);
                    let inside =
                        (0..3).all(|a| pi[a] >= 0 && (pi[a] as usize) < self.prior_dims[a]);
                    let total = self.node_total[n] as f32;
                    for c in self.class_start[n] as usize..self.class_start[n + 1] as usize {
                        if !inside {
                            continue;
                        }
                        let pp = self.prior_index(pi[0] as usize, pi[1] as usize, pi[2] as usize);
                        let (a, b) = (
                            self.prior_start[pp] as usize,
                            self.prior_start[pp + 1] as usize,
                        );
                        let label = self.class_label[c];
                        let prior = match (a..b).find(|&i| self.prior_label[i] == label) {
                            Some(i) => {
                                let v = self.prior_value[i];
                                if (v as f64).abs() < 1e-15 { 1e-10 } else { v }
                            }
                            None => {
                                let t = self.prior_total[pp];
                                if t > 0 { 0.1f32 / t as f32 } else { 1e-10 }
                            }
                        };
                        out[c] = c_int((total * prior) as f64);
                    }
                }
            }
        }
        out
    }
}
