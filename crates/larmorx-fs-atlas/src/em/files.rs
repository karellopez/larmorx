// SPDX-License-Identifier: Apache-2.0
//! The program's other files (`specs/mri_em_register.md` §4 to §6): the samples as volumes on the
//! input's grid (`-samples`, `-fsamples`, `-nsamples`), the atlas's mean image (`-write_mean`) and the
//! input with its intensities normalised (`-norm`).

use larmorx_core::defects::{FS_1388, FS_1389, FS_2192};
use larmorx_core::math::exp;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::cli::{Rows, f};
use super::criteria::{Gaussians, OUTSIDE, Places};
use super::program::{End, fatal, file_name, line, named};
use super::samples::Samples;
use super::{affine, intensity, model};
use crate::gca::Atlas;
use crate::mgh::Place;

/// The label an unknown sample is written with.
const UNDETERMINED: u16 = 29;
/// White matter, left and right, of the brain and of the cerebellum.
const WHITE: [u16; 4] = [2, 41, 7, 46];
/// The structures whose intensity a control point given by hand takes.
const BRIGHT: [u16; 5] = [2, 41, 7, 46, 16];

/// Samples with the voxels a transform gives them.
pub struct Placed<'a> {
    pub atlas: &'a Atlas,
    pub samples: &'a Samples,
    pub at: Vec<u32>,
}

impl<'a> Placed<'a> {
    /// `samples` under the transform `l` (input voxels to atlas voxels).
    pub fn new(atlas: &'a Atlas, samples: &'a Samples, l: &Rows, extent: [usize; 3]) -> Self {
        let mut at = Vec::new();
        let Some(m) = affine::single::inverse(l) else {
            at.resize(samples.len(), OUTSIDE);
            return Placed { atlas, samples, at };
        };
        // (a sample whose place itself is beyond the outermost voxels' centres is outside, though the
        // criterion scores it at the nearest voxel: observed)
        Places::new(samples, atlas.prior_spacing).voxels(&m, extent, true, &mut at);
        Placed { atlas, samples, at }
    }

    /// `samples` at their own prior points, half a point further on.
    pub fn at_their_points(atlas: &'a Atlas, samples: &'a Samples, extent: [usize; 3]) -> Self {
        let s = f64::from(atlas.prior_spacing);
        let at = (0..samples.len())
            .map(|i| {
                let v = [0, 1, 2].map(|a| (f64::from(samples.point[a][i]) * s + 0.5 * s) as usize);
                if (0..3).all(|a| v[a] < extent[a]) {
                    ((v[2] * extent[1] + v[1]) * extent[0] + v[0]) as u32
                } else {
                    OUTSIDE
                }
            })
            .collect();
        Placed { atlas, samples, at }
    }

    /// The samples' labels in a volume of bytes; `label` gives each sample's (`None`: not written).
    pub fn labels(&self, n: usize, label: impl Fn(usize) -> Option<u16>) -> Vec<u8> {
        let mut out = vec![0u8; n];
        for (i, &o) in self.at.iter().enumerate() {
            if o != OUTSIDE
                && let Some(l) = label(i)
            {
                out[o as usize] = if l == 0 { UNDETERMINED } else { l } as u8;
            }
        }
        out
    }

    /// The samples' own labels in a volume of bytes.
    pub fn own_labels(&self, n: usize) -> Vec<u8> {
        self.labels(n, |i| Some(self.samples.label[i]))
    }

    /// How likely each sample's label is at its voxel among those of its prior point, by its own class.
    pub fn posteriors(&self, frames: &[Vec<f32>], gauss: &Gaussians) -> Vec<f32> {
        let mut out = vec![0f32; frames.first().map_or(0, Vec::len)];
        let atlas = self.atlas;
        for (i, &o) in self.at.iter().enumerate() {
            if o == OUTSIDE {
                continue;
            }
            let far = f64::from(gauss.distance_single(i, |k| frames[k][o as usize]));
            let density = exp(-far) / f64::from(gauss.det[i]).sqrt();
            let p = [0, 1, 2].map(|a| usize::from(self.samples.point[a][i]));
            let point = atlas.prior_index(p[0], p[1], p[2]);
            let of = atlas.prior_start[point] as usize..atlas.prior_start[point + 1] as usize;
            let all: f64 = atlas.prior_value[of]
                .iter()
                .map(|&v| density * f64::from(v))
                .sum();
            let own = density * f64::from(self.samples.prior[i]);
            out[o as usize] = if all > 1e-15 { own / all } else { own } as f32;
        }
        out
    }

