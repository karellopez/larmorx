// SPDX-License-Identifier: Apache-2.0
//! NRRD files (`specs/freesurfer-io.md` §126), read by larmorx's port of NrrdIO ([`larmorx_io::nrrd`]).

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{
    FS_734, FS_735, FS_736, FS_737, FS_738, FS_739, FS_740, FS_741, Notices,
};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_io::nrrd::{Biff, LoadError, NRRD, Nrrd, load_with_errno, spaces, type_name};

/// A process's two streams.
pub(super) struct Told<'a>(pub &'a mut Process);

impl Streams for Told<'_> {
    fn out(&mut self, text: &str) {
        self.0.put_out(text.as_bytes());
    }
    fn err(&mut self, text: &str) {
        self.0.put_err(text.as_bytes());
    }
}

/// The samples' types: 8, 16, 32 and 64 bits, signed and unsigned, and floats.
mod sample {
    pub use larmorx_io::nrrd::types::{
        CHAR, FLOAT, INT, LLONG, SHORT, UCHAR, UINT, ULLONG, USHORT,
    };
}

/// `mriNrrdRead`.
pub(super) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
    let mut messages = Biff::new();
    let mut notices = Notices::new(p.mode());
    let (read, errno) = load_with_errno(name, &mut messages, &mut notices, &mut Told(p));
    for notice in notices.into_vec() {
        p.note(notice.defect, notice.detail);
    }
    if let Some(errno) = errno {
        p.errno = errno;
    }
    let quoted = [b"\"", name, b"\""].concat();
    let n = match read {
        Ok(n) => n,
        Err(LoadError::Exit { status, message }) => {
            p.put_err(&message);
            return Err(Stop::Exit(status));
        }
        Err(LoadError::Failed { .. }) => {
            p.put_err(&[b"mriNrrdRead: trouble reading ", &quoted[..], b":\n"].concat());
            p.put_err(&messages.get(NRRD).unwrap_or_default());
            return Ok(None);
        }
    };
    let fix = !p.mode().reproduce();
    if !(3..=4).contains(&n.dim) || n.space_dim != 3 {
        let (count, size) = (n.element_number(), n.element_size());
        let whole = count as u64 <= i32::MAX as u64 && size as u64 <= i32::MAX as u64;
        if !whole {
            p.note(
                &FS_740,
                if fix {
                    "printed whole"
                } else {
                    "their low 32 bits"
                },
            );
        }
        let shown = |v: usize| if fix { v as i64 } else { i64::from(v as i32) };
        let text = format!(
            " is a {}-dimensional nrrd of type {} ({})\nmriNrrdRead: the array contains {} elements, {} bytes in size\n",
            n.dim,
            n.type_,
            type_name(n.type_),
            shown(count),
            shown(size)
        );
        p.put_out(&[b"mriNrrdRead: ", &quoted[..], text.as_bytes()].concat());
        if let Some(content) = &n.content {
            p.put_out(&[b"mriNrrdRead: content: ", &content[..], b"\n"].concat());
        }
        p.error_printf(
            codes::UNSUPPORTED,
            b"Nrrd input of diffusion data not supported!",
        );
        return Ok(None);
    }
    for (i, (key, value)) in n.kvp.iter().enumerate() {
        let first = format!("mriNrrdRead: key:value {i} = ");
        p.put_out(&[first.as_bytes(), key, b":", value, b"\n"].concat());
    }
    let Some(kind) = kind_of(p, &n, &quoted)? else {
        return Ok(None);
    };
    let mut extent = [1i32; 4];
    for (k, to) in extent.iter_mut().enumerate().take(n.dim as usize) {
        let size = n.axis[k].size;
        *to = match i32::try_from(size) {
            Ok(size) => size,
            Err(_) if !fix => size as i32,
            Err(_) => {
                let text = format!("mriNrrdRead: axis {k} of ");
                let after = format!(" has {size} samples: more than a volume's extent can hold\n");
                p.note(&FS_739, "an error");
                p.put_err(&[text.as_bytes(), &quoted, after.as_bytes()].concat());
                return Ok(None);
            }
        };
    }
    let [w, h, d, frames] = extent;
    let mut m = p.mri_alloc_sequence(w, h, d, kind, frames)?;
    fill(p, &n, &mut m, w.max(1) as usize);
    let placed = match fix {
        true => place(p, &n, &mut m, &quoted)?,
        false => {
            place_as_freesurfer(p, &n, &mut m);
            true
        }
    };
    Ok(placed.then_some(m))
}

/// The samples of a type as numbers.
fn over<const N: usize>(data: &[u8], is: impl Fn([u8; N]) -> bool) -> bool {
    data.as_chunks::<N>().0.iter().any(|b| is(*b))
}

