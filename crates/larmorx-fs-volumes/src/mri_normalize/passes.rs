// SPDX-License-Identifier: Apache-2.0
//! The passes of `mri_normalize` over one volume of floats, for the calls recon-all makes and every
//! other one without diagnostics, control volumes to write or a pruning: the control points
//! ([`search`](super::search), [`middle`](super::middle)), then the volume divided by their field
//! ([`field`](super::field)). They work on the volume in place and keep one field's memory.
//!
//! Each gives what the library's function gives, bit for bit, and tells the same; where one does not
//! serve (a search that has to look twice, values no bin or `int` holds), it says so before it has
//! told or changed anything, and the library's function does the pass.

use larmorx_core::cubic_spline::{open_spline, open_splint};
use larmorx_core::defects::Notices;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::filter::normalize::NormInfo;
use larmorx_fs_core::maths::{Output, Returned};
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::field::{Corrected, Field, Gentle, NARROW, Plain, Rule, Voxels, WIDE};
use super::search::{self, Head};
use super::{Job, PROGRAM, TARGET, extents, floats_of, middle};
use crate::bits::{Bits, share};
use crate::text::doubles;
use crate::voxels::{in_pieces, like, to_byte};

/// The field of a volume of up to 256 columns, or up to 512.
enum Fields {
    Narrow(Field<NARROW>),
    Wide(Field<WIDE>),
}

/// The passes of one volume.
pub(super) struct Passes {
    fields: Fields,
    sizes: [f32; 3],
    threads: usize,
    /// How many control points a file or a label gives.
    points: u64,
}

/// Whether a volume is one frame of floats, whole in its memory.
fn is_plain(m: &Mri) -> bool {
    let size = extents(m).map(i64::from);
    m.kind == types::FLOAT
        && m.nframes == 1
        && size.iter().all(|&n| n > 0)
        && m.voxels.as_ref().map(|v| v.len() as i64) == Some(size.iter().product::<i64>() * 4)
}

/// Whether these passes may serve a program with this input.
pub(super) fn serve(job: &Job, p: &Process, m: &Mri) -> bool {
    let g = &m.geom;
    p.gdiag == 0
        && p.gvoxel[0] < 0
        && job.o.written.iter().all(Option::is_none)
        && job.o.gradient <= 0.0
        && !job.outside
        && job.o.prune <= 0
        && job.o.sigma > 0.0
        && is_plain(m)
        && [g.xsize, g.ysize, g.zsize]
            .iter()
            .all(|s| (0.05..=100.0).contains(s))
}

/// Whether two volumes have one grid.
pub(super) fn same_grid(a: &VolGeom, b: &VolGeom) -> bool {
    let of = |g: &VolGeom| {
        let sizes = [g.xsize, g.ysize, g.zsize];
        let numbers = [sizes, g.x, g.y, g.z, g.c].map(|v| v.map(f32::to_bits));
        ([g.width, g.height, g.depth, g.ras_good_flag], numbers)
    };
    of(a) == of(b)
}

/// The voxels that hold one of two labels; none for types without a single number.
pub(super) fn labelled(m: &Mri, labels: [i32; 2]) -> Option<Bits> {
    let voxels = m.voxels.as_deref()?;
    let size = extents(m);
    let bytes: Vec<u8> = match m.kind {
        types::UCHAR => {
            return Some(Bits::of(size, voxels, |v| labels.contains(&v.into())));
        }
        types::SHORT => voxels
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u8::from(labels.contains(&i16::from_le_bytes(*b).into())))
            .collect(),
        types::INT => voxels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u8::from(labels.contains(&i32::from_le_bytes(*b))))
            .collect(),
        types::FLOAT => {
            let labels = labels.map(|l| l as f32);
            let blocks = voxels.as_chunks::<4>().0.iter();
            blocks
                .map(|b| u8::from(labels.contains(&f32::from_le_bytes(*b))))
                .collect()
        }
        _ => return None,
    };
    Some(Bits::of(size, &bytes, |v| v != 0))
}

