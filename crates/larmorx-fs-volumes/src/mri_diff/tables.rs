// SPDX-License-Identifier: Apache-2.0
//! `mri_diff --diff-ctab` (§5, item 7): the colour tables that two volumes carry.

use larmorx_fs_core::Process;
use larmorx_fs_core::mri::Mri;

/// Whether the two tables differ, after what is said of it.
pub(super) fn compare(p: &mut Process, a: &Mri, b: &Mri, verbose: bool) -> bool {
    p.put_out(b"\nDiff embedded colortables ...\n");
    let mut count = 0;
    if let (Some(x), Some(y)) = (&a.ct, &b.ct) {
        let (m, n) = (x.entries.len(), y.entries.len());
        if m != n {
            let what = "[WARN] colortab number of entries";
            let least = m.min(n);
            p.put_out(
                format!(
                    "{what} ({m} and {n}) do not match. First {least} entries will be compared.\n"
                )
                .as_bytes(),
            );
        }
        for (i, pair) in x.entries.iter().zip(&y.entries).enumerate() {
            let how = match pair {
                (None, None) => continue,
                (None, Some(_)) => b"colortable #1 has no entry\n".to_vec(),
                (Some(_), None) => b"colortable #2 has no entry\n".to_vec(),
                (Some(u), Some(v)) if u.name != v.name => {
                    [b"label name (", &u.name[..], b") vs (", &v.name, b")\n"].concat()
                }
                (Some(u), Some(v)) if u.rgbai != v.rgbai => {
                    let [f, g] = [u, v].map(|e| e.rgbai.map(|c| c.to_string()).join(", "));
                    format!("RGBi ({f})\n{:35}({g})\n", "").into_bytes()
                }
                _ => continue,
            };
            count += 1;
            if verbose {
                p.put_out(&[format!("[INFO] differ at entry {i:5}, ").as_bytes(), &how].concat());
            }
        }
    } else {
        p.put_out(b"[INFO] No colortables to diff\n");
    }
    p.put_out(&match count {
        0 => b"****** No difference found!\n".to_vec(),
        n => format!("****** Found {n} differences between color tables\n").into_bytes(),
    });
    count > 0
}
