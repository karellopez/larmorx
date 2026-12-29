// SPDX-License-Identifier: Apache-2.0
//! The longer messages, as the script prints them.

use larmorx_fs_core::files::path_of;

use crate::words::text;

pub(crate) const NOTHING: &str = "ERROR: nothing to do. You must specify an operation to perform by adding\nflags. Eg, -all, -autorecon1, -autorecon2, -autorecon3, etc.\n";

pub(crate) const FOLDER: &str = "ERROR: You cannot give recon-all a folder as input. It must be an image file.\nIf you have multiple files, you need multiple -i flags.\n";

pub(crate) const AGAIN: &str = "ERROR: You are trying to re-run an existing subject with (possibly)\n new input data (-i). If this is truly new input data, you should delete\n the subject folder and re-run, or specify a different subject name.\n If you are just continuing an analysis of an existing subject, then \n omit all -i flags.\n";

pub(crate) const LONG_NAME: &str = "\nERROR: Are you trying to run or re-run a longitudinal time point?\n       If so, please specify the following parameters:\n\n       \\' -long <tpNid> <templateid> \\'\n\n       where <tpNid> is the time point id (SAME as cross sectional\n       ID) and <templateid> is the ID created in the -base run.\n       The directory <tpNid>.long.<templateid> will be created\n       automatically or used for output, if it already exists.\n\n";

pub(crate) const DRY: &str =
    "INFO: -dontrun flag is in effect, so subsequent commands\nmay not have accurate arguments!\n";

pub(crate) const NOT_COMPARED: &str = "INFO: mri_seg_diff was not actually executed,\nso subsequent commands (shown with -dontrun)\nmay not have accurate arguments!";

pub(crate) const RUNS: &str = "Only one run found so motion\ncorrection will not be performed. I'll\ncopy the run to rawavg and continue.\n";

pub(crate) const TALAIRACH_KEPT: &str = "\nINFO: transforms/talairach.xfm already exists!\nThe new transforms/talairach.auto.xfm will not be copied to transforms/talairach.xfm\nThis is done to retain any edits made to transforms/talairach.xfm\nAdd the -clean-tal flag to recon-all to overwrite transforms/talairach.xfm\n\n";

pub(crate) const TALAIRACH_FAILED: &str = "\n\nManual Talairach alignment may be necessary, or\ninclude the -notal-check flag to skip this test,\nmaking sure the -notal-check flag follows -all\nor -autorecon1 in the command string.\nSee:\n\nhttp://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Talairach\n\n";

pub(crate) const OWN_MASK_KEPT: &str = "\nINFO: brainmask.mgz already exists!\nIt will not be overwritten.\nThis is done to retain any edits made to brainmask.mgz.\nAdd the -clean-bm flag to recon-all to overwrite brainmask.mgz.\n\n";

pub(crate) const BRAINSTEM: &str = " \nERROR: the brainstem module is now a separate script: segmentBS.sh\n \nFor help, please execute the script with the flag --help: \n \n     segmentBS.sh --help\n \nor visit the following page: \n \nhttps://surfer.nmr.mgh.harvard.edu/fswiki/BrainstemSubstructures\n \n";

pub(crate) const HIPPOCAMPUS: &str = " \nERROR: the hippocampal subfield module is now in separate scripts:\n  segmentHA_T1.sh\n  segmentHA_T2.sh\n  segmentHA_T1_long.sh\n \nFor help, please execute the corresponding script  with the flag --help: \n \n     segmentHA_T1.sh --help\n     segmentHA_T2.sh --help\n     segmentHA_T1_long.sh --help\n \nor visit the following page: \n \nhttps://surfer.nmr.mgh.harvard.edu/fswiki/HippocampalSubfieldsAndNucleiOfAmygdala\n \n";

pub(crate) const GCUT: &str = "\nINFO: Care must be taken to thoroughly inspect your data\n      when using mri_gcut. In particular, inspect the edges of\n      gm and cerebellum for over-aggressive cutting.\n      Add -segmentation brainmask.gcuts.mgz to the tkmedit\n      command string to view the voxels which gcut has removed.\n\n";