/// 64 voxels: a bit for each that is not +0.
struct Some64<'a>(&'a [[u8; 4]]);

impl Kernel for Some64<'_> {
    type Out = u64;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> u64 {
        let mut is = [0u8; 64];
        for (is, b) in is.iter_mut().zip(self.0) {
            *is = u8::from(u32::from_le_bytes(*b) != 0);
        }
        let mut bits = 0;
        for (k, b) in is.as_chunks::<8>().0.iter().enumerate() {
            bits |= (u64::from_le_bytes(*b).wrapping_mul(0x0102_0408_1020_4080) >> 56) << (8 * k);
        }
        bits
    }
}

impl Passes {
    /// For a volume that [`serve`] takes; none where nothing in it is to be changed.
    pub(super) fn new(
        p: &mut Process,
        m: &mut Mri,
        sigma: f32,
        threads: usize,
        points: u64,
    ) -> Result<Option<Passes>, Stop> {
        let mut support = Bits::none(extents(m));
        let (width, row) = (m.geom.width as usize, support.words_of_row());
        let voxels: &Voxels = floats_of(m);
        let lines = support
            .words_mut()
            .chunks_mut(row)
            .zip(voxels.chunks(width));
        let mut tasks: Vec<_> = lines.collect();
        share(threads, tasks.chunks_mut(256).collect(), |lines| {
            for (words, line) in lines {
                for (word, part) in words.iter_mut().zip(line.chunks(64)) {
                    *word = wide::run(Some64(part));
                }
            }
        });
        let kernel = p.mri_gaussian_1d(sigma, -1)?;
        let kernel = kernel
            .voxels
            .as_deref()
            .unwrap_or_default()
            .as_chunks::<4>()
            .0;
        let kernel = kernel.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let g = &m.geom;
        let sizes = [g.xsize, g.ysize, g.zsize];
        let fields = if width <= 256 {
            Field::new(support, kernel, threads).map(Fields::Narrow)
        } else {
            Field::new(support, kernel, threads).map(Fields::Wide)
        };
        Ok(fields.map(|fields| Passes {
            fields,
            sizes,
            threads,
            points,
        }))
    }

    fn apply(&mut self, m: &mut Mri, control: &Bits, rule: impl Rule) {
        match &mut self.fields {
            Fields::Narrow(f) => f.apply(floats_of(m), control, rule),
            Fields::Wide(f) => f.apply(floats_of(m), control, rule),
        }
    }

    fn head<'a>(&'a self, volume: &'a Voxels) -> Head<'a> {
        Head {
            volume,
            support: match &self.fields {
                Fields::Narrow(f) => f.support(),
                Fields::Wide(f) => f.support(),
            },
            xsize: self.sizes[0],
            threads: self.threads,
        }
    }

    /// The control points of the file or the label, with their messages (those where the volume is 0
    /// are none).
    fn filed(&self, p: &mut Process, m: &Mri) -> Result<Option<Bits>, Stop> {
        if self.points == 0 {
            return Ok(None);
        }
        let mut control = like(p, m, types::UCHAR, 1)?;
        p.mri_norm_add_file_points(&mut control, 1, Some(m))?;
        let bytes = control.voxels.as_deref().unwrap_or_default();
        Ok(Some(Bits::of(extents(m), bytes, |v| v != 0)))
    }

    /// The gentle pass (§26).
    pub(super) fn gently(
        &mut self,
        p: &mut Process,
        m: &mut Mri,
        [above, below]: [f32; 2],
        sigma: f32,
    ) -> Result<bool, Stop> {
        let found = search::gently(self.head(floats_of(m)), TARGET, above, below);
        let Some(mut control) = found else {
            return Ok(false);
        };
        if let Some(filed) = self.filed(p, m)? {
            control.join(&filed);
        }
        told_of_the_field(p, sigma);
        self.apply(m, &control, Gentle(TARGET));
        Ok(true)
    }

