// SPDX-License-Identifier: Apache-2.0
//! `avi2talxfm` (`specs/freesurfer-classic-small.md` §4): a transform between two volumes' voxels, as the registration
//! before it leaves one, made a `talairach.xfm`. FreeSurfer's script goes through text files in a temporary folder; here
//! the same texts stay in memory.

use std::io::Write;

use larmorx_core::defects::FS_1277;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use crate::mri_info;
use crate::mri_matrix_multiply::{Given, fsl_product};
use crate::script::reason;
use crate::transform::apart;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let [_, input, target, voxels, output] = argv else {
        p.put_out(b"av2talxfm InVol Targ Vox2Vox XFMOut\n");
        return Ok(1);
    };
    if argv[1..]
        .iter()
        .any(|w| w.is_empty() || w.iter().any(|c| b" \t\n*?[]{}~$`\"'".contains(c)))
    {
        p.note(
            &FS_1277,
            "every name as given (FreeSurfer's script reads them again as shell words)",
        );
    }
    // (the target's header is read first)
    let target_text = scanner(p, target)?;
    let input_text = scanner(p, input)?;
    let voxels_text = without_comments(p, voxels);
    let files = [
        Given {
            name: target,
            text: &target_text,
            inverted: false,
        },
        Given {
            name: voxels,
            text: &voxels_text,
            inverted: true,
        },
        Given {
            name: input,
            text: &input_text,
            inverted: true,
        },
    ];
    let rows = fsl_product(p, &files)?;
    let mut text =
        b"MNI Transform File\n% avi2talxfm\n\nTransform_Type = Linear;\nLinear_Transform = \n"
            .to_vec();
    if let Some(rows) = rows {
        for (k, row) in rows.split_inclusive(|&c| c == b'\n').take(3).enumerate() {
            text.extend_from_slice(row.trim_ascii_end());
            text.extend_from_slice(if k == 2 { b";\n" } else { b"\n" });
        }
    } else {
        // (the script goes on without the file of the product)
        p.put_err(
            b"head: cannot open '/tmp/tmp.XXXXXX/X.fsl' for reading: No such file or directory\n",
        );
    }
    if let Err(what) = replaced(p, output, &text) {
        p.put_err(&[&output[..], b": ", what.as_bytes(), b".\n"].concat());
        return Ok(1);
    }
    p.put_out(b"avi2talxfm done\n");
    Ok(0)
}

/// A volume's matrix from voxels to scanner coordinates, as `mri_info --vox2ras` writes it; what else it says is said.
fn scanner(p: &mut Process, volume: &[u8]) -> Result<Vec<u8>, Stop> {
    let words = [&b"mri_info"[..], b"--vox2ras", volume].map(<[u8]>::to_vec);
    let (status, out, err) = apart(p, |q| {
        q.progname = b"mri_info".to_vec();
        mri_info::program(q, &words).unwrap_or_else(Stop::status)
    });
    p.put_err(&err);
    if status != 0 {
        p.put_out(&out);
        return Ok(Vec::new());
    }
    Ok(out)
}

/// The lines of a file that hold no `#`; none of a file that cannot be read, after `cat`'s message.
fn without_comments(p: &mut Process, name: &[u8]) -> Vec<u8> {
    let text = match std::fs::read(path_of(name)) {
        Ok(text) => text,
        Err(e) => {
            // (Windows says of a folder that it may not be read)
            let what = if path_of(name).is_dir() {
                "Is a directory"
            } else {
                reason(&e)
            };
            p.put_err(&[b"cat: ", name, b": ", what.as_bytes(), b"\n"].concat());
            return Vec::new();
        }
    };
    text.split_inclusive(|&c| c == b'\n')
        .filter(|line| !line.contains(&b'#'))
        .flatten()
        .copied()
        .collect()
}

/// The output made anew, or the system's words for why it cannot be.
fn replaced(p: &mut Process, name: &[u8], text: &[u8]) -> Result<(), &'static str> {
    let path = path_of(name);
    if path.is_dir() {
        p.put_err(&[b"rm: cannot remove '", name, b"': Is a directory\n"].concat());
        return Err("Is a directory");
    }
    let _ = std::fs::remove_file(&path);
    let mut file = std::fs::File::create(&path).map_err(|e| reason(&e))?;
    file.write_all(text).map_err(|e| reason(&e))
}
