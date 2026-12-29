// SPDX-License-Identifier: Apache-2.0
//! The watershed (`specs/mri_watershed.md` §3): the head's bright basins from the brightest voxel down, the brain's
//! first among them.

use larmorx_core::defects::{FS_1650, FS_1656, FS_1657, FS_1658};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::alike;
use super::guide::{Guide, Place};
use super::options::Options;
use super::white::{self, White};
use super::{CRASHED, Size, error};
use crate::text::doubles;

/// Outside every basin.
pub(super) const NONE: u32 = 0;
/// The brain's basin.
pub(super) const MAIN: u32 = 1;
/// What each of FreeSurfer's seeds adds to the size that it prints, in memory's place (FS-1656).
const STAND_IN: u64 = 93_824_992_251_904;
/// The value of normalized white matter.
pub const T1: u8 = 110;

/// A basin.
#[derive(Clone, Copy, Debug)]
pub(super) struct Basin {
    /// The one it went into; itself while it stands.
    up: u32,
    depth: u8,
    pub size: u32,
    /// The voxel that started it.
    pub own: u32,
}

/// The volume's numbers by which the surface is fitted later.
pub struct Watershed {
    /// Each voxel's basin.
    pub(super) of: Vec<u32>,
    pub(super) basins: Vec<Basin>,
    /// How often each value came into the brain's basin while the volume was flooded (§3.5): of the voxels beside it, up
    /// to the white matter's least value.
    pub flooded: [u64; 256],
    pub csf: i32,
    pub brightest: u8,
    pub white: White,
    /// By what the volume was scaled when it was too dark: in single precision, where the scaling itself was in double.
    pub scale: f32,
}

/// The numbers of the head's place.
pub struct Head {
    pub centre: [f64; 3],
    pub radius: f64,
    /// Its volume, in voxels, by the radius.
    pub size: u64,
}

impl Watershed {
    pub(super) fn top(&mut self, mut k: u32) -> u32 {
        while self.basins[k as usize].up != k {
            let up = self.basins[self.basins[k as usize].up as usize].up;
            self.basins[k as usize].up = up;
            k = up;
        }
        k
    }

    /// The basin that each went into.
    pub(super) fn tops(&self) -> Vec<u32> {
        // (a basin goes into an older one or a younger one: each followed to its end)
        (0..self.basins.len() as u32)
            .map(|mut k| {
                while self.basins[k as usize].up != k {
                    k = self.basins[k as usize].up;
                }
                k
            })
            .collect()
    }

    /// Whether each voxel lies in the brain's basin, a byte each.
    pub fn brain(&self) -> Vec<u8> {
        let tops = self.tops();
        let on = self.of.par_iter();
        on.map(|&k| u8::from(tops[k as usize] == MAIN)).collect()
    }
}

/// The inner region's rows: slices, rows and columns from 2 to 3 before the end.
pub(super) fn inner(size: Size) -> impl Iterator<Item = (usize, std::ops::Range<usize>)> {
    let [w, h, d] = size;
    let rows = move |z| (2..h.saturating_sub(2)).map(move |y| (z, y));
    (2..d.saturating_sub(2)).flat_map(rows).map(move |(z, y)| {
        let at = (z * h + y) * w;
        (y + h * z, at + 2..at + w.max(4) - 2)
    })
}

/// How often each value comes among the inner region's.
fn histogram(v: &[u8], size: Size) -> [u64; 256] {
    let mut counts = [0; 256];
    for (_, row) in inner(size) {
        v[row].iter().for_each(|&v| counts[usize::from(v)] += 1);
    }
    counts
}

/// Each voxel of a volume that is too dark, as many times as bright: `to` gives a value's product.
pub fn brighter(v: &mut [u8], to: impl Fn(u8) -> f64) {
    let to: [u8; 256] = std::array::from_fn(|v| to(v as u8).min(255.0) as u8);
    v.iter_mut().for_each(|v| *v = to[usize::from(*v)]);
}

