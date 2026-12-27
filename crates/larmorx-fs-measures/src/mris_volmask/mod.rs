// SPDX-License-Identifier: Apache-2.0
//! `mris_volmask` (`specs/mris_volmask.md`): every voxel of a head labelled by where its centre lies between the surfaces: in the white
//! matter, in the cortex, or outside.
//!
//! FreeSurfer measures every voxel's distance to the surfaces, and asks a tree of boxes for every crossing along the line of some 45,000
//! voxels a surface. What the labels need is less: which voxels have a face within 1 ([`near`]: each face marks its own neighbours) and a side for each
//! group of the others and for the voxels between them ([`sides`]), from the faces that show in one direction from one point ([`view`]).

use std::time::Instant;

use larmorx_core::defects::{
    Defect, FS_1698, FS_1699, FS_1900, FS_1901, FS_1905, FS_1906, FS_1907, FS_1908, FS_2430,
    FS_2431,
};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{ColorTable, Mri, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::{each, team};
use larmorx_fs_surf::{Surface, read};
use larmorx_fs_volumes::formats::AnyFormat;

mod edit;
mod near;
mod options;
mod sides;
mod tree;
mod view;

use near::Placed;
use options::{Labels, Options, parse};
use sides::Sides;

use crate::bits::Bits;
use crate::held::{Apart, held};

const PROGRAM: &[u8] = b"mris_volmask";
const HELP: &[u8] = include_bytes!("help.txt");
const HEMISPHERES: [&str; 2] = ["lh", "rh"];
const SIDES: [&str; 2] = ["left", "right"];
const KINDS: [&str; 2] = ["white", "pial"];
/// The largest distance from which FreeSurfer's voxels around a face are no numbers of 32 bits.
const TOO_FAR: f64 = 2_147_483_648.0;
/// The faces of a surface up to which FreeSurfer may end at one without area.
const SMALL: usize = 8192;
/// FreeSurfer's buffer for an output's name.
const NAME: usize = 256;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let started = Instant::now();
    // (FreeSurfer never sets the name its messages would have)
    p.progname = b"(null)".to_vec();
    let (versions, left) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    let folder = p.fsenv_get_subjects_dir().unwrap_or_default();
    let args = left.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(HELP);
        return Ok(0);
    }
    let (o, subject) = parse(p, folder, args)?;
    if o.folder.is_empty() {
        p.put_err(b"SUBJECTS_DIR not found. Use --sd <dir>, or set SUBJECTS_DIR\n");
        return Ok(1);
    }
    p.put_out(&[b"SUBJECTS_DIR is ", &o.folder[..], b"\n"].concat());
    p.flush();
    let threads = p.io_threads();
    let run = |p: &mut Process| team(threads, || masks(p, &o, subject.as_deref(), started));
    if p.mode().reproduce() {
        held(p, run)
    } else {
        run(p)
    }
}

/// A head's inputs.
struct Head {
    /// The white and the pial surface of the hemispheres asked for.
    surfaces: [Option<[Surface; 2]>; 2],
    /// Whether a hemisphere's faces are turned round.
    turned: [bool; 2],
    volume: Mri,
}

/// The names of a subject's files.
struct Files<'a> {
    o: &'a Options,
    /// None without a subject (FS-1907): FreeSurfer's names are empty then.
    subject: Option<&'a [u8]>,
}

impl Files<'_> {
    fn of(&self, folder: &str, name: &[u8]) -> Vec<u8> {
        let Some(subject) = self.subject else {
            return Vec::new();
        };
        [
            &self.o.folder[..],
            b"/",
            subject,
            b"/",
            folder.as_bytes(),
            b"/",
            name,
        ]
        .concat()
    }
}

fn masks(
    p: &mut Process,
    o: &Options,
    subject: Option<&[u8]>,
    started: Instant,
) -> Result<i32, Stop> {
    let files = Files { o, subject };
    if subject.is_none() {
        if !p.mode().reproduce() {
            p.note(&FS_1907, "an error");
            p.put_err(&[PROGRAM, b": no subject given\n"].concat());
            return Ok(1);
        }
        p.note(&FS_1907, "FreeSurfer's empty names");
    }
    if o.only == [true; 2] {
        if !p.mode().reproduce() {
            p.note(&FS_1699, "an error");
            p.put_err(&[PROGRAM, b": --lh-only and --rh-only cannot both be given\n"].concat());
            return Ok(1);
        }
        p.note(
            &FS_1699,
            if o.edit {
                "the segmentation unchanged"
            } else {
                "the right hemisphere only"
            },
        );
    }
    let asked = [!o.only[1], !o.only[0] || o.only[1]];
    p.put_out(b"loading input data...\n");
    let head = load(p, o, &files, asked)?;
    let status = if o.edit {
        edit::edit(p, &files, head)?;
        0
    } else {
        label(p, o, &files, asked, head)?
    };
    if status == 0 {
        let took = sprintf_f64(b"%2.2f", started.elapsed().as_secs_f64());
        p.put_err(&[PROGRAM, b" took ", &took[..], b" seconds\n"].concat());
    }
    Ok(status)
}

