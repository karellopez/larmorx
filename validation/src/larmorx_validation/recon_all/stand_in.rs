// SPDX-License-Identifier: Apache-2.0
//! A stand-in for every program that `recon-all` starts: it writes its call into a list, makes the files that the program would make (each holds the
//! call), says a line on either stream and ends with the status that the test chose. `recon.py` puts one copy, under the programs' names, in front
//! of FreeSurfer's programs on the search path, and gives larmorx's `recon-all` the same folder: both scripts then run every step in seconds.
//!
//! Its environment: `STAND_SLOW` (a call takes up to so many milliseconds, by its words), `STAND_LIST` (the list), `STAND_FAIL` (`<program>@<k>=<status>`, parted by commas: the k-th call of a program fails, 0: every one),
//! `STAND_SAY` (`<program>=<text>`, parted by `;`: what a program prints beside its line, for the answers that recon-all reads; `talairach_avi:log`: what
//! that program's log holds besides).
use std::io::Write;
use std::path::Path;

/// The flags of a program that take values, so that its other words can be counted.
fn values(program: &str, flag: &str) -> usize {
    match (program, flag) {
        ("mri_convert", "-rt" | "-at" | "-odt" | "--no_scale" | "-ait" | "-rl" | "--conform_size" | "-c" | "-oc") => 1,
        ("mri_normalize", "-g" | "-seed" | "-f" | "-n" | "-b" | "-aseg" | "-mask" | "-sigma") => 1,
        ("mri_normalize", "-W") => 2,
        ("mri_em_register", "-uns" | "-mask" | "-t") => 1,
        ("mri_watershed", "-h" | "-less" | "-more" | "-brain_atlas") => usize::from(flag != "-less" && flag != "-more") + usize::from(flag == "-brain_atlas"),
        ("mri_watershed", "-keep") => 3,
        ("mri_watershed", "-s") => 3,
        ("mri_ca_normalize", "-c" | "-mask" | "-f" | "-long") => 1,
        ("mri_ca_register", "-T" | "-mask" | "-n" | "-tol" | "-twm" | "-smoothness" | "-levels" | "-A") => 1,
        ("mri_ca_label", "-relabel_unlikely") => 2,
        ("mri_ca_label", "-prior" | "-r" | "-cblum-from-seg" | "-l") => 1,
        ("mri_mask", "-T" | "-transfer" | "-keep_mask_deletion_edits") => usize::from(flag != "-keep_mask_deletion_edits"),
        ("mri_segment", "-wsizemm" | "-wlo" | "-ghi" | "-thicken") => 1,
        ("mri_fill", "-a" | "-xform" | "-segmentation" | "-ctab") => 1,
        ("mri_fill", "-C" | "-P" | "-lh" | "-rh" | "-CC" | "-PV" | "-auto-man") => 3,
        ("mris_smooth", "-n" | "-seed") => 1,
        ("mris_inflate", "-n" | "-seed") => 1,
        ("mris_sphere", "-p" | "-a" | "-seed" | "-threads") => 1,
        ("mris_ca_label", "-l" | "-aseg" | "-seed" | "-t" | "-R" | "-long") => 1,
        ("mrisp_paint", "-a") => 1,
        ("mris_register", "-threads" | "-curv") => 1,
        _ => 0,
    }
}

/// The words that are no flag and no flag's value.
fn plain(program: &str, args: &[String]) -> Vec<String> {
    let (mut out, mut k) = (Vec::new(), 0);
    while k < args.len() {
        if args[k].starts_with('-') && args[k].len() > 1 && !args[k][1..].starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            k += values(program, &args[k]);
        } else {
            out.push(args[k].clone());
        }
        k += 1;
    }
    out
}

/// The words after a flag, up to the next one.
fn after(args: &[String], flag: &str, most: usize) -> Vec<String> {
    let Some(at) = args.iter().position(|a| a == flag) else { return Vec::new() };
    args[at + 1..].iter().take_while(|a| !a.starts_with("--")).take(most).cloned().collect()
}

