// SPDX-License-Identifier: Apache-2.0
//! The volume made simple (`specs/mris_place_surface.md` §3): the white matter no brighter than 110, bright voxels outside it (fat, vessels)
//! out of the way.
//!
//! FreeSurfer goes over the whole volume a dozen times to find and widen some ten thousand bright voxels. Here one pass finds them, and
//! what is done around them is done around them alone. Volumes of other types than bytes go FreeSurfer's way ([`by_steps`]).

use larmorx_core::defects::{FS_1464, FS_1557};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::binvol::DeMorphBinVol;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::{each, pieces, team_size};

use super::grid::{Grid, Voxel};
use super::options::{Kind, Options};
use super::stats::Stats;
use super::still::tissue;
use super::text;

/// What FreeSurfer numbers bright voxels outside the white matter, and their border.
const BRIGHT: i32 = 130;
const BORDER: i32 = 100;
/// White matter in the volume of the white matter; the brightest it may be in the image.
const WHITE: u8 = 5;
const BRIGHTEST: u8 = 110;
/// Brighter than this is no brain; at least this bright what lies beside it is not either.
const TOO_BRIGHT: u8 = 125;
const STILL_BRIGHT: u8 = 100;
/// So many voxels are given to a thread together.
const PIECE: usize = 1 << 18;

/// The volumes of a placement: the targets' and, when it is another, the movement's.
pub(crate) struct Prepared<T> {
    pub first: Grid<T>,
    pub second: Option<Grid<T>>,
}

/// The same, by what the voxels are held in: bytes, as recon-all's are, or numbers.
pub(crate) enum Volumes {
    Bytes(Prepared<u8>),
    Numbers(Prepared<f32>),
}

impl Volumes {
    /// The movement's volume, and the targets' own if there is one.
    pub fn new(p: &mut Process, movement: &Mri, targets: Option<&Mri>) -> Result<Volumes, Stop> {
        fn both<T: Voxel>(
            p: &mut Process,
            movement: &Mri,
            targets: Option<&Mri>,
        ) -> Result<Prepared<T>, Stop> {
            let second = Grid::new(p, movement, T::of)?;
            Ok(match targets {
                None => Prepared {
                    first: second,
                    second: None,
                },
                Some(t) => Prepared {
                    first: Grid::new(p, t, T::of)?,
                    second: Some(second),
                },
            })
        }
        Ok(if movement.kind == types::UCHAR {
            Volumes::Bytes(both(p, movement, targets)?)
        } else {
            Volumes::Numbers(both(p, movement, targets)?)
        })
    }
}

/// What the volume is prepared for, and what more is asked of it.
pub(crate) struct Asked<'a> {
    /// The volume with the bright voxels as they were is wanted too.
    pub whole: bool,
    pub kind: Kind,
    pub stats: &'a Stats,
    pub options: &'a Options,
    pub segmentation: Option<&'a Mri>,
}