/// §2: the surfaces and the volume.
fn load(p: &mut Process, o: &Options, files: &Files, asked: [bool; 2]) -> Result<Head, Stop> {
    // each surface read in a run of its own, side by side; what they say in FreeSurfer's order, up to the first that cannot be read
    let read = |p: &mut Process, h: usize, k: usize| -> Result<Surface, Stop> {
        let name = [&o.white, &o.pial][k];
        let file = files.of("surf", &[HEMISPHERES[h].as_bytes(), b".", name].concat());
        p.put_out(&[b"Loading ", &file[..], b"\n"].concat());
        match read::mris_read(p, &file, true)? {
            Some(s) => Ok(s),
            None => Err(unread(
                p,
                &format!("{} {} surface", SIDES[h], KINDS[k]),
                &file,
            )),
        }
    };
    struct Job {
        side: usize,
        kind: usize,
        run: Apart,
        surface: Option<Result<Surface, Stop>>,
    }
    let mut jobs: Vec<Job> = (0..4)
        .filter(|j| asked[j / 2])
        .map(|j| Job {
            side: j / 2,
            kind: j % 2,
            run: Apart::new(p),
            surface: None,
        })
        .collect();
    each(p.io_threads(), jobs.iter_mut().collect(), |j: &mut Job| {
        j.surface = Some(read(&mut j.run.process, j.side, j.kind));
    });
    let mut surfaces = [None, None];
    let mut turned = [false; 2];
    let mut jobs = jobs.into_iter();
    while let (Some(white), Some(pial)) = (jobs.next(), jobs.next()) {
        let h = white.side;
        let mut take = |j: Job| {
            j.run.join(p, false);
            j.surface.unwrap_or(Err(Stop::Exit(1)))
        };
        let pair = [take(white)?, take(pial)?];
        turned[h] = determinant_above_0(p, &pair[0])?;
        if turned[h] {
            let t = format!(
                "INFO: {} surf vg vox2ras determinant is > 0 so reversing face order\n",
                HEMISPHERES[h]
            );
            p.put_out(t.as_bytes());
        }
        surfaces[h] = Some(pair);
    }
    let file = files.of("mri", &[&o.aseg[..], b".mgz"].concat());
    p.put_out(&[b"Loading ", &file[..], b"\n"].concat());
    let Some(volume) = p.read_volume(&file, ftype::UNKNOWN, true)? else {
        return Err(unread(p, "template mri", &file));
    };
    Ok(Head {
        surfaces,
        turned,
        volume,
    })
}

/// A file that cannot be read ends the program.
fn unread(p: &mut Process, what: &str, file: &[u8]) -> Stop {
    p.put_err(b" Exception caught while processing input files \n");
    if p.mode().reproduce() {
        p.note(&FS_1905, "FreeSurfer's 'std::exception'");
        p.put_err(b"std::exception\n");
    } else {
        p.note(&FS_1905, "what could not be read");
        p.put_err(&[format!("failed to read {what} ").as_bytes(), file, b"\n"].concat());
    }
    Stop::Exit(1)
}

/// Whether the volume geometry of a surface turns the other way than FreeSurfer's usual one.
fn determinant_above_0(p: &mut Process, s: &Surface) -> Result<bool, Stop> {
    if s.geometry.valid == 0 {
        // (the default geometry's determinant is -1)
        return Ok(false);
    }
    let m = p.vox2ras_scanner(&s.geometry, 0, false)?;
    let v = |r: i32, c: i32| f64::from(m.at(r, c));
    let d = v(1, 1) * (v(2, 2) * v(3, 3) - v(2, 3) * v(3, 2))
        - v(1, 2) * (v(2, 1) * v(3, 3) - v(2, 3) * v(3, 1))
        + v(1, 3) * (v(2, 1) * v(3, 2) - v(2, 2) * v(3, 1));
    Ok(d > 0.0)
}

