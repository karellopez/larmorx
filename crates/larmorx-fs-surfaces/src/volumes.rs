// SPDX-License-Identifier: Apache-2.0
//! Volumes read and written by these programs in every format there is: those of [`larmorx_fs_core`], and AFNI's, GDF, NRRD, GIFTI and MINC
//! files ([`AnyFormat`]).

use larmorx_fs_core::clib::glob::file_name_from_wildcard;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;

/// Whether a file's name has the ending of a format that the core library leaves to [`AnyFormat`].
fn is_other(name: &[u8]) -> bool {
    let file = name.split(|&b| b == b'#' || b == b'@').next();
    let end = file.and_then(|f| f.rsplit(|&b| b == b'.').next());
    let end = end.unwrap_or_default().to_ascii_lowercase();
    let known: [&[u8]; 7] = [b"brik", b"head", b"gdf", b"nrrd", b"nhdr", b"mnc", b"gii"];
    known.contains(&&end[..])
}

/// `MRIread(name)`: the volume, its voxels that are not finite set to 0; none after the reader's messages.
pub(crate) fn read_whole(p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
    let file = file_name_from_wildcard(name);
    if file != name && !is_other(&file) {
        return p.mri_read_whole(name);
    }
    let mut m = p.read_volume(&file, ftype::UNKNOWN, true)?;
    if let Some(m) = &mut m {
        p.mri_remove_nans(m);
    }
    Ok(m)
}

/// `MRIwrite(volume, name)`: the status; `frame`: the one to write, or -1.
pub(crate) fn write(p: &mut Process, m: &mut Mri, name: &[u8], frame: i32) -> Result<i32, Stop> {
    if is_other(name) {
        return p.write_named(m, name);
    }
    p.mri_write(m, name, frame)
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects::Fix;
    use larmorx_fs_core::Environment;
    use larmorx_fs_core::mri::types;

    use super::*;

    /// A small volume written and read in three formats, of which one is not the core library's: the same voxels.
    #[test]
    fn written_and_read() {
        let sink = || Box::new(std::io::sink());
        let mut p = Process::new(Environment::new(), Fix, sink(), sink());
        let folder = std::env::temp_dir().join(format!("larmorx-volumes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for ending in ["mgz", "mnc", "nii.gz"] {
            let mut m = p.mri_alloc(5, 4, 3, types::UCHAR, 1, true).unwrap();
            let voxels: Vec<u8> = (0..60).map(|i| (i * 7 % 256) as u8).collect();
            m.voxels = Some(voxels.clone());
            let name = folder.join(format!("v.{ending}"));
            let name = name.to_str().unwrap().replace('\\', "/").into_bytes();
            assert_eq!(write(&mut p, &mut m, &name, 0).unwrap(), 0, "{ending}");
            let mut m = read_whole(&mut p, &name).unwrap().expect(ending);
            let sum: f32 = (0..60)
                .map(|i| {
                    let v = p.mri_get_vox_val(&mut m, i % 5, i / 5 % 4, i / 20, 0, 0);
                    (v.unwrap() - f32::from(voxels[i as usize])).abs()
                })
                .sum();
            assert_eq!(sum, 0.0, "{ending}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
