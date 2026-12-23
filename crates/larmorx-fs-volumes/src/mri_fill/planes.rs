// SPDX-License-Identifier: Apache-2.0
//! The cutting planes through the corpus callosum and the pons (`specs/mri_fill.md` §3).

use std::io::Write;

use larmorx_core::defects::{FS_1293, FS_1295, FS_1300};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::volume::Region;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::resample::orientation;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::{CRASHED, ON};
use crate::text::doubles;

/// The structure that a plane cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    Callosum,
    Pons,
}

/// What a plane's section of a structure looks like: its area (mm²) and its height over its width.
struct Looks {
    area: [f64; 2],
    aspect: [f64; 2],
}

impl Which {
    fn looks(self) -> Looks {
        match self {
            Which::Callosum => Looks {
                area: [350.0, 1400.0],
                aspect: [0.1, 0.75],
            },
            Which::Pons => Looks {
                area: [350.0, 790.0],
                aspect: [0.6, 1.2],
            },
        }
    }

    /// A voxel's slice in the volume's planes and its place in it.
    fn in_plane(self, [x, y, z]: [i32; 3]) -> (i32, [i32; 2]) {
        match self {
            Which::Callosum => (x, [z, y]),
            Which::Pons => (y, [x, z]),
        }
    }

    /// The coordinate (left to right, or foot to head) that the planes beside a plane differ in.
    fn axis(self) -> usize {
        match self {
            Which::Callosum => 0,
            Which::Pons => 2,
        }
    }

    fn orientation(self) -> i32 {
        match self {
            Which::Callosum => orientation::SAGITTAL,
            Which::Pons => orientation::HORIZONTAL,
        }
    }
}

/// A plane found: a volume with 200 where it cuts, and the voxel it goes through.
pub(super) struct Cut {
    pub volume: Mri,
    pub at: [i32; 3],
}

/// The numbers that a voxel's size makes of the millimetres.
struct Scale {
    /// The smallest and largest areas, voxels.
    area: [i32; 2],
    slices: i32,
    half: i32,
    step: i32,
    farthest: i32,
    /// An area no plane has.
    beyond: i32,
}

/// A plane, the structure's section in it and what it looks like.
struct Section {
    plane: Mri,
    blob: Mri,
    area: i32,
    region: Region,
    aspect: f64,
}

fn own(p: &mut Process, made: VolOut) -> Result<Mri, Stop> {
    match made {
        VolOut::New(m) => Ok(m),
        _ => Err(super::alone::no_volume(p, "a cutting plane")),
    }
}

/// The smallest voxel size.
pub(super) fn smallest_size(m: &Mri) -> f64 {
    let g = &m.geom;
    f64::from(g.xsize.min(g.ysize).min(g.zsize))
}

/// A volume's byte, 0 outside it.
pub(super) fn byte(m: &Mri, at: [i32; 3]) -> u8 {
    let e = [m.geom.width, m.geom.height, m.geom.depth];
    if m.kind != types::UCHAR || (0..3).any(|k| at[k] < 0 || at[k] >= e[k]) {
        return 0;
    }
    let [x, y, z] = at.map(|v| v as usize);
    let place = (z * e[1] as usize + y) * e[0] as usize + x;
    m.voxels
        .as_deref()
        .and_then(|v| v.get(place))
        .copied()
        .unwrap_or(0)
}

/// `nint` of a point.
pub(super) fn nearest(p: &mut Process, at: [f64; 3]) -> [i32; 3] {
    at.map(|v| p.nint(v))
}

struct Search<'a> {
    volume: &'a mut Mri,
    which: Which,
    scale: Scale,
}

impl Search<'_> {
    /// The section of the plane `slice` around a point of it.
    fn section(&mut self, p: &mut Process, slice: i32, [x, y]: [i32; 2]) -> Result<Section, Stop> {
        let made = p.mri_extract_plane(self.volume, Dst::New, self.which.orientation(), slice)?;
        let mut plane = own(p, made)?;
        let mut area = 0;
        let made = p.mri_fill_fg(&mut plane, Dst::New, [x, y, 0], ON, 127, &mut area)?;
        let blob = own(p, made)?;
        let mut region = Region::default();
        p.mri_bounding_box(&blob, 1, &mut region)?;
        let aspect = f64::from(region.dy) / f64::from(region.dx);
        Ok(Section {
            plane,
            blob,
            area,
            region,
            aspect,
        })
    }

    /// Whether the section can be the structure's.
    fn fits(&self, s: &Section) -> bool {
        let (r, width) = (&s.region, s.plane.geom.width);
        let inside = r.x > 0 && r.y > 0 && r.x + r.dx < width - 1 && r.y + r.dy < width - 1;
        self.right_size(s) && inside
    }

    fn right_size(&self, s: &Section) -> bool {
        let ([least, most], [low, high]) = (self.scale.area, self.which.looks().aspect);
        (least..=most).contains(&s.area) && s.aspect >= low && s.aspect <= high
    }

    fn tell(&self, p: &mut Process, s: &Section) {
        let ([least, most], [low, high]) = (self.scale.area, self.which.looks().aspect);
        let head = format!("area[0] = {} (min = {least}, max = {most}), ", s.area);
        let line = format!("{head}aspect = %.2f (min = %.2f, max = %.2f)\n");
        p.put_err(&doubles(&line, &[s.aspect, low, high]));
    }

    /// The voxel of a plane's slice and place.
    fn voxel(&self, slice: i32, [x, y]: [i32; 2]) -> [i32; 3] {
        match self.which {
            Which::Callosum => [slice, y, x],
            Which::Pons => [x, slice, y],
        }
    }
}