fn product(
    p: &mut Process,
    a: Option<&Matrix>,
    b: Option<&Matrix>,
) -> Result<Option<Matrix>, Stop> {
    use larmorx_fs_core::maths::Returned;
    Ok(match p.matrix_multiply(a, b, None)? {
        Returned::New(m) => Some(m),
        _ => None,
    })
}

/// From a surface's coordinates to a volume's voxels (`specs/freesurfer-io.md` §87's last part).
fn to_voxels(p: &mut Process, s: &Surface, volume: &Mri) -> Result<Matrix, Stop> {
    let to_scanner = if s.geometry.valid != 0 {
        p.vg_tkreg_to_ras(&s.geometry)?
    } else {
        match p.tkreg_to_scanner(&volume.geom, None)? {
            larmorx_fs_core::maths::Returned::New(m) => Some(m),
            _ => None,
        }
    };
    let to_ras = p.vox2ras_scanner(&volume.geom, 0, false)?;
    let to_voxels = p.inverse_of(&to_ras)?;
    product(p, to_voxels.as_ref(), to_scanner.as_ref())?.ok_or(Stop::Exit(1))
}

/// The surface's vertices in the volume's voxels.
fn place(p: &mut Process, s: &Surface, volume: &Mri) -> Result<Vec<[f32; 3]>, Stop> {
    let m = to_voxels(p, s, volume)?;
    let m = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    Ok(s.position
        .triples()
        .map(|[x, y, z]| m.map(|r| 0.0 + r[0] * x + r[1] * y + r[2] * z + r[3]))
        .collect())
}

/// A volume of FreeSurfer's with these voxels and the head's header.
fn volume_of(
    p: &mut Process,
    head: &Mri,
    kind: i32,
    voxels: Vec<u8>,
    table: Option<&ColorTable>,
) -> Result<Mri, Stop> {
    let g = &head.geom;
    let mut m = p.mri_alloc(g.width, g.height, g.depth, kind, 1, false)?;
    p.mri_copy_header(head, Some(&mut m))?;
    m.voxels = Some(voxels);
    m.index = true;
    if let Some(t) = table {
        m.ct = Some(t.clone());
    }
    Ok(m)
}