/// §3: the basins of `v` (changed on the way), or the end of the program; none where the strip fails.
pub fn find(
    p: &mut Process,
    o: &mut Options,
    v: &mut [u8],
    size: Size,
    guide: Option<&Guide>,
    input: &Mri,
    threads: usize,
) -> Result<Option<Watershed>, Stop> {
    p.put_out(b"\n*************************WATERSHED**************************");
    p.put_out(b"\nSorting...");
    let main = normalized(p, o, v, size, guide.is_some(), input)?;
    let (mut scale, mut scaled) = (1f64, None);
    let (head, csf, brightest, white) = loop {
        let (csf, brightest, head) = place(p, o, v, size)?;
        let half = (head.radius / 2.0) as i32;
        if 20 * half >= 9 * size[0].min(size[1]) as i32 {
            p.put_out(b"\n main radius too high");
        }
        let cube = white::Cube::around(head.centre, half, size);
        let Some(cube) = cube else {
            p.note(&FS_1650, "an error in both modes");
            let text = "the brain radius is too large for the volume's size (use -r)\n";
            return Err(error(p, text));
        };
        let table = white::Table::of(v, size, &cube, csf, brightest, threads);
        let white = if o.t1 {
            White::normalized()
        } else {
            white::white(p, &table, scaled)?
        };
        if white.value < csf {
            let [first, stars] = [43, 47].map(|n| "*".repeat(n));
            let text = format!(
                "\n\n\n\n{first}\n{stars}\n{stars}\nWhite matter intensity {} is lower than CSF intensity {csf}.\nPlease examine input images.  Will terminate ...\n{stars}\n{stars}\n{stars}\n",
                white.value
            );
            p.put_out(text.as_bytes());
            return Ok(None);
        }
        if white.value + white.variance < 80 {
            if (scale - 1.0).abs() > 0.001 {
                return Ok(None);
            }
            scale = 160.0 / f64::from(white.max);
            scaled = Some((f64::from(white.max) * scale) as f32);
            p.put_out(b"\nmean intensity too low !");
            p.put_out(&doubles(
                "\nModification of the image: intensity*%2.2f",
                &[scale],
            ));
            brighter(v, |v| scale * f64::from(v));
            continue;
        }
        break (head, csf, brightest, (white, table, cube));
    };
    let (mut white, table, cube) = white;
    let top = table.flattest(&cube, white.half[1]).unwrap_or_else(|| {
        // (FreeSurfer takes the centre's own numbers for a place in the cube)
        [0, 1, 2].map(|a| cube.first[a] + (head.centre[a] + 0.5) as usize + 1)
    });
    if (0..3).any(|a| top[a] >= size[a]) {
        let ([i, j, k], [w, h, d]) = (top, size);
        let text = format!(
            "\nWM coord ({i}, {j}, {k}) out of bounds ({w}, {h}, {d}), normalization failed?\n"
        );
        p.put_out(text.as_bytes());
        return Err(error(p, "indices out of bounds\n"));
    }
    let place_of = |[x, y, z]: [usize; 3]| x + size[0] * (y + size[1] * z);
    let kept = v[place_of(top)];
    v[place_of(top)] = brightest;
    let mut seeds: Vec<(usize, u8)> = Vec::new();
    let mut at: Vec<[usize; 3]> = o.seeds.iter().map(|s| s.map(|v| v as usize)).collect();
    if let (Some(guide), true) = (guide, o.atlas_seeds) {
        at.extend(from_atlas(p, v, size, guide, &white, threads));
    }
    for &s in &at {
        let k = place_of(s);
        seeds.push((k, v[k]));
        v[k] = brightest;
    }
    let mut w = Watershed {
        of: vec![NONE; v.len()],
        basins: vec![
            Basin {
                up: 0,
                depth: 0,
                size: 0,
                own: 0,
            },
            Basin {
                up: MAIN,
                depth: brightest,
                size: 0,
                own: 0,
            },
        ],
        flooded: [0; 256],
        csf,
        brightest,
        white,
        scale: scale as f32,
    };
    let mut first: Vec<usize> = vec![place_of(top)];
    first.extend(seeds.iter().map(|s| s.0));
    if let Some(main) = &main {
        // (each voxel with its whole neighbourhood in the main component)
        first.extend(main.iter().copied());
    }
    for k in first {
        if w.of[k] == NONE {
            w.of[k] = MAIN;
            w.basins[MAIN as usize].size += 1;
        }
        v[k] = brightest;
    }
    if table.constant() == Some(i64::from(T1)) && white.max == i32::from(T1) {
        (white.value, white.variance) = (i32::from(T1), 5);
    }
    let [x, y, z] = top;
    p.put_out(
        format!("\n      global maximum in x={x}, y={y}, z={z}, Imax={brightest}").as_bytes(),
    );
    let White {
        value,
        variance,
        half,
        max,
        ..
    } = white;
    p.put_out(
        format!("\n      CSF={csf}, WM_intensity={value}, WM_VARIANCE={variance}").as_bytes(),
    );
    p.put_out(
        format!(
            "\n      WM_MIN={}, WM_HALF_MIN={}, WM_HALF_MAX={}, WM_MAX={max} ",
            white.min, half[0], half[1]
        )
        .as_bytes(),
    );
    white.settle(p, csf);
    w.white = white;
    p.put_out(format!("\n      preflooding height equal to {} percent", o.height).as_bytes());
    w.flood(v, size, o);
    p.put_out(b"\ndone.");
    p.put_out(b"\nAnalyze...\n");
    let voxel = {
        let g = &input.geom;
        f64::from(g.xsize * g.ysize * g.zsize)
    };
    let own = u64::from(w.basins[MAIN as usize].size);
    let mut told = own;
    if !seeds.is_empty() {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_1656,
            if reproduce {
                "a stand-in added for each seed"
            } else {
                "the voxels counted"
            },
        );
        if reproduce {
            told += STAND_IN * seeds.len() as u64;
        }
    }
    let n = told as f64 * voxel;
    p.put_out(&doubles(
        &format!("\n      main basin size={told:8} voxels, voxel volume =%.3f \n                     = %.0f mmm3 = %.3f cm3"),
        &[voxel, n, told as f64 / 1000.0 * voxel],
    ));
    v[place_of(top)] = kept;
    for &(k, value) in seeds.iter().rev() {
        v[k] = value;
    }
    p.put_out(b"\ndone.");
    p.put_out(b"\nPostAnalyze...");
    w.after(p, o, v, size, guide, &head, told, threads)?;
    p.put_out(b"done.\n");
    Ok(Some(w))
}

