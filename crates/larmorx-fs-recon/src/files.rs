// SPDX-License-Identifier: Apache-2.0
//! The steps as a table: what each program of recon-all reads and writes besides what its words name, how much work it is and how much memory it
//! takes. From it follows what may run side by side ([`crate::engine`]).
//!
//! Every word of a command that could be a file's name counts as read; a program's row says which of them it writes, and which files it finds by the
//! subject's name alone. A program that has no row, one that got options of a person's own (`-expert`) and one whose words the row does not know
//! run alone, after everything before and before everything after them.
//!
//! The rows are what the programs were seen to do: `validation/investigations/freesurfer-cleanroom-recon-all/traces.py` holds every file that a
//! program of a whole run opened, wrote, moved or removed against them.

use crate::stage::{Stage, own_work};
use crate::system::last_part;
use crate::words::{Line, text};

/// A program of the steps.
struct Row {
    name: &'static str,
    /// What it reads: `mri/orig.mgz` a file of the subject's, `{h}` each of the call's hemispheres.
    reads: &'static str,
    /// What it writes: `@2` its second word, `$1` its last, `-o` the word after this option, `-o:2` the second one after it, `./x.log` in the folder
    /// of the call, else as above; `?` before one that it may leave as it was.
    writes: &'static str,
    /// Seconds on one thread, the threads that it makes use of, and MiB: on a head of 1 mm.
    seconds: f32,
    most: usize,
    memory: u32,
}

const ANY: usize = usize::MAX;

/// The programs that tell the number of their threads (`mris_sphere` where its words do not say it).
const TELLS: [&str; 3] = ["mri_em_register", "mri_ca_register", "mri_ca_label"];

