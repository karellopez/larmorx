// SPDX-License-Identifier: Apache-2.0
//! `-curvs`, `-H`, `-K`, `-k1`, `-k2`, `-k1k2` (`specs/mris_curvature.md` §7): a program of its own, the curvatures of the surface as the
//! polyhedron it is, each a volume of one voxel a vertex.

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{FS_1609, FS_1610};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::threads::team;

/// FreeSurfer's names have room for this many bytes here.
const ROOM: usize = 2000;
/// The status of a program that its C library stops.
const ABORTED: i32 = 134;

/// What one of these options asks for.
#[derive(Clone, Debug)]
pub(super) struct Family<'a> {
    /// The option, in small letters.
    pub kind: Vec<u8>,
    pub surface: &'a [u8],
    pub hops: &'a [u8],
    /// The outputs' names but for their last part.
    pub base: &'a [u8],
}

pub(super) fn run(p: &mut Process, f: &Family) -> Result<i32, Stop> {
    let threads = p.io_threads().max(1);
    team(threads, || volumes(p, f, threads))
}

fn volumes(p: &mut Process, f: &Family, threads: usize) -> Result<i32, Stop> {
    let Some(surface) = read::mris_read(p, f.surface, true)? else {
        return Err(Stop::Exit(1));
    };
    let mut s = Shape::measured(p, &surface, threads)?;
    let hops = match sscanf_i32(f.hops) {
        Some(n) => n,
        None if p.mode().reproduce() => {
            p.note(&FS_1609, "0 for memory never written");
            0
        }
        None => {
            p.note(&FS_1609, "refused");
            let [kind, word] = [&f.kind[..], f.hops].map(String::from_utf8_lossy);
            let t =
                format!("mris_curvature: -{kind}: the neighbourhood size {word} is not a number\n");
            p.put_err(t.as_bytes());
            return Err(Stop::Exit(1));
        }
    };
    p.put_out(format!("nbrhdsize {hops}\n").as_bytes());
    s.set_hops(p, hops)?;
    let c = s.discrete_curvatures(p, false)?;
    let wanted: &[&str] = match &f.kind[..] {
        b"h" => &["H"],
        b"k" => &["K"],
        b"k1" => &["k1"],
        b"k2" => &["k2"],
        b"k1k2" => &["k1", "k2"],
        _ => &["H", "K", "k1", "k2"],
    };
    for (name, of) in [
        ("H", &c.mean),
        ("K", &c.gauss),
        ("k1", &c.first),
        ("k2", &c.second),
    ] {
        if !wanted.contains(&name) {
            continue;
        }
        let file = [f.base, b".", name.as_bytes(), b".mgz"].concat();
        if file.len() >= ROOM {
            if p.mode().reproduce() {
                p.note(&FS_1610, "FreeSurfer's abort");
                p.put_err(b"*** buffer overflow detected ***: terminated\n");
                return Err(Stop::Exit(ABORTED));
            }
            p.note(&FS_1610, "the whole name");
        }
        let mut m = p.mri_alloc_sequence(of.len() as i32, 1, 1, types::FLOAT, 1)?;
        m.voxels = Some(of.iter().flat_map(|v| v.to_le_bytes()).collect());
        let status = crate::volumes::write(p, &mut m, &file, -1)?;
        if status != 0 {
            return Err(Stop::Exit(status & 255));
        }
    }
    Ok(0)
}