/// §3.1: whether the volume is a normalized one, found or told: the voxels whose neighbourhood lies in its largest piece of
/// white matter then.
fn normalized(
    p: &mut Process,
    o: &mut Options,
    v: &[u8],
    size: Size,
    weighted: bool,
    input: &Mri,
) -> Result<Option<Vec<usize>>, Stop> {
    if weighted || o.no_t1 {
        return Ok(None);
    }
    if !o.t1 {
        let counts = histogram(v, size);
        let others: u64 = (100..120)
            .filter(|&k| k != usize::from(T1))
            .map(|k| counts[k])
            .sum();
        o.t1 = counts[usize::from(T1)] as f64 > 5.0 * (others as f64 / 19.0);
    }
    if !o.t1 {
        return Ok(None);
    }
    p.put_out(b"\n      T1-weighted MRI image");
    if o.height == 25 {
        o.height = 15;
        p.put_out(b"\n      modification of the preflooding height to 15 percent");
    }
    let n = v.iter().filter(|&&v| v == T1).count();
    p.put_out(format!("\n      Count how many 110 voxels are present :  {n}\n").as_bytes());
    p.put_out(b"\n      Find the largest 110-component...");
    let value = f32::from(T1);
    let found = if input.kind == types::UCHAR {
        p.mri_max_segment(input, value, value)?
    } else {
        return Err(CRASHED);
    };
    p.put_out(b"done\n      And identify it as the main brain basin...done");
    let mut largest: Option<&[[i16; 3]]> = None;
    for s in &found.segments[..found.nsegments as usize] {
        if largest.is_none_or(|l| s.voxels.len() > l.len()) {
            largest = Some(&s.voxels);
        }
    }
    let largest = largest.unwrap_or_default();
    p.put_out(format!("\n      Main component: {} voxels", largest.len()).as_bytes());
    let [w, h, _] = size;
    let place = |at: [i16; 3]| at[0] as usize + w * (at[1] as usize + h * at[2] as usize);
    let mut on = vec![0u8; v.len()];
    largest.iter().for_each(|&at| on[place(at)] = 1);
    let whole = |k: &usize| {
        let near = [0, 1, 2]
            .into_iter()
            .flat_map(|z| [0, 1, 2].map(|y| (z, y)));
        near.into_iter().all(|(z, y)| {
            let row = *k + z * w * h + y * w - w * h - w - 1;
            on[row..row + 3] == [1; 3]
        })
    };
    let inside = |at: &&[i16; 3]| (0..3).all(|a| at[a] > 1 && (at[a] as usize) < size[a] - 2);
    let mut kept: Vec<usize> = largest
        .iter()
        .filter(inside)
        .map(|&at| place(at))
        .filter(whole)
        .collect();
    kept.sort_unstable();
    Ok(Some(kept))
}