/// The lines about it, and its volumes.
pub(crate) fn prepare(
    p: &mut Process,
    brain: &mut Mri,
    wm: &mut Mri,
    asked: &Asked,
) -> Result<Volumes, Stop> {
    let (kind, stats) = (asked.kind, asked.stats);
    let restore = asked.options.restore && kind == Kind::White;
    let size = [brain.geom.width, brain.geom.height, brain.geom.depth].map(|e| e.max(0) as usize);
    let same = size == [wm.geom.width, wm.geom.height, wm.geom.depth].map(|e| e.max(0) as usize);
    let n = size.iter().product::<usize>();
    let bytes = |m: &Mri| {
        m.kind == types::UCHAR && m.nframes == 1 && m.voxels.as_ref().is_some_and(|v| v.len() >= n)
    };
    let plain = asked.options.ventricles.is_none() && !p.env.is_set("FS_MRIMASK_ALLOW_DIFF_GEOM");
    if !same || n == 0 || !bytes(brain) || !bytes(wm) || !plain {
        let targets = by_steps(p, brain, wm, asked, None)?;
        return Volumes::new(p, brain, targets.targets.as_ref());
    }
    let (Some(voxels), Some(white)) = (brain.voxels.take(), wm.voxels.take()) else {
        return Err(Stop::Exit(1));
    };
    let mut image = Grid {
        size,
        voxels,
        outside: 0.0,
    };
    let mut brightest = Vec::new();
    if restore {
        for (k, v) in image.voxels.chunks(64).enumerate() {
            if v.iter().fold(false, |a, v| a | (*v == 255)) {
                let at = (0..v.len()).filter(|&i| v[i] == 255);
                brightest.extend(at.map(|i| (k * 64 + i) as u32));
            }
        }
        tell_brightest(p, brightest.len());
    }
    let mut counts = vec![0u32; n.div_ceil(PIECE)];
    let jobs = pieces(&mut image.voxels, PIECE)
        .into_iter()
        .zip(&mut counts);
    each(team_size(), jobs.collect(), |((first, v), clipped)| {
        for (v, w) in v.chunks_mut(4096).zip(white[first..].chunks(4096)) {
            let mut count = 0u32;
            for (v, w) in v.iter_mut().zip(w) {
                let bright = (*w >= WHITE) & (*v > BRIGHTEST);
                count += u32::from(bright);
                *v = if bright { BRIGHTEST } else { *v };
            }
            *clipped += count;
        }
    });
    let clipped = counts.iter().sum::<u32>();
    p.put_out(format!("MRIclipBrightWM(): nthresh={clipped}, wmmin=5, clip=110 \n").as_bytes());
    let found = Bright::find(&image, &white);
    drop(white);
    p.put_out(
        format!(
            "MRIfindBrightNonWM(): {} bright non-wm voxels segmented.\n",
            found.count
        )
        .as_bytes(),
    );
    let told = |p: &mut Process, times: usize| {
        for _ in 0..times {
            p.put_out(b"MRImask(): AllowDiffGeom = 1\n");
        }
    };
    let set = |g: &mut Grid<u8>, at: &[u32], to: u8| {
        for &i in at {
            g.voxels[i as usize] = to;
        }
    };
    Ok(Volumes::Bytes(match kind {
        Kind::White => {
            p.put_out(b"Masking bright non-wm for white surface\n");
            told(p, 2);
            set(&mut image, &found.bright, 0);
            set(&mut image, &found.border, 0);
            if restore {
                tell_restored(p, brightest.len());
                set(&mut image, &brightest, BRIGHTEST);
            }
            Prepared {
                first: image,
                second: None,
            }
        }
        Kind::Pial => {
            tell_gray(p, stats);
            told(p, 3);
            let gray = p.nint(f64::from(stats.middle_gray() as f32)).clamp(0, 255);
            set(&mut image, &found.border, gray as u8);
            let mut targets = image.clone();
            set(&mut targets, &found.bright, 255);
            set(&mut image, &found.bright, 0);
            Prepared {
                first: targets,
                second: Some(image),
            }
        }
    }))
}

fn tell_brightest(p: &mut Process, n: usize) {
    p.put_out(format!("MRItrack255() nhits = {n}\n").as_bytes());
}

fn tell_restored(p: &mut Process, n: usize) {
    p.put_out(format!("Restoring 255->110 {n}\n").as_bytes());
}

fn tell_gray(p: &mut Process, stats: &Stats) {
    let gray = text("%g", stats.middle_gray());
    p.put_out(format!("Masking bright non-wm for pial surface mid_gray = {gray}\n").as_bytes());
}

/// The pial surface's volumes beside the movement's.
#[derive(Default)]
pub(crate) struct Made {
    pub targets: Option<Mri>,
    /// The one with the bright voxels as they were.
    pub whole: Option<Mri>,
}

