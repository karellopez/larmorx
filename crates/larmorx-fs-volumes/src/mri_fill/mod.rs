// SPDX-License-Identifier: Apache-2.0
//! `mri_fill` (`specs/mri_fill.md`): the white matter cut into two hemispheres, each filled with a
//! value of its own.
//!
//! [`program`] reads the command line ([`options`], §1), makes the Talairach volume (§2) and follows
//! FreeSurfer's steps; [`planes`] holds the cutting planes (§3), [`sides`] the fill with a
//! segmentation (§4.2), [`flood`] the fill without one (§4.3), [`fills`] what
//! it starts from, [`alone`] the options that are
//! programs of their own.

mod alone;
mod fills;
mod flood;
pub(crate) mod moved;
mod options;
mod planes;
mod sides;
mod topology;
mod ventricles;

use std::time::Instant;

use larmorx_core::defects::{FS_53, FS_60, FS_1291, FS_1294, FS_1299};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::xform::TransformKind;
use larmorx_fs_core::mri::{Lta, Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::talairach::TalPoint;
use larmorx_fs_core::{Process, Stop};

use crate::bits::{Bits, share};
use crate::input::Reader;
use crate::regrid;
use crate::text::doubles;
use moved::Moved;
use options::{Options, PlaneSeed, Seed};
use planes::{Cut, Which, byte, nearest};

const PROGRAM: &str = "mri_fill";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);
/// The smallest value of white matter (`WM_MIN_VAL`).
const ON: i32 = 5;
/// The labels of the fill, which a volume can hold already.
const LABELS: [u8; 5] = [200, 210, 220, 230, 240];
/// The Talairach volume: at least so bright is white matter, which gets this value.
const THRESHOLD: f32 = 54.0;
const WHITE: f32 = 110.0;
/// How far from a plane's seed a bright voxel is searched, each way.
const NEAREST: i32 = 4;
/// The brainstem.
const BRAINSTEM: i32 = 16;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let command: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&command, PROGRAM.as_bytes());
    let (versions, argv) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let args = argv.get(1..).unwrap_or_default();
    if versions > 0 && args.is_empty() {
        return Ok(0);
    }
    p.diag_init();
    let start = Instant::now();
    let (o, names) = options::parse(p, args)?;
    let [input, output, ..] = names else {
        p.put_out(HELP);
        return Ok(0);
    };
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut job = Job {
        o,
        reader: Reader::default(),
        threads,
        space: None,
    };
    p.put_out(&[b"reading input volume... ", &input[..]].concat());
    let read = job.reader.read_named(p, input)?;
    let Some(mut m) = read else {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"could not read ", &input[..]].concat(),
        ));
    };
    m.cmdlines.push(command);
    if m.nframes > 1 {
        p.note(&FS_53, "a volume of several frames: the first one");
        if p.mode().reproduce() {
            return Err(CRASHED);
        }
    }
    if m.kind != types::UCHAR {
        match p.mri_change_type(&m, types::UCHAR, 0.0, 0.999, 1)? {
            Some(bytes) => m = bytes,
            None => return Err(alone::no_volume(p, "the input as bytes")),
        }
    }
    job.run(p, m, output, start)
}

/// `error_exit` with the program's name before the message.
fn failed(p: &mut Process, code: i32, what: &[u8]) -> Stop {
    let text = [PROGRAM.as_bytes(), b": ", what].concat();
    match p.error_exit(code, &text) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(code & 0xff),
    }
}