/// Writes a volume; an error's status when it cannot be written (FS-1901).
fn save(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<(), Stop> {
    if name.len() >= NAME && p.mode().reproduce() {
        p.note(&FS_1906, "FreeSurfer's abort");
        p.put_err(b"*** buffer overflow detected ***: terminated\n");
        return Err(Stop::Exit(134));
    }
    if name.len() >= NAME {
        p.note(&FS_1906, "the file written");
    }
    if p.write_named(m, name)? != 0 {
        if p.mode().reproduce() {
            p.note(&FS_1901, "FreeSurfer goes on");
        } else {
            p.note(&FS_1901, "an error");
            p.put_err(&[PROGRAM, b": could not write ", name, b"\n"].concat());
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

/// A surface to be measured, and what was found.
struct Work<'a> {
    side: usize,
    kind: usize,
    placed: Placed<'a>,
    found: Option<Found>,
}

struct Found {
    /// Every voxel's distance, when it is asked for.
    field: Option<Vec<f32>>,
    sides: Sides,
    /// The voxels on the surface.
    on: Vec<[u32; 3]>,
}

/// Tells a defect once a surface was measured.
fn tell(p: &mut Process, d: &'static Defect, fixed: &str, reproduced: &str) {
    let t = if p.mode().reproduce() {
        reproduced
    } else {
        fixed
    };
    p.note(d, t);
}

/// §3 to §5: the masks.
fn label(
    p: &mut Process,
    o: &Options,
    files: &Files,
    asked: [bool; 2],
    head: Head,
) -> Result<i32, Stop> {
    let threads = p.io_threads();
    let g = &head.volume.geom;
    let dims = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let count = asked.iter().filter(|&&a| a).count();
    p.put_out(&if o.parallel {
        format!(
            "Computing surface distance in parallel ({} threads)\n",
            2 * count
        )
        .into_bytes()
    } else {
        b"Computing surface distance serially\n".to_vec()
    });
    let limit = o.limit as f32;
    if o.limit >= TOO_FAR {
        // (FreeSurfer's voxels around a face are counted in 32 bits; beyond them no voxel is near any face)
        tell(
            p,
            &FS_2430,
            "the distances measured",
            "no distance measured",
        );
    }
    let blind = o.limit >= TOO_FAR && p.mode().reproduce();
    let reproduce = p.mode().reproduce();
    let mut work = Vec::with_capacity(4);
    for h in 0..2 {
        for (k, s) in head.surfaces[h].iter().flatten().enumerate() {
            work.push(Work {
                side: h,
                kind: k,
                placed: Placed {
                    at: place(p, s, &head.volume)?,
                    faces: s.mesh.faces(),
                    turned: head.turned[h],
                },
                found: None,
            });
        }
    }
    let measure = |w: &mut Work| {
        let field = o.save_distance.then(|| {
            if blind {
                vec![limit; dims[0] * dims[1] * dims[2]]
            } else {
                near::distances(&w.placed, dims, limit, threads)
            }
        });
        let (near, on) = if blind {
            (Bits::new(dims, false), Vec::new())
        } else {
            near::near(&w.placed, dims, threads)
        };
        // (with a smaller limit no voxel is farther than 1)
        let near = if limit > 1.0 {
            near
        } else {
            Bits::new(dims, true)
        };
        let sides = sides::sides(&w.placed, &near, reproduce, threads);
        w.found = Some(Found { field, sides, on });
    };
    if !o.save_distance {
        each(threads, work.iter_mut().collect(), measure);
    }
    // the voxels with a distance above 0, for each surface
    let mut inside: [Option<[Bits; 2]>; 2] = [None, None];
    let mut white = None;
    for (order, mut w) in work.into_iter().enumerate() {
        let thread = if o.parallel { order } else { 0 };
        let (hemi, what) = (HEMISPHERES[w.side], KINDS[w.kind]);
        p.put_out(
            format!("[thread {thread}] computing distance to {hemi} {what} surface\n").as_bytes(),
        );
        if o.save_distance {
            measure(&mut w);
        }
        let Some(Found { field, sides, on }) = w.found else {
            continue;
        };
        if !blind && w.placed.faces.len() <= SMALL && w.placed.has_no_area() {
            p.note(
                &FS_2431,
                "a face without area: the voxels labelled all the same",
            );
        }
        if sides.another {
            tell(p, &FS_1908, "the next face's crossing", "distance 0");
        }
        let mut within = sides.inside;
        if let Some(mut field) = field {
            sign(&mut field, &within, threads);
            for v in &sides.without {
                let [x, y, z] = v.map(|v| v as usize);
                field[(z * dims[1] + y) * dims[0] + x] = 0.0;
            }
            let bytes = field.iter().flat_map(|v| v.to_le_bytes()).collect();
            drop(field);
            let mut m = volume_of(p, &head.volume, types::FLOAT, bytes, None)?;
            let name = format!("{hemi}.d{what}.");
            let name = files.of("mri", &[name.as_bytes(), &o.root[..], b".mgz"].concat());
            save(p, &mut m, &name)?;
            let t = format!("[thread {thread}] saved {hemi} {what} signed distance field (");
            p.put_out(&[t.as_bytes(), &name[..], b")\n"].concat());
        }
        // a voxel on the surface is not inside it
        if limit > 0.0 {
            for [x, y, z] in on.into_iter().map(|v| v.map(|v| v as usize)) {
                within.clear(x, y, z);
            }
        }
        match white.take() {
            None => white = Some(within),
            Some(first) => inside[w.side] = Some([first, within]),
        }
    }
    if limit <= 0.0 || limit.is_nan() {
        // every voxel has the limit itself: above 0 is what is outside when it is below 0, and nothing when it is 0
        for b in inside.iter_mut().flatten().flatten() {
            if limit < 0.0 {
                b.turn();
            } else {
                *b = Bits::new(dims, false);
            }
        }
    }
    if !asked[0] && p.mode().reproduce() {
        p.note(&FS_1698, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    }
    let table = p.ctab_read_default();
    if o.save_ribbon {
        for h in 0..2 {
            let Some(pair) = &inside[h] else { continue };
            let thread = if o.parallel {
                h * usize::from(asked[0])
            } else {
                0
            };
            let l = &o.labels;
            let mut voxels = vec![0u8; dims[0] * dims[1] * dims[2]];
            let ribbon =
                [l.background, l.white[h], l.ribbon[h]].map(|v| u8::from(v == l.ribbon[h]));
            paint(&mut voxels, pair, ribbon, threads);
            let first = voxels.first().copied().unwrap_or(0);
            let mut m = volume_of(p, &head.volume, types::UCHAR, voxels, table.as_ref())?;
            let name = [HEMISPHERES[h].as_bytes(), b".", &o.root[..], b".mgz"].concat();
            let name = files.of("mri", &name);
            save(p, &mut m, &name)?;
            let t = format!(
                "[thread {thread}] saved {} cortical ribbon mask (",
                HEMISPHERES[h]
            );
            p.put_out(&[t.as_bytes(), &name[..], b")\n"].concat());
            if first != 0 {
                let t = format!(
                    "[ERROR] [thread {thread}] {} ribbon has non-zero value at location 0,0,0\n",
                    HEMISPHERES[h]
                );
                p.put_err(t.as_bytes());
                return Ok(1);
            }
        }
    }
    if !asked[0] {
        p.note(&FS_1698, "the right hemisphere's mask");
    }
    write_mask(p, o, files, &head.volume, &inside, table.as_ref())
}

/// The distances outside made negative.
fn sign(field: &mut [f32], inside: &Bits, threads: usize) {
    let w = inside.dims[0].max(1);
    let jobs = field
        .chunks_mut(w * 1024)
        .zip(inside.data.chunks(inside.words.max(1) * 1024))
        .collect();
    each(threads, jobs, |(field, bits)| {
        for (row, bits) in field.chunks_mut(w).zip(bits.chunks(inside.words)) {
            for (x, v) in row.iter_mut().enumerate() {
                if bits[x / 64] >> (x % 64) & 1 == 0 {
                    // (a limit that is no number stays one: a product with -1 keeps its sign)
                    *v = if v.is_nan() { *v } else { -*v };
                }
            }
        }
    });
}

/// One value a voxel: outside both, inside the white surface, between it and the pial one.
fn paint(
    voxels: &mut [u8],
    [white, pial]: &[Bits; 2],
    [outside, matter, ribbon]: [u8; 3],
    threads: usize,
) {
    let (w, words) = (white.dims[0].max(1), white.words.max(1));
    let jobs = voxels
        .chunks_mut(w * 1024)
        .zip(white.data.chunks(words * 1024))
        .zip(pial.data.chunks(words * 1024))
        .collect();
    each(threads, jobs, |((out, white), pial)| {
        let rows = out
            .chunks_mut(w)
            .zip(white.chunks(words).zip(pial.chunks(words)));
        for (row, (white, pial)) in rows {
            if outside == 0 && white.iter().chain(pial).all(|&b| b == 0) {
                continue;
            }
            for (part, (&white, &pial)) in row.chunks_mut(64).zip(white.iter().zip(pial)) {
                for (x, v) in part.iter_mut().enumerate() {
                    *v = if white >> x & 1 != 0 {
                        matter
                    } else if pial >> x & 1 != 0 {
                        ribbon
                    } else {
                        outside
                    };
                }
            }
        }
    });
}

/// §4: the two hemispheres in one mask.
fn write_mask(
    p: &mut Process,
    o: &Options,
    files: &Files,
    head: &Mri,
    inside: &[Option<[Bits; 2]>; 2],
    table: Option<&ColorTable>,
) -> Result<i32, Stop> {
    let threads = p.io_threads();
    let Labels {
        background,
        white,
        ribbon,
    } = o.labels;
    let g = &head.geom;
    let count = [g.width, g.height, g.depth]
        .map(|n| n.max(0) as usize)
        .iter()
        .product();
    let mut mask = vec![background; count];
    let mut first = true;
    let mut overlap = 0usize;
    for h in 0..2 {
        let Some(pair) = &inside[h] else { continue };
        let values = [background, white[h], ribbon[h]];
        if first {
            paint(&mut mask, pair, values, threads);
        } else {
            let mut other = vec![0u8; count];
            paint(&mut other, pair, values, threads);
            for (m, r) in mask.iter_mut().zip(other) {
                overlap += usize::from(*m != background && r != background);
                *m = if *m == background { r } else { *m };
            }
        }
        first = false;
    }
    if inside.iter().flatten().count() == 2 {
        p.put_out(format!(" hemi masks overlap voxels = {overlap}\n").as_bytes());
        p.flush();
    }
    let corner = mask.first().copied().unwrap_or(0);
    let mut m = volume_of(p, head, types::UCHAR, mask, table)?;
    let name = files.of("mri", &[&o.root[..], b".mgz"].concat());
    p.put_out(&[b"writing cortical ribbon mask ", &name[..], b"\n"].concat());
    p.flush();
    save(p, &mut m, &name)?;
    if corner != 0 {
        if corner == background && !p.mode().reproduce() {
            p.note(&FS_1900, "the mask is as asked for");
            return Ok(0);
        }
        if corner == background {
            p.note(&FS_1900, "FreeSurfer's error");
        }
        p.put_err(b"ERROR: ribbon has non-zero value at location 0,0,0\n");
        return Ok(1);
    }
    Ok(0)
}