/// The section with each of its columns on from its first voxel to its box's end, or the plane's.
fn cut_of(s: &Section, which: Which) -> Mri {
    let mut cut = s.blob.clone();
    let (w, h) = (cut.geom.width, cut.geom.height);
    let r = &s.region;
    let end = match which {
        Which::Callosum => w,
        Which::Pons => r.y + r.dy,
    };
    let Some(v) = cut.voxels.as_deref_mut() else {
        return cut;
    };
    for x in r.x.max(0)..(r.x + r.dx).min(w) {
        let mut on = false;
        // (a plane's columns end with it: FS-1300)
        for y in r.y.max(0)..end.min(h) {
            let v = &mut v[(y * w + x) as usize];
            on |= *v != 0;
            if on {
                *v = 1;
            }
        }
    }
    cut
}

/// `find_slice_center`: the voxel nearest to all the plane's, then one beside it whose neighbours are
/// all on.
fn centre(plane: &Mri) -> [i32; 2] {
    let (w, h) = (plane.geom.width, plane.geom.height);
    let at = |x: i32, y: i32| i32::from(byte(plane, [x, y, 0]));
    let on: Vec<[i32; 2]> = (0..h)
        .flat_map(|y| (0..w).map(move |x| [x, y]))
        .filter(|&[x, y]| at(x, y) >= ON)
        .collect();
    let far = |&[x, y]: &[i32; 2]| {
        on.iter().fold(0i32, |sum, &[a, b]| {
            let (dx, dy) = (a - x, b - y);
            sum.wrapping_add(dx * dx + dy * dy)
        })
    };
    let mut best = ([0, 0], i32::MAX);
    for v in &on {
        let d = far(v);
        if d < best.1 {
            best = (*v, d);
        }
    }
    let ([x0, y0], _) = best;
    let mut found = [x0, y0];
    'near: for y in y0 - 1..=y0 + 1 {
        for x in x0 - 1..=x0 + 1 {
            if at(x, y) < ON {
                continue;
            }
            found = [x, y];
            let around = (-1..=1).flat_map(|b| (-1..=1).map(move |a| [a, b]));
            if around.clone().all(|[a, b]| at(x + a, y + b) != 0) {
                break 'near;
            }
        }
    }
    found
}

fn scale_of(p: &mut Process, m: &Mri, which: Which) -> Result<Scale, Stop> {
    let v = smallest_size(m);
    let looks = which.looks();
    let slices = (15.0 / v).ceil();
    if !(v >= 0.5 && v < 15.0) {
        p.note(&FS_1293, "an error");
        let text = doubles(
            "mri_fill: voxels of %g mm: a cutting plane is searched with voxels from 0.5 to 15 mm\n",
            &[v],
        );
        p.put_err(&text);
        return Err(Stop::Exit(1));
    }
    Ok(Scale {
        area: [
            ((looks.area[0] / (v * v)).floor() as i32).max(1),
            (looks.area[1] / (v * v)).ceil() as i32,
        ],
        slices: slices as i32,
        half: (slices as i32 - 1) / 2,
        step: (3.0 / v).ceil() as i32,
        farthest: (50.0 / v).ceil() as i32,
        beyond: (10000.0 / (v * v)).floor() as i32,
    })
}