#[rustfmt::skip]
const ROWS: &[Row] = &[
    row("mri_convert", "", "@2 $1", 0.3, 4, 60),
    row("mri_add_xform_to_header", "", "$1", 0.1, 2, 40),
    row("mri_info", "", "", 0.05, 1, 20),
    row("lta_convert", "", "--outlta --outmni", 0.05, 1, 20),
    row("mri_nu_correct.mni", "", "--o ./orig_nu.log ./mri_nu_correct.mni.log ./mri_nu_correct.mni.log.bak ./nu0.mgz ./ones.mgz ./input.mean.dat ./output.mean.dat ./sum.junk", 2.7, ANY, 290),
    row("talairach_avi", "", "--xfm mri/transforms/talairach.auto.xfm.lta mri/transforms/talairach_avi.log mri/transforms/talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt", 0.6, ANY, 160),
    row("talairach_afd", "", "", 0.05, 1, 20),
    row("mri_normalize", "", "$1 -W -W:2 -w -w:2", 1.8, ANY, 240),
    row("mri_em_register", "", "$1 ./talairach.log ./talairach_with_skull.log ./talairach_with_skull_2.log", 2.3, ANY, 200),
    row("mri_watershed", "", "$1 -keep -keep:2 ?-keep:3", 1.6, 2, 210),
    row("mri_ca_normalize", "", "$1 -c", 2.2, ANY, 480),
    row("mri_ca_register", "", "$1 mri/talairach.label_intensities.txt mri/talairach.invalid.mgz mri/talairach.status.mgz", 109.9, ANY, 1040),
    row("mri_ca_label", "", "$1 mri/aseg.auto_noCCseg.label_intensities.txt", 8.4, ANY, 1060),
    row("seg2cc", "mri/aseg.auto_noCCseg.mgz mri/norm.mgz", "mri/aseg.auto.mgz mri/isconformed mri/tmp mri/transforms/cc_up.lta scripts/seg2cc.log", 0.7, 1, 180),
    row("mri_mask", "", "$1", 0.1, 4, 80),
    row("mri_binarize", "", "--o --count", 0.3, 4, 200),
    row("AntsDenoiseImageFs", "", "-o", 3.3, ANY, 240),
    row("mri_segment", "", "$1 ./segment.dat", 2.4, 4, 170),
    row("mri_edit_wm_with_aseg", "", "$1", 0.2, 4, 150),
    row("mri_pretess", "", "$1", 0.1, 4, 70),
    row("mri_fill", "", "$1 -a -auto-man:3", 0.8, 4, 360),
    row("mri_tessellate", "", "$1", 0.05, 1, 50),
    row("mris_extract_main_component", "", "$1", 0.05, 1, 40),
    row("mris_smooth", "", "$1", 0.1, 4, 90),
    row("mris_inflate", "", "$1 surf/{h}.sulc", 0.6, 4, 100),
    row("mris_sphere", "surf/{h}.smoothwm surf/{h}.smoothwm.nofix", "$1", 10.5, ANY, 250),
    row("mris_fix_topology", "mri/brain.mgz mri/wm.mgz surf/{h}.inflated.nofix surf/{h}.orig.nofix surf/{h}.qsphere.nofix", "surf/{h}.defect_borders surf/{h}.defect_chull surf/{h}.defect_labels surf/{h}.orig.premesh surf/{h}.orig", 8.1, ANY, 320),
    row("mris_euler_number", "", "", 0.05, 1, 30),
    row("defect2seg", "mri/aseg.presurf.mgz mri/orig.mgz surf/{h}.defect_labels surf/{h}.orig.nofix", "label/{h}.nofix.cortex.label mri/surface.defects.mgz scripts/defect2seg.log surf/{h}.defects.pointset", 0.7, 2, 200),
    row("mris_remesh", "", "--output", 1.5, 2, 210),
    row("mris_remove_intersection", "", "$1", 0.1, 4, 50),
    row("mris_autodet_gwstats", "", "--o", 0.8, 1, 220),
    row("mris_place_surface", "", "--o --curv-map:4 --area-map:2 --thickness:5", 6.8, ANY, 350),
    row("label-cortex", "mri/aseg.presurf.mgz surf/{h}.white.preaparc", "label/{h}.cortex.label", 0.3, 4, 190),
    row("mris_curvature", "", "$1.H $1.K", 2.3, 4, 180),
    row("rca-surfreg", "surf/{h}.smoothwm surf/{h}.sphere surf/{h}.sulc surf/{h}.inflated.H surf/{h}.curv", "surf/{h}.fsaverage.sphere.reg surf/{h}.sphere.reg", 9.0, ANY, 290),
    row("mris_jacobian", "", "$1", 0.2, 1, 160),
    row("mris_register", "surf/{h}.smoothwm surf/{h}.sulc surf/{h}.inflated.H surf/{h}.curv", "$1 -jacobian", 4.0, ANY, 400),
    row("mrisp_paint", "", "$1", 0.1, 1, 40),
    row("mris_ca_label", "surf/{h}.smoothwm surf/{h}.sulc surf/{h}.inflated.H", "$1", 0.7, 4, 290),
    row("vertexvol", "label/{h}.cortex.label surf/{h}.area surf/{h}.area.pial surf/{h}.pial surf/{h}.white", "surf/{h}.area.mid surf/{h}.volume", 0.1, 2, 50),
    row("mris_curvature_stats", "surf/{h}.curv surf/{h}.smoothwm surf/{h}.sulc", "-o surf/{h}.smoothwm.BE.crv surf/{h}.smoothwm.C.crv surf/{h}.smoothwm.FI.crv surf/{h}.smoothwm.H.crv surf/{h}.smoothwm.K.crv surf/{h}.smoothwm.K1.crv surf/{h}.smoothwm.K2.crv surf/{h}.smoothwm.S.crv", 0.2, 4, 110),
    row("mris_volmask", "mri/aseg.presurf.mgz surf/{h}.white surf/{h}.pial", "mri/ribbon.mgz mri/{h}.ribbon.mgz", 0.5, 4, 250),
    row("pctsurfcon", "label/{h}.aparc.annot label/{h}.cortex.label mri/orig.mgz mri/rawavg.mgz surf/{h}.thickness surf/{h}.white", "scripts/{h}.gm.mgh scripts/{h}.wm.mgh scripts/pctsurfcon.log scripts/pctsurfcon.log.old stats/{h}.w-g.pct.stats surf/{h}.w-g.pct.mgh", 0.3, 2, 120),
    row("mri_relabel_hypointensities", "surf/{h}.white", "$1", 0.6, 4, 200),
    row("mri_surf2volseg", "", "--o", 0.7, 4, 270),
    row("mri_brainvol_stats", "mri/aseg.mgz mri/brainmask.mgz mri/ribbon.mgz surf/{h}.pial surf/{h}.white", "stats/brainvol.stats", 0.1, 2, 150),
    row("mri_segstats", "mri/ribbon.mgz mri/aseg.mgz stats/brainvol.stats surf/{h}.orig.nofix surf/{h}.white surf/{h}.pial", "--sum", 0.1, 4, 130),
    row("mris_anatomical_stats", "mri/wm.mgz mri/ribbon.mgz stats/brainvol.stats surf/{h}.pial surf/{h}.thickness surf/{h}.white surf/{h}.volume surf/{h}.curv surf/{h}.area", "-f -c", 0.2, 4, 80),
    row("mri_label2label", "surf/{h}.sphere.reg surf/{h}.white surf/{h}.white.preaparc", "--trglabel --label-cortex:4", 0.3, 1, 180),
    row("mris_label2annot", "surf/{h}.orig surf/{h}.white", "label/{h}.{--a}.annot", 0.05, 1, 30),
];

