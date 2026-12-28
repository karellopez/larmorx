// SPDX-License-Identifier: Apache-2.0
//! The command line of `fslregister` (`specs/fslregister.md` §1).

use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::{Process, Stop};

use super::{FULL, TRANSLATIONS, file_of, line, refuse};

/// The endings that a reference's name loses.
const ENDINGS: [&str; 9] = [
    ".nii.gz", ".mgh", ".mgz", ".nii", ".img", ".bhdr", ".annot", ".m3z", ".gii",
];

pub(super) struct Options {
    pub subject: Vec<u8>,
    pub mov: Vec<u8>,
    pub reg: Vec<u8>,
    /// The reference in the subject's `mri`, without its ending.
    pub reference: Vec<u8>,
    pub frame: Vec<u8>,
    pub middle: bool,
    pub parameters: Vec<u8>,
    pub bins: Vec<u8>,
    pub cost: Vec<u8>,
    pub angle: Vec<u8>,
    pub verbose: Vec<u8>,
    pub times: Vec<u8>,
    /// A first run over translations alone, its schedule.
    pub translations: bool,
    /// The full search by FreeSurfer's schedule.
    pub scheduled: bool,
    pub from_header: bool,
    pub from_matrix: Option<Vec<u8>>,
    pub swap: bool,
    pub brain: bool,
    pub brain_part: Vec<u8>,
    pub brain_by_series: bool,
    pub brain_of_reference: bool,
    pub out: Option<Vec<u8>>,
    pub template: Option<Vec<u8>>,
    pub lta: Option<Vec<u8>>,
    pub matrix: Option<Vec<u8>>,
    /// The registration refined by the surfaces.
    pub refined: Option<Vec<u8>>,
    pub refined_masked: bool,
    pub tmp: Option<Vec<u8>>,
    pub cleanup: bool,
    pub log: bool,
}

fn defaults() -> Options {
    let text = |t: &str| t.as_bytes().to_vec();
    Options {
        subject: Vec::new(),
        mov: Vec::new(),
        reg: Vec::new(),
        reference: text("brainmask"),
        frame: text("0"),
        middle: false,
        parameters: text("6"),
        bins: text("256"),
        cost: text("corratio"),
        angle: text("90"),
        verbose: text("0"),
        times: text("1"),
        translations: true,
        scheduled: true,
        from_header: true,
        from_matrix: None,
        swap: true,
        brain: false,
        brain_part: text("0.1"),
        brain_by_series: false,
        brain_of_reference: false,
        out: None,
        template: None,
        lta: None,
        matrix: None,
        refined: None,
        refined_masked: true,
        tmp: None,
        cleanup: true,
        log: true,
    }
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = defaults();
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let mut given = |p: &mut Process| {
            let value = rest.next().cloned();
            value.ok_or_else(|| refuse(p, &[b"ERROR: flag ", flag, b" requires one argument"]))
        };
        match &flag[..] {
            b"--s" => o.subject = given(p)?,
            b"--mov" => o.mov = given(p)?,
            b"--reg" => o.reg = given(p)?,
            b"--fsvol" => {
                let name = given(p)?;
                let without = |e: &&str| name.strip_suffix(e.as_bytes()).filter(|s| !s.is_empty());
                o.reference = ENDINGS
                    .iter()
                    .find_map(|e| without(&e))
                    .unwrap_or(&name)
                    .to_vec();
            }
            b"--frame" => o.frame = given(p)?,
            b"--mid-frame" => o.middle = true,
            b"--dof" => o.parameters = given(p)?,
            b"--bins" => o.bins = given(p)?,
            b"--cost" => o.cost = given(p)?,
            b"--maxangle" => o.angle = given(p)?,
            b"--verbose" => o.verbose = given(p)?,
            b"--niters" => o.times = given(p)?,
            b"--trans" => o.translations = true,
            b"--notrans" | b"--no-trans" => o.translations = false,
            b"--no-new-schedule" => o.scheduled = false,
            b"--initxfm" => o.from_header = true,
            b"--noinitxfm" => o.from_header = false,
            b"--initfslmat" => {
                let name = given(p)?;
                if !file_exists(&name) {
                    return Err(refuse(p, &[b"ERROR: cannot find ", &name]));
                }
                o.from_matrix = Some(name);
                o.from_header = false;
            }
            b"--allow-swap" => o.swap = true,
            b"--noallow-swap" | b"--no-allow-swap" => o.swap = false,
            b"--betmov" => o.brain = true,
            b"--nobetmov" => o.brain = false,
            b"--betfvalue" => o.brain_part = given(p)?,
            b"--betfunc" => o.brain_by_series = true,
            b"--betref" => o.brain_of_reference = true,
            b"--out" => o.out = Some(given(p)?),
            b"--template-out" => o.template = Some(given(p)?),
            b"--lta" => o.lta = Some(given(p)?),
            b"--fslmat" => o.matrix = Some(given(p)?),
            b"--bbr" | b"--segreg" => o.refined = Some(given(p)?),
            b"--bbr-mask" => o.refined_masked = true,
            b"--bbr-no-mask" => o.refined_masked = false,
            b"--tmp" => {
                o.tmp = Some(given(p)?);
                o.cleanup = false;
            }
            b"--cleanup" => o.cleanup = true,
            b"--nocleanup" => o.cleanup = false,
            b"--nolog" | b"--no-log" => o.log = false,
            b"--debug" => p.put_err(
                b"larmorx: fslregister --debug: the shell's trace of its commands is not given\n",
            ),
            _ => {
                line(p, &[b"ERROR: Flag ", flag, b" unrecognized."]);
                return Err(refuse(p, &[&args.join(&b' ')]));
            }
        }
    }
    Ok(o)
}

/// What must be given and be there (§1): the subjects' folder.
pub(super) fn checked(p: &mut Process, o: &mut Options) -> Result<Vec<u8>, Stop> {
    if o.subject.is_empty() {
        return Err(refuse(p, &[b"ERROR: must spec a subject id"]));
    }
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        p.put_err(b"SUBJECTS_DIR: Undefined variable.\n");
        return Err(Stop::Exit(1));
    };
    let own = [&subjects[..], b"/", &o.subject].concat();
    if !file_exists(&own) {
        return Err(refuse(p, &[b"ERROR: cannot find ", &own]));
    }
    if o.mov.is_empty() {
        return Err(refuse(p, &[b"ERROR: must spec an movput vol"]));
    }
    if !file_exists(&o.mov) {
        return Err(refuse(p, &[b"ERROR: cannot find ", &o.mov]));
    }
    if o.reg.is_empty() {
        return Err(refuse(p, &[b"ERROR: must spec an output reg file"]));
    }
    if o.from_header && o.from_matrix.is_some() {
        let text = b"ERROR: cannot specify both --initxfm and --initfslmat";
        return Err(refuse(p, &[text]));
    }
    if p.mode().reproduce() {
        for (asked, name) in [(o.translations, TRANSLATIONS), (o.scheduled, FULL)] {
            let file = file_of(p, name);
            if asked && !file_exists(&file) {
                return Err(refuse(p, &[b"ERROR: cannot find ", &file]));
            }
        }
    }
    Ok(subjects)
}
