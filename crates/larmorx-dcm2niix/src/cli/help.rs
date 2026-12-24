// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The command's help (`showHelp`, `showXML`, `main_console.cpp`).

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use super::Call;
use crate::series::{Range16, Sidecar};

fn yes_no(b: bool) -> char {
    if b { 'y' } else { 'n' }
}

/// The help, with the settings as they are so far. `program`: how the command is called.
pub(super) fn help(program: &str, call: &Call, notices: &Notices) -> String {
    let o = &call.options;
    let windows = cfg!(windows);
    let range = match call.range {
        1 => 'y',
        2 => 'o',
        _ => 'n',
    };
    let fix = notices.fix();
    let level = call.level;
    let bids = yes_no(matches!(o.sidecar, Sidecar::Beside | Sidecar::Only));
    let anonymous = yes_no(o.anonymous);
    let depth = o.depth;
    let name = &o.name;
    let update = match (windows, fix) {
        (true, _) => "",
        (_, false) => "  -u : up-to-date check\n",
        (_, true) => "  -u : not here: larmorx never asks the internet by itself\n",
    };
    let gz = yes_no(call.gz);
    let compress = match (windows, fix) {
        (false, false) => {
            "(y/o/i/n/3, default {gz}) [y=pigz, o=optimal pigz, i=internal:miniz, n=no, 3=no,3D]"
        }
        (true, false) => "(y/i/n/3, default {gz}) [y=pigz, i=internal:miniz, n=no, 3=no,3D]",
        (_, true) => "(y/o/i/n/3, default {gz}) [y, o, i=by larmorx itself, n=no, 3=no,3D]",
    }
    .replace("{gz}", &gz.to_string());
    let progress = if windows {
        "report progress"
    } else {
        "Slicer format progress information"
    };
    let file = if windows && !fix {
        " Defaults stored in Windows registry\n".to_owned()
    } else {
        format!(" Defaults file : {}\n", call.settings_file.display())
    };
    let examples = if windows {
        [
            "c:\\DICOM\\dir",
            "-c \"my comment\" c:\\DICOM\\dir",
            "-o c:\\out\\dir c:\\DICOM\\dir",
            "-f mystudy%s c:\\DICOM\\dir",
            "-o \"c:\\dir with spaces\\dir\" c:\\dicomdir",
            "",
        ]
    } else {
        [
            "/Users/chris/dir",
            "-c \"my comment\" /Users/chris/dir",
            "-o /users/cr/outdir/ -z y ~/dicomdir",
            "-f %p_%s -b y -ba n ~/dicomdir",
            "-f mystudy%s ~/dicomdir",
            "-o \"~/dir with spaces/dir\" ~/dicomdir",
        ]
    };
    let examples = examples.iter().filter(|e| !e.is_empty());
    let examples: String = examples.map(|e| format!("  {program} {e}\n")).collect();
    format!(
        "usage: {program} [options] <in_folder>\n Options :\n  \
  -1..-9 : gz compression level (1=fastest..9=smallest, default {level})\n  \
  -a : adjacent DICOMs (images from same series always in same folder) for faster conversion (n/y, default n)\n  \
  -b : BIDS sidecar (y/n/o [o=only: no NIfTI], default {bids})\n   \
   -ba : anonymize BIDS (y/n, default {anonymous})\n  \
  -c : comment stored in NIfTI aux_file (up to 24 characters e.g. '-c VIP', empty to anonymize e.g. 0020,4000 e.g. '-c \"\"')\n  \
  -d : directory search depth. Convert DICOMs in sub-folders of in_folder? (0..9, default {depth})\n  \
  -e : export as NRRD (y) or MGH (o) or JSON/JNIfTI (j) or BJNIfTI (b) instead of NIfTI (y/n/o/j/b, default n)\n  \
  -f : filename (%a=antenna (coil) name, %b=basename, %c=comments, %d=description, %e=echo number, %f=folder name, %g=accession number, %i=ID of patient, %j=seriesInstanceUID, %k=studyInstanceUID, %m=manufacturer, %n=name of patient, %o=mediaObjectInstanceUID, %p=protocol, %r=instance number, %s=series number, %t=time, %u=acquisition number, %v=vendor, %x=study ID; %z=sequence name; default '{name}')\n  \
  -g : generate defaults file (y/n/o/i [o=only: reset and write defaults; i=ignore: reset defaults], default n)\n  \
  -h : show help\n  \
  -i : ignore derived, localizer and 2D images (y/n, default n)\n  \
  -l : losslessly scale 16-bit integers to use dynamic range (y/n/o [yes=scale, no=no, but uint16->int16, o=original], default {range})\n  \
  -m : merge 2D slices from same series regardless of echo, exposure, etc. (n/y or 0/1/2, default 2) [no, yes, auto]\n  \
  -n : only convert this series CRC number - can be used up to 16 times (default convert all)\n  \
  -o : output directory (omit to save to input folder)\n  \
  -p : Philips precise float (not display) scaling (y/n, default y)\n  \
  -q : only search directory for DICOMs (y/l/n, default y) [y=show number of DICOMs found, l=additionally list DICOMs found, n=no]\n  \
  -r : rename instead of convert DICOMs (y/n, default n)\n  \
  -s : single file mode, do not convert other images in folder (y/n, default n)\n\
{update}  \
  -v : verbose (n/y or 0/1/2, default 0) [no, yes, logorrheic]\n  \
  -w : write behavior for name conflicts (0,1,2, default 2: 0=skip duplicates, 1=overwrite, 2=add suffix)\n  \
  -x : crop 3D acquisitions (y/n/i, default n, use 'i'gnore to neither crop nor rotate 3D acquisitions)\n  \
  -z : gz compress images {compress}\n  \
  --big-endian : byte order (y/n/o, default o) [y=big-end, n=little-end, o=optimal/native]\n  \
  --progress : {progress} (y/n, default n)\n  \
  --ignore_trigger_times : disregard values in 0018,1060 and 0020,9153\n  \
  --terse : omit filename post-fixes (can cause overwrites)\n  \
  --version : report version\n  \
  --xml : Slicer format features\n\
{file} Examples :\n{examples}"
    )
}

/// What 3D Slicer asks a program for.
pub(super) fn xml(notices: &mut Notices) -> String {
    // The original's quotes end its own text.
    notices.add(&defects::DCM_98, "--xml");
    let q = if notices.fix() { "\"" } else { "" };
    format!(
        "<?xml version={q}1.0{q} encoding={q}utf-8{q}?>\n<executable>\n<title>dcm2niix</title>\n\
         <description>DICOM importer</description>\n  <parameters>\n    At least one parameter\n  </parameters>\n</executable>\n"
    )
}

/// The setting of 16-bit values as the settings file counts it.
pub(super) fn range_of(told: i32) -> Range16 {
    match told {
        0 => Range16::Signed,
        1 => Range16::Stretched,
        _ => Range16::Kept,
    }
}

pub(super) fn seconds(v: f64) -> String {
    cfmt::f(v, 6)
}