/// `find_cutting_plane` (§3.1): the plane through a point of the volume's coordinates, or near it
/// unless the point was given (`seeded`).
pub(super) fn find(
    p: &mut Process,
    volume: &mut Mri,
    mut world: [f64; 3],
    which: Which,
    seeded: bool,
    statistics: bool,
) -> Result<Option<Cut>, Stop> {
    let [x, y, z] = world;
    let place = p.world_to_voxel(&mut volume.geom, x, y, z)?;
    let given = nearest(p, place);
    let mut voxel = given;
    if !super::inside(volume, voxel) {
        p.note(&FS_1300, "a seed outside the volume reads as 0");
    }
    if i32::from(byte(volume, voxel)) < ON {
        p.put_out(b"find_cutting_plane:seed point not in structure! Searching neighborhood...\n");
        // (the nearest to the rounded voxel)
        let [x, y, z] = given.map(f64::from);
        let from = (x, y, z);
        p.mri_find_nearest_nonzero_location(volume, 9, from, Some(&mut voxel))?;
    }
    let mut file = match statistics {
        true => Some(statistics_file(p, which)?),
        false => None,
    };
    let scale = scale_of(p, volume, which)?;
    let mut s = Search {
        volume,
        which,
        scale,
    };
    let [least, most] = s.scale.area;
    p.put_err(format!("Looking for area (min, max) = ({least}, {most})\n").as_bytes());
    let (slice, point) = which.in_plane(voxel);
    let first = s.section(p, slice, point)?;
    let fits = s.fits(&first);
    s.tell(p, &first);
    let need: &[u8] = if fits {
        b"no need to search\n"
    } else {
        b"need search nearby\n"
    };
    p.put_err(need);
    if seeded {
        // (the plane is cut where the nearest voxel lies, and put where the seed was)
        let [x, y, z] = given;
        let line = format!("using seed ({x}, {y}, {z}), TAL = (%2.1f, %2.1f, %2.1f)\n");
        p.put_err(&doubles(&line, &world));
        let cut = cut_of(&first, which);
        return Ok(Some(volume_of(p, &s, &cut, given)?));
    }
    let middle = if fits {
        Some((slice, centre(&first.blob)))
    } else {
        near(p, &mut s, voxel)?
    };
    let Some((slice, at)) = middle else {
        return Ok(None);
    };
    voxel = s.voxel(slice, at);
    let [x, y, z] = voxel.map(f64::from);
    world = p.voxel_to_world(&mut s.volume.geom, x, y, z)?;
    best(p, &mut s, world, point, file.as_mut())
}

/// §3.1.5: the plane's slice and its middle, searched around a voxel, ever farther.
fn near(
    p: &mut Process,
    s: &mut Search<'_>,
    voxel: [i32; 3],
) -> Result<Option<(i32, [i32; 2])>, Stop> {
    let g = &s.volume.geom;
    let ends = [g.width, g.height, g.depth];
    let mut offset = s.scale.step;
    while offset < s.scale.farthest {
        let line = format!("using +/- offset search region where offset is {offset}.....\n");
        p.put_err(line.as_bytes());
        for k in 0..27 {
            let step = [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1];
            let at = [0, 1, 2].map(|a| (voxel[a] + offset * step[a]).clamp(0, ends[a] - 1));
            let (slice, point) = s.which.in_plane(at);
            let section = s.section(p, slice, point)?;
            if s.fits(&section) {
                s.tell(p, &section);
                return Ok(Some((slice, centre(&section.blob))));
            }
        }
        offset += s.scale.step;
    }
    Ok(None)
}

/// §3.1.6: of the planes around a point the one that cuts best.
fn best(
    p: &mut Process,
    s: &mut Search<'_>,
    world: [f64; 3],
    point: [i32; 2],
    statistics: Option<&mut std::fs::File>,
) -> Result<Option<Cut>, Stop> {
    let axis = s.which.axis();
    let mut sections = Vec::new();
    for k in 0..s.scale.slices {
        let mut at = world;
        at[axis] += f64::from(k - s.scale.half);
        let place = p.world_to_voxel(&mut s.volume.geom, at[0], at[1], at[2])?;
        let place = nearest(p, place);
        let (slice, _) = s.which.in_plane(place);
        sections.push((place, s.section(p, slice, point)?));
    }
    let [least, most] = s.scale.area;
    let mut found = None;
    let mut smallest;
    // (the first and the last slice are looked at by neither)
    let inner = sections
        .iter()
        .enumerate()
        .skip(1)
        .take(sections.len().saturating_sub(2));
    if s.which == Which::Pons {
        smallest = s.scale.beyond;
        for (k, (_, section)) in inner {
            let a = section.area;
            let line = format!("area[{k}]={a}, min_area0 = {smallest}, max_area = {most}\n");
            p.put_err(line.as_bytes());
            if (least..=most).contains(&a) && a < smallest {
                (smallest, found) = (a, Some(k));
            }
        }
    } else {
        let g = &sections[0].1.plane.geom;
        smallest = g.width.wrapping_mul(g.height);
        for (k, (_, section)) in inner {
            if !s.right_size(section) {
                continue;
            }
            let all = p.mri_total_voxels_on(&section.plane, ON)?;
            let line =
                format!("slice={k}, slice_area=%.1f, min_area0 = {smallest}, max_area = {most}\n");
            p.put_err(&doubles(&line, &[f64::from(all)]));
            if all < smallest {
                (smallest, found) = (all, Some(k));
            }
        }
    }
    let shown = found.map_or(-1, |k| k as i32);
    p.put_err(format!("min_slice = {shown}, min_area = {smallest}\n").as_bytes());
    let Some(k) = found else {
        return Ok(None);
    };
    let (place, section) = &sections[k];
    if let Some(file) = statistics {
        let line = format!("area {}, aspect %2.2f\n", section.area);
        drop(file.write_all(&doubles(&line, &[section.aspect])));
    }
    let cut = cut_of(section, s.which);
    Ok(Some(volume_of(p, s, &cut, *place)?))
}

