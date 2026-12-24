// SPDX-License-Identifier: Apache-2.0
//! A file's image as the harness built from dcm2niix prints it
//! (`validation/investigations/dcm2niix/make_header_dump.py --image`): the NIfTI header's bytes and a hash
//! of each slice, loaded, scaled and turned.

use std::path::Path;

use larmorx_core::defects::{Notice, Notices};
use larmorx_dcm2niix::{
    DicomHeader, Image, Messages, NiftiHeader, Prefs, Volumes, complete_header, file_header,
    flip_rows, flip_slices, nifti, read_image, to_triplets,
};

/// A line of the listing, or what the program prints between two.
pub enum Shown {
    Line(String),
    Messages(Messages),
    Notices(Vec<Notice>),
}

/// The harness's hash.
pub fn mixed(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325 ^ bytes.len() as u64;
    for part in bytes.chunks(8) {
        let mut word = [0; 8];
        word[..part.len()].copy_from_slice(part);
        h = (h ^ u64::from_le_bytes(word)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 29;
    }
    h
}

fn header(name: &str, h: &NiftiHeader) -> Shown {
    let hex: String = h.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
    Shown::Line(format!("@ {name} {hex}"))
}

fn image(name: &str, h: &NiftiHeader, voxels: &[u8], out: &mut Vec<Shown>) {
    out.push(header(name, h));
    for (i, slice) in voxels.chunks(h.slice_bytes().max(1)).enumerate() {
        out.push(Shown::Line(format!("@ {name}[{i}] {:016x}", mixed(slice))));
    }
}

/// The image of the file at `path`; `before` is the valid file read before it.
pub fn file(
    path: &Path,
    d: &DicomHeader,
    before: &DicomHeader,
    volumes: Option<&Volumes>,
    prefs: &Prefs,
    kept: &mut Option<Image>,
) -> Vec<Shown> {
    let mut out = Vec::new();
    let mut log = Messages::default();
    let mut notices = Notices::new(prefs.defects);
    if let Some(mut h) = file_header(d, &mut log, &mut notices) {
        (h.dim[0], h.dim[3]) = (3, 8);
        let direction = complete_header(before, d, &mut h, true, prefs, &mut log);
        out.push(Shown::Messages(log));
        out.push(Shown::Line(format!("@ direction {direction}")));
        out.push(header("stack", &h));
    } else {
        out.push(Shown::Messages(log));
    }
    for (varies, name) in [(false, "image"), (true, "varies")] {
        let read = read_image(path, d, volumes, varies, prefs);
        out.push(Shown::Messages(read.messages));
        out.push(Shown::Notices(read.notices));
        let Some(mut read) = read.image else {
            out.push(Shown::Line(format!("@ {name} none")));
            continue;
        };
        if !varies {
            *kept = Some(read.clone());
        }
        let (h, voxels) = (&mut read.header, &mut read.voxels);
        image(name, h, voxels, &mut out);
        if varies {
            continue;
        }
        let mut log = Messages::default();
        flip_slices(h, voxels, prefs, &mut log);
        out.push(Shown::Messages(log));
        image("flipZ", h, voxels, &mut out);
        let mut log = Messages::default();
        flip_rows(h, voxels, prefs, &mut log);
        out.push(Shown::Messages(log));
        image("flipY", h, voxels, &mut out);
        if h.datatype == nifti::RGB24 {
            to_triplets(h, voxels);
            image("triplets", h, voxels, &mut out);
        }
    }
    out
}