/// The volume's type: FreeSurfer's, or one that holds the samples it has.
fn kind_of(p: &mut Process, n: &Nrrd, quoted: &[u8]) -> Result<Option<i32>, Stop> {
    let data = n.data.as_deref().unwrap_or_default();
    let reproduce = p.mode().reproduce();
    let (kind, wider, odd) = match n.type_ {
        sample::CHAR => (types::UCHAR, types::SHORT, over::<1>(data, |b| b[0] > 127)),
        sample::UCHAR => (types::UCHAR, types::UCHAR, false),
        sample::SHORT => (types::SHORT, types::SHORT, false),
        sample::USHORT => {
            let odd = over::<2>(data, |b| b[1] > 127);
            (types::SHORT, types::INT, odd)
        }
        sample::INT => (types::INT, types::INT, false),
        sample::UINT => (types::INT, types::LONG, over::<4>(data, |b| b[3] > 127)),
        sample::LLONG => (types::LONG, types::LONG, false),
        sample::ULLONG => {
            let (words, _) = data.as_chunks::<8>();
            let large = words.iter().map(|b| u64::from_le_bytes(*b));
            if let Some(v) = large.clone().find(|&v| v > i64::MAX as u64) {
                p.note(&FS_735, if reproduce { "negative" } else { "an error" });
                if !reproduce {
                    let after = format!(
                        " holds the unsigned 64-bit sample {v}: more than a 64-bit signed voxel holds\n"
                    );
                    p.put_err(&[b"mriNrrdRead: ", quoted, after.as_bytes()].concat());
                    return Ok(None);
                }
            }
            (types::LONG, types::LONG, false)
        }
        sample::FLOAT => (types::FLOAT, types::FLOAT, false),
        other => {
            let name = type_name(other);
            let text = format!("mriNrrdRead: Unsupported type: {other} ({name})\n");
            p.put_out(text.as_bytes());
            return Ok(None);
        }
    };
    if odd {
        p.note(
            &FS_734,
            if reproduce {
                "their bytes"
            } else {
                "their values"
            },
        );
    }
    Ok(Some(if odd && !reproduce { wider } else { kind }))
}

/// The samples, in the file's order.
fn fill(p: &mut Process, n: &Nrrd, m: &mut Mri, width: usize) {
    let data = n.data.as_deref().unwrap_or_default();
    let to = m.voxels.as_deref_mut().unwrap_or_default();
    let long = matches!(n.type_, sample::LLONG | sample::ULLONG);
    if long {
        p.note(&FS_741, "one sample a voxel");
        if p.mode().reproduce() {
            // (each row's low halves, two to a voxel, then zeros)
            for (from, to) in data.chunks(8 * width).zip(to.chunks_mut(8 * width)) {
                to.fill(0);
                let from = from.as_chunks::<8>().0;
                for (a, b) in from.iter().zip(to.as_chunks_mut::<4>().0) {
                    b.copy_from_slice(&a[..4]);
                }
            }
            return;
        }
    }
    match (n.type_, m.kind) {
        (sample::CHAR, types::SHORT) => {
            let pairs = data.iter().zip(to.as_chunks_mut::<2>().0);
            pairs.for_each(|(a, b)| *b = i16::from(*a as i8).to_le_bytes());
        }
        (sample::USHORT, types::INT) => {
            let pairs = data
                .as_chunks::<2>()
                .0
                .iter()
                .zip(to.as_chunks_mut::<4>().0);
            pairs.for_each(|(a, b)| *b = u32::from(u16::from_le_bytes(*a)).to_le_bytes());
        }
        (sample::UINT, types::LONG) => {
            let pairs = data
                .as_chunks::<4>()
                .0
                .iter()
                .zip(to.as_chunks_mut::<8>().0);
            pairs.for_each(|(a, b)| *b = u64::from(u32::from_le_bytes(*a)).to_le_bytes());
        }
        _ => {
            let n = data.len().min(to.len());
            to[..n].copy_from_slice(&data[..n]);
        }
    }
}

/// The geometry as FreeSurfer takes it: the directions' diagonal, the axes by the space's name, the origin as centre.
fn place_as_freesurfer(p: &mut Process, n: &Nrrd, m: &mut Mri) {
    p.note(
        &FS_736,
        "the first voxel's place as the centre, the axes by the space's name",
    );
    let g = &mut m.geom;
    g.c = [0, 1, 2].map(|k| n.space_origin[k] as f32);
    g.ras_good_flag = 1;
    let size = |k: usize| n.axis[k].space_direction[k] as f32;
    [g.xsize, g.ysize, g.zsize] = [size(0), size(1), size(2)];
    let axes = match n.space {
        spaces::RAS => Some([1.0, 1.0]),
        spaces::LAS => Some([-1.0, 1.0]),
        spaces::LPS => Some([-1.0, -1.0]),
        _ => None,
    };
    if let Some([x, y]) = axes {
        [g.x, g.y, g.z] = [[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, 1.0]];
    }
}

/// The geometry the file states, in scanner coordinates.
fn place(p: &mut Process, n: &Nrrd, m: &mut Mri, quoted: &[u8]) -> Result<bool, Stop> {
    p.note(&FS_736, "the geometry the file states");
    let turn = match n.space {
        spaces::RAS => [1.0, 1.0, 1.0],
        spaces::LAS => [-1.0, 1.0, 1.0],
        _ => [-1.0, -1.0, 1.0],
    };
    let mut axes = [[0f32; 3]; 3];
    let mut sizes = [1f32; 3];
    for k in 0..3 {
        let v = n.axis[k].space_direction;
        if (0..3).any(|a| v[a].is_nan()) {
            p.note(&FS_738, "a size of 1 along the axis's own direction");
            axes[k][k] = [-1.0, -1.0, 1.0][k];
            continue;
        }
        let v = [0, 1, 2].map(|a| v[a] * turn[a]);
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if length == 0.0 {
            let text = format!("mriNrrdRead: axis {k} of ");
            let after = b" has a space direction of length 0\n";
            p.put_err(&[text.as_bytes(), quoted, after].concat());
            return Ok(false);
        }
        sizes[k] = length as f32;
        axes[k] = v.map(|v| (v / length) as f32);
    }
    let mut origin = [0, 1, 2].map(|k| n.space_origin[k] * turn[k]);
    if origin.iter().any(|v| v.is_nan()) {
        p.note(&FS_737, "an origin of 0");
        origin = [0.0; 3];
    }
    let g = &mut m.geom;
    [g.x, g.y, g.z] = axes;
    [g.xsize, g.ysize, g.zsize] = sizes;
    g.ras_good_flag = 1;
    p.p0_to_cras(g, origin[0], origin[1], origin[2])?;
    Ok(true)
}