    /// The three-dimensional normalisation (§28).
    pub(super) fn normalize(
        &mut self,
        p: &mut Process,
        m: &mut Mri,
        [above, below]: [f32; 2],
        sigma: f32,
    ) -> Result<bool, Stop> {
        // (a point of a file is no new one of a search: they are counted apart)
        let first = self.points > 0;
        let volume: &Voxels = floats_of(m);
        let head = self.head(volume);
        let Some(start) = search::Start::of(p, head, TARGET, above, below, self.points) else {
            return Ok(false);
        };
        let filed = match first {
            true => self.filed(p, m)?,
            false => None,
        };
        let head = self.head(floats_of(m));
        let mut control = start.control_points(p, head, filed.as_ref())?;
        if let Some(filed) = self.filed(p, m)? {
            control.join(&filed);
        }
        told_of_the_field(p, sigma);
        self.apply(m, &control, Plain(TARGET));
        Ok(true)
    }

    /// `-surface`'s control points: the volume divided by their field.
    pub(super) fn by_points_inside(
        &mut self,
        p: &mut Process,
        m: &mut Mri,
        control: &Bits,
        smoothing: &[u8],
    ) {
        told_of_the_field(p, 0.0);
        p.put_out(smoothing);
        p.put_out(b"MRIapplyBiasCorrectionSameGeometry()\n");
        self.apply(m, control, Corrected(TARGET));
    }

    /// Step 8: the segmentation's white matter as control points, without its outliers.
    pub(super) fn by_white_matter(
        &mut self,
        p: &mut Process,
        m: &mut Mri,
        white: &Bits,
        below: i32,
        sigma: f32,
    ) -> Result<bool, Stop> {
        let Some(mut control) = middle::ridges(p, white, self.sizes)? else {
            return Ok(false);
        };
        let volume: &Voxels = floats_of(m);
        let head = self.head(volume);
        // (every point above 0: the field is above 0 everywhere, and a voxel of 0 stays 0)
        if control.count() == 0 || !control.places().all(|i| head.at(i) > 0.0) {
            return Ok(false);
        }
        let mut h = head.histogram_of(p, &control, Some(256))?;
        let Returned::New(h) = p.histo_smooth(&mut h, Output::New, 2.0)? else {
            return Ok(false);
        };
        let peak = p.histo_find_highest_peak_in_region(&h, 1, h.nbins - 1);
        let Some(&peak) = usize::try_from(peak).ok().and_then(|k| h.bins.get(k)) else {
            return Ok(false);
        };
        let peak = crate::input::to_int(p, peak.into());
        let removed = middle::remove_dark(&mut control, head, (peak - below) as f32, below);
        p.put_out(format!("{removed} control points removed\n").as_bytes());
        if let Some(filed) = self.filed(p, m)? {
            control.join(&filed);
        }
        p.put_out(b"Building bias image\n");
        told_of_the_field(p, 0.0);
        p.put_out(&doubles("Smoothing with sigma %g\n", &[sigma.into()]));
        p.put_out(b"Applying bias correction\n");
        self.apply(m, &control, Corrected(TARGET));
        Ok(true)
    }
}

/// `MRIbuildBiasImage`'s two lines.
fn told_of_the_field(p: &mut Process, sigma: f32) {
    p.put_out(b"building Voronoi diagram...\n");
    let line = "performing soap bubble smoothing, sigma = %g...\n";
    p.put_out(&doubles(line, &[sigma.into()]));
}

/// Whether [`along_rows`] serves a program: no diagnostics, no noise drawn voxel by voxel (`RAN`).
pub(super) fn serve_rows(p: &Process, m: &Mri) -> bool {
    p.gdiag == 0 && is_plain(m) && !p.env.is_set("RAN")
}

/// What `MRInormalize` says where it finds no peak.
const NO_PEAKS: &[u8] = b"ERROR: MRInormalize(): could not find any valid peaks.
Make sure the Talairach alignment is correct. See \nhttp://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Talairach_freeview
";