/// §3.2: the fluid's value, the brightest, and where the head lies.
fn place(p: &mut Process, o: &Options, v: &mut [u8], size: Size) -> Result<(i32, u8, Head), Stop> {
    let counts = histogram(v, size);
    let all: u64 = counts[1..].iter().sum();
    let mut sum = 0;
    let mut last = 0;
    for (k, n) in counts.iter().enumerate().skip(1) {
        sum += n;
        if sum as f64 * 100.0 <= 99.8 * all as f64 {
            last = k;
        }
    }
    let csf = (last / 10 + 1) as i32;
    // the head's voxels by column, row and slice: every sum over them is one over these counts
    let mut by: [Vec<u64>; 3] = size.map(|n| vec![0u64; n]);
    let mut far: [Vec<u64>; 3] = by.clone();
    let mut bright = [0u64; 256];
    let (w, h) = (size[0], size[1]);
    for (row, range) in inner(size) {
        let (y, z) = (row % h, row / h);
        let (mut n, mut m) = (0, 0);
        for (x, &v) in (2..w - 2).zip(&v[range]) {
            if i32::from(v) > csf {
                bright[usize::from(v)] += 1;
                far[0][x] += 1;
                m += 1;
            }
            if if o.t1 { v == T1 } else { i32::from(v) > csf } {
                by[0][x] += 1;
                n += 1;
            }
        }
        by[1][y] += n;
        by[2][z] += n;
        far[1][y] += m;
        far[2][z] += m;
    }
    let n: u64 = by[0].iter().sum();
    if n <= 100 {
        let text = if o.t1 {
            "\nProblem in the COG calculation:\nT1.mgz may not contain properly normalized white-matter.\nConfirm that T1.mgz has enough white-matter voxels of value 110.\nIf white-matter contains few if any voxels of value 110,\ntry adding wm control-points to nu.mgz, and re-run recon-all.\n"
        } else {
            "\n Problem in the COG calculation "
        };
        return Err(error(p, text));
    }
    let mut centre = [0, 1, 2].map(|a| {
        let sum: u64 = by[a].iter().zip(0..).map(|(n, k)| n * k).sum();
        sum as f64 / n as f64
    });
    // (the largest value whose count of voxels up to it is not above all of them: the last there is)
    let brightest = 255u8;
    for (_, range) in inner(size) {
        for v in &mut v[range] {
            *v = (*v).min(brightest - 1);
        }
    }
    let m: u64 = far[0].iter().sum();
    let mut sum = 0.0;
    for a in 0..3 {
        for (k, &n) in far[a].iter().enumerate() {
            let d = k as f64 - centre[a];
            sum += n as f64 * (d * d);
        }
    }
    if m == 0 {
        return Err(error(p, "\n Problem with the radius calculation "));
    }
    let mut radius = (sum / m as f64).sqrt();
    let [x, y, z] = centre.map(|v| v as i32);
    let r = radius as i32;
    p.put_out(
        format!("\n      first estimation of the COG coord: x={x} y={y} z={z} r={r}").as_bytes(),
    );
    if let Some([x, y, z]) = o.centre {
        centre = [x, y, z].map(f64::from);
        p.put_out(format!("\n      modification of the brain COG: x={x} y={y} z={z}").as_bytes());
    }
    if let Some(r) = o.radius {
        radius = f64::from(r);
        p.put_out(format!("\n      modification of the brain radius to {r}").as_bytes());
    }
    let volume = (4.19 * (radius * radius * radius)) as u64;
    p.put_out(
        format!("\n      first estimation of the main basin volume: {volume} voxels").as_bytes(),
    );
    Ok((
        csf,
        brightest,
        Head {
            centre,
            radius,
            size: volume,
        },
    ))
}

