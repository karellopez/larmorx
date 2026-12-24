// SPDX-License-Identifier: Apache-2.0
//! The defects of FreeSurfer's surface files (`specs/freesurfer-surfio.md` §73 to §86) in both modes: what larmorx gives by
//! default, what `reproduce` gives, and the notice of each. (The bytes of whole results: `golden_surf.rs`.)

mod surf_files;

use std::path::PathBuf;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::{Surface, names, positions, read, write};
use surf_files::*;

/// A folder of a test's own.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("larmorx-surf-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("a temporary folder");
        Dir(d)
    }

    /// A file of these bytes; its name.
    fn file(&self, name: &str, bytes: &[u8]) -> Vec<u8> {
        std::fs::write(self.0.join(name), bytes).expect("a file");
        self.name(name)
    }

    fn name(&self, name: &str) -> Vec<u8> {
        self.0
            .join(name)
            .to_string_lossy()
            .into_owned()
            .into_bytes()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn process(mode: UpstreamDefects) -> Process {
    Process::silent(Environment::new(), mode)
}

/// The defects a run noted.
fn noted(p: &Process) -> Vec<&'static str> {
    p.notices().as_slice().iter().map(|n| n.defect.id).collect()
}

/// A file read in a mode: the surface or how the program ended, and the defects noted.
fn surface(
    name: &[u8],
    mode: UpstreamDefects,
) -> (Result<Option<Surface>, Stop>, Vec<&'static str>) {
    let mut p = process(mode);
    let s = read::mris_read(&mut p, name, true);
    let ids = noted(&p);
    (s, ids)
}

fn given(r: Result<Option<Surface>, Stop>) -> Surface {
    r.expect("not the end").expect("a surface")
}

#[test]
fn a_lone_triangle_of_a_quadrangle_file_is_kept() {
    let d = Dir::new("lone");
    let at = octahedron(10.0).0;
    // the numbers of a quadrangle decide its diagonal: with these, the first triangle of each has a vertex twice
    let lone = [[0, 1, 1, 4], [1, 2, 2, 4], [2, 3, 3, 4]];
    let f = d.file(
        "lh.x",
        &quadrangles(&at, &lone, Form::Floats, &tags(0, 1, false)),
    );
    let (s, ids) = surface(&f, Fix);
    assert_eq!(given(s).mesh.faces().len(), 3);
    assert!(ids.contains(&"FS-353"));
    let (s, ids) = surface(&f, Reproduce);
    assert!(given(s).mesh.faces().len() < 3);
    assert!(ids.contains(&"FS-353"));
}

#[test]
fn a_long_creator_line_is_read_to_its_end() {
    let d = Dir::new("creator");
    let shape = octahedron(10.0);
    let f = d.file(
        "lh.x",
        &triangles_by(&shape, &("w".repeat(300) + "\n\n"), &tags(0, 1, false)),
    );
    let (s, ids) = surface(&f, Fix);
    assert_eq!(given(s).position.len(), 6);
    assert!(ids.contains(&"FS-354"));
    // the line's text as counts: more than any file of this size holds
    let (s, ids) = surface(&f, Reproduce);
    assert!(s.is_err() && ids.contains(&"FS-354"));
    // 199 bytes and the newline after them are within FreeSurfer's reading
    let f = d.file(
        "lh.y",
        &triangles_by(&shape, &("w".repeat(199) + "\n\n"), &[]),
    );
    let (s, ids) = surface(&f, Fix);
    assert_eq!(
        (given(s).position.len(), ids.contains(&"FS-354")),
        (6, false)
    );
}

#[test]
fn command_lines_of_impossible_lengths() {
    let d = Dir::new("commands");
    let o = octahedron(10.0);
    let minus = d.file(
        "lh.a",
        &triangles(&o, &[command("abc", Some(-1)), tags(0, 1, false)].concat()),
    );
    let (s, ids) = surface(&minus, Fix);
    assert_eq!(
        (s.err(), ids.contains(&"FS-346")),
        (Some(Stop::Exit(251)), true)
    );
    let (s, _) = surface(&minus, Reproduce);
    assert_eq!(given(s).commands, [b"abc"]);
    let low = d.file(
        "lh.b",
        &quadrangles(&o.0, &QUADS, Form::Floats, &command("abc", Some(-2))),
    );
    assert_eq!(surface(&low, Fix).0.err(), Some(Stop::Exit(254)));
    let (s, ids) = surface(&low, Reproduce);
    assert_eq!(
        (s.err(), ids.contains(&"FS-348")),
        (Some(Stop::Exit(139)), true)
    );
    let full = [tags(0, 1, false), command("a", None).repeat(999)].concat();
    let f = d.file("lh.c", &triangles(&o, &full));
    assert_eq!(given(surface(&f, Fix).0).commands.len(), 1000);
    let more = [full, command("a", None)].concat();
    let f = d.file("lh.d", &triangles(&o, &more));
    for mode in [Fix, Reproduce] {
        let (s, ids) = surface(&f, mode);
        assert_eq!(
            (s.err(), ids.contains(&"FS-347")),
            (Some(Stop::Exit(254)), true)
        );
    }
}