/// A subject that is a base, called as any other.
pub(crate) fn is_base(subject: &[u8]) -> Vec<u8> {
    text![
        b"\nERROR: It appears that this subject ID is an existing\n       base/template from longitudinal processing (-base):\n       ", subject,
        b"\n       If you are trying to re-run a -base template you\n       need to pass the -base and all -tp flags: \n\n       \\' -base <templateid> -tp <tpNid> ... -all \\'\n\n       (Instead of -all you can pass other flags, such\n       as -autorecon2 -autorecon3 to run only parts.)\n"
    ]
}

/// A base that is a subject already.
pub(crate) fn is_subject(base: &[u8]) -> Vec<u8> {
    text![
        b"\nERROR: It appears that the -base templateID that you passed:\n       -base ", base,
        b"\n       is an existing regular (cross sectional) run!\n       Please make sure you pass a new name (not one of\n       the time points) for the template with -base.\n       For example, if you are trying to create a -base:\n\n       \\' -base BertTemplate -tp Bert1 -tp Bert2 ... \\'\n\n"
    ]
}

/// Another run is on.
pub(crate) fn is_running(subject: &[u8], mark: &[u8]) -> Vec<u8> {
    let rule = "-".repeat(58);
    let text = std::fs::read(path_of(mark)).unwrap_or_default();
    text![
        b"\nERROR: it appears that recon-all is already running\nfor ", subject, b" based on the presence of ", mark,
        b". It could\nalso be that recon-all was running at one point but\ndied in an unexpected way. If it is the case that there\nis a process running, you can kill it and start over or\njust let it run. If the process has died, you should type:\n\n rm ", mark,
        b"\n\nand re-run. Or you can add -no-isrunning to the recon-all\ncommand-line. The contents of this file are:\n", rule, b"\n", text, rule, b"\n"
    ]
}

/// A time point named with `.long.`.
pub(crate) const LONG_POINT: &str = "\nERROR: Detected \\'.long.\\' in a subject id!\n\n       If you are trying to run or re-run a longitudinal time point\n       please specify the following parameters:\n\n       \\' -long <tpNid> <templateid> \\'\n\n       where <tpNid> is the time point id (SAME as cross sectional\n       ID) and <templateid> is the ID created in the -base run.\n       The directory <tpNid>.long.<templateid> will be created\n       automatically or used for output, if it already exists.\n\n       If you are running a \\'-base\\' please specify a different name.\n       Usage of \\'.long.\\' is reserved for the automatically created\n       longitudinal output.\n\n";
/// A base named with `.long.`.
pub(crate) const LONG_BASE: &str = "\nERROR: The <templateid> may not contain .long. (reserved for\n       automatic output of a longitudinal time point).\n       Specify the <templateid> for this subject template \n       (created during the -base run):\n\n       \\' -long  <tpNid> <templateid> \\'\n\n";
/// A base that is one of its time points.
pub(crate) const OWN_POINT: &str = "ERROR: you need to specify a new ID for the base/template. \nIt cannot be one of the time points.\nFind more info at:\nhttp://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing\n";

/// `filled.auto.mgz` of a run with that option, and none now.
pub(crate) fn filled(auto: &[u8]) -> Vec<u8> {
    let words = [b"ERROR: " as &[u8], b" exists but option is not turned on for this run\nThis probably means that you ran with the option turned on at some point\nIf you do not want to use this option, then delete the auto file with\n  rm -f ", b"\n  Note that if you have made edits to filled.mgz, they will be lost when you re-run\nIf you want to run with this option, then add -allow-filled-edit or run\n  setenv FS_ALLOW_FILLED_EDIT 1\n\n"];
    words.join(auto)
}

/// An options file of an earlier run, and another in the call.
pub(crate) fn experts(given: &[u8]) -> Vec<u8> {
    text![b"ERROR: there is a pre-existing expert options file and\nyou have specified an expert options file on the command-line.\nIf you want to use the file specified on the command-line,\nyou must run with -xopts-overwrite, or you may edit the \nexisting file ", given, b" (and not use the -expert option).\n"]
}

/// A base whose list names itself.
pub(crate) fn own_list(list: &[u8]) -> Vec<u8> {
    text![b"ERROR: Template/base ID cannot be the same as a time point ID\n       (in ", list, b")\n\n       Find more info at:\n       http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing\n\n"]
}