/// §3.4: seeds of the brain's basin where the atlas is sure: two in the cerebellum, the others in the white matter,
/// wherever the user's own are.
fn from_atlas(
    p: &mut Process,
    v: &[u8],
    size: Size,
    guide: &Guide,
    white: &White,
    threads: usize,
) -> Vec<[usize; 3]> {
    p.put_out(b"\n      Looking for seedpoints ");
    let [w, h, d] = size;
    // the cerebellum's voxels in the order of the volume: their values, and where the atlas is sure
    let slice = |z: usize| {
        let mut values: Vec<u8> = Vec::new();
        let mut sure: Vec<[usize; 3]> = Vec::new();
        let mut places = vec![Place::default(); w];
        for y in 0..h {
            guide.row(y, z, &mut places);
            for (x, place) in places.iter().enumerate() {
                let prior = guide.white_cerebellum[place.held()];
                if prior > 0.0 {
                    values.push(v[x + w * (y + h * z)]);
                    if prior > 0.9 {
                        sure.push([x, y, z]);
                    }
                }
            }
        }
        (values, sure)
    };
    let slices: Vec<_> =
        crate::segmentation::parallel(threads, || (0..d).into_par_iter().map(slice).collect());
    let (mut n, mut sum, mut squares) = (0u32, 0f32, 0f32);
    for &v in slices.iter().flat_map(|s| &s.0) {
        let v = f32::from(v);
        n += 1;
        sum += v;
        squares += v * v;
    }
    let mean = sum / n as f32;
    let deviation = (squares / n as f32 - mean * mean).sqrt();
    let apart = |a: [usize; 3], b: [usize; 3]| {
        let d = [0, 1, 2].map(|k| a[k] as f64 - b[k] as f64);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let mut found: Vec<[usize; 3]> = Vec::new();
    for &at in slices.iter().flat_map(|s| &s.1) {
        if found.len() == 2 {
            break;
        }
        let v = f32::from(v[at[0] + w * (at[1] + h * at[2])]);
        let near = (v - mean).abs() < deviation / 2.0;
        if near && found.iter().all(|&s| apart(at, s) > 10.0) {
            found.push(at);
        }
    }
    let cerebellum = found.len();
    p.put_out(format!("\n        {cerebellum} found in the cerebellum ").as_bytes());
    let values = white.min..=white.max;
    let mut places = vec![Place::default(); w];
    'volume: for (k, row) in v.chunks(w).enumerate() {
        let mut known = false;
        for (x, _) in row
            .iter()
            .enumerate()
            .filter(|(_, v)| values.contains(&i32::from(**v)))
        {
            let at = [x, k % h, k / h];
            if found.iter().any(|&s| apart(at, s) <= 40.0) {
                continue;
            }
            if !known {
                guide.row(at[1], at[2], &mut places);
                known = true;
            }
            if guide.brain[places[x].held()] > 0.995 {
                found.push(at);
                if found.len() == 20 {
                    break 'volume;
                }
            }
        }
    }
    let others = found.len() - cerebellum;
    p.put_out(format!("\n        {others} found in the rest of the brain ").as_bytes());
    found
}