fn extents(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

fn inside(m: &Mri, at: [i32; 3]) -> bool {
    let e = extents(m);
    (0..3).all(|k| (0..e[k]).contains(&at[k]))
}

/// The Talairach space: a volume of its grid, and the transform to it.
struct Space {
    volume: Mri,
    lta: Lta,
    /// How to find its voxels one by one, while the volume does not hold them all.
    moved: Option<Moved>,
}

struct Job {
    o: Options,
    reader: Reader,
    threads: usize,
    space: Option<Space>,
}

impl Job {
    fn run(
        &mut self,
        p: &mut Process,
        mut m: Mri,
        output: &[u8],
        start: Instant,
    ) -> Result<i32, Stop> {
        // (one is searched; only `-fillonly` starts from it)
        let find = self.o.find.iter().position(|&f| f);
        let found = match find {
            Some(side) => Some((side, fills::seed_with_all_neighbours(p, &m, side)?)),
            None => None,
        };
        if self.o.fill_only {
            if let Some((side, at)) = found {
                self.o.seeds[side] = Seed::Voxel(at);
            }
            return alone::fill_only(p, &self.o, &m, output);
        }
        // §2.3: the labels of a fill wait aside
        let voxels = m.voxels.as_deref_mut().unwrap_or_default();
        let count = m.vox_per_vol as usize;
        let saved: Vec<(usize, u8)> = voxels[..count]
            .iter_mut()
            .enumerate()
            .filter(|(_, v)| LABELS.contains(v))
            .map(|(k, v)| (k, std::mem::take(v)))
            .collect();
        p.put_err(b"done.\nsearching for cutting planes...");
        self.make_space(p, &m)?;
        let quick = self.o.segmentation.is_some() && self.o.callosum == PlaneSeed::default();
        if quick {
            self.ready_space(p, &mut m)?;
        } else {
            self.fill_space(p, &mut m)?;
        }
        let mut seg = match self.o.segmentation.clone() {
            Some(name) => Some(self.segmentation(p, name.as_deref().unwrap_or(b"(null)"))?),
            None => None,
        };
        let callosum = self.callosum(p, &mut m, seg.as_mut())?;
        let mut plane = None;
        let cuts = match quick {
            true => self.cuts(p, &callosum.volume, &m, &saved)?,
            false => {
                let made = self.back(p, &callosum.volume, &m)?;
                let v = made.voxels.as_deref().unwrap_or_default();
                let cuts = saved.iter().map(|&(k, _)| v[k] != 0).collect();
                plane = Some(made);
                cuts
            }
        };
        let at = callosum.at.map(f64::from);
        let world = self.world_of(p, at)?;
        p.put_out(&doubles(
            "talairach cc position changed to (%.2f, %.2f, %.2f)\n",
            &world,
        ));
        self.log(["CC:  ", "CC"], callosum.at, world);
        let mut saved: Vec<(usize, u8)> = saved
            .into_iter()
            .zip(cuts)
            .filter_map(|(v, cut)| (!cut).then_some(v))
            .collect();
        if seg.is_some() {
            p.put_out(b"Erasing brainstem...");
        } else if let Some(callosum_plane) = plane {
            let pons = self.pons(p, &m, &callosum_plane, world, callosum.at)?;
            saved.retain(|&(k, _)| pons.voxels.as_deref().is_none_or(|v| v[k] == 0));
            self.cut(&mut m, &[callosum_plane, pons]);
        }
        if let Some(seg) = &mut seg {
            sides::erase(p, &mut m, seg, BRAINSTEM, self.threads)?;
            p.put_out(b"done.\n");
        }
        self.o.log = None;
        self.o.places = None;
        if self.o.plane_value != 0 {
            p.put_err(b"writing out image with cutting planes to 'planes.mgz'.\n");
            let status = p.mri_write(&mut m, b"planes.mgz", -1)?;
            p.put_err(b"done.\n");
            return Ok(written(p, status));
        }
        let voxels = m.voxels.as_deref_mut().unwrap_or_default();
        saved.into_iter().for_each(|(k, v)| voxels[k] = v);
        p.put_err(b"done.\n");
        let seeds = self.seeds(p, &m, world)?;
        let mut filled = match &mut seg {
            Some(seg) => sides::fill(p, &self.o, &mut m, seg, self.threads)?,
            None => flood::both(p, &self.o, &mut m, seeds)?,
        };
        drop(seg);
        self.after(p, &mut filled, seeds, world)?;
        if let Some(table) = self.o.table.take() {
            p.put_out(b"Embedding colortable\n");
            filled.ct = Some(table);
        }
        p.put_out(&[b"mri_fill done, writing output to ", output, b"...\n"].concat());
        let status = p.mri_write(&mut filled, output, -1)?;
        let minutes = start.elapsed().as_secs_f64() / 60.0;
        p.put_err(&doubles("filling took %2.1f minutes\n", &[minutes]));
        if self.o.only == [false; 2] {
            self.check(p, &filled, world[0])?;
        }
        Ok(written(p, status))
    }

    /// §2.5: the grid of the Talairach space and the transform to it.
    fn make_space(&mut self, p: &mut Process, m: &Mri) -> Result<(), Stop> {
        let mut volume = crate::voxels::like(p, m, types::UCHAR, 1)?;
        volume.cmdlines.clear();
        let lta = match self.o.transform.take() {
            Some(mut lta) => {
                let valid = lta
                    .xforms
                    .first()
                    .is_some_and(|t| t.src.valid == 1 && t.dst.valid == 1);
                if lta.kind == lta_type::LINEAR_RAS_TO_RAS {
                    // (as it is)
                } else if valid {
                    p.lta_change_type(&mut lta, lta_type::LINEAR_RAS_TO_RAS)?;
                } else {
                    p.lta_voxel_transform_to_coronal_ras_transform(&mut lta)?;
                }
                p.modify_talairach_cras(&mut volume, Some(&lta))?;
                lta
            }
            None => {
                let mut lta = p.lta_alloc(1, None)?;
                lta.kind = lta_type::LINEAR_RAS_TO_RAS;
                let own = m.transform.as_ref();
                if let Some(t) = own.filter(|t| matches!(t.kind, TransformKind::Linear)) {
                    // (the input's own, as a volume names one)
                    let to = &mut lta.xforms[0];
                    if let Some(l) = &mut to.m_l {
                        let cells = t.effective().iter().zip(0..);
                        cells.for_each(|(v, k)| l.set(k / 4 + 1, k % 4 + 1, *v as f32));
                    }
                    let mut own = m.geom.clone();
                    own.valid = 1;
                    (to.src, to.dst) = (own.clone(), own);
                    tell_matrix(p, "talairach transform\n", to.m_l.as_ref());
                    if p.env.is_set("NO_AVERAGE305") {
                        p.put_err(b"INFO: tal dst c_(r,a,s) not modified\n");
                    } else {
                        p.put_err(
                            b"INFO: Modifying talairach volume c_(r,a,s) based on average_305\n",
                        );
                        to.dst.c = [-0.095, -16.51, 9.75];
                    }
                    p.modify_talairach_cras(&mut volume, Some(&lta))?;
                    self.space = Some(Space {
                        volume,
                        lta,
                        moved: None,
                    });
                    return Ok(());
                }
                p.put_out(
                    b"INFO: volume does not have linear_transform set nor lta is given by option.-xform.\n\
                      INFO: use identity matrix as the talairach transform.\n\
                      INFO: use src volume parameters for the talairach volume.\n",
                );
                let mut own = m.geom.clone();
                own.valid = 1;
                lta.xforms[0].src = own.clone();
                lta.xforms[0].dst = own;
                p.reinit_cache(&mut volume.geom)?;
                lta
            }
        };
        self.space = Some(Space {
            volume,
            lta,
            moved: None,
        });
        Ok(())
    }

    fn space(&mut self) -> &mut Space {
        self.space.as_mut().expect("the Talairach space")
    }

    /// §2.6: the volume in the Talairach space, 110 where it is white matter.
    fn fill_space(&mut self, p: &mut Process, m: &mut Mri) -> Result<(), Stop> {
        let threads = self.threads;
        let s = self.space();
        s.moved = None;
        let to = p.mtal_voxel_from_voxel(m, Some(&s.lta))?;
        tell_matrix(p, "voxel to talairach voxel transform\n", to.as_ref());
        regrid::moved(
            p,
            m,
            &mut s.volume,
            to.as_ref(),
            sample_type::TRILINEAR,
            threads,
        )?;
        threshold(&mut s.volume, THRESHOLD as u8, WHITE as u8)
    }

    /// The same for a segmentation's steps, which ask for few of its voxels: they are made then.
    fn ready_space(&mut self, p: &mut Process, m: &mut Mri) -> Result<(), Stop> {
        let s = self.space();
        let to = p.mtal_voxel_from_voxel(m, Some(&s.lta))?;
        s.moved = Moved::new(p, m, to.as_ref())?;
        if s.moved.is_none() {
            return self.fill_space(p, m);
        }
        tell_matrix(p, "voxel to talairach voxel transform\n", to.as_ref());
        Ok(())
    }

    /// Makes voxels of the Talairach volume that it does not hold yet.
    fn make(
        &mut self,
        p: &mut Process,
        m: &Mri,
        voxels: impl Iterator<Item = [i32; 3]>,
    ) -> Result<(), Stop> {
        let s = self.space();
        let Some(moved) = &s.moved else {
            return Ok(());
        };
        let [w, h, _] = extents(&s.volume);
        let to = s.volume.voxels.as_deref_mut().ok_or(CRASHED)?;
        for at in voxels {
            let v = f32::from(moved.byte(p, m, at)?);
            let k = ((at[2] * h + at[1]) * w + at[0]) as usize;
            to[k] = if v < THRESHOLD { 0 } else { WHITE as u8 };
        }
        Ok(())
    }

    /// A volume of the Talairach space back in the input's: 1 where it cuts.
    fn back(&mut self, p: &mut Process, cut: &Mri, m: &Mri) -> Result<Mri, Stop> {
        let mut plane = m.clone();
        let mut cut = cut.clone();
        let to = p.mvoxel_from_tal_voxel(&plane, Some(&self.space().lta))?;
        tell_matrix(p, "talairach voxel to voxel transform\n", to.as_ref());
        regrid::moved(
            p,
            &mut cut,
            &mut plane,
            to.as_ref(),
            sample_type::TRILINEAR,
            self.threads,
        )?;
        threshold(&mut plane, 1, 1)?;
        Ok(plane)
    }

    /// Which of some voxels of the input a volume of the Talairach space cuts.
    fn cuts(
        &mut self,
        p: &mut Process,
        cut: &Mri,
        m: &Mri,
        voxels: &[(usize, u8)],
    ) -> Result<Vec<bool>, Stop> {
        let to = p.mvoxel_from_tal_voxel(m, Some(&self.space().lta))?;
        let Some(moved) = Moved::new(p, cut, to.as_ref())? else {
            let plane = self.back(p, cut, m)?;
            let at = |k: usize| plane.voxels.as_deref().is_some_and(|v| v[k] != 0);
            return Ok(voxels.iter().map(|&(k, _)| at(k)).collect());
        };
        tell_matrix(p, "talairach voxel to voxel transform\n", to.as_ref());
        let [w, h, _] = extents(m);
        let at = |k: usize| {
            let k = k as i32;
            [k % w, k / w % h, k / w / h]
        };
        voxels
            .iter()
            .map(|&(k, _)| Ok(moved.byte(p, cut, at(k))? >= 1))
            .collect()
    }

    /// A voxel of the Talairach volume in its coordinates.
    fn world_of(&mut self, p: &mut Process, [x, y, z]: [f64; 3]) -> Result<[f64; 3], Stop> {
        p.voxel_to_world(&mut self.space().volume.geom, x, y, z)
    }

    fn point(
        &mut self,
        p: &mut Process,
        kind: TalPoint,
        m: &Mri,
        [x, y, z]: [f64; 3],
    ) -> Result<[f64; 3], Stop> {
        let (_, at) = p.talairach_point(kind, m, (x, y, z), Some(&self.space().lta))?;
        Ok(at.unwrap_or_default())
    }

    /// A plane's place in the logs.
    fn log(&mut self, [named, short]: [&str; 2], [x, y, z]: [i32; 3], world: [f64; 3]) {
        if let Some(log) = &mut self.o.log {
            let line = format!("{named} {x}, {y}, {z} (TAL: %2.1f, %2.1f, %2.1f)\n");
            log.put(&doubles(&line, &world));
        }
        if let Some(log) = &mut self.o.places {
            let line = format!("{short}-CRS {x} {y} {z}\n{short}-TAL %5.1f %5.1f %5.1f\n");
            log.put(&doubles(&line, &world));
        }
    }

    /// §2.7: the segmentation, the callosum's labels given to the nearer side.
    fn segmentation(&mut self, p: &mut Process, name: &[u8]) -> Result<Mri, Stop> {
        p.put_out(&[b"reading segmented volume ", name, b"\n"].concat());
        let Some(mut seg) = self.reader.read_named(p, name)? else {
            let what = [b"could not read segmentation from ", name].concat();
            return Err(failed(p, codes::NO_FILE, &what));
        };
        if p.mri_label_in_volume(&seg, 253)? != 0 {
            p.put_out(b"removing CC from segmentation\n");
            sides::give_callosum(p, &mut seg, self.threads)?;
        }
        Ok(seg)
    }

    /// §3.2: the corpus callosum's plane.
    fn callosum(
        &mut self,
        p: &mut Process,
        m: &mut Mri,
        seg: Option<&mut Mri>,
    ) -> Result<Cut, Stop> {
        let given = self.o.callosum;
        let which = Which::Callosum;
        let stats = self.o.statistics;
        if let Some(world) = self.given_point(p, m, given, "cc")?
            && let Some(cut) = planes::find(p, &mut self.space().volume, world, which, true, stats)?
        {
            return Ok(cut);
        }
        if let Some(seg) = seg {
            return self.callosum_of(p, m, seg);
        }
        let volume = &mut self.space().volume;
        if let Some(world) = planes::callosum_seed(p, volume)?
            && let Some(cut) = planes::find(p, volume, world, which, false, stats)?
        {
            return Ok(cut);
        }
        match planes::find(p, volume, [0.0, 0.0, 27.0], which, false, stats)? {
            Some(cut) => Ok(cut),
            None => Err(failed(
                p,
                codes::BAD_PARM,
                b"could not find corpus callosum",
            )),
        }
    }

    /// The point that `-C` and `-CV` (or `-P` and `-PV`) give, checked.
    fn given_point(
        &mut self,
        p: &mut Process,
        m: &Mri,
        given: PlaneSeed,
        short: &str,
    ) -> Result<Option<[f64; 3]>, Stop> {
        let pons = short == "pons";
        let e = extents(m).map(f64::from);
        let by_voxel = |s: &mut Self, p: &mut Process| -> Result<Option<[f64; 3]>, Stop> {
            let Some(at) = given.voxel else {
                return Ok(None);
            };
            for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
                if !(at[k] >= 0.0 && at[k] < e[k]) {
                    let text =
                        format!("ERROR: {short}_vol_{axis} voxel coordinate out-of-bounds!\n");
                    p.error_exit(codes::BAD_PARM, text.as_bytes())?;
                }
            }
            let world = s.point(p, TalPoint::VoxelToTalairach, m, at)?;
            let line = if pons {
                "Using voxel pons seed point, calculated talairach pons position (%.2f, %.2f, %.2f)\n"
            } else {
                "Calculated talairach cc position (%.2f, %.2f, %.2f)\n"
            };
            p.put_out(&doubles(line, &world));
            Ok(Some(world))
        };
        if pons && let Some(world) = by_voxel(self, p)? {
            return Ok(Some(world));
        }
        if let Some(world) = given.talairach {
            if !pons {
                p.put_out(b"Using the seed to calculate the cutting plane\n");
            }
            p.put_out(b"Verify whether the seed point is inside the volume first\n");
            let at = self.point(p, TalPoint::TalairachToVoxel, m, world)?;
            if (0..3).any(|k| !(at[k] >= 0.0 && at[k] <= e[k] - 1.0)) {
                let numbers = [world, at].concat();
                let line =
                    "The seed point (%.2f, %.2f, %.2f) is mapped to a voxel (%.2f, %.2f. %.2f).\n";
                p.put_err(&doubles(line, &numbers));
                let option = if pons { "-PV" } else { "-CV" };
                let line = format!(
                    "Make sure that the seed point is given in talaraich position or use {option} option\n"
                );
                p.put_err(line.as_bytes());
                return Err(Stop::Exit(255));
            }
            return Ok(Some(world));
        }
        if pons {
            return Ok(None);
        }
        let found = by_voxel(self, p)?;
        if found.is_some() {
            p.put_out(b"Using the seed to calculate the cutting plane\n");
        }
        Ok(found)
    }

    /// §3.2.3: the plane where the segmentation's two white matters meet.
    fn callosum_of(&mut self, p: &mut Process, m: &Mri, seg: &mut Mri) -> Result<Cut, Stop> {
        if seg.transform.is_some() && m.transform.is_none() {
            // (as a wm.mgz written by other software: recon-all's own call)
            p.note(
                &FS_60,
                "the segmentation names a transform and the input none, where FreeSurfer's program crashes; the fill goes on",
            );
        }
        // (a midline voxel is white matter; the plane keeps the others between white matter too)
        let [between, middle] = self.between(p, seg)?;
        let e = between.size;
        let place = |k: usize| {
            let k = k as i32;
            [k % e[0], k / e[0] % e[1], k / e[0] / e[1]]
        };
        let mut list: Vec<[i32; 3]> = middle.places().map(place).collect();
        self.make(p, m, list.iter().copied())?;
        let volume = &self.space().volume;
        let on = |at: [i32; 3]| i32::from(byte(volume, at)) >= ON;
        // (the voxels of a window that count are bright too; its middle need not be)
        let mut bright = Bits::none(e);
        let ones = list.iter().filter(|at| on(**at));
        ones.for_each(|&at| bright.set(at));
        list.sort_unstable();
        let mut best: Option<([i32; 3], u32)> = None;
        for at in list {
            // (at the volume's sides its nearest voxels count again)
            let window = (-5..=5).flat_map(|b| (-5..=5).map(move |c| [0, b, c]));
            let n = window
                .map(|d| [0, 1, 2].map(|k| (at[k] + d[k]).clamp(0, e[k] - 1)))
                .filter(|&q| bright.has(q))
                .count() as u32;
            if n > best.map_or(0, |(_, most)| most) {
                best = Some((at, n));
            }
        }
        let Some((at, _)) = best else {
            let what = b"could not find any points where lh and rh wm  are nbrs";
            return Err(failed(p, codes::BAD_FILE, what));
        };
        let world = self.world_of(p, at.map(f64::from))?;
        let [x, y, z] = at;
        let line =
            format!("segmentation indicates cc at ({x},  {y},  {z}) --> (%2.1f, %2.1f, %2.1f)\n");
        p.put_out(&doubles(&line, &world));
        // (the plane through the seed is all that is looked at, or through a bright voxel near a dark one)
        let reach = match i32::from(byte(&self.space().volume, at)) < ON {
            true => NEAREST,
            false => 0,
        };
        let [first, last] = [(x - reach).max(0), (x + reach).min(e[0] - 1)];
        let slices = (0..(e[1] * e[2]).max(0))
            .flat_map(|k| (first..=last).map(move |x| [x, k % e[1], k / e[1]]));
        self.make(p, m, slices)?;
        let stats = self.o.statistics;
        let volume = &mut self.space().volume;
        // (a plane through a given point is always there)
        let cut = planes::find(p, volume, world, Which::Callosum, true, stats)?;
        let mut cut = cut.ok_or(CRASHED)?;
        if let Some(v) = cut.volume.voxels.as_deref_mut() {
            for z in 0..e[2] {
                for y in 0..e[1] {
                    if !between.has([x, y, z]) {
                        v[((z * e[1] + y) * e[0] + x) as usize] = 0;
                    }
                }
            }
        }
        Ok(cut)
    }

    /// The Talairach volume's voxels of white matter between two of white matter, one of another
    /// label, by the segmentation's nearest voxels.
    fn between(&mut self, p: &mut Process, seg: &mut Mri) -> Result<[Bits; 2], Stop> {
        let s = self.space();
        let e = extents(&s.volume);
        let to = p.mtal_voxel_from_voxel(seg, Some(&s.lta))?;
        let moved = Moved::new(p, seg, to.as_ref())?;
        let mut whole = None;
        if moved.is_some() {
            tell_matrix(p, "voxel to talairach voxel transform\n", to.as_ref());
        } else {
            let mut made = crate::voxels::like(p, &s.volume, seg.kind, 1)?;
            p.mri_to_talairach_ex_interp(
                seg,
                Dst::Given(&mut made),
                Some(&s.lta),
                sample_type::NEAREST,
            )?;
            whole = Some(made);
        }
        let source = whole.as_ref().unwrap_or(seg);
        if extents(source) != e {
            p.note(&FS_1291, "the segmentation's own voxels alone");
        }
        let (whites, within) = sides::whites(p, source, self.threads)?;
        let grid = extents(source);
        let [mut any, mut middle] = [Bits::none(e), Bits::none(e)];
        let words = any.words_of_row();
        let rows = e[1].max(1) as usize;
        let slices: Vec<_> = any
            .words_mut()
            .chunks_mut(words * rows)
            .zip(middle.words_mut().chunks_mut(words * rows))
            .enumerate()
            .collect();
        share(self.threads, slices, |(z, (to, middle))| {
            let mut row = vec![0u8; e[0].max(0) as usize];
            let lines = to.chunks_mut(words).zip(middle.chunks_mut(words));
            for (y, (to, middle)) in lines.enumerate() {
                let there = match &moved {
                    Some(m) => m.nearest_row(&whites, grid, within, [y as i32, z as i32], &mut row),
                    None => {
                        let at = (z * rows + y) * row.len();
                        let n = row.len();
                        row.copy_from_slice(&whites[at..at + n]);
                        true
                    }
                };
                if there {
                    between_whites(&row, to, middle);
                }
            }
        });
        Ok([any, middle])
    }

    /// The column of a point in the Talairach volume.
    fn column(&mut self, p: &mut Process, at: [f64; 3]) -> Result<i32, Stop> {
        let g = &mut self.space().volume.geom;
        let place = p.world_to_voxel(g, at[0], at[1], at[2])?;
        Ok(p.nint(place[0]))
    }

    /// §3.3: the pons' plane.
    fn pons(
        &mut self,
        p: &mut Process,
        m: &Mri,
        callosum: &Mri,
        cc: [f64; 3],
        cc_voxel: [i32; 3],
    ) -> Result<Mri, Stop> {
        let given = self.o.pons;
        let stats = self.o.statistics;
        let which = Which::Pons;
        let point = self.given_point(p, m, given, "pons")?;
        let mut masked = m.clone();
        // (where a search finds nothing the place before it stays: at first this one)
        const PONS: [f64; 3] = [-2.0, -15.0, -17.0];
        let mut world = point.unwrap_or(PONS);
        let mut column = 0;
        if point.is_none() {
            if self.o.mask_pons {
                p.put_err(b"masking possible pons locations using cc cutting plane\n");
                fills::keep_below(p, callosum, &mut masked)?;
            }
            self.fill_space(p, &mut masked)?;
            column = self.column(p, cc)?;
            let volume = &mut self.space().volume;
            world = fills::brainstem(p, volume, column, false)?.unwrap_or(world);
        }
        let seeded = point.is_some();
        let volume = &mut self.space().volume;
        let mut found = planes::find(p, volume, world, which, seeded, stats)?;
        if found.is_none() && !seeded {
            p.put_err(
                b"initial attempt at finding brainstem failed - initiating backup plan A....\n",
            );
            // (FreeSurfer makes the same Talairach volume again)
            let to = p.mtal_voxel_from_voxel(&masked, Some(&self.space().lta))?;
            tell_matrix(p, "voxel to talairach voxel transform\n", to.as_ref());
            p.note(&FS_1294, "searched in the input's space, as FreeSurfer");
            world = fills::brainstem(p, &mut masked, column, true)?.unwrap_or(world);
            found = planes::find(p, &mut self.space().volume, world, which, false, stats)?;
            if found.is_none() {
                world = PONS;
                // (the input as it was, without the mask)
                masked = m.clone();
                found = planes::find(p, &mut masked, world, which, false, stats)?;
            }
        }
        let _ = cc_voxel;
        let Some(cut) = found else {
            return Err(failed(p, codes::BAD_PARM, b"could not find pons"));
        };
        // (the point the search began from, beside the voxel of the plane found)
        self.log(["PONS:", "PONS"], cut.at, world);
        let mut plane = self.back(p, &cut.volume, m)?;
        p.mri_dilate(&mut plane, Dst::Src)?;
        Ok(plane)
    }

    /// §3.4: the planes taken out of the input.
    fn cut(&self, m: &mut Mri, planes: &[Mri]) {
        let value = self.o.plane_value as u8;
        let count = m.vox_per_vol as usize;
        let Some(voxels) = m.voxels.as_deref_mut() else {
            return;
        };
        for plane in planes.iter().filter_map(|c| c.voxels.as_deref()) {
            let pairs = voxels[..count].iter_mut().zip(plane);
            pairs
                .filter(|(_, c)| **c != 0)
                .for_each(|(v, _)| *v = value);
        }
    }

    /// §4.1: the voxels the hemispheres' fills start from: right, left.
    fn seeds(&mut self, p: &mut Process, m: &Mri, cc: [f64; 3]) -> Result<[[i32; 3]; 2], Stop> {
        let reach = (9.0 / planes::smallest_size(m)).ceil() as i32;
        p.put_out(format!("seed_search_size = {reach}, min_neighbors = 5\n").as_bytes());
        let mut seeds = [[-1; 3]; 2];
        for side in 0..2 {
            let short = ["rh", "lh"][side];
            if side == 0 && self.o.only[1] {
                continue;
            }
            seeds[side] = match self.o.seeds[side] {
                Seed::Voxel(at) => at,
                Seed::Talairach(world) => {
                    let at = self.point(p, TalPoint::TalairachToVoxel, m, world)?;
                    nearest(p, at)
                }
                Seed::Searched => {
                    let mut world = cc;
                    world[0] += [18.0, -18.0][side];
                    let at = self.point(p, TalPoint::TalairachToVoxel, m, world)?;
                    let gap = [":(%.2f, %.2f, %.2f)", " (%.2f, %.2f, %.2f),"][side];
                    let line = format!(
                        "search {short} wm seed point around talairach space{gap} SRC: (%.2f, %.2f, %.2f)\n"
                    );
                    p.put_out(&doubles(&line, &[world, at].concat()));
                    let at = nearest(p, at);
                    if side == 1 && self.o.only[0] {
                        continue;
                    }
                    self.within(p, m, at, short)?;
                    fills::seed_near(p, m, at, reach, short)?
                }
            };
        }
        if self.o.only[0] {
            seeds[1] = [-1; 3];
        }
        for side in 0..2 {
            if !self.o.only[1 - side] {
                self.within(p, m, seeds[side], ["rh", "lh"][side])?;
            }
        }
        Ok(seeds)
    }

    fn within(&self, p: &mut Process, m: &Mri, at: [i32; 3], short: &str) -> Result<(), Stop> {
        if inside(m, at) {
            return Ok(());
        }
        let [x, y, z] = at;
        let text = format!("{short} white matter seed point out of bounds ({x}, {y}, {z})\n");
        p.error_exit(codes::BAD_PARM, text.as_bytes())
    }

    /// §4.4: what follows the fill.
    fn after(
        &mut self,
        p: &mut Process,
        filled: &mut Mri,
        seeds: [[i32; 3]; 2],
        world: [f64; 3],
    ) -> Result<(), Stop> {
        if let Some(names) = self.o.atlas.take() {
            ventricles::join(p, self, &names, filled, seeds, world)?;
        }
        if let Some(name) = self.o.fix.take() {
            let values = self.o.values;
            topology::fix(p, &mut self.reader, filled, values, name.as_deref())?;
        }
        if let Some(edits) = self.o.edits.take() {
            alone::edit(p, &edits, !self.o.no_edits, filled)?;
        }
        Ok(())
    }

    /// §5: whether each side lies on its side of the callosum. (Of two sides with one value, all voxels are the
    /// right's, and the left's misplaced ones are counted too; observed.)
    fn check(&mut self, p: &mut Process, filled: &Mri, middle: f64) -> Result<(), Stop> {
        let m = p.mtalairach_from_voxel(filled, Some(&self.space().lta))?;
        let Some(m) = m else {
            return Ok(());
        };
        let e = extents(filled);
        let voxels = filled.voxels.as_deref().unwrap_or_default();
        let voxels = &voxels[..filled.vox_per_vol as usize];
        let of = |value: i32| Bits::of(e, voxels, |v| v != 0 && i32::from(v) == value);
        let sides = self.o.values.map(of);
        let row = [1, 2, 3, 4].map(|c| m.at(1, c));
        let [mut wrong, mut all] = [[0i32; 2]; 2];
        for (side, voxels) in sides.iter().enumerate() {
            for k in voxels.places() {
                let k = k as i32;
                let [x, y, z] = [k % e[0], k / e[0] % e[1], k / e[0] / e[1]].map(|n| n as f32);
                let at = f64::from(row[0] * x + row[1] * y + row[2] * z + row[3]);
                all[side] += 1;
                wrong[side] += i32::from(if side == 0 { at < middle } else { at > middle });
            }
        }
        if self.o.values[0] == self.o.values[1] {
            all[1] = 0;
        }
        let g = &filled.geom;
        let size = f64::from(g.xsize * g.ysize * g.zsize);
        if wrong.iter().any(|&n| f64::from(n) * size > 10000.0) {
            let [r, l] = wrong;
            let line = format!("badRH = {r}/{}, badLH={l}/{}\n", all[0], all[1]);
            p.put_err(line.as_bytes());
            p.errno = 0;
            let text = b"Please check filled volume.  Cerebellum may be included.\n";
            p.error_printf(codes::BAD_PARM, text);
        }
        Ok(())
    }
}

