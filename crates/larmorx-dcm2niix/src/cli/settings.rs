// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The user's own defaults, `~/.dcm2nii.ini` (`readIniFile`, `saveIniFile`, `nii_dicom_batch.cpp`). On
//! Windows the original keeps them in the registry; larmorx in the same file, in the user's folder.

use std::fs;

use larmorx_core::cscan::strtol10;

use super::Call;
use crate::series::Sidecar;

/// The file's settings: a name, `=`, a value to the end of the line. The first line of another form ends
/// it.
fn entries(text: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.iter().position(|&b| b == b'=').filter(|&at| at > 0) {
        let (name, value) = (&rest[..at], &rest[at + 1..]);
        let end = value.iter().position(|&b| b == b'\n');
        let end = end.unwrap_or(value.len());
        if end == 0 {
            break;
        }
        out.push((name, &value[..end]));
        rest = value[end..].trim_ascii_start();
    }
    out
}

pub(super) fn read(call: &mut Call) {
    let Ok(text) = fs::read(&call.settings_file) else {
        return;
    };
    for (name, value) in entries(&text) {
        let number = strtol10(value).0 as i32;
        match name {
            b"isGZ" => call.gz = number != 0,
            b"isMaximize16BitRange" => call.range = number,
            b"isBIDS" => {
                call.options.sidecar = if number != 0 {
                    Sidecar::Beside
                } else {
                    Sidecar::None
                }
            }
            b"filename" => call.options.name = String::from_utf8_lossy(value).into_owned(),
            _ => {}
        }
    }
}

/// Writes the file; whether it could.
pub(super) fn save(call: &Call) -> bool {
    let sidecar = call.options.sidecar;
    let text = format!(
        "isGZ={}\nisMaximize16BitRange={}\nisBIDS={}\nfilename={}\n",
        u8::from(call.gz),
        call.range,
        u8::from(matches!(sidecar, Sidecar::Beside | Sidecar::Only)),
        call.options.name,
    );
    fs::write(&call.settings_file, text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file() {
        let text = b"isGZ=1\n\n  filename=%f %s \nother=\nisBIDS=0\n";
        let its = entries(text);
        assert_eq!(its, [(&b"isGZ"[..], &b"1"[..]), (b"filename", b"%f %s ")]);
        assert!(entries(b"=1\n").is_empty());
        assert_eq!(entries(b"no line=x"), [(&b"no line"[..], &b"x"[..])]);
    }
}