/// `-D`: the file of the working folder that a plane's numbers are added to.
fn statistics_file(p: &mut Process, which: Which) -> Result<std::fs::File, Stop> {
    let name: &[u8] = match which {
        Which::Callosum => b"cc.log",
        Which::Pons => b"pons.log",
    };
    let mut open = std::fs::OpenOptions::new();
    let Ok(file) = open.append(true).create(true).open(path_of(name)) else {
        if p.mode().reproduce() {
            p.note(&FS_1295, "FreeSurfer's crash");
            return Err(CRASHED);
        }
        p.note(&FS_1295, "an error");
        p.put_err(&[b"mri_fill: could not open ", name, b"\n"].concat());
        return Err(Stop::Exit(1));
    };
    Ok(file)
}

/// §3.1.7: a volume of the plane, 200 where it cuts.
fn volume_of(p: &mut Process, s: &Search<'_>, cut: &Mri, at: [i32; 3]) -> Result<Cut, Stop> {
    let mut volume = p.mri_clone_new(s.volume)?;
    let (slice, _) = s.which.in_plane(at);
    p.mri_fill_plane(cut, &mut volume, s.which.orientation(), slice, 200)?;
    Ok(Cut { volume, at })
}

/// §3.2.4: a point of the corpus callosum, searched in the volume of the Talairach space.
pub(super) fn callosum_seed(p: &mut Process, volume: &mut Mri) -> Result<Option<[f64; 3]>, Stop> {
    let v = smallest_size(volume);
    let mut region = Region::default();
    p.mri_bounding_box(volume, ON, &mut region)?;
    let middle = region.x + region.dx / 2;
    let origin = p.world_to_voxel(&mut volume.geom, 0.0, 0.0, 0.0)?;
    let z = p.nint(origin[2]);
    let reach = (17.0 / v).ceil() as i32;
    let [thinnest, thickest] = [3.0, 20.0].map(|mm: f64| (mm / v).ceil() as i32);
    let height = volume.geom.height;
    let mut best: Option<[i32; 3]> = None;
    let mut top = 0;
    for x in middle - reach..=middle + reach {
        let on = |y: i32| i32::from(byte(volume, [x, y, z]));
        let Some(y) = (0..height).find(|&y| on(y) >= ON) else {
            continue;
        };
        if y <= top {
            continue;
        }
        let run = (y..height).take_while(|&y| on(y) != 0).count() as i32;
        if run > thinnest && run < thickest {
            top = y;
            best = Some([x, y + run / 2, z]);
        }
    }
    let Some([x, y, z]) = best else {
        return Ok(None);
    };
    let mut world = p.voxel_to_world(&mut volume.geom, f64::from(x), f64::from(y), f64::from(z))?;
    // the sagittal slice around it with the smallest section
    let which = Which::Callosum;
    let scale = scale_of(p, volume, which)?;
    let half = ((7.0 / v).floor() as i32).max(1);
    let looks = which.looks();
    let least = (looks.area[0] / (v * v)).floor() as i32;
    let most = (looks.area[1] / (v * v)).ceil() as i32;
    let mut s = Search {
        volume,
        which,
        scale,
    };
    let (mut smallest, mut found) = (10000, None);
    let slices = s.scale.slices;
    for k in 1..slices - 1 {
        let at = world[0] + f64::from(k - half);
        let place = p.world_to_voxel(&mut s.volume.geom, at, world[1], world[2])?;
        let place = nearest(p, place);
        let section = s.section(p, place[0], [z, y])?;
        let r = &section.region;
        let (w, h) = (section.plane.geom.width, section.plane.geom.height);
        let touches = r.x <= 0 || r.y <= 0 || r.x + r.dx >= w - 1 || r.y + r.dy >= h - 1;
        let area = if touches { 0 } else { section.area };
        if area >= least && area <= most && area < smallest {
            (smallest, found) = (area, Some(at));
        }
    }
    match found {
        Some(x) => world[0] = x,
        None => p.error_printf(
            codes::BAD_PARM,
            b"mri_fill: could not find valid seed for the cc",
        ),
    }
    Ok(Some(world))
}