    /// The samples' class means, a volume for each input.
    pub fn means(&self, n: usize) -> Vec<Vec<f32>> {
        let s = self.samples;
        (0..s.inputs.max(1))
            .map(|k| {
                let mut out = vec![0f32; n];
                for (i, &o) in self.at.iter().enumerate() {
                    if o != OUTSIDE {
                        out[o as usize] = if s.inputs > 1 {
                            s.means[i * s.inputs + k]
                        } else {
                            s.mean[i]
                        };
                    }
                }
                out
            })
            .collect()
    }
}

/// A volume's voxels as its file holds them.
pub enum Voxels {
    Bytes(Vec<u8>),
    Reals(Vec<Vec<f32>>),
}

/// A volume with the header of `like`, and the geometry `geom` in place of its own where one is given.
pub fn volume(
    p: &mut Process,
    like: &Mri,
    geom: Option<&VolGeom>,
    voxels: Voxels,
) -> Result<Mri, Stop> {
    let g = &like.geom;
    let (kind, frames) = match &voxels {
        Voxels::Bytes(_) => (types::UCHAR, 1),
        Voxels::Reals(v) => (types::FLOAT, v.len() as i32),
    };
    let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, kind, frames)?;
    p.mri_copy_header(like, Some(&mut m))?;
    m.nframes = frames;
    if let Some(geom) = geom {
        // (the volume keeps its own extent)
        let geom = VolGeom {
            width: g.width,
            height: g.height,
            depth: g.depth,
            ..geom.clone()
        };
        p.use_vol_geom(&geom, &mut m)?;
    }
    m.voxels = Some(match voxels {
        Voxels::Bytes(v) => v,
        Voxels::Reals(v) => v.iter().flatten().flat_map(|v| v.to_le_bytes()).collect(),
    });
    Ok(m)
}

/// A volume written under the name as given; whether it could be.
pub fn write(p: &mut Process, mut m: Mri, name: &[u8], place: &Place) -> Result<bool, Stop> {
    Ok(p.mri_write(&mut m, &file_name(name, place), 0)? == 0)
}

/// `-write_mean`: the atlas's mean image on the input's grid, in the input's type.
pub fn mean_image(
    p: &mut Process,
    atlas: &Atlas,
    input: &Mri,
    name: &[u8],
    place: &Place,
) -> Result<(), End> {
    named(p, "writing gca volume to ", name, "...");
    let m = mean_volume(p, atlas, input)?;
    write(p, m, name, place)?;
    line(p, "done");
    Ok(())
}

/// The atlas's mean image on the input's grid and in its type.
pub fn mean_volume(p: &mut Process, atlas: &Atlas, input: &Mri) -> Result<Mri, Stop> {
    image_of(p, atlas, input, |a, at, k| Some(model::mean_at(a, at, k)))
}

/// The image of the likeliest labels' means on the input's grid and in its type.
pub fn likeliest_volume(p: &mut Process, atlas: &Atlas, input: &Mri) -> Result<Mri, End> {
    if input.nframes as usize != atlas.ninputs {
        p.errno = 0;
        let text = format!(
            "GCAbuildMostLikelyVolume: mri->frames ({}) does not match gca->ninputs ({})",
            input.nframes, atlas.ninputs
        );
        return Err(fatal(p, codes::BAD_PARM, text.as_bytes()));
    }
    Ok(image_of(p, atlas, input, model::likeliest_mean_at)?)
}