#[test]
fn a_vertex_of_256_faces() {
    let d = Dir::new("faces");
    let f = d.file("lh.x", &triangles(&fan(255), &tags(0, 1, false)));
    assert_eq!(given(surface(&f, Fix).0).mesh.corners().longest(), 255);
    let f = d.file("lh.y", &triangles(&fan(256), &tags(0, 1, false)));
    let (s, ids) = surface(&f, Fix);
    assert!(s.expect("no end").is_none() && ids.contains(&"FS-147"));
    let (s, ids) = surface(&f, Reproduce);
    assert_eq!(given(s).mesh.corners().longest(), 256);
    assert!(ids.contains(&"FS-147"));
}

#[test]
fn a_quadrangle_outside_the_surface() {
    let d = Dir::new("outside");
    let at = octahedron(10.0).0;
    let f = d.file(
        "lh.x",
        &quadrangles(&at, &[[0, 1, 2, 9], [0, 1, 2, 3]], Form::Floats, &[]),
    );
    let (s, ids) = surface(&f, Fix);
    assert!(s.expect("no end").is_none() && ids.contains(&"FS-352"));
    assert_eq!(surface(&f, Reproduce).0.err(), Some(Stop::Exit(139)));
}

#[test]
fn long_names() {
    // no file: the names are only looked at
    let long = [b"./".repeat(511), b"lh.x".to_vec()].concat();
    let mut p = process(Reproduce);
    assert_eq!(
        read::mris_read(&mut p, &long, true).err(),
        Some(Stop::Exit(134))
    );
    assert!(noted(&p).contains(&"FS-126"));
    let mut p = process(Fix);
    assert!(
        read::mris_read(&mut p, &long, true)
            .expect("no end")
            .is_none()
    );
    assert!(noted(&p).contains(&"FS-126"));
    let mut p = process(Fix);
    names::file_name_type(&mut p, &b"x".repeat(1024));
    assert_eq!(noted(&p), ["FS-356"]);
}

#[test]
fn a_file_that_ends_in_its_numbers() {
    let d = Dir::new("ends");
    let whole = triangles(&octahedron(10.0), &tags(0, 1, false));
    let f = d.file("lh.x", &whole[..29 + 8 + 65]);
    let (s, ids) = surface(&f, Fix);
    let s = given(s);
    // the file holds the last vertex's x and one byte of its y
    assert_eq!(s.position.at(5), [3.078125, 0.0, 0.0]);
    assert!(ids.contains(&"FS-167") && ids.contains(&"FS-49"));
    // counts beyond anything the file could hold ask for no memory
    let mut huge = whole.clone();
    huge[29..33].copy_from_slice(&int(i32::MAX));
    let f = d.file("lh.y", &huge);
    assert_eq!(surface(&f, Fix).0.err(), Some(Stop::Exit(254)));
}

#[test]
fn the_same_surface_read_again_from_its_own_file() {
    let d = Dir::new("again");
    let o = octahedron(10.0);
    let f = d.file("lh.a", &triangles(&o, &tags(0, 1, true)));
    let s = given(surface(&f, Fix).0);
    let mut p = process(Fix);
    let g = d.name("rh.b");
    assert_eq!(write::mris_write(&mut p, &s, &g), Ok(0));
    let t = given(surface(&g, Fix).0);
    assert_eq!(
        (&t.position, &t.mesh, &t.commands),
        (&s.position, &s.mesh, &s.commands)
    );
    assert_eq!((t.hemisphere.code(), &t.geometry), (1, &s.geometry));
    let c = read::counts(&mut p, &g)
        .expect("no end")
        .expect("a surface");
    assert_eq!((c.vertices, c.faces, c.edges, c.euler()), (6, 8, 12, 2));
    let alone = positions::read_vertices_only(&mut p, &g).expect("no end");
    assert_eq!(alone.as_ref(), Some(&s.position));
    // the folder of a file name without a folder is the surface's
    let mut u = s.clone();
    assert_eq!(
        positions::read_vertex_positions(&mut p, &mut u, b"lh.a"),
        Ok(0)
    );
}