impl Watershed {
    /// §3.5: the basins, from the brightest voxel down.
    fn flood(&mut self, v: &[u8], size: Size, o: &Options) {
        let [w, h, _] = size;
        let counts = histogram(v, size);
        let brightest = usize::from(self.brightest);
        let mut start = vec![0usize; brightest + 1];
        let mut sum = 0;
        for k in (1..brightest).rev() {
            start[k] = sum;
            sum += counts[k] as usize;
        }
        let mut order = vec![0u32; sum];
        for (_, range) in inner(size) {
            for (k, &v) in range.clone().zip(&v[range]) {
                let v = usize::from(v);
                if v > 0 && v < brightest {
                    order[start[v]] = k as u32;
                    start[v] += 1;
                }
            }
        }
        let limit = u32::from(o.height) * u32::from(self.brightest);
        let steps: [isize; 6] = steps(w, h);
        // (the voxels of one value lie all over the volume: a few of them are looked at together first, so that the memory
        // brings what they need at once)
        const TOGETHER: usize = 64;
        let mut looked = 0u32;
        let ahead = |of: &[u32], place: usize| {
            order[place..].iter().take(TOGETHER).fold(0u32, |any, &k| {
                let near = |s: isize| of[(k as usize).wrapping_add_signed(s)];
                any ^ near(steps[0]) ^ near(steps[1]) ^ near(steps[2]) ^ near(steps[3]) ^ near(1)
            })
        };
        for (place, &k) in order.iter().enumerate() {
            if place % TOGETHER == 0 {
                looked ^= ahead(&self.of, place);
            }
            let k = k as usize;
            let value = v[k];
            let mut near = [NONE; 6];
            let mut n = 0;
            let mut best = NONE;
            for s in steps {
                let b = self.of[k.wrapping_add_signed(s)];
                if b == NONE {
                    continue;
                }
                let b = if b == MAIN { MAIN } else { self.top(b) };
                if near[..n].contains(&b) {
                    continue;
                }
                near[n] = b;
                n += 1;
                if best == NONE || self.basins[b as usize].depth > self.basins[best as usize].depth
                {
                    best = b;
                }
            }
            if best == NONE {
                let own = self.basins.len() as u32;
                self.basins.push(Basin {
                    up: own,
                    depth: value,
                    size: 1,
                    own: k as u32,
                });
                self.of[k] = own;
            } else {
                for &b in &near[..n] {
                    if b == best {
                        continue;
                    }
                    let Basin { depth, size, .. } = self.basins[b as usize];
                    if 100 * u32::from(depth - value) < limit {
                        self.basins[b as usize].up = best;
                        self.basins[best as usize].size += size;
                    }
                }
                self.of[k] = best;
                self.basins[best as usize].size += 1;
                if best == MAIN && i32::from(value) <= self.white.min {
                    self.flooded[usize::from(value)] += 1;
                }
            }
        }
        std::hint::black_box(looked);
    }