/// The voxels of a row between two of white matter, one of them of another label, whatever the voxel
/// itself is; and those that are white matter too. (0: no white matter.)
fn between_whites(row: &[u8], to: &mut [u64], white: &mut [u64]) {
    let last = row.len().saturating_sub(1);
    // (labels come in runs: only a run's ends have another label beside them)
    let mut at = 0;
    while at <= last {
        let own = row[at];
        let end = row[at..].iter().position(|&v| v != own);
        let end = end.map_or(last, |n| at + n - 1);
        for x in [at, end] {
            let (left, right) = (row[x.saturating_sub(1)], row[(x + 1).min(last)]);
            if (left != own || right != own) && left != 0 && right != 0 {
                to[x / 64] |= 1 << (x % 64);
                white[x / 64] |= u64::from(own != 0) << (x % 64);
            }
        }
        at = end + 1;
    }
}

/// A transform between voxels as the resamplings print it.
/// A volume of bytes made `value` from `least` on, and 0 below.
fn threshold(m: &mut Mri, least: u8, value: u8) -> Result<(), Stop> {
    if m.kind != types::UCHAR {
        return Err(CRASHED);
    }
    let voxels = m.voxels.as_deref_mut().ok_or(CRASHED)?;
    voxels
        .iter_mut()
        .for_each(|v| *v = if *v < least { 0 } else { value });
    Ok(())
}

fn tell_matrix(p: &mut Process, what: &str, m: Option<&Matrix>) {
    p.put_err(what.as_bytes());
    p.matrix_print(Some(true), m, 5);
}

/// The exit status after a write (FS-1299).
fn written(p: &mut Process, status: i32) -> i32 {
    if status == 0 {
        return 0;
    }
    if p.mode().reproduce() {
        p.note(&FS_1299, "exit status 0");
        return 0;
    }
    p.note(&FS_1299, "exit status 1");
    1
}
