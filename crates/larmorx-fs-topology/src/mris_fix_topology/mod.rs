// SPDX-License-Identifier: Apache-2.0
//! `mris_fix_topology` (`specs/freesurfer-mris-fix-topology.md`, the options, messages and files in `specs/mris_fix_topology.md`): the
//! places where a cortex's first surface has a handle or a hole found, cut out and spanned anew, until the whole is a sphere
//! (Fischl, Liu, Dale 2001; Ségonne, Grimson, Fischl 2005; Ségonne, Pacheco, Fischl 2007).

use std::sync::Arc;
use std::time::Instant;

use larmorx_core::defects::{
    FS_1523, FS_1525, FS_1526, FS_1527, FS_1579, FS_1756, FS_2206, FS_2208,
};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop, files};
use larmorx_fs_surf::crossing::crossing_faces;
use larmorx_fs_surf::shape::{Four, Shape, columns, fours, set};
use larmorx_fs_surf::threads::{each, pieces, team};
use larmorx_fs_surf::{Mesh, Surface, positions, read, values, write};

mod arcs;
mod bench;
pub(crate) mod bend;
mod clusters;
mod correct;
mod corrected;
pub(crate) mod defects;
mod distance;
pub(crate) mod draws;
mod faces;
mod finish;
mod fitness;
mod greedy;
pub(crate) mod grid;
mod kinds;
mod laid;
pub(crate) mod learn;
pub(crate) mod moves;
pub(crate) mod options;
mod patch;
mod save;
mod search;
pub(crate) mod statistics;
mod table;
mod walk;

use corrected::Corrected;
use defects::Defect;
use grid::{Grid, Image, Way};
use options::{Options, Search, help, parse, tell, text};
use search::Run;

/// Logarithms, exponentials and the like with the C library's last digits, by default too: the search asks thousands of times whether one
/// patch is fitter than another, and one answer that falls otherwise changes every defect after it (the program-level spec, §4). With
/// them the default makes FreeSurfer's patches, and is not one more draw among the many FreeSurfer might have given.
const GLIBC: bool = true;

const PROGRAM: &str = "mris_fix_topology";
const HELP: &[u8] = include_bytes!("help.txt");

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let started = Instant::now();
    let whole: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&whole, PROGRAM.as_bytes());
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = parse(p, left.get(1..).unwrap_or_default())?;
    let Some((subject, more)) = names.split_first() else {
        return Err(help(p));
    };
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => p.io_threads(),
    };
    tell(p, &o);
    p.put_out(b"8.2.0\n  8.2.0\n");
    p.flush();
    let hemisphere = match more.first() {
        Some(h) => h.clone(),
        None if p.mode().reproduce() => {
            p.note(&FS_1525, "the missing hemisphere used as (null)");
            b"(null)".to_vec()
        }
        None => {
            p.note(
                &FS_1525,
                "a clear error where the hemisphere is missing (FreeSurfer: (null))",
            );
            p.put_err(b"mris_fix_topology: the hemisphere is missing (<subject> <hemisphere>)\n");
            return Err(Stop::Exit(1));
        }
    };
    let Some(subjects) = o
        .subjects
        .clone()
        .or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec))
    else {
        p.error_exit(
            codes::BAD_PARM,
            b"mris_fix_topology: SUBJECTS_DIR not defined in environment.\n",
        )?;
        return Ok(1);
    };
    if subjects.len() >= 1024 || o.suffix.len() >= 1024 {
        p.note(&FS_1526, "a folder or a suffix of 1,024 bytes or more");
        if p.mode().reproduce() {
            return Ok(134);
        }
        p.put_err(b"mris_fix_topology: a folder or a suffix of 1,024 bytes or more\n");
        return Ok(1);
    }
    let files = Files {
        subject: [&subjects[..], b"/", subject].concat(),
        hemisphere,
        o: &o,
    };
    team(threads, || fix(p, &files, command, threads, started))
}

/// Where the program's files are.
struct Files<'a> {
    subject: Vec<u8>,
    hemisphere: Vec<u8>,
    o: &'a Options,
}

