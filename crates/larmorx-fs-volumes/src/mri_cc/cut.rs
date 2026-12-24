// SPDX-License-Identifier: Apache-2.0
//! The fornix cut off a sagittal slice of the white matter (`specs/mri_cc.md` §3.4): two corners are
//! looked for along columns and rows, and what lies below the line between them goes.

use larmorx_core::defects::{FS_53, FS_1208, FS_1209};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

/// Where the searches end, and the last row that is cleared.
const END: i32 = 256;
/// The tallest and the widest slice on which they do.
const TALLEST: i32 = 258;
const WIDEST: i32 = 257;

/// A slice's voxels, on or not; none is outside it.
#[derive(Clone)]
struct On {
    width: i32,
    height: i32,
    voxels: Vec<bool>,
}

impl On {
    fn at(&self, x: i32, y: i32) -> bool {
        (0..self.width).contains(&x)
            && (0..self.height).contains(&y)
            && self.voxels[(y * self.width + x) as usize]
    }

    /// Each voxel inside the slice's edge as `is` says.
    fn map(&self, is: impl Fn(i32, i32) -> bool) -> On {
        let mut out = On {
            voxels: vec![false; self.voxels.len()],
            ..*self
        };
        for y in 1..self.height - 1 {
            for x in 1..self.width - 1 {
                out.voxels[(y * self.width + x) as usize] = is(x, y);
            }
        }
        out
    }

    fn cross(&self, x: i32, y: i32) -> [bool; 5] {
        [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]].map(|[a, b]| self.at(x + a, y + b))
    }

    /// The column from a row on.
    fn clear(&mut self, x: i32, from: i32) {
        if (0..self.width).contains(&x) {
            for y in from.max(0)..self.height.min(END) {
                self.voxels[(y * self.width + x) as usize] = false;
            }
        }
    }

    /// The next run of voxels down a column, its length; `y` goes past it.
    fn down(&self, x: i32, y: &mut i32) -> i32 {
        while *y < END && !self.at(x, *y) {
            *y += 1;
        }
        let from = *y;
        while *y < END && self.at(x, *y) {
            *y += 1;
        }
        *y - from
    }

    /// The next run of voxels along a row, one or two missing between them no matter.
    fn along(&self, x: &mut i32, y: i32) -> i32 {
        while *x < END && !self.at(*x, y) {
            *x += 1;
        }
        let from = *x;
        loop {
            while *x < END && self.at(*x, y) {
                *x += 1;
            }
            let end = *x;
            while *x < END && !self.at(*x, y) {
                *x += 1;
            }
            if *x - end > 2 || *x >= END {
                *x = end;
                return end - from;
            }
        }
    }
}

/// Cuts the slice around its seed; how many voxels stay.
pub fn cut(p: &mut Process, plane: &mut Mri, [zv, yv]: [i32; 2]) -> Result<i32, Stop> {
    let (w, h) = (plane.geom.width, plane.geom.height);
    if h > TALLEST || w > WIDEST {
        p.note(&FS_1209, "an error");
        let text = format!(
            "mri_cc: the white-matter path's fornix cut does not end on a sagittal slice of {w} x {h} voxels (its searches stop at voxel 256)\n"
        );
        p.put_err(text.as_bytes());
        return Err(Stop::Exit(1));
    }
    if h < END || w < END {
        // (FreeSurfer's searches go on past the slice, in the memory after it)
        p.note(
            &FS_53,
            "no voxels past the edges of a slice of fewer than 256",
        );
    }
    let mut fill = On {
        width: w,
        height: h,
        voxels: Vec::with_capacity((w * h) as usize),
    };
    for y in 0..h {
        for x in 0..w {
            let v = p.mri_get_vox_val(plane, x, y, 0, 0, 0)?;
            fill.voxels.push(p.nint(f64::from(v)) != 0);
        }
    }
    // closed: a voxel of a cross more, then one less
    let wide = fill.map(|x, y| fill.cross(x, y).contains(&true));
    let mut slice = wide.map(|x, y| !wide.cross(x, y).contains(&false));
    let (mut xl, mut xh, mut yl, mut yh) = (255, 0, 255, 0);
    for y in 0..h {
        for x in (0..w).filter(|&x| slice.at(x, y)) {
            (xl, xh) = (xl.min(x), xh.max(x));
            (yl, yh) = (yl.min(y), yh.max(y));
        }
    }
    if yh > yl + 50 {
        for x in 0..w {
            for y in yl + 40..h {
                slice.voxels[(y * w + x) as usize] = false;
            }
        }
    }
    let mut out = slice.clone();
    let mut old = 0;
    let mut last = 0;
    let [mut x1, mut y1, mut x2, mut y2] = [0; 4];
    let mut flag = 0;
    for x in (xl + (xh - xl) / 7..=xh - (xh - xl) / 4).rev() {
        let (mut y, mut edges) = (0, 0);
        while edges < 3 && y < h - 2 {
            let run = slice.down(x, &mut y);
            edges += i32::from(run > 1);
            if edges == 1 && run > 1 {
                if run >= 20 && x > xl + 15 && x < zv + 20 {
                    last = old;
                    if x1 < x {
                        (x1, y1) = (x, old);
                        out.clear(x, last);
                    }
                    flag = 2;
                } else {
                    last = y;
                }
                if y < yv - 3 {
                    edges -= 1;
                } else if run > 2 && x > xl + 15 && x < zv + 17 {
                    out.clear(x, y + 1);
                }
            }
            if run > 1 && edges > 1 && y < yh + 1 && y > yv + 15 {
                edges -= 1;
            }
        }
        if edges >= 2 && flag == 0 {
            flag = 1;
        } else if edges <= 1 && flag == 1 && x > xl + 13 {
            flag = 0;
            (x1, y1) = (x, old);
        }
        old = last;
    }
    // the second corner, by rows
    flag = 0;
    let mut before = None;
    let mut second = 0;
    for y in (yv..=yv + 20).rev() {
        let (mut x, mut edges, mut section) = (0, 0, 0);
        while x < w - 1 {
            let run = slice.along(&mut x, y);
            edges += i32::from(run >= 2);
            if edges == 1 {
                last = x;
                if section == 0 {
                    section = run;
                }
            }
            if edges == 2 {
                second = x - run;
            }
        }
        if edges >= 3 && flag == 0 {
            flag = 1;
        } else if edges <= 2 && flag == 1 {
            flag = 0;
            (x2, y2) = (old, y);
            if y2 <= yl + 20 {
                break;
            }
        } else if x2 == 0 {
            let grown = |p: &mut Process| {
                if before.is_none() {
                    p.note(&FS_1208, "0 for the row before the first");
                }
                4 * before.unwrap_or(0) < 3 * section
            };
            if section >= 19 || grown(p) {
                (x2, y2) = (old, y);
                if y2 <= yl + 22 {
                    break;
                }
            }
        }
        old = if edges >= 4 && second < x1 {
            second - 1
        } else {
            last
        };
        before = Some(section);
    }
    if x2 > 0 && x1 > xl + 8 && x1 > x2 && x1 < zv + 5 {
        let [[ax, ay], [bx, by]] = [[x2, y2], [x1, y1]];
        for x in ax..=bx {
            out.clear(x, ay + (by - ay) * (x - ax) / (bx - ax) + 1);
        }
    }
    let mut count = 0;
    for y in 0..h {
        for x in 0..w {
            let on = out.at(x, y);
            count += i32::from(on);
            p.mri_set_vox_val(plane, x, y, 0, 0, if on { 100.0 } else { 0.0 }, 0)?;
        }
    }
    Ok(count)
}