/// The same step by step on the volumes as they are: the movement's is `brain`, the pial surface's targets have their own; `out`: where
/// the volume is written before the two are parted.
pub(crate) fn by_steps(
    p: &mut Process,
    brain: &mut Mri,
    wm: &mut Mri,
    asked: &Asked,
    out: Option<&[u8]>,
) -> Result<Made, Stop> {
    let (kind, stats) = (asked.kind, asked.stats);
    let mut brightest = Vec::new();
    let restore = asked.options.restore && kind == Kind::White;
    if restore {
        for at in places(brain) {
            if p.mri_get_vox_val(brain, at[0], at[1], at[2], 0, 0)? == 255.0 {
                brightest.push(at);
            }
        }
        tell_brightest(p, brightest.len());
    }
    p.mri_clip_bright_wm(brain, wm)?;
    let mut bright = p.mri_find_bright_non_wm(brain, wm)?;
    match kind {
        Kind::White => {
            p.put_out(b"Masking bright non-wm for white surface\n");
            p.mri_mask(brain, &mut bright, Dst::Src, BRIGHT, 0.0)?;
            p.mri_mask(brain, &mut bright, Dst::Src, BORDER, 0.0)?;
            if restore {
                tell_restored(p, brightest.len());
                for [x, y, z] in brightest {
                    p.mri_set_vox_val(brain, x, y, z, 0, f32::from(BRIGHTEST), 0)?;
                }
            }
            fill_ventricles(p, brain, asked)?;
            if let Some(name) = out {
                write_or_end(p, brain, name)?;
            }
            Ok(Made::default())
        }
        Kind::Pial => {
            tell_gray(p, stats);
            let gray = stats.middle_gray() as f32;
            p.mri_mask(brain, &mut bright, Dst::Src, BORDER, gray)?;
            let mut whole = brain.clone();
            let mut targets = brain.clone();
            p.mri_mask(&mut targets, &mut bright, Dst::Src, BRIGHT, 255.0)?;
            p.mri_mask(brain, &mut bright, Dst::Src, BRIGHT, 0.0)?;
            // (the volume written has them filled, the two the surface is placed in do not: observed)
            fill_ventricles(p, &mut whole, asked)?;
            if let Some(name) = out {
                write_or_end(p, &mut whole, name)?;
            }
            Ok(Made {
                targets: Some(targets),
                whole: asked.whole.then_some(whole),
            })
        }
    }
}