impl Files<'_> {
    /// A surface of the hemisphere.
    fn surface(&self, name: &[u8]) -> Vec<u8> {
        let folder = &self.o.folder[..];
        [
            &self.subject[..],
            b"/",
            folder,
            b"/",
            &self.hemisphere,
            b".",
            name,
        ]
        .concat()
    }

    fn volume(&self, p: &mut Process, name: &[u8]) -> Vec<u8> {
        let mut f = [&self.subject[..], b"/mri/", name].concat();
        if f.len() >= 1020 {
            p.note(
                &FS_1527,
                "a volume's name of 1,020 bytes or more taken whole",
            );
        }
        if self.o.mgz {
            f.extend(b".mgz");
        }
        f
    }
}

/// A name cut as the program's buffer cuts it.
fn cut(p: &mut Process, name: Vec<u8>, line: u32) -> Vec<u8> {
    larmorx_fs_surf::names::cut(p, name, "main", line)
}

/// A volume by its name, brought down to 255 where it goes above.
fn read_volume(p: &mut Process, file: &[u8], what: &str) -> Result<Option<(Mri, Grid)>, Stop> {
    let Some(m) = p.mri_read_whole(file)? else {
        let t = [
            format!("mris_fix_topology: could not read {what} volume from ").as_bytes(),
            file,
        ]
        .concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(None);
    };
    let mut g = Grid::new(p, &m)?;
    let most = g.largest();
    if most > 255.0 {
        let by = 255.0 / most;
        let shown = text("%2.3f", 255.0 / f64::from(most));
        p.put_out(format!("scaling intensities down by {shown}\n").as_bytes());
        g.scale(by);
    }
    Ok(Some((m, g)))
}

/// Every vertex moved to the mean of its neighbours and back onto the sphere of 100 mm, `rounds` times.
fn smooth_on_sphere(mesh: &Mesh, at: &mut Vec<Four>, rounds: i32, threads: usize) {
    let near = mesh.neighbours();
    for _ in 0..rounds {
        let mut next = vec![[0f32; 4]; at.len()];
        each(threads, pieces(&mut next, 4096), |(first, to)| {
            for (i, to) in to.iter_mut().enumerate() {
                let list = near.of(first + i);
                let mut m = at[first + i];
                if !list.is_empty() {
                    let mut s = [0f32; 3];
                    for &w in list {
                        let q = at[w as usize];
                        for k in 0..3 {
                            s[k] += q[k];
                        }
                    }
                    let n = list.len() as f32;
                    m = [s[0] / n, s[1] / n, s[2] / n, 0.0];
                }
                for _ in 0..2 {
                    let far = ((m[0] * m[0] + m[1] * m[1]) + m[2] * m[2]).sqrt();
                    let by = 100.0 / f64::from(far);
                    m = [m[0], m[1], m[2], 0.0].map(|c| (f64::from(c) * by) as f32);
                }
                *to = m;
            }
        });
        *at = next;
    }
}

/// The surface as the fixer is given it.
struct Given {
    surface: Surface,
    /// Its positions: on the sphere now, the original and the inflated ones kept.
    shape: Shape,
    image: Image,
    wm: Mri,
}