fn image_of(
    p: &mut Process,
    atlas: &Atlas,
    input: &Mri,
    value: fn(&Atlas, [usize; 3], usize) -> Option<f32>,
) -> Result<Mri, Stop> {
    let g = &input.geom;
    let extent = [g.width, g.height, g.depth].map(|v| v as usize);
    let points = model::nearest_points(atlas, extent, [g.xsize, g.ysize, g.zsize]);
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, input.kind, input.nframes)?;
    p.mri_copy_header(input, Some(&mut out))?;
    // (the atlas's axes and centre with the input's voxels)
    let a = &atlas.geometry;
    let geom = VolGeom {
        x: a.cosines[0],
        y: a.cosines[1],
        z: a.cosines[2],
        c: a.centre,
        ..g.copied()
    };
    p.use_vol_geom(&geom, &mut out)?;
    let mut bytes = Vec::with_capacity(out.voxels.as_ref().map_or(0, Vec::len));
    // (FS-2192: where the atlas has no value FreeSurfer leaves the input's)
    let kept = p.mode().reproduce().then(|| intensity::values(input));
    let given = input.voxels.as_deref().unwrap_or(&[]);
    let wide = given.len() / (extent.iter().product::<usize>() * atlas.ninputs).max(1);
    let mut lost = false;
    for k in 0..atlas.ninputs {
        for z in 0..extent[2] {
            for y in 0..extent[1] {
                for x in 0..extent[0] {
                    let own = || {
                        let o = ((k * extent[2] + z) * extent[1] + y) * extent[0] + x;
                        lost = lost || given[o * wide..][..wide].iter().any(|&b| b != 0);
                        kept.as_ref().map_or(0.0, |v| v[o])
                    };
                    let at = [points[0][x], points[1][y], points[2][z]];
                    let v = value(atlas, at, k).unwrap_or_else(own);
                    intensity::store(&mut bytes, v, input.kind);
                }
            }
        }
    }
    if lost {
        p.note(
            &FS_2192,
            "the most likely image: 0 where the atlas has no class of the likeliest label",
        );
    }
    out.voxels = Some(bytes);
    Ok(out)
}

/// `-norm`'s settings.
pub struct Normalisation<'a> {
    pub output: &'a [u8],
    /// `-nsamples`' file.
    pub samples: Option<&'a [u8]>,
    /// `-f`'s control points.
    pub points: Option<&'a [u8]>,
    /// Whether a search was made, whose samples outside the volume have a density of 0.
    pub searched: bool,
    /// `-p`: the share of the white matter's samples that become control points.
    pub share: f64,
}

/// `-norm`: the input's intensities normalised by a field through its likeliest white matter samples.
pub fn normalise(
    p: &mut Process,
    how: &Normalisation<'_>,
    placed: &mut Placed<'_>,
    input: &mut Mri,
    l: &Rows,
    place: &Place,
) -> Result<(), End> {
    let s = placed.samples;
    let n = s.len();
    let frames = intensity::frames(input);
    let gauss = Gaussians::new(s, p.mode().reproduce());
    // the white matter's samples whose voxel is within two deviations of their class, by likelihood
    let mut label: Vec<i32> = s.label.iter().map(|&l| i32::from(l)).collect();
    let mut score = vec![0f64; n];
    let (mut white, mut side) = (0usize, [0usize; 2]);
    for i in 0..n {
        let o = placed.at[i];
        let far = if o == OUTSIDE {
            0.0
        } else {
            f64::from(gauss.distance(i, |k| frames[k][o as usize]))
        };
        if !WHITE.contains(&s.label[i]) {
            (label[i], score[i]) = (-1, -100_000.0);
            continue;
        }
        white += 1;
        side[0] += usize::from(s.label[i] == 7);
        side[1] += usize::from(s.label[i] == 46);
        if o == OUTSIDE {
            score[i] = -1_000_000.0;
            continue;
        }
        score[i] = larmorx_core::math::log(f64::from(s.prior[i]))
            - larmorx_core::math::log(f64::from(gauss.det[i]).sqrt())
            - 0.5 * far;
        if far.sqrt() >= 2.0 {
            (label[i], score[i]) = (0, -1_000_000.0);
        }
    }
    line(
        p,
        format!(
            "sorting {white} ({}/{} l/r cerebellum) white matter points by likelihood",
            side[0], side[1]
        ),
    );
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| score[a].total_cmp(&score[b]));
    order.reverse();
    let top = p.nint(white as f64 * how.share).max(0) as usize;
    let least = side.map(|c| (c as f64 * how.share + 0.9).round() as usize);
    let mut kept = vec![false; n];
    let mut had = [0usize; 2];
    let which = |l: i32| match l {
        7 => Some(0),
        46 => Some(1),
        _ => None,
    };
    for &i in order.iter().take(top) {
        kept[i] = true;
        if let Some(c) = which(label[i]) {
            had[c] += 1;
        }
    }
    line(
        p,
        format!(
            "{}/{} (l/r) cerebellar points initially in top {}%, min ({},{})",
            had[0],
            had[1],
            (100.0 * how.share).round() as i64,
            least[0],
            least[1]
        ),
    );
    for &i in order.iter().skip(top) {
        if let Some(c) = which(label[i])
            && had[c] < least[c]
        {
            kept[i] = true;
            had[c] += 1;
        }
    }
    let points = kept.iter().filter(|&&k| k).count();
    if points == 0 {
        // the C library's last failure: a density that became 0
        p.errno = if how.searched { 34 } else { 0 };
        p.error_printf(
            codes::BAD_PARM,
            format!("mri_em_register: too few control points ({white}) for normalization")
                .as_bytes(),
        );
        return Ok(());
    }
    for i in 0..n {
        if !kept[i] {
            label[i] = -1;
        }
    }
    let voxels = frames.first().map_or(0, Vec::len);
    if let Some(name) = how.samples {
        named(p, "writing samples to ", name, "");
        let v = placed.labels(voxels, |i| u16::try_from(label[i]).ok());
        let m = volume(p, input, None, Voxels::Bytes(v))?;
        write(p, m, name, place)?;
    }
    let mut out = field(p, how, placed, &label, &frames, input, l, place)?;
    named(p, "writing normalized volume to ", how.output, "...");
    if p.mri_write(&mut out, &file_name(how.output, place), 0)? != 0 {
        let text = [
            b"mri_em_register: could not write normalized volume to ".as_slice(),
            how.output,
        ]
        .concat();
        return Err(fatal(p, codes::BAD_FILE, &text));
    }
    Ok(())
}