/// Writes the volume made ready; the program ends with the writer's status when it cannot be written (observed).
fn write_or_end(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<(), Stop> {
    match crate::volumes::write(p, m, name, 0)? {
        0 => Ok(()),
        code => Err(Stop::Exit(code & 255)),
    }
}

/// A volume's voxels, in the file's order.
fn places(m: &Mri) -> impl Iterator<Item = [i32; 3]> + use<> {
    let (nx, ny, nz) = (m.geom.width, m.geom.height, m.geom.depth);
    (0..nz).flat_map(move |z| (0..ny).flat_map(move |y| (0..nx).map(move |x| [x, y, z])))
}

/// `--fill-lat-vents`: the lateral ventricles as bright as white matter, and the white matter around them.
fn fill_ventricles(p: &mut Process, brain: &mut Mri, asked: &Asked) -> Result<(), Stop> {
    let Some((far, near, neighbours)) = asked.options.ventricles else {
        return Ok(());
    };
    let Some(labels) = asked.segmentation else {
        return Ok(());
    };
    p.put_out(b"Filling lateral ventricles\n");
    let g = &labels.geom;
    let voxel = (f64::from(g.xsize) + f64::from(g.ysize) + f64::from(g.zsize)) / 3.0;
    let steps = p.nint(far / voxel);
    p.put_out(
        format!(
            "FillLatVents: dilmm={}, vosize={}, ndil={steps}, val=110\n",
            text("%g", far),
            text("%g", voxel)
        )
        .as_bytes(),
    );
    let mut inside = p.mri_alloc(g.width, g.height, g.depth, types::UCHAR, 1, true)?;
    p.mri_copy_header(labels, Some(&mut inside))?;
    inside.ct = None;
    let places: Vec<[i32; 3]> = places(labels).collect();
    let mut of = Vec::with_capacity(places.len());
    for &[x, y, z] in &places {
        let l = p.mri_get_vox_val(labels, x, y, z, 0, 0)? as i32;
        of.push(l);
        if tissue::is_lateral_ventricle(l) {
            p.mri_set_vox_val(&mut inside, x, y, z, 0, 1.0, 0)?;
        }
    }
    let scratch = p.mode().reproduce();
    if scratch {
        crate::volumes::write(p, &mut inside, b"bin0.mgz", 0)?;
    }
    if steps > 0 {
        // (FreeSurfer grows over the faces whatever was asked for)
        let topo = if near == 1 || scratch { 1 } else { near };
        if near != 1 {
            p.note(
                &FS_1464,
                if scratch {
                    "the growth over the faces"
                } else {
                    "the growth over the neighbourhood given"
                },
            );
        }
        let mut grow = DeMorphBinVol {
            topo,
            nnbrsthresh: neighbours,
            nmorph: steps,
            ..DeMorphBinVol::default()
        };
        if let Some(m) = p.dem_morph(&mut grow, &inside)? {
            inside = m;
        }
        if scratch {
            crate::volumes::write(p, &mut inside, b"bin.mgz", 0)?;
        }
    }
    p.note(
        &FS_1557,
        if scratch {
            "the two working volumes written"
        } else {
            "the two working volumes not written"
        },
    );
    let (mut ventricles, mut white) = (0, 0);
    for (&[x, y, z], l) in places.iter().zip(of) {
        if p.mri_get_vox_val(&inside, x, y, z, 0, 0)? < 0.5 {
            continue;
        }
        if tissue::is_lateral_ventricle(l) {
            ventricles += 1;
        } else if matches!(l, 2 | 41) {
            white += 1;
        } else {
            continue;
        }
        p.mri_set_vox_val(brain, x, y, z, 0, f32::from(BRIGHTEST), 0)?;
    }
    p.put_out(format!("   nvents={ventricles}  nwm={white}\n").as_bytes());
    Ok(())
}

/// The bright voxels outside the white matter, and their border, by their places.
struct Bright {
    bright: Vec<u32>,
    border: Vec<u32>,
    /// The bright ones before they were widened into the empty voxels around them.
    count: usize,
}

/// The places of a voxel's block of 3 x 3 x 3, itself among them, as far as they lie in the volume.
#[derive(Clone, Copy)]
struct Blocks([usize; 3]);

impl Blocks {
    fn of(self, i: u32) -> impl Iterator<Item = u32> {
        let [nx, ny, nz] = self.0;
        let i = i as usize;
        let (x, y, z) = (i % nx, i / nx % ny, i / (nx * ny));
        let side = |c: usize, n: usize| c.saturating_sub(1)..=(c + 1).min(n - 1);
        side(z, nz).flat_map(move |z| {
            side(y, ny).flat_map(move |y| side(x, nx).map(move |x| ((z * ny + y) * nx + x) as u32))
        })
    }

    /// Whether a voxel lies on a side of the volume, where its block is counted with some voxels twice.
    fn at_side(self, i: u32) -> bool {
        let [nx, ny, nz] = self.0;
        let i = i as usize;
        let (x, y, z) = (i % nx, i / nx % ny, i / (nx * ny));
        x == 0 || y == 0 || z == 0 || x + 1 == nx || y + 1 == ny || z + 1 == nz
    }

    /// How many of a voxel's 27 neighbours, those outside the volume taken from its side, are white matter.
    fn white(self, white: &[u8], i: u32) -> usize {
        if !self.at_side(i) {
            return self.of(i).filter(|&j| white[j as usize] >= WHITE).count();
        }
        let [nx, ny, nz] = self.0;
        let c = i as usize;
        let at = [c % nx, c / nx % ny, c / (nx * ny)];
        let near = |c: usize, by: usize, n: usize| (c + by).saturating_sub(1).min(n - 1);
        (0..27)
            .filter(|k| {
                let x = near(at[0], k % 3, nx);
                let y = near(at[1], k / 3 % 3, ny);
                let z = near(at[2], k / 9, nz);
                white[(z * ny + y) * nx + x] >= WHITE
            })
            .count()
    }
}

impl Bright {
    fn find(image: &Grid<u8>, white: &[u8]) -> Bright {
        let blocks = Blocks(image.size);
        let v = &image.voxels;
        let mut seeds = vec![Vec::new(); v.len().div_ceil(PIECE)];
        each(team_size(), pieces(&mut seeds, 1), |(piece, to)| {
            let first = piece * PIECE;
            let some = v[first..].chunks(64).zip(white[first..].chunks(64));
            for (k, (v, w)) in some.take(PIECE / 64).enumerate() {
                // (nearly every one has none)
                let any = v
                    .iter()
                    .zip(w)
                    .fold(false, |a, (v, w)| a | ((*v > TOO_BRIGHT) & (*w < WHITE)));
                if any {
                    let bright = (0..v.len()).filter(|&i| v[i] > TOO_BRIGHT && w[i] < WHITE);
                    to[0].extend(bright.map(|i| (first + k * 64 + i) as u32));
                }
            }
        });
        let mut seeds = seeds.concat();
        seeds.retain(|&i| blocks.white(white, i) < 13);
        // closed: widened by one voxel, then narrowed
        let mut mark = vec![0u8; v.len()];
        let mut wide = Vec::new();
        for &i in &seeds {
            for j in blocks.of(i) {
                if mark[j as usize] == 0 {
                    mark[j as usize] = 1;
                    wide.push(j);
                }
            }
        }
        let mut bright: Vec<u32> = wide
            .iter()
            .copied()
            .filter(|&i| blocks.of(i).all(|j| mark[j as usize] == 1))
            .collect();
        for i in wide {
            mark[i as usize] = 0;
        }
        const IS_BRIGHT: u8 = 2;
        const IS_BORDER: u8 = 3;
        for &i in &bright {
            mark[i as usize] = IS_BRIGHT;
        }
        // the border: what is bright enough beside them
        let mut border = Vec::new();
        for &i in &bright {
            for j in blocks.of(i) {
                if mark[j as usize] == 0 && v[j as usize] >= STILL_BRIGHT {
                    mark[j as usize] = IS_BORDER;
                    border.push(j);
                }
            }
        }
        let count = bright.len();
        // three voxels far into the empty ones around them
        let mut from = 0;
        for _ in 0..3 {
            let to = bright.len();
            for k in from..to {
                for j in blocks.of(bright[k]) {
                    if mark[j as usize] != IS_BRIGHT && v[j as usize] == 0 {
                        mark[j as usize] = IS_BRIGHT;
                        bright.push(j);
                    }
                }
            }
            from = to;
        }
        Bright {
            bright,
            border,
            count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beside the library's steps, on small volumes of random blobs that touch every side.
    #[test]
    fn beside_the_steps() {
        let mut state = 3u32;
        let mut draw = |n: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) % n
        };
        let mut stats = Stats::default();
        stats.numbers[super::super::stats::at::MIDDLE_GRAY] = 62.7;
        for case in 0..40 {
            let new = || {
                Process::silent(
                    larmorx_fs_core::Environment::default(),
                    larmorx_core::defects::UpstreamDefects::Reproduce,
                )
            };
            let mut p = new();
            let size = [0; 3].map(|_| 5 + draw(9) as i32);
            let volume = |p: &mut Process| {
                p.mri_alloc(size[0], size[1], size[2], types::UCHAR, 1, true)
                    .unwrap()
            };
            let (mut brain, mut wm) = (volume(&mut p), volume(&mut p));
            let share = 2 + case % 5;
            for v in brain.voxels.as_mut().unwrap() {
                *v = match draw(4) {
                    0 => 0,
                    1 => 95 + draw(20) as u8,
                    2 if draw(share) == 0 => {
                        (120 + draw(136) as u8) | if draw(3) == 0 { 255 } else { 0 }
                    }
                    _ => draw(100) as u8,
                };
            }
            for v in wm.voxels.as_mut().unwrap() {
                *v = if draw(3) == 0 { draw(120) as u8 } else { 0 };
            }
            for (kind, restore) in [
                (Kind::White, false),
                (Kind::White, true),
                (Kind::Pial, false),
            ] {
                let options = Options {
                    restore,
                    ..Options::default()
                };
                let asked = Asked {
                    kind,
                    stats: &stats,
                    options: &options,
                    segmentation: None,
                    whole: false,
                };
                let (mut a, mut b) = (brain.clone(), wm.clone());
                let targets = by_steps(&mut p, &mut a, &mut b, &asked, None).unwrap();
                let (mut c, mut d) = (brain.clone(), wm.clone());
                let Volumes::Bytes(got) = prepare(&mut p, &mut c, &mut d, &asked).unwrap() else {
                    panic!("bytes");
                };
                let moved = got.second.as_ref().unwrap_or(&got.first);
                assert_eq!(a.voxels.as_ref().unwrap(), &moved.voxels, "{case} {kind:?}");
                if let Some(t) = targets.targets {
                    assert_eq!(t.voxels.unwrap(), got.first.voxels, "{case} {kind:?}");
                }
            }
        }
    }
}
