// SPDX-License-Identifier: Apache-2.0
//! `fname2stem` (`specs/freesurfer-small-scripts.md` §7): a file's name without its extension.

use larmorx_core::defects::{FS_1277, FS_2084};
use larmorx_fs_core::files::{is_separator, last_separator};
use larmorx_fs_core::{Process, Stop};

use crate::frame::{as_given, refuse};
use crate::shell::folder_of;

/// The extensions that are taken off.
const KNOWN: [&[u8]; 9] = [
    b"mgh", b"mgz", b"nii", b"nii.gz", b"img", b"bhdr", b"annot", b"m3z", b"gii",
];

/// A name without the first of the known extensions that it ends with. `capitals`: in capitals too.
fn without_extension(name: &[u8], capitals: bool) -> Option<&[u8]> {
    KNOWN.iter().find_map(|known| {
        let at = name.len().checked_sub(known.len() + 1)?;
        let (stem, end) = name.split_at(at);
        let same = end[0] == b'.'
            && if capitals {
                end[1..].eq_ignore_ascii_case(known)
            } else {
                &end[1..] == *known
            };
        (same && !stem.is_empty()).then_some(stem)
    })
}

/// The program.
pub(crate) fn fname2stem(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let [_, name] = argv else {
        p.put_out(include_bytes!("names.txt"));
        return Ok(1);
    };
    as_given(p, &argv[1..]);
    if name.starts_with(b"-") {
        p.note(&FS_1277, "every name as given");
    }
    let end = name.iter().rposition(|&c| !is_separator(c));
    let trimmed = &name[..end.map_or(0, |k| k + 1)];
    let last = last_separator(trimmed).map_or(trimmed, |k| &trimmed[k + 1..]);
    let folder = folder_of(name);
    let root = folder.len() == 1 && is_separator(folder[0]);
    let small = without_extension(last, false);
    let stem = small.or_else(|| without_extension(last, true));
    if root && (small.is_some() || last.is_empty()) {
        let reproduce = p.mode().reproduce();
        let told = ["a file in the root folder has its stem", "FreeSurfer's end"];
        p.note(&FS_2084, told[usize::from(reproduce)]);
        if reproduce {
            p.put_err(b"Division by 0.\n");
            return Ok(1);
        }
    }
    let known = match (small, stem) {
        (None, Some(found)) => {
            let reproduce = p.mode().reproduce();
            let told = [
                "an extension in capitals is taken off",
                "an extension in capitals is none",
            ];
            p.note(&FS_2084, told[usize::from(reproduce)]);
            (!reproduce).then_some(found)
        }
        (found, _) => found,
    };
    let Some(stem) = known else {
        return Err(refuse(p, &[b"ERROR: cannot determine stem"]));
    };
    let folder: &[u8] = if root { b"" } else { folder };
    // (printed as it is: no character of a name is read as another here)
    let said = if folder == b"." {
        [stem, b"\n"].concat()
    } else {
        [folder, b"/", stem, b"\n"].concat()
    };
    p.put_out(&said);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::without_extension;

    #[test]
    fn extensions() {
        for (name, stem) in [
            ("f.nii.gz", Some("f")),
            ("f.mgz.nii.gz", Some("f.mgz")),
            (".nii.gz", None),
            ("..mgz", Some(".")),
            ("f.gz", None),
            ("mgz", None),
        ] {
            let found = without_extension(name.as_bytes(), false);
            assert_eq!(found, stem.map(str::as_bytes), "{name}");
        }
        assert_eq!(without_extension(b"f.MGZ", true), Some(&b"f"[..]));
        assert_eq!(without_extension(b"f.MGZ", false), None);
    }
}
