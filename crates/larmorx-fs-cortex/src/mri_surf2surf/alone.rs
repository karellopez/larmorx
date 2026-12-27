// SPDX-License-Identifier: Apache-2.0
//! `--proj-norm` and `--proj-surf` (spec §10): a surface moved along its normals and written, all at once.

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_1915, FS_1917};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, fours};
use larmorx_fs_surf::{Shape, Surface, read, write};

use super::values::project;
use crate::files;
use crate::speech::{CRASHED, refuse, say, told};

fn end(status: Result<i32, Stop>) -> Stop {
    match status {
        Ok(status) => Stop::Exit(status),
        Err(stop) => stop,
    }
}

fn surface(p: &mut Process, name: &[u8]) -> Result<(Surface, Vec<Four>), Stop> {
    let s = read::mris_read(p, name, true)?.ok_or(Stop::Exit(1))?;
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    shape.measure_normals_alone(p);
    Ok((s, shape.normal))
}

/// `--proj-norm <surface> <mm> <out>`.
pub(super) fn along_normals(p: &mut Process, words: &[Vec<u8>]) -> Stop {
    let mut go = || {
        let (mut s, normal) = surface(p, &words[0])?;
        let far = sscanf_f64(&words[1]).unwrap_or(0.0) as f32;
        project(&mut s, &normal, |_| far);
        write::mris_write(p, &s, &words[2]).map(|status| status & 0xff)
    };
    end(go())
}

/// `--proj-surf <surface> <values> <scale> <out>`.
pub(super) fn by_values(p: &mut Process, option: &[u8], words: &[Vec<u8>]) -> Stop {
    let mut go = || {
        if words.len() < 4 && !told(p, &FS_1915, "FreeSurfer's crash", "an error") {
            say(p, &[b"ERROR: ", option, b" flag needs 4 arguments"]);
            return Err(Stop::Exit(255));
        }
        let (mut s, normal) = surface(p, &words[0])?;
        let read = files::whole(p, &words[1])?;
        let m = read.ok_or(Stop::Exit(1))?;
        let n = s.position.len();
        if m.geom.width as usize != n {
            let text = format!("ERROR: dimension mismatch {n} {}", m.geom.width);
            return Err(refuse(p, &[text.as_bytes()]));
        }
        let scale = sscanf_f64(&words[2]).unwrap_or(0.0);
        say(p, &[b"proj scale ", &sprintf_f64(b"%lf", scale)]);
        let far = files::first_frame(&m);
        for (v, n) in normal.iter().enumerate() {
            let d = f64::from(far[v]) * scale;
            let at = s.position.at(v);
            let to = |k: usize| (f64::from(at[k]) + d * f64::from(n[k])) as f32;
            s.position.set(v, std::array::from_fn(to));
        }
        let Some(out) = words.get(3) else {
            return Err(CRASHED);
        };
        if write::mris_write(p, &s, out)? == 0 {
            return Ok(0);
        }
        Ok(i32::from(!told(p, &FS_1917, "status 0", "status 1")))
    };
    end(go())
}
