// SPDX-License-Identifier: Apache-2.0
//! A map on the sphere in a file (`specs/mrisp_paint.md` §3): a volume's slices or a picture's pages, a frame each.

use larmorx_core::defects::{FS_1614, FS_1615};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::map::Map;
use larmorx_fs_surf::shape::Shape;

use larmorx_fs_surf::images::{self, Pixel};

/// A map as its file has it.
pub(super) struct Chart {
    cols: usize,
    rows: usize,
    frames: usize,
    /// The numbers, a frame after the other.
    numbers: Vec<f32>,
    /// They are what the file's own numbers look like, which are of another kind.
    guessed: bool,
}

impl Chart {
    /// `MRISPread`: none after a message.
    pub fn read(p: &mut Process, name: &[u8]) -> Result<Option<Chart>, Stop> {
        if matches!(p.mri_identify(name), ftype::MGH | ftype::NII) {
            return Ok(Map::read(p, name)?.map(|m| Chart {
                cols: m.cols,
                rows: m.rows,
                frames: m.frames.len(),
                numbers: m.frames.concat(),
                guessed: false,
            }));
        }
        let Some(q) = images::read(p, name)? else {
            let t = [b"MRISPread(", name, b"): could not open file"].concat();
            p.error_printf(codes::NO_FILE, &t);
            return Ok(None);
        };
        Ok(Some(Chart {
            cols: q.cols,
            rows: q.rows,
            frames: q.frames,
            numbers: q.floats(),
            guessed: q.pixel != Pixel::Float,
        }))
    }

    /// Frame `k` alone as a map; `what`: the function that asks for it.
    pub fn frame(&self, p: &mut Process, k: i32, what: &str) -> Result<Map, Stop> {
        /// A block of this many bytes or more lies in memory by itself.
        const ALONE: usize = 128 << 10;
        let size = self.cols * self.rows;
        if self.guessed {
            if p.mode().fix() {
                p.note(&FS_1615, "an error");
                p.put_err(
                    format!("{what}: the map's image does not hold float values\n").as_bytes(),
                );
                return Err(Stop::Exit(1));
            }
            if size == 0 {
                p.note(&FS_1615, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_1615, "the bytes that exist, zeros past them");
        }
        let there = usize::try_from(k).is_ok_and(|k| k < self.frames);
        if !there {
            if p.mode().fix() {
                p.note(&FS_1614, "an error");
                let n = self.frames;
                p.put_err(
                    format!("{what}: the map has no frame {k} (it has {n} frames)\n").as_bytes(),
                );
                return Err(Stop::Exit(1));
            }
            if k < 0 && size * self.frames * 4 >= ALONE {
                p.note(&FS_1614, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_1614, "zeros");
        }
        let mut frame = vec![0f32; size];
        if there {
            let from = self.numbers.get(k as usize * size..).unwrap_or_default();
            frame.iter_mut().zip(from).for_each(|(to, &v)| *to = v);
        }
        Ok(Map {
            cols: self.cols,
            rows: self.rows,
            frames: vec![frame],
        })
    }
}

/// The first vertex whose angles on the sphere are no numbers.
pub(super) fn without_angles(s: &mut Shape) -> Option<usize> {
    s.measure_bounds();
    let c = s.bounds.centre;
    let far = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    let moved = f64::from(far) > 0.1;
    let r = s.mean_radius() as f32;
    s.at.iter().position(|q| {
        let [x, y, z] = std::array::from_fn(|k| if moved { q[k] - c[k] } else { q[k] });
        (y / r).is_nan() || (x / r).is_nan() || z.is_nan() || (r * r - z * z).is_nan()
    })
}