fn outputs(program: &str, args: &[String]) -> Vec<String> {
    let subjects = std::env::var("SUBJECTS_DIR").unwrap_or_default();
    let one = |flag: &str| after(args, flag, 1);
    let subject = || one("--s").pop().or_else(|| one("-s").pop()).or_else(|| one("--subject").pop()).unwrap_or_default();
    let within = |s: &str, names: &[String]| -> Vec<String> { names.iter().map(|n| format!("{subjects}/{s}/{n}")).collect() };
    let last = || plain(program, args).pop().into_iter().collect::<Vec<_>>();
    let sides = |flags: [&str; 2]| -> Vec<&str> {
        let has = |f: &str| args.iter().any(|a| a == f);
        match (has(flags[0]), has(flags[1])) {
            (true, false) => vec!["lh"],
            (false, true) => vec!["rh"],
            _ => vec!["lh", "rh"],
        }
    };
    let each = |sides: Vec<&str>, names: &[&str]| -> Vec<String> { sides.iter().flat_map(|h| names.iter().map(move |n| n.replace('?', h))).collect() };
    match program {
        "mri_info" | "mris_euler_number" | "talairach_afd" | "mri_log_likelihood" | "tal_QC_AZS" | "mri_diff" => Vec::new(),
        "mri_robust_template" => [after(args, "--template", 1), after(args, "--lta", 99), after(args, "--iscaleout", 99)].concat(),
        "mri_robust_register" => [one("--lta"), one("--mapmov"), one("--weights")].concat(),
        "mri_nu_correct.mni" | "mri_synthstrip" | "mri_vol2vol" | "mri_surf2volseg" | "mris_autodet_gwstats" | "mri_entowm_seg" | "mri_synthseg" | "mri_mcadura_seg"
        | "mri_vsinus_seg" | "mri_stopmask" | "mri_binarize" | "mri_concat" | "mri_vol2surf" | "mri_surf2surf" | "mris_preproc" | "mri_label2vol"
            if !args.iter().any(|a| a == "-o") => [one("--o"), one("--vol"), one("--out")].concat(),
        "AntsDenoiseImageFs" => one("-o"),
        "talairach_avi" => {
            let x = one("--xfm");
            let log = x.first().map(|x| Path::new(x).with_file_name("talairach_avi.log").to_string_lossy().into_owned());
            [x, log.into_iter().collect()].concat()
        }
        "talairach" => one("--xfm"),
        "lta_convert" => [one("--outlta"), one("--outxfm")].concat(),
        "bbregister" => one("--lta"),
        "mri_segstats" => [one("--sum"), one("--avgwf"), one("--ctab-out")].concat(),
        "seg2cc" => within(&subject(), &["mri/aseg.auto.mgz".into(), "mri/transforms/cc_up.lta".into()]),
        "mri_fill" => [last(), one("-a")].concat(),
        "mri_ca_normalize" => [last(), one("-c")].concat(),
        "mris_inflate" => {
            let out = last();
            let sulc = out.first().filter(|_| !args.iter().any(|a| a == "-no-save-sulc")).map(|o| o.replace("inflated", "sulc"));
            [out, sulc.into_iter().collect()].concat()
        }
        "mris_fix_topology" | "mris_topo_fixer" => {
            let p = plain_topology(args);
            let mut names = vec![format!("surf/{}.{}", p.2, p.0)];
            if program == "mris_fix_topology" {
                names.extend(["defect_labels", "defect_borders", "defect_chull"].map(|n| format!("surf/{}.{n}", p.2)));
            }
            within(&p.1, &names)
        }
        "defect2seg" => within(&subject(), &["mri/surface.defects.mgz".into()]),
        "mris_remesh" => [one("--output"), one("-o")].concat(),
        "mris_place_surface" => {
            for (flag, k) in [("--curv-map", 3), ("--area-map", 1), ("--thickness", 4), ("--rip-surf-map", 2)] {
                if let Some(at) = args.iter().position(|a| a == flag) {
                    return args.get(at + 1 + k).cloned().into_iter().collect();
                }
            }
            [one("--o"), one("--rip")].concat()
        }
        "label-cortex" => {
            let s = subject();
            within(&s, &each(sides(["--lh", "--rh"]), &["label/?.cortex.label"]))
        }
        "mri_label2label" => match args.iter().position(|a| a == "--label-cortex") {
            Some(at) => args.get(at + 4).cloned().into_iter().collect(),
            None => one("--trglabel").into_iter().map(|n| if n.contains('/') { n } else { format!("./{n}") }).collect(),
        },
        "mris_curvature" => args.last().map(|n| vec![format!("{n}.H"), format!("{n}.K")]).unwrap_or_default(),
        "rca-surfreg" => within(&subject(), &each(sides(["--lh", "--rh"]), &["surf/?.sphere.reg"])),
        "mris_curvature_stats" => one("-o"),
        "mris_volmask" => within(args.last().map_or("", String::as_str), &["mri/ribbon.mgz".into(), "mri/lh.ribbon.mgz".into(), "mri/rh.ribbon.mgz".into()]),
        "pctsurfcon" => within(&subject(), &each(sides(["--lh-only", "--rh-only"]), &["surf/?.w-g.pct.mgh", "stats/?.w-g.pct.stats"])),
        "mri_brainvol_stats" => within(&subject(), &["stats/brainvol.stats".into()]),
        "vertexvol" => within(&subject(), &each(sides(["--lh", "--rh"]), &["surf/?.area.mid", "surf/?.volume"])),
        "mris_anatomical_stats" => [one("-f"), one("-c")].concat(),
        "mris_label2annot" => {
            let (s, h, a) = (subject(), one("--h").pop().or_else(|| one("--hemi").pop()).unwrap_or_default(), one("--a").pop().unwrap_or_default());
            within(&s, &[format!("label/{h}.{a}.annot")])
        }
        "mri_concatenate_lta" | "make_upright" => last(),
        "mri_map_cpdat" => one("-out"),
        "mri_fuse_segmentations" | "mri_seg_diff" => [last_of(args, program), one("--diff"), one("--merged")].concat(),
        "mri_compile_edits" => last(),
        "samseg" | "samseg2recon" | "run_samseg" | "rca-talairach" | "fs-synthmorph-reg" | "recon-all" => Vec::new(),
        "extract_talairach_avi_QA.awk" => Vec::new(),
        _ if args.is_empty() => Vec::new(),
        _ => last(),
    }
}

