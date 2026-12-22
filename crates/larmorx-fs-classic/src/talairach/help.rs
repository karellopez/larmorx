// SPDX-License-Identifier: Apache-2.0
//! `talairach_avi`'s help text (spec §2.3, as the program prints it).

/// The text of `--help`, `-h` and a call without arguments.
pub const HELP: &str = "\
\t\t\t\tHelp\n\
\n\
NAME\n\
\ttalairach_avi\n\
\n\
SYNOPSIS\n\
\t******************************************************************\n\
\n\
DESCRIPTION\n\
\tFront-end for Avi Snyders image registration tool. Computes the \n\
\ttalairach transform that maps the input volume to the MNI average_305.\n\
\tThis does not add the xfm to the header of the input file. When called\n\
\tby recon-all, the xfm is added to the header after the transform is \n\
\tcomputed.\n\
\n\
POSITIONAL ARGUMENTS\n\
\t*******************************************************************\n\
\n\
REQUIRED FLAGGED ARGUMENTS\n\
\t--i invol\n\
\t\tinput volume\n\
\n\
\t--xfm outxfm\n\
\t\toutput xfm file\n\
\n\
OPTIONAL FLAGGED ARGUMENTS\n\
\t--atlas\n\
\t\talternate target atlas (in freesurfer/average dir)\n\
\n\
\t--log\n\
\t\tlog file. default is outdir/talairach_avi.log\n\
\n\
\t--help\n\
\t\tprint help and exit\n\
\n\
\t--debug\n\
\t\tturn on debugging\n\
\n\
\t--version\n\
\t\tprint version and exit\n\
\n\
REPORTING\n\
\tReport bugs to <freesurfer@nmr.mgh.harvard.edu>\n\
\n\
SEE ALSO\n\
\tmri_add_xform_to_header\n\
\n\
\n";