/// Reads everything (§2); nothing after an error's message.
fn open(
    p: &mut Process,
    f: &Files,
    command: Vec<u8>,
    threads: usize,
) -> Result<Option<Given>, Stop> {
    let o = f.o;
    let file = f.surface(&o.sphere);
    let file = cut(p, file, 192);
    p.put_out(&[b"reading input surface ", &file[..], b"...\n"].concat());
    // (this read looks for no other form of a file that is not there)
    let given = if files::file_exists(&file) {
        read::read_shape(p, &file, true, threads)?
    } else {
        p.errno = 2;
        let t = [b"MRISread(", &file[..], b"): could not open file"].concat();
        let _ = p.error_exit(codes::NO_FILE, &t);
        None
    };
    let Some((mut surface, mut shape)) = given else {
        let t = [
            b"mris_fix_topology: could not read input surface ",
            &file[..],
        ]
        .concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(None);
    };
    surface.commands.push(command);
    let counts = Counts::of(&surface.mesh);
    p.put_err(format!("before topology correction, {}\n", counts.told()).as_bytes());
    if o.sphere_smooth < 0 {
        p.note(
            &FS_1523,
            "a negative number of rounds on the sphere refused",
        );
        p.put_err(b"mris_fix_topology: -sphere_smooth needs a number of 0 or more\n");
        return Ok(None);
    }
    shape.project_onto_sphere(100.0);
    let mut at = shape.at.clone();
    smooth_on_sphere(&surface.mesh, &mut at, o.sphere_smooth, threads);
    shape.place(at);
    shape.save(p, set::CANONICAL)?;
    p.put_out(&[b"reading brain volume from ", &o.brain[..], b"...\n"].concat());
    let file = f.volume(p, &o.brain);
    let file = cut(p, file, 214);
    let Some((brain, grid)) = read_volume(p, &file, "brain")? else {
        return Ok(None);
    };
    p.put_out(&[b"reading wm segmentation from ", &o.wm[..], b"...\n"].concat());
    let file = f.volume(p, &o.wm);
    let file = cut(p, file, 237);
    let Some((mut wm, _)) = read_volume(p, &file, "wm")? else {
        return Ok(None);
    };
    wm.voxels = None;
    p.put_out(&[b"Reading original properties of ", &o.original[..], b"\n"].concat());
    let mut other = surface.clone();
    if positions::read_vertex_positions(p, &mut other, &o.original)? != 0 {
        let t = b"MRISreadOriginalProperties: could not read surface file ";
        let _ = p.error_exit(codes::NO_FILE, &[&t[..], &o.original[..]].concat());
        let t = [
            b"mris_fix_topology: could not read original surface ",
            &o.original[..],
        ];
        p.error_exit(codes::NO_FILE, &t.concat())?;
        return Ok(None);
    }
    shape.place(fours(&other.position));
    // (kept as they were read, before the measures move a vertex without a direction)
    shape.save(p, set::ORIGINAL)?;
    shape.measure(p)?;
    shape.store();
    p.put_out(&[b"Reading vertex positions of ", &o.inflated[..], b"\n"].concat());
    if positions::read_vertex_positions(p, &mut other, &o.inflated)? != 0 {
        let t = [
            b"mris_fix_topology: could not read inflated surface ",
            &o.inflated[..],
        ];
        p.error_exit(codes::NO_FILE, &t.concat())?;
        return Ok(None);
    }
    shape.place(fours(&other.position));
    shape.save(p, set::TEMPORARY)?;
    shape.back(p, set::CANONICAL)?;
    shape.measure(p)?;
    p.flush();
    let way = Way::new(p, &brain)?;
    Ok(Some(Given {
        surface,
        shape,
        image: Image { grid, way },
        wm,
    }))
}

/// A surface's vertices, faces and edges.
struct Counts([i64; 3]);

impl Counts {
    fn of(mesh: &Mesh) -> Counts {
        Counts([mesh.vertices(), mesh.faces().len(), mesh.edges()].map(|n| n as i64))
    }

    /// The corrected surface's, by its lists: a vertex without a face counts, and an edge that no face has.
    fn of_lists(c: &Corrected) -> Counts {
        let ends: usize = c.near.iter().map(Vec::len).sum();
        Counts([c.near.len(), c.faces.len(), ends / 2].map(|n| n as i64))
    }

    fn told(&self) -> String {
        let [v, f, e] = self.0;
        let x = v - e + f;
        format!("eno={x} (nv={v}, nf={f}, ne={e}, g={})", (2 - x) / 2)
    }
}

/// The program after its options.
fn fix(
    p: &mut Process,
    f: &Files,
    command: Vec<u8>,
    threads: usize,
    started: Instant,
) -> Result<i32, Stop> {
    let Some(mut g) = open(p, f, command, threads)? else {
        return Ok(1);
    };
    p.put_err(b"using quasi-homeomorphic spherical map to tessellate cortical surface...\n");
    let all = find(p, f, &mut g, threads)?;
    if f.o.diag_only {
        return Ok(0);
    }
    let how = if p.env.get("USE_RANDOM_TOPOLOGY_CORRECTION").is_some() {
        Search::Random
    } else {
        f.o.search
    };
    // (the whole defects' sampling: two voxels a millimetre where nothing is said)
    let l = learn::learn(p, &mut g.shape, &all, &g.image)?;
    if f.o.search != Search::Greedy {
        learn::tell_statistics(p, &g.shape, &l, &g.image)?;
    }
    if f.o.mappings && how != Search::Greedy && !all.is_empty() {
        p.note(
            &FS_1579,
            "-mappings: an error (FreeSurfer ends with a crash)",
        );
        p.put_err(b"mris_fix_topology: -mappings is not possible: FreeSurfer's program ends with a crash there\n");
        return Ok(if p.mode().reproduce() { 139 } else { 1 });
    }
    let (c, run) = {
        let work = correct::Work {
            o: f.o,
            how,
            given: &g.surface,
            shape: &g.shape,
            all: &all,
            learnt: &l,
            image: &g.image,
        };
        correct::correct(p, &work)?
    };
    let clock = Clock { started, threads };
    end(p, f, &mut g, c, (&run, how, &all), &clock)
}

