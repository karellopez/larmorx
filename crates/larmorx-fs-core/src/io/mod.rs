// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's file helpers (`fs.io`), a clean room of `specs/freesurfer-io.md` part 1
//! (§1 to §9): C streams and znz files as FreeSurfer reads and writes them (§1), the readers of
//! one big-endian number (§2, §3) and its writers (§4), the file-name helpers (§5) and file tests
//! (§6), the tab-separated tables (§7), the byte swaps of a buffer and the zeroed allocation that
//! ends the program (§8), with the defects §9.4 indexes as D13 switches; and part 2 (§10 to §18):
//! the tags on C streams and znz files and the matrix tags ([`tags`]), the binary colour tables
//! ([`ctabbin`]), the tags of an `.mgz` and of FreeSurfer's NIfTI extension with a volume
//! geometry's stored form ([`fstags`]), and §17.1's numbers cut by the end of the file
//! ([`slots`]), with the defects §18.4 indexes; and part 3 (§19 to §24): NumPy `.npy` files read
//! as volumes ([`npy`]), two helpers over gifticlib's GIFTI structures ([`gii`], on the main
//! package's `larmorx_io::gifti`), the diffusion files, names and gradient spaces ([`dti`]), with
//! the defects §24.4 indexes; and part 4 (§25 to §33): the volume format probe, the formats'
//! numbers and words, `mri_identify` and its format tests, the stem helpers, Bruker's study
//! folders, GE Signa's header test ([`format`]) and the DICOM format probe ([`dicomid`]), with the
//! defects §33.4 indexes; and part 5 (§34 to §39): the mosaics ([`mosaic`]) and MATLAB's `.mat`
//! files ([`matlab`] the writers, [`matread`] the readers), with the defects §39.4 indexes; and
//! part 6 (§40 to §47): MGH and MGZ volumes and the tags after their data ([`mgh`]), a volume read
//! by its name ([`mriread`]), FreeSurfer's `.xfm` reader ([`xfmfile`]) and registration files
//! ([`register`]), with the defects §47.4 indexes; and part 7 (§48 to §55): Bruker ParaVision studies
//! ([`bruker`]), with the defects §55.4 indexes; and part 8 (§56 to §64): FreeSurfer's 2-D images
//! ([`image`]), with the defects §64.4 indexes; and volumes written: by their names, by type and by
//! frame ([`mriwrite`], §84 and §88), as MGH and MGZ with their tags ([`mghwrite`], part 13, §90 to
//! §92); and NIfTI files and pairs written ([`niiwrite`], part 14, §93 to §96) and read
//! ([`niiread`], part 15, §97 to §99; the header's fields in [`niiheader`]), with the defects §86.4,
//! §89.4, §92.4, §94.4 and §99.4 index; ANALYZE pairs and series ([`analyze`], [`analyzewrite`],
//! part 16, §101 and §102), COR folders ([`cor`], §104), bshort and bfloat volumes ([`bvolume`], §105; part
//! 19), volumes read whole ([`conformed`] with [`mriread`], parts 30 and 31) and GCA morphs read as volumes ([`morphs`], part 33, §142). The rest of the
//! registration files ([`regfile`], §75) is here too; the text colour tables, labels and point sets
//! (parts 9 to 12) are [`crate::labels`].
//! FreeSurfer runs none of these parts on threads (§1, §10, §19, §25, §34, §40, §48, §56, §84, §88,
//! §90).
//!
//! The streams are larmorx's own models of the C library's and zlib 1.2.11's behaviour as the
//! spec states it: [`CFile`] a C stream (`fopen`, `fread`, `fwrite`, `ftell`, `feof`, `ferror`),
//! [`GzFile`] zlib's `gzFile` (`gzopen`, `gzread`, `gzwrite`, `gzeof`; the deflate data through
//! `larmorx_core::zlib`, zlib's own compressor and decompressor), [`ZnzFile`] the two behind
//! FreeSurfer's znz interface. `errno` values are Linux's on every platform ([`errno_of`]).

pub mod analyze;
pub mod analyzewrite;
mod blocks;
pub mod bruker;
pub mod bvolume;
pub mod conformed;
pub mod cor;
pub mod cstream;
pub mod ctabbin;
pub mod curv;
pub mod dicomid;
pub mod dti;
pub mod format;
pub mod fstags;
pub mod gii;
pub mod gz;
pub mod image;
mod inflate;
pub mod matlab;
pub mod matread;
pub mod mgh;
pub mod mghwrite;
pub mod morphs;
pub mod mosaic;
pub mod mriread;
pub mod mriwrite;
pub mod names;
pub mod niiheader;
pub mod niiread;
pub mod niiwrite;
pub mod npy;
pub mod numbers;
mod pargz;
mod quickgz;
pub mod regfile;
pub mod register;
pub mod slots;
pub mod swapbuf;
pub mod tags;
mod tailgz;
pub mod transform;
pub mod tsv;
pub mod whole;
pub mod xfmfile;
pub mod znz;

pub use bruker::{AcqpTimes, BrukerTransform, D3proc};
pub use cstream::CFile;
pub use dicomid::{FreeSurferCtn, IoState};
pub use format::ftype;
pub use fstags::{FsTags, NameField, ScanParams, StoredFrame, StoredGeom};
pub use gz::GzFile;
pub use image::Image;
pub use matread::{MatData, MatFile, MatlabContents};
pub use slots::Slots;
pub use tsv::Tsv;
pub use znz::ZnzFile;

/// Linux's `errno` numbers the module uses.
pub mod errno {
    pub const ENOENT: i32 = 2;
    pub const EIO: i32 = 5;
    pub const EBADF: i32 = 9;
    pub const ENOMEM: i32 = 12;
    pub const EACCES: i32 = 13;
    pub const EEXIST: i32 = 17;
    pub const ENOTDIR: i32 = 20;
    pub const EISDIR: i32 = 21;
    pub const EINVAL: i32 = 22;
    pub const ENOSPC: i32 = 28;
    pub const ERANGE: i32 = 34;
    pub const ENAMETOOLONG: i32 = 36;
    pub const ELOOP: i32 = 40;
}

/// A failure's `errno` as Linux numbers it (§1, §9.5): the system's own number on Linux, the
/// platform's mapped to Linux's elsewhere.
pub fn errno_of(e: &std::io::Error) -> i32 {
    #[cfg(target_os = "linux")]
    if let Some(n) = e.raw_os_error() {
        return n;
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    if let Some(n) = e.raw_os_error() {
        // the BSD numbers that differ from Linux's (macOS)
        return match n {
            62 => errno::ELOOP,
            63 => errno::ENAMETOOLONG,
            n => n,
        };
    }
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => errno::ENOENT,
        K::PermissionDenied => errno::EACCES,
        K::AlreadyExists => errno::EEXIST,
        K::NotADirectory => errno::ENOTDIR,
        K::IsADirectory => errno::EISDIR,
        K::InvalidFilename => errno::ENAMETOOLONG,
        K::InvalidInput => errno::EINVAL,
        K::OutOfMemory => errno::ENOMEM,
        K::StorageFull => errno::ENOSPC,
        _ => errno::EIO,
    }
}