fn last_of(args: &[String], program: &str) -> Vec<String> {
    if program == "mri_fuse_segmentations" { args.last().cloned().into_iter().collect() } else { Vec::new() }
}

/// The surface that is made, the subject and the hemisphere.
fn plain_topology(args: &[String]) -> (String, String, String) {
    let value = |f: &str| args.iter().position(|a| a == f).and_then(|k| args.get(k + 1)).cloned();
    let n = args.len();
    let (s, h) = if n >= 2 { (args[n - 2].clone(), args[n - 1].clone()) } else { Default::default() };
    (value("-out").unwrap_or_else(|| "orig".into()), s, h)
}

/// What a program prints that recon-all reads.
fn usual_words(program: &str) -> Option<String> {
    match program {
        "mris_euler_number" => Some("euler # = v-e+f = 2g-2: 100 - 294 + 196 = 2 --> 0 holes\n      F =2V-4:          196 = 200-4 (0)\n      2E=3F:            588 = 588 (0)\n\ntotal defect index = 0".into()),
        _ => None,
    }
}

fn main() {
    let mut words = std::env::args();
    let program = words.next().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_string();
    let args: Vec<String> = words.collect();
    if args.iter().any(|a| matches!(a.as_str(), "-all-info" | "--all-info" | "--version" | "-version")) {
        println!("{program} {} the stand-in", args.join(" "));
        return;
    }
    let here = std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let name = std::env::var("STAND_LIST").expect("STAND_LIST");
    let threads = std::env::var("OMP_NUM_THREADS").unwrap_or_else(|_| "-".into());
    let line = format!("{here}\t{threads}\t{program}\t{}\n", args.join("\t"));
    let mut list = std::fs::OpenOptions::new().create(true).append(true).open(&name).expect("the list");
    list.write_all(line.as_bytes()).expect("the list");
    let text = std::fs::read_to_string(&name).unwrap_or_default();
    let calls = text.lines().filter(|l| l.split('\t').nth(2) == Some(&program)).count();
    if let Some(most) = std::env::var("STAND_SLOW").ok().and_then(|n| n.parse::<u64>().ok()).filter(|&n| n > 0) {
        // (a time of the call's own, so that calls end in another order than they began)
        let sum = line.bytes().fold(1469598103934665603_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(1099511628211));
        std::thread::sleep(std::time::Duration::from_millis(sum % (most + 1)));
    }
    let mut status = 0;
    for rule in std::env::var("STAND_FAIL").unwrap_or_default().split(',') {
        if let Some((who, s)) = rule.split_once('=') {
            let (who, k) = who.split_once('@').unwrap_or((who, "0"));
            if who == program && (k == "0" || k.parse() == Ok(calls)) {
                status = s.parse().unwrap_or(1);
            }
        }
    }
    let say = std::env::var("STAND_SAY").unwrap_or_default();
    let said = |who: &str| say.split(';').filter_map(|rule| rule.split_once('=')).find(|(w, _)| *w == who).map(|(_, text)| text.replace("\\n", "\n").replace("\\s", " "));
    if program == "mri_info" && args.first().is_some_and(|a| a.starts_with("--")) {
        // (a question of recon-all's: the answer alone)
        let question = args[0].trim_start_matches('-');
        let usual = match question {
            "nframes" | "cres" | "rres" | "sres" => "1",
            "type" => "uchar",
            _ => "256",
        };
        println!("{}", said(&format!("mri_info --{question}")).unwrap_or_else(|| usual.into()));
        std::process::exit(status);
    }
    println!("{program}: said on standard output");
    if let Some(text) = said(&program).or_else(|| usual_words(&program)) {
        println!("{text}");
    }
    let _ = std::io::stdout().flush();
    if program != "mri_log_likelihood" {
        // (the last line of that one is its answer)
        eprintln!("{program}: said on standard error");
    }
    if let Some(file) = after(&args, "--count", 1).first() {
        // (`mri_binarize`'s count)
        let _ = std::fs::write(file, said(&format!("{program} --count")).unwrap_or_else(|| "7 100 7.0 7.0".into()) + "\n");
    }
    // (a program takes longer than the file system's clock ticks: what is made later is younger)
    std::thread::sleep(std::time::Duration::from_millis(8));
    if status == 0 {
        let gifti = std::env::var("FS_GII").is_ok_and(|v| v == ".gii");
        for mut file in outputs(&program, &args) {
            // (the programs add the ending to a surface's or a map's name by themselves)
            let name = file.rsplit('/').next().unwrap_or_default().to_owned();
            let other = [".gii", ".mgz", ".mgh", ".annot", ".label", ".stats", ".ctab", ".dat", ".log", ".lta", ".pointset"];
            if gifti && (name.starts_with("lh.") || name.starts_with("rh.")) && !other.iter().any(|e| name.ends_with(e)) {
                file += ".gii";
            }
            let text = format!("{program} {}\n", args.join(" "));
            let more = file.ends_with("talairach_avi.log").then(|| said("talairach_avi:log")).flatten().unwrap_or_default();
            let text = format!("{text}{more}");
            if let Err(e) = std::fs::write(&file, text) {
                eprintln!("{program}: {file}: {e}");
            }
        }
    }
    std::process::exit(status);
}