/// When the program began, and how many threads it has.
struct Clock {
    started: Instant,
    threads: usize,
}

/// The defects (§3): found, joined, their vertices chosen, and the three files about them.
fn find(p: &mut Process, f: &Files, g: &mut Given, threads: usize) -> Result<Vec<Defect>, Stop> {
    p.put_err(b"\nCorrection of the Topology\n");
    let s = &mut g.shape;
    // (from the positions kept, not from those the measures moved a vertex without a direction to: observed)
    s.back(p, set::CANONICAL)?;
    s.centre_sphere(p)?;
    s.save(p, set::CANONICAL)?;
    p.put_err(b"marking ambiguous vertices...\n");
    let folded = defects::folded(p, &s.mesh, &s.at, threads)?;
    p.put_err(format!("{} ambiguous faces found in tessellation\n", folded.faces).as_bytes());
    p.put_err(b"segmenting defects...\n");
    let mesh = s.mesh.clone();
    let all = defects::segments(p, &mesh, &folded.vertices)?;
    p.put_err(
        format!(
            "{} defects found, arbitrating ambiguous regions...\n",
            all.len()
        )
        .as_bytes(),
    );
    s.measure(p)?;
    let mut all = defects::merge(p, &mesh, all);
    let mut inside_out = vec![false; mesh.vertices()];
    for (t, n) in mesh.faces().iter().zip(&s.face) {
        if n[3] < 0.0 {
            for &v in t {
                inside_out[v as usize] = true;
            }
        }
    }
    let original = s.positions(set::ORIGINAL).into_owned();
    each(threads, all.iter_mut().collect(), |d: &mut Defect| {
        defects::prepare(d, &mesh, &s.at, &original, &inside_out, f.o.keep);
    });
    let pairs: usize = all.iter().map(|d| defects::coincident(d, &s.at)).sum();
    p.put_err(format!("{pairs} vertices coincident\n").as_bytes());
    let mut map = vec![0f32; mesh.vertices()];
    if f.o.diag {
        for d in &all {
            for (&v, &kept) in d.vertices.iter().zip(&d.kept) {
                map[v as usize] = if kept { 1.0 } else { -1.0 };
            }
        }
        values::write_values(p, &g.surface, &map, b"defect_status")?;
        map.fill(0.0);
    }
    let number = |i: usize| (i + 1) as f32;
    let save = |p: &mut Process, map: &[f32], what: &[u8]| {
        let mut name = [&f.o.defect[..], what].concat();
        if let Some(more) = p.env.get("FS_GII") {
            name.extend(more);
        }
        values::write_values(p, &g.surface, map, &name)
    };
    for (i, d) in all.iter().enumerate() {
        d.vertices.iter().for_each(|&v| map[v as usize] = number(i));
    }
    save(p, &map, b"_labels")?;
    for (i, d) in all.iter().enumerate() {
        d.border.iter().for_each(|&v| map[v as usize] = number(i));
    }
    save(p, &map, b"_borders")?;
    for (i, d) in all.iter().enumerate() {
        d.hull.iter().for_each(|&v| map[v as usize] = 2.0);
        d.border.iter().for_each(|&v| map[v as usize] = -1.0);
        d.vertices.iter().for_each(|&v| map[v as usize] = number(i));
    }
    save(p, &map, b"_chull")?;
    Ok(all)
}

/// The faces that cut others drawn apart: first the patches' vertices alone, those outside the defects (the first `outside`) left where
/// they are; then, where the given surface cuts itself outside its defects, the vertices there too.
fn uncross(p: &mut Process, mesh: &Arc<Mesh>, at: &mut Vec<Four>, outside: usize, threads: usize) {
    if !crossing_faces(mesh, at, threads).contains(&true) {
        return;
    }
    p.note(
        &FS_1756,
        "the crossing faces taken out of the surface that is written (FreeSurfer: out of other positions, its file keeps them)",
    );
    let mut s = Shape::new(mesh.clone(), std::mem::take(at), threads);
    let free = s.clone();
    (0..outside).for_each(|v| s.rip(v));
    s.remove_crossings(p);
    let inner = std::mem::take(&mut s.at);
    let mut s = free;
    s.place(inner);
    s.remove_crossings(p);
    *at = s.at;
}