/// The 1-D normalisation of a volume (§28's `MRInormalize`), in place: each row times the value there
/// of the spline through the peaks; false when it fails (told, nothing changed).
pub(super) fn along_rows(
    p: &mut Process,
    m: &mut Mri,
    windows: &mut NormInfo,
    threads: usize,
) -> Result<bool, Stop> {
    p.mri_norm_fill_histograms(m, windows)?;
    let (mut rows, mut scales) = (Vec::new(), Vec::new());
    let n = p.mri_norm_find_peaks(windows, &mut rows, &mut scales)?;
    if n == 0 {
        p.put_out(NO_PEAKS);
        p.error_printf(codes::BAD_PARM, b"");
        return Ok(false);
    }
    p.put_out(format!("MRIsplineNormalize(): npeaks = {n}\n").as_bytes());
    if n == 1 {
        p.put_out(b"ERROR: number of peaks must be > 1 for spline\n");
        return Ok(false);
    }
    p.put_out(format!("Starting OpenSpline(): npoints = {n}\n").as_bytes());
    // (FreeSurfer draws a number for every voxel, 0 each: the first draw tells when no seed was given)
    if p.env.non_empty("FREESURFER_SEED").is_some() {
        p.random_number(0.0, 0.0)?;
    } else if p.random_seed() == 0 {
        p.put_err(PROGRAM.as_bytes());
        p.put_err(b" supposed to be reproducible but seed not set\n");
    }
    let n = n.clamp(0, rows.len().min(scales.len()) as i32) as usize;
    let (rows, scales) = (&rows[..n], &scales[..n]);
    let Ok(bends) = open_spline(rows, scales, 0.0, 0.0, &mut Notices::default()) else {
        let what = b"MRIsplineNormalize: no spline through these points";
        p.error_printf(codes::BAD_PARM, what);
        return Ok(false);
    };
    let [w, h, _] = extents(m).map(|n| n as usize);
    let by: Vec<f32> = (0..h)
        .map(|y| open_splint(rows, scales, &bends, y as f32))
        .collect();
    let slices = floats_of(m).chunks_mut(w * h).collect();
    share(threads, slices, |slice: &mut Voxels| {
        for (line, &by) in slice.chunks_mut(w).zip(&by) {
            wide::run(Scaled(line, by));
        }
    });
    Ok(true)
}

/// A row times its scale, as whole numbers of a byte.
struct Scaled<'a>(&'a mut Voxels, f32);

impl Kernel for Scaled<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for b in self.0 {
            let v = to_byte(f32::from_le_bytes(*b) * self.1);
            *b = f32::from(v).to_le_bytes();
        }
    }
}

/// A volume of floats as bytes: the nearest whole numbers; none where one lies outside a byte, unless
/// it is `kept` within it.
pub(super) fn as_bytes(
    p: &mut Process,
    m: &Mri,
    kept: bool,
    threads: usize,
) -> Result<Option<Mri>, Stop> {
    let voxels = m.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0;
    let fits = |b: &[u8; 4]| {
        let v = f32::from_le_bytes(*b);
        if kept {
            !v.is_nan()
        } else {
            (0.0..=255.0).contains(&v)
        }
    };
    if m.kind != types::FLOAT || m.nframes != 1 || !voxels.iter().all(fits) {
        return Ok(None);
    }
    let mut out = like(p, m, types::UCHAR, 1)?;
    let bytes = out.voxels.as_deref_mut().unwrap_or_default();
    in_pieces(threads, bytes, |at, piece| {
        wide::run(Rounded(&voxels[at..at + piece.len()], piece));
    });
    Ok(Some(out))
}

struct Rounded<'a>(&'a Voxels, &'a mut [u8]);

impl Kernel for Rounded<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (to, b) in self.1.iter_mut().zip(self.0) {
            *to = to_byte(f32::from_le_bytes(*b));
        }
    }
}
