// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/label-cortex.md` §1).

use larmorx_fs_core::{Process, Stop};

use crate::frame::{LogName, unrecognized, untraced, value};

pub(super) struct Options {
    pub subject: Option<Vec<u8>>,
    /// The one hemisphere asked for (the last named).
    pub side: Option<&'static str>,
    /// The labels' folder instead of the subject's.
    pub out: Option<Vec<u8>>,
    /// The gyrus ambiens belongs to the cortex.
    pub ambiens: bool,
    /// Also the label with the hippocampus and the amygdala.
    pub whole: bool,
    pub threshold: Vec<u8>,
    pub subjects: Option<Vec<u8>>,
    pub gifti: bool,
    pub force: bool,
    pub dry: bool,
    pub log: LogName,
    pub temporary: Option<Vec<u8>>,
    pub cleanup: bool,
}

/// The options, or the end at one that is wrong.
pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        subject: None,
        side: None,
        out: None,
        ambiens: false,
        whole: false,
        threshold: b"0.01".to_vec(),
        subjects: None,
        gifti: false,
        force: false,
        dry: false,
        log: LogName::Own,
        temporary: None,
        cleanup: true,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"--s" => o.subject = Some(value(p, flag, &mut rest)?),
            b"--lh" => o.side = Some("lh"),
            b"--rh" => o.side = Some("rh"),
            b"--o" => o.out = Some(value(p, flag, &mut rest)?),
            b"--fix-ga" => o.ambiens = true,
            b"--no-fix-ga" => o.ambiens = false,
            b"--hip-amyg" => o.whole = true,
            b"--no-hip-amyg" => o.whole = false,
            b"--thresh" => o.threshold = value(p, flag, &mut rest)?,
            b"--sd" => o.subjects = Some(value(p, flag, &mut rest)?),
            b"--gii" => o.gifti = true,
            b"--force" | b"--force-update" => o.force = true,
            b"--no-force" => o.force = false,
            b"--dontrun" | b"-dontrun" | b"--no-run" | b"-no-run" => o.dry = true,
            b"--log" => o.log = LogName::Given(value(p, flag, &mut rest)?),
            b"--nolog" | b"--no-log" => o.log = LogName::No,
            b"--tmp" | b"--tmpdir" => {
                o.temporary = Some(value(p, flag, &mut rest)?);
                o.cleanup = false;
            }
            b"--cleanup" => o.cleanup = true,
            b"--nocleanup" => o.cleanup = false,
            b"--debug" => untraced(p, "label-cortex"),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    Ok(o)
}