const fn row(
    name: &'static str,
    reads: &'static str,
    writes: &'static str,
    seconds: f32,
    most: usize,
    memory: u32,
) -> Row {
    Row {
        name,
        reads,
        writes,
        seconds,
        most,
        memory,
    }
}

/// The programs of the table, in recon-all's order.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    ROWS.iter().map(|r| r.name)
}

/// What a command does with files, by whole names, and what it takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Access {
    pub reads: Vec<Vec<u8>>,
    pub writes: Vec<Vec<u8>>,
    /// Those of them that it may leave as they were.
    pub maybe: Vec<Vec<u8>>,
    /// Nothing runs beside it.
    pub alone: bool,
    /// It gets all threads of the call: it tells their number, which is FreeSurfer's with `reproduce`.
    pub whole: bool,
    /// What it writes is taken away.
    pub gone: bool,
    /// A link that it makes, and where that leads.
    pub link: Option<(Vec<u8>, Vec<u8>)>,
    /// A file that it takes to another place.
    pub moved: Option<Vec<u8>>,
    pub seconds: f32,
    pub most: usize,
    pub memory: u32,
}

/// What a command reads and writes, called where the script stands.
pub(crate) fn of(s: &Stage, line: &Line) -> Access {
    let whole = |name: &[u8]| plain(&s.here(name));
    if own_work(line) {
        return of_system(line, &whole);
    }
    let name = String::from_utf8_lossy(&line[0]).into_owned();
    let row = ROWS.iter().find(|r| r.name == name);
    // (options of a person's own may name files of any kind)
    let Some(row) = row.filter(|_| !s.has_own(line)) else {
        return Access {
            alone: true,
            most: ANY,
            ..Access::default()
        };
    };
    let (words, sides) = (&line[1..], sides(line));
    let named = |form: &str| -> Vec<Vec<u8>> {
        let form = match form.split_once("{--a}") {
            Some((a, b)) => {
                let value = after(words, "--a").cloned().unwrap_or_default();
                text![a, value, b]
            }
            None => form.as_bytes().to_vec(),
        };
        let form = String::from_utf8_lossy(&form).into_owned();
        let place = |f: &str| match f.strip_prefix("./") {
            Some(file) => whole(file.as_bytes()),
            None => plain(&s.at(f)),
        };
        if form.contains("{h}") {
            sides
                .iter()
                .map(|h| place(&form.replace("{h}", h)))
                .collect()
        } else {
            vec![place(&form)]
        }
    };
    let mut reads: Vec<Vec<u8>> = words.iter().map(|w| whole(w)).collect();
    // (every volume names the Talairach transform, and its readers look for it)
    reads.extend(named("mri/transforms/talairach.xfm"));
    reads.extend(row.reads.split_whitespace().flat_map(named));
    let (mut writes, mut maybe) = (Vec::new(), Vec::new());
    for form in row.writes.split_whitespace() {
        let (form, sure) = form.strip_prefix('?').map_or((form, true), |f| (f, false));
        let before = writes.len();
        let (place, end) = form.split_at(
            form.find('.')
                .filter(|_| form.starts_with('$'))
                .unwrap_or(form.len()),
        );
        if let Some(k) = place.strip_prefix('@') {
            let k: usize = k.parse().unwrap_or(1);
            writes.extend(words.get(k - 1).map(|w| whole(w)));
        } else if let Some(k) = place.strip_prefix('$') {
            let k: usize = k.parse().unwrap_or(1);
            let word = words.len().checked_sub(k).map(|k| &words[k]);
            writes.extend(word.map(|w| whole(&text![w, end])));
        } else if form.starts_with('-') {
            let (option, k) = form.split_once(':').unwrap_or((form, "1"));
            let at = words.iter().position(|w| w == option.as_bytes());
            let word = at.and_then(|at| words.get(at + k.parse::<usize>().unwrap_or(1)));
            writes.extend(word.map(|w| whole(w)));
        } else {
            writes.extend(named(form));
        }
        if !sure {
            maybe.extend_from_slice(&writes[before..]);
        }
    }
    let share = weight(row, words);
    Access {
        reads,
        writes,
        maybe,
        seconds: row.seconds * share,
        whole: s.mode().reproduce()
            && (TELLS.contains(&row.name)
                || row.name == "mris_sphere" && after(words, "-threads").is_none()),
        most: row.most,
        // (a second image's voxels around every vertex)
        memory: row.memory
            + if words.iter().any(|w| w == b"--mmvol") {
                650
            } else {
                0
            },
        ..Access::default()
    }
}