/// The corrected surface finished and written (§4e).
fn end(
    p: &mut Process,
    f: &Files,
    g: &mut Given,
    mut c: Corrected,
    (run, how, all): (&Run, Search, &[Defect]),
    clock: &Clock,
) -> Result<i32, Stop> {
    let (o, threads) = (f.o, clock.threads);
    p.put_err(b"computing original vertex metric properties...\nstoring new metric properties...\ncomputing tessellation statistics...\n");
    p.note(&FS_2208, "the lines about the faces' areas");
    let areas = !p.mode().reproduce();
    let spacing = c.spacing(areas);
    p.put_err(spacing.as_bytes());
    let n = o.smooth_after;
    p.put_err(
        format!("performing soap bubble on retessellated vertices for {n} iterations...\n")
            .as_bytes(),
    );
    if n > 0 {
        let mut free = vec![false; c.original.len()];
        for &v in all.iter().flat_map(|d| d.vertices.iter().chain(&d.border)) {
            if let Some(to) = free.get_mut(c.place_of[v as usize] as usize) {
                *to = true;
            }
        }
        finish::soap_bubble(p, &mut c, &free, n, o.watched);
    }
    p.put_err(c.spacing(areas).as_bytes());
    p.put_err(b"tessellation finished, orienting corrected surface...\n");
    if how == Search::Greedy {
        greedy::orient(p, &mut c);
    }
    if o.save.is_some() {
        let turned = tell_turned(p, &c);
        if turned.count > 0 {
            save_turned(p, f, g, &c, all, &turned)?;
        }
    }
    let (m, x, k) = (run.mutations, run.crossovers, run.eliminated);
    if m + x == 0 {
        p.put_err(format!("{k} vertices were eliminated\n").as_bytes());
    } else {
        let part = |n: usize| text("%2.1f", (100.0 * n as f32 / (m + x) as f32).into());
        p.put_err(
            format!(
                "{m} mutations ({}%), {x} crossovers ({}%), {k} vertices were eliminated\n",
                part(m),
                part(x)
            )
            .as_bytes(),
        );
    }
    p.put_err(b"building final representation...\n");
    let outside = c.outside;
    if how == Search::Greedy && p.mode().reproduce() {
        // (the greedy search measures its surface last)
        let at = std::mem::take(&mut c.current);
        c.current = c.settled(at);
    }
    let gone = c.renumber();
    p.put_err(
        format!("{gone} vertices and 0 faces have been removed from triangulation\n").as_bytes(),
    );
    let mesh = Arc::new(Mesh::new(c.original.len(), c.faces.clone()));
    if o.uncross && p.mode().reproduce() {
        p.note(
            &FS_1756,
            "the crossing faces taken out of positions that are not written",
        );
        // (its answer is not kept: `-wi` writes the positions as they were too)
        let mut s = Shape::new(mesh.clone(), c.current.clone(), threads);
        s.remove_crossings(p);
    } else if o.uncross {
        uncross(p, &mesh, &mut c.original, outside, threads);
    }
    p.put_err(
        format!(
            "after topology correction, {}\n",
            Counts::of_lists(&c).told()
        )
        .as_bytes(),
    );
    // (a surface of its own: nothing of how the given one was made goes with it)
    let mut out = Surface {
        mesh,
        commands: Vec::new(),
        talairach: None,
        group_area: 0.0,
        group_vertex_area: None,
        face_normal: None,
        ripped: None,
        values: None,
        ..g.surface.clone()
    };
    if o.divide {
        finish::divide_long_edges(p, &mut c)?;
        out.mesh = Arc::new(Mesh::new(c.original.len(), c.faces.clone()));
    }
    out.geometry = g.wm.geom.clone();
    out.geometry.valid = 1;
    if o.write_inflated {
        write_inflated(p, f, &mut out, &c)?;
    }
    out.position = columns(&c.original);
    let file = f.surface(&[&o.out[..], &o.suffix].concat());
    let file = cut(p, file, 309);
    p.put_err(&[b"writing corrected surface to ", &file[..], b"...\n"].concat());
    write::mris_write(p, &out, &file)?;
    tell_turned(p, &c);
    let seconds = clock.started.elapsed().as_secs_f64();
    p.put_out(
        format!(
            "topology fixing took {} minutes\n",
            text("%2.1f", seconds / 60.0)
        )
        .as_bytes(),
    );
    let hours = text("%7.4f", seconds / 3600.0);
    let side = String::from_utf8_lossy(&f.hemisphere);
    p.put_out(
        format!("FSRUNTIME@ mris_fix_topology {side} {hours} hours {threads} threads\n").as_bytes(),
    );
    let peak = p.vm_peak();
    p.put_out(format!("#VMPC# mris_fix_topology VmPeak  {peak}\n").as_bytes());
    Ok(0)
}