    /// §3.6.
    #[allow(clippy::too_many_arguments)]
    fn after(
        &mut self,
        p: &mut Process,
        o: &Options,
        v: &[u8],
        size: Size,
        guide: Option<&Guide>,
        head: &Head,
        told: u64,
        threads: usize,
    ) -> Result<(), Stop> {
        if told < head.size / 5 {
            self.complement(p, size, head)?;
        }
        if let (Some(guide), Some(prior)) = (guide, o.basin_prior.filter(|&b| b != 0.0)) {
            p.put_out(b"Basin Prior\n");
            let tops = self.tops();
            let mut priors = vec![0f64; self.basins.len()];
            let mut places = vec![Place::default(); size[0]];
            for (row, range) in inner(size) {
                let of = &self.of[range];
                if of.iter().all(|&b| b <= MAIN) {
                    continue;
                }
                guide.row(row % size[1], row / size[1], &mut places);
                for (&b, place) in of.iter().zip(&places[2..]) {
                    let top = tops[b as usize];
                    if top > MAIN
                        && let Some(k) = place.strict()
                    {
                        priors[top as usize] += f64::from(guide.brain[k]);
                    }
                }
            }
            let mut merged = 0;
            for k in MAIN + 1..self.basins.len() as u32 {
                let b = self.basins[k as usize];
                if b.up == k && priors[k as usize] / f64::from(b.size) > f64::from(prior) {
                    self.join(k, MAIN);
                    merged += 1;
                }
            }
            p.put_out(format!(" {merged} basins merged thanks to atlas ").as_bytes());
        }
        if !o.analysis {
            return Ok(());
        }
        alike::merge(p, self, o.share, v, size, threads);
        Ok(())
    }

    pub(super) fn join(&mut self, k: u32, to: u32) {
        let b = self.basins[k as usize];
        self.basins[k as usize].up = to;
        self.basins[to as usize].size += b.size;
    }

    /// A main basin far too small: the largest of those met above the centre joins it.
    fn complement(&mut self, p: &mut Process, size: Size, head: &Head) -> Result<(), Stop> {
        p.put_out(b"\n      Main basin size probably too small...looking for complement...");
        let reproduce = p.mode().reproduce();
        let [x, y, z] = head.centre;
        let reach = f64::from((head.radius / 5.0) as i32);
        let beside = |v: f64| (v - reach) as i32..(v + reach) as i32;
        let above = (y - 2.0 * reach) as i32..y as i32;
        let mut met: Option<u32> = None;
        let (mut passed, mut beyond) = (false, false);
        for x in beside(x) {
            for y in above.clone() {
                for z in beside(z) {
                    let at = [x, y, z];
                    if at.iter().zip(size).any(|(&v, s)| v < 0 || v >= s as i32) {
                        beyond = true;
                        continue;
                    }
                    let k = x as usize + size[0] * (y as usize + size[1] * z as usize);
                    if self.of[k] == NONE {
                        continue;
                    }
                    let b = self.top(self.of[k]);
                    let Basin {
                        own, depth, size, ..
                    } = self.basins[b as usize];
                    if b == MAIN {
                        continue;
                    }
                    if own as usize == k {
                        passed = true;
                        if reproduce {
                            if depth <= 2 {
                                p.note(&FS_1657, "FreeSurfer's crash");
                                return Err(CRASHED);
                            }
                            continue;
                        }
                    }
                    let n = u64::from(size);
                    let largest = met.map_or(0, |m| u64::from(self.basins[m as usize].size));
                    if n < 2 * head.size && n > largest {
                        met = Some(b);
                    }
                }
            }
        }
        if passed {
            let what = if reproduce {
                "the basins' own voxels passed over"
            } else {
                "every voxel looked at"
            };
            p.note(&FS_1657, what);
        }
        if beyond {
            p.note(&FS_1658, "the voxels outside the volume passed over");
        }
        if let Some(b) = met {
            self.join(b, MAIN);
            let n = self.basins[MAIN as usize].size;
            p.put_out(format!("OK\n      Corrected main basin size = {n}\n").as_bytes());
        } else {
            p.put_out(b"Could not find a correcting basin\n");
        }
        Ok(())
    }
}

fn steps(w: usize, h: usize) -> [isize; 6] {
    let (y, z) = (w as isize, (w * h) as isize);
    // (of neighbours equally deep the first here counts)
    [-z, z, -y, y, -1, 1]
}