/// How much of its row's work a call is: some programs do much and little.
fn weight(row: &Row, words: &[Vec<u8>]) -> f32 {
    let has = |w: &str| words.iter().any(|x| x == w.as_bytes());
    match row.name {
        "mris_place_surface" if has("--curv-map") || has("--thickness") => 0.1,
        "mris_place_surface" if has("--area-map") => 0.02,
        "mris_sphere" if has("-q") => 0.2,
        _ => 1.0,
    }
}

/// The word after an option.
fn after<'a>(words: &'a [Vec<u8>], option: &str) -> Option<&'a Vec<u8>> {
    let at = words.iter().position(|w| w == option.as_bytes())?;
    words.get(at + 1)
}

/// The hemispheres that a call names, both where it names none.
fn sides(line: &Line) -> Vec<&'static str> {
    let names = |h: &str, w: &[u8]| {
        let bare = w.iter().position(|&c| c != b'-').map_or(w, |k| &w[k..]);
        let bare = if w.starts_with(b"-") {
            bare.strip_suffix(b"-only").unwrap_or(bare)
        } else {
            last_part(bare)
        };
        bare == h.as_bytes() || !w.starts_with(b"-") && bare.starts_with(text![h, b"."].as_slice())
    };
    let named: Vec<&'static str> = ["lh", "rh"]
        .into_iter()
        .filter(|h| line[1..].iter().any(|w| names(h, w)))
        .collect();
    if named.is_empty() {
        vec!["lh", "rh"]
    } else {
        named
    }
}

/// `cp`, `rm`, `mv` and `ln`.
fn of_system(line: &Line, whole: &dyn Fn(&[u8]) -> Vec<u8>) -> Access {
    let names: Vec<&Vec<u8>> = line[1..].iter().filter(|w| !w.starts_with(b"-")).collect();
    let mut access = Access {
        most: 1,
        seconds: 0.05,
        memory: 1,
        ..Access::default()
    };
    let last = names.last().map(|n| whole(n)).unwrap_or_default();
    match &line[0][..] {
        b"rm" => {
            access.writes = names.iter().map(|n| whole(n)).collect();
            access.gone = true;
        }
        b"ln" => {
            let folder = last[..last.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec();
            let to = names.first().map(|n| {
                if crate::system::whole(n) {
                    plain(n)
                } else {
                    plain(&text![folder, b"/", n])
                }
            });
            access.link = to.map(|to| (last.clone(), to));
            access.writes = vec![last];
        }
        _ => {
            let first = names.first().map(|n| whole(n)).unwrap_or_default();
            // (into a folder: under its own name)
            let inside = text![last, b"/", last_part(&first)];
            if line[0] == b"mv" {
                access.moved = Some(first);
            } else {
                access.reads = vec![first];
            }
            access.writes = vec![last, inside];
        }
    }
    access
}

/// A whole name without its steps back (`scripts/../surf/lh.white`), so that every way to a file is one name; and without the end that `-gii` gives
/// the surfaces' names, as some programs put it there themselves.
pub(crate) fn plain(name: &[u8]) -> Vec<u8> {
    let separator = |c: &u8| *c == b'/' || cfg!(windows) && *c == b'\\';
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in name.split(separator) {
        match part {
            b"" | b"." => {}
            b".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let first: &[u8] = if name.first().is_some_and(separator) {
        b"/"
    } else {
        b""
    };
    let name = text![first, parts.join(&b'/')];
    name.strip_suffix(b".gii")
        .map_or(name.clone(), <[u8]>::to_vec)
}

#[cfg(test)]
mod tests {
    use super::{ROWS, plain, sides};
    use crate::words::words;

    #[test]
    fn every_way_to_a_file_is_one_name() {
        assert_eq!(plain(b"/s/scripts/../surf/./lh.white"), b"/s/surf/lh.white");
        assert_eq!(plain(b"/s//mri/../../t/x"), b"/t/x");
        assert_eq!(plain(b"C:/s/a/../b"), b"C:/s/b");
        assert_eq!(plain(b"/s/surf/lh.white.gii"), plain(b"/s/surf/lh.white"));
    }

    #[test]
    fn a_call_names_its_hemispheres() {
        for (line, two) in [
            (words!["p", "--s", "s", "--lh-only"], vec!["lh"]),
            (words!["p", "s", "rh", "white"], vec!["rh"]),
            (words!["p", "../surf/lh.orig", "x"], vec!["lh"]),
            (words!["p", "--lh", "--rh"], vec!["lh", "rh"]),
            (words!["p", "--s", "s"], vec!["lh", "rh"]),
        ] {
            assert_eq!(sides(&line), two);
        }
    }

    #[test]
    fn a_program_has_one_row() {
        let mut names: Vec<&str> = ROWS.iter().map(|r| r.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ROWS.len());
    }
}