/// How many edges have two faces that do not look the same way, told.
fn tell_turned(p: &mut Process, c: &Corrected) -> finish::Turned {
    let turned = finish::turned(p, c);
    let part = 100.0 * turned.count as f64 / c.near.len().max(1) as f64;
    let (part, n) = (text("%2.3f", part), turned.count);
    p.put_err(
        format!("\n{part} % of the vertices ({n} vertices) exhibit an orientation change\n")
            .as_bytes(),
    );
    turned
}

/// The files about faces that look the wrong way (`-save`; §4g step 6): where, on the given and on the corrected surface; the defects'
/// borders; the corrected surface on the sphere.
fn save_turned(
    p: &mut Process,
    f: &Files,
    g: &Given,
    c: &Corrected,
    all: &[Defect],
    turned: &finish::Turned,
) -> Result<(), Stop> {
    let Some((folder, _)) = &f.o.save else {
        return Ok(());
    };
    let name = |n: &str| [&folder[..], b"/", n.as_bytes()].concat();
    let at = |v: u32| turned.codes.get(c.place_of[v as usize] as usize);
    let map: Vec<f32> = (0..c.given as u32)
        .map(|v| at(v).copied().unwrap_or(0.0))
        .collect();
    values::write_values(p, &g.surface, &map, &name("orientation_changes"))?;
    let mut s = g.surface.clone();
    s.mesh = Arc::new(Mesh::new(c.original.len(), c.faces.clone()));
    values::write_values(p, &s, &turned.codes, &name("orientation_changes2"))?;
    let mut map = vec![0f32; c.original.len()];
    for &v in all.iter().flat_map(|d| &d.border) {
        if let Some(to) = map.get_mut(c.place_of[v as usize] as usize) {
            *to = -1.0;
        }
    }
    values::write_values(p, &s, &map, &name("borders"))?;
    s.position = columns(&c.sphere);
    write::mris_write(p, &s, &name("new_sphere"))?;
    Ok(())
}

/// The corrected inflated surface (`-wi`): each vertex where the inflated surface has it. FreeSurfer writes the positions the crossings
/// are looked for on, under the same name (FS-2206).
fn write_inflated(
    p: &mut Process,
    f: &Files,
    out: &mut Surface,
    c: &Corrected,
) -> Result<(), Stop> {
    let o = f.o;
    p.note(
        &FS_2206,
        "-wi: the positions under the inflated surface's name",
    );
    if p.mode().reproduce() {
        out.position = columns(&c.current);
    } else {
        let mut other = Surface {
            mesh: Arc::new(Mesh::new(c.given, Vec::new())),
            ..out.clone()
        };
        if positions::read_vertex_positions(p, &mut other, &o.inflated)? != 0 {
            return Ok(());
        }
        let at = fours(&other.position);
        let middle = |[a, b]: [u32; 2]| -> Four {
            let (a, b) = (at[a as usize], at[b as usize]);
            std::array::from_fn(|k| (a[k] + b[k]) / 2.0)
        };
        out.position = columns(&c.was.iter().map(|&w| middle(w)).collect::<Vec<_>>());
    }
    let file = f.surface(&[&o.inflated[..], &o.suffix].concat());
    let file = cut(p, file, 299);
    p.put_err(&[b"writing corrected surface to ", &file[..], b"...\n"].concat());
    write::mris_write(p, out, &file)?;
    Ok(())
}