fn whole(v: VolOut, or: Mri) -> Mri {
    match v {
        VolOut::New(m) => m,
        _ => or,
    }
}

/// The input times the field that puts the control points' intensities at their classes' means.
#[allow(clippy::too_many_arguments)]
fn field(
    p: &mut Process,
    how: &Normalisation<'_>,
    placed: &Placed<'_>,
    label: &[i32],
    frames: &[Vec<f32>],
    input: &mut Mri,
    l: &Rows,
    place: &Place,
) -> Result<Mri, End> {
    let g = input.geom.clone();
    let extent = [g.width, g.height, g.depth].map(|v| v as usize);
    let (atlas, s) = (placed.atlas, placed.samples);
    let voxels = extent.iter().product::<usize>();
    let (mut bias, mut control) = (vec![1000i16; voxels], vec![0u8; voxels]);
    if let Some(name) = how.points {
        p.mri_3d_use_file_points(input, &file_name(name, place))?;
        let mut marks = p.mri_alloc(g.width, g.height, g.depth, types::UCHAR, 1, true)?;
        p.mri_norm_add_file_points(&mut marks, 1, None)?;
        let marks = marks.voxels.unwrap_or_default();
        for o in (0..voxels).filter(|&o| marks[o] != 0) {
            let v = [
                o % extent[0],
                o / extent[0] % extent[1],
                o / extent[0] / extent[1],
            ];
            let at = affine::single::place(l, v.map(|v| v as f32));
            let Some(mean) = brightest_mean(atlas, at) else {
                continue;
            };
            let mut value = frames[0][o];
            if value == 0.0 {
                value = 1.0;
            }
            let b = (1000.0 * mean / value).clamp(750.0, 1250.0);
            (bias[o], control[o]) = (b.round() as i16, 1);
        }
    }
    for (i, &o) in placed.at.iter().enumerate() {
        if o == OUTSIDE || label[i] < 0 {
            continue;
        }
        let o = o as usize;
        let mut b = 0f32;
        for (k, frame) in frames.iter().enumerate() {
            let mean = if s.inputs > 1 {
                s.means[i * s.inputs + k]
            } else {
                s.mean[i]
            };
            let value = if frame[o] == 0.0 { 1.0 } else { frame[o] };
            b += mean / value;
        }
        let b = 1000.0 * b / frames.len() as f32;
        (bias[o], control[o]) = (b.round() as i16, 1);
    }
    let marked: Vec<f64> = (0..voxels)
        .filter(|&o| control[o] != 0)
        .map(|o| f64::from(bias[o]))
        .collect();
    let n = marked.len() as f64;
    let mean = marked.iter().sum::<f64>() / n;
    let deviation = (marked.iter().map(|v| v * v).sum::<f64>() / n - mean * mean).sqrt();
    line(
        p,
        format!(
            "bias field = {} +- {}",
            f("%2.3f", mean / 1000.0),
            f("%2.3f", deviation / 1000.0)
        ),
    );
    let mut discarded = 0;
    for o in 0..voxels {
        if control[o] != 0 && (f64::from(bias[o]) - mean).abs() > 4.0 * deviation {
            (bias[o], control[o]) = (1000, 0);
            discarded += 1;
        }
    }
    line(
        p,
        format!("{discarded} of {} control points discarded", marked.len()),
    );
    let mut b = p.mri_alloc(g.width, g.height, g.depth, types::SHORT, 1, true)?;
    p.mri_copy_header(input, Some(&mut b))?;
    b.voxels = Some(bias.iter().flat_map(|v| v.to_le_bytes()).collect());
    let mut c = p.mri_alloc(g.width, g.height, g.depth, types::UCHAR, 1, true)?;
    p.mri_copy_header(input, Some(&mut c))?;
    c.voxels = Some(control);
    let threads = rayon::current_num_threads();
    let filled = p.mri_voronoi_diagram(&mut b, &mut c, Dst::Src, threads)?;
    let mut b = whole(filled, b);
    drop(c);
    let small = p.mri_downsample2(&mut b, Dst::New)?;
    let mut small = whole(small, b);
    let kernel = p.mri_gaussian_1d(16.0, 100)?;
    let smooth = p.mri_convolve_gaussian(&mut small, Dst::New, &kernel, threads)?;
    let mut smooth = whole(smooth, small);
    let large = p.mri_upsample2(&mut smooth, Dst::New)?;
    let mut large = whole(large, smooth);
    let kernel = p.mri_gaussian_1d(2.0, 100)?;
    let field = p.mri_convolve_gaussian(&mut large, Dst::New, &kernel, threads)?;
    let field = whole(field, large);
    let wide = [field.geom.width, field.geom.height, field.geom.depth].map(|v| v as usize);
    let field = intensity::values(&field);
    if wide != extent {
        p.note(
            &FS_1388,
            "a normalised volume of odd extent: the field's nearest voxel past its end",
        );
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(139));
        }
    }
    if !matches!(
        input.kind,
        types::UCHAR | types::SHORT | types::USHRT | types::FLOAT
    ) {
        p.note(
            &FS_1389,
            "-norm with an input of a type it does not normalise ends with an error",
        );
        p.errno = 0;
        let text = format!("GCAnormalizeSamples: unsupported type {}", input.kind);
        p.error_printf(codes::UNSUPPORTED, text.as_bytes());
        p.flush();
        let status = if p.mode().reproduce() { 139 } else { 1 };
        return Err(End::Status(status));
    }
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, input.kind, input.nframes)?;
    p.mri_copy_header(input, Some(&mut out))?;
    let mut bytes = Vec::with_capacity(out.voxels.as_ref().map_or(0, Vec::len));
    for frame in frames {
        for z in 0..extent[2] {
            for y in 0..extent[1] {
                for x in 0..extent[0] {
                    let at = [x, y, z];
                    let at = [0, 1, 2].map(|a| at[a].min(wide[a].max(1) - 1));
                    let b = field[(at[2] * wide[1] + at[1]) * wide[0] + at[0]] / 1000.0;
                    // (the product in double precision decides the halves: observed)
                    let v = f64::from(frame[(z * extent[1] + y) * extent[0] + x]) * f64::from(b);
                    match input.kind {
                        types::UCHAR => bytes.push(v.round().clamp(0.0, 255.0) as u8),
                        types::SHORT => {
                            bytes.extend_from_slice(&(v.round() as i32 as i16).to_le_bytes());
                        }
                        types::USHRT => {
                            bytes.extend_from_slice(&(v.round() as i32 as u16).to_le_bytes());
                        }
                        _ => bytes.extend_from_slice(&(v as f32).to_le_bytes()),
                    }
                }
            }
        }
    }
    out.voxels = Some(bytes);
    Ok(out)
}

/// The class mean of the likeliest white matter or brain stem label at an atlas place.
fn brightest_mean(atlas: &Atlas, at: [f32; 3]) -> Option<f32> {
    let v = at.map(|v| (v / atlas.prior_spacing).round());
    if (0..3).any(|a| v[a] < 0.0 || v[a] >= atlas.prior_dims[a] as f32) {
        return None;
    }
    let p = v.map(|v| v as usize);
    let node = [0, 1, 2].map(|a| atlas.node_of_prior(p[a], a));
    let node = atlas.node_index(node[0], node[1], node[2]);
    let point = atlas.prior_index(p[0], p[1], p[2]);
    let mut best: Option<(f32, f32)> = None;
    for c in atlas.class_start[node] as usize..atlas.class_start[node + 1] as usize {
        let label = atlas.class_label[c];
        if !BRIGHT.contains(&label) {
            continue;
        }
        let prior = atlas.prior_weight(point, label);
        if best.is_none_or(|b| prior > b.0) {
            best = Some((prior, atlas.class_mean[c * atlas.ninputs]));
        }
    }
    best.map(|b| b.1)
}
