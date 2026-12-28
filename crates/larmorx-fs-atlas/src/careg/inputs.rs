// SPDX-License-Identifier: Apache-2.0
//! The input volumes and what masks them (§3.1, §3.2; `-T2MASK`, `-AMASK`: `specs/freesurfer-filter.md` §37).

use larmorx_core::defects::{FS_1486, FS_2320};
use larmorx_fs_core::Process;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;

use crate::ca::several;
use crate::cli::Settings;
use crate::em::program::{End, fatal, file_name, named};
use crate::em::{flash, intensity};
use crate::mgh::{Geometry, Place, Volume, kind};

/// `mri_ca_register: could not open <what> <name>.` and an empty line, status 255.
pub(crate) fn cannot_open(p: &mut Process, what: &str, name: &[u8]) -> End {
    p.errno = 0;
    let text = [
        format!("mri_ca_register: could not open {what} ").as_bytes(),
        name,
        b".\n",
    ]
    .concat();
    fatal(p, codes::NO_FILE, &text)
}

fn volume(p: &mut Process, name: &[u8], place: &Place, what: &str) -> Result<Mri, End> {
    match p.mri_read(&file_name(name, place), ftype::UNKNOWN, true)? {
        Some(m) => Ok(m),
        None => Err(cannot_open(p, what, name)),
    }
}

/// The inputs as the frames of one volume of the first's type and header, and each one's TR, flip angle
/// (radians) and TE.
pub(crate) fn read(
    p: &mut Process,
    names: &[Vec<u8>],
    place: &Place,
) -> Result<(Mri, Vec<flash::Sequence>), End> {
    let (mut all, mut sequences) = (None, Vec::new());
    for (f, name) in names.iter().enumerate() {
        named(p, "reading input volume '", name, "'...");
        let one = volume(p, name, place, "input volume")?;
        sequences.push([f64::from(one.tr), one.flip_angle, f64::from(one.te)]);
        all = Some(if names.len() == 1 {
            one
        } else {
            several::gather(p, all, one, f, names.len())?
        });
    }
    all.map(|m| (m, sequences)).ok_or(End::Status(1))
}

/// `-mask`, then `-T2MASK` or `-AMASK`: voxels of `input` set to 0.
pub(crate) fn mask(
    p: &mut Process,
    s: &Settings,
    input: &mut Mri,
    place: &Place,
) -> Result<(), End> {
    if let Some(name) = &s.mask {
        let mask = volume(p, name, place, "mask volume")?;
        below_white(input, &mask);
    }
    let Some(with) = &s.t2_mask else {
        return Ok(());
    };
    let segmentation = match &with.segmentation {
        Some(name) => Some(volume(p, name, place, "aparc+aseg volume")?),
        None => None,
    };
    let t2 = match p.mri_read(&file_name(&with.image, place), ftype::UNKNOWN, true)? {
        Some(m) => m,
        None => {
            // (FreeSurfer names the volume of `-mask` here, `(null)` without one)
            p.note(&FS_2320, "the T2 volume that cannot be read is named");
            let name = match (p.mode().reproduce(), &s.mask) {
                (false, _) => with.image.clone(),
                (true, Some(mask)) => mask.clone(),
                (true, None) => b"(null)".to_vec(),
            };
            return Err(cannot_open(p, "T2 mask volume", &name));
        }
    };
    match crate::t2mask::mask(p, input, &t2, segmentation.as_ref(), with.least, false)? {
        Some(status) => Err(End::Status(status)),
        None => Ok(()),
    }
}

/// §3.2: every voxel whose mask voxel is below 5 becomes 0, in every frame.
fn below_white(input: &mut Mri, mask: &Mri) {
    let keep = intensity::values(mask);
    let one = keep.len();
    let Some(voxels) = input.voxels.as_deref_mut() else {
        return;
    };
    let size = (input.bytes_per_vox as usize).max(1);
    let n = voxels.len() / size;
    if one == 0 || !n.is_multiple_of(one) {
        return;
    }
    for frame in voxels.chunks_mut(one * size) {
        for (v, &k) in frame.chunks_mut(size).zip(&keep) {
            if k < 5.0 {
                v.fill(0);
            }
        }
    }
}

/// §4.11's `-B`: the masked input blurred once, stored in its own type.
pub(crate) fn blur(p: &mut Process, input: &mut Mri, sigma: f64) {
    if input.kind == kind::USHRT {
        if p.mode().reproduce() {
            // FS-1486: FreeSurfer's convolution refuses a 16-bit unsigned volume
            if sigma.abs() >= f64::from(f32::EPSILON) {
                crate::descent::unsupported_ushort(p);
            }
            return;
        }
        p.note(
            &FS_1486,
            "a 16-bit unsigned input blurred as the other integer types (FreeSurfer leaves it unblurred)",
        );
    }
    intensity::blur(input, sigma);
}

/// The volume as the registration reads it: every frame's values as real numbers.
pub(crate) fn values(m: &Mri) -> Volume {
    let frames = m.nframes.max(1) as usize;
    let mut data = intensity::values(m);
    for f in 1..frames {
        data.extend(intensity::frame_values(m, f));
    }
    Volume {
        geometry: geometry(m),
        frames,
        kind: m.kind,
        tr: m.tr,
        flip: m.flip_angle as f32,
        te: m.te,
        ti: m.ti,
        data,
    }
}

/// The volume's place in space.
pub(crate) fn geometry(m: &Mri) -> Geometry {
    let g = &m.geom;
    Geometry {
        width: g.width,
        height: g.height,
        depth: g.depth,
        sizes: [g.xsize, g.ysize, g.zsize],
        cosines: [
            [g.x[0], g.x[1], g.x[2]],
            [g.y[0], g.y[1], g.y[2]],
            [g.z[0], g.z[1], g.z[2]],
        ],
        centre: [g.c[0], g.c[1], g.c[2]],
    }
}
