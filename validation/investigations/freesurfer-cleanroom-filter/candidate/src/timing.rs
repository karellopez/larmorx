// SPDX-License-Identifier: Apache-2.0
//! `fs-filter-candidate time <function> <folder> <times> <threads>...`: a filter's time on the volumes of
//! `../speed/speed.py inputs`, the best of the runs, on each number of threads.

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Environment, Process};

fn process() -> Process {
    let (out, err) = (Box::new(std::io::sink()), Box::new(std::io::sink()));
    Process::new(Environment::from_process(), UpstreamDefects::default(), out, err)
}

/// A volume `speed.py` wrote: its voxels, and its extent and type at the start of the `.w` file.
fn read(p: &mut Process, folder: &Path, name: &str) -> Mri {
    let head = std::fs::read_to_string(folder.join(format!("{name}.w"))).expect("the volume's header");
    let n: Vec<i32> = head.split(' ').take(4).map(|v| v.parse().expect("a number")).collect();
    let Ok(mut m) = p.mri_alloc_sequence(n[0], n[1], n[2], n[3], 1) else {
        panic!("no volume");
    };
    m.voxels = Some(std::fs::read(folder.join(name)).expect("the volume's voxels"));
    m
}

pub fn run(args: &[String]) -> ExitCode {
    let [what, folder, times, threads @ ..] = args else {
        eprintln!("usage: fs-filter-candidate time <function> <folder> <times> <threads>...");
        return ExitCode::from(2);
    };
    let folder = Path::new(folder);
    let times: usize = times.parse().unwrap_or(1);
    let mut p = process();
    let volume = |p: &mut Process, name: &str| read(p, folder, name);
    let first = match what.as_str() {
        "gaussian_uchar" | "reclassify" | "planes" | "strands" | "gentle_points" | "control_points" | "normalize_3d" => "brain",
        "border" => "labels",
        "segments" | "distance" | "largest_component" | "islands" => "wm",
        _ => "norm_f",
    };
    let second = match what.as_str() {
        "reclassify" | "planes" => "labels",
        "strands" => "wm",
        "voronoi" | "bubble" => "marks",
        _ => first,
    };
    let a = volume(&mut p, first);
    let b = volume(&mut p, second);
    assert!(a.kind == types::UCHAR || a.kind == types::FLOAT);
    let mut line = format!("{what:20}");
    for t in threads {
        let t: usize = t.parse().unwrap_or(1);
        let mut best = f64::INFINITY;
        for _ in 0..times {
            let (mut a, mut b) = (a.clone(), b.clone());
            let k = match what.as_str() {
                "gaussian_uchar" => p.mri_gaussian_1d(0.25, 100).ok(),
                "gaussian_float" => p.mri_gaussian_1d(1.0, 100).ok(),
                _ => None,
            };
            let start = Instant::now();
            let ok = match what.as_str() {
                "gaussian_uchar" | "gaussian_float" => p.mri_convolve_gaussian(&mut a, Dst::New, k.as_ref().expect("a kernel"), t).is_ok(),
                "smooth_float" => p.mri_gaussian_smooth(&mut a, 2.0, 1, Dst::New, t).is_ok(),
                "mean5" => p.mri_mean(&mut a, Dst::New, 5, t).is_ok(),
                "sobel" => p.mri_sobel(&mut a, None, None, t).is_ok(),
                "border" => p.mri_mark_border_voxels(&mut a, Dst::New, t).is_ok(),
                "reclassify" => p.mri_reclassify(&a, &mut b, Dst::Other, 79.0, 100.0, 5, t).is_ok(),
                "planes" => p.mri_plane_curve_segment(&a, &mut b, 5, 3.0, 100.0, 80.0, t).is_ok(),
                "strands" => p.mri_thicken_thin_wm_strands(&a, &mut b, 4, 20, 125.0, t).is_ok(),
                "segments" => p.mri_segment(&a, 5.0, 255.0).is_ok(),
                "distance" => p.mri_distance_transform(&mut a, Dst::New, 110, 10.0, 1, None).is_ok(),
                "voronoi" => p.mri_voronoi_diagram(&mut a, &mut b, Dst::New, t).is_ok(),
                "bubble" => p.mri_soap_bubble(&mut a, &mut b, Dst::New, 30, -1.0, t).is_ok(),
                "gentle_points" => p.mri_norm_gently_find_points(&mut a, 110.0, 25.0, 10.0, None, None, t).is_ok(),
                "control_points" => p.mri_norm_find_control_points(&mut a, 110.0, 25.0, 10.0, None, 2, None, t).is_ok(),
                "normalize_3d" => p.mri_3d_normalize(None, &mut a, 110.0, Dst::Src, 25.0, 10.0, false, true, 8.0, None, t).is_ok(),
                "largest_component" => p.largest_component_6(&mut a, t).is_ok(),
                "islands" => p.mri_remove_volume_islands(&mut a, 5.0, 1, Dst::New, t).is_ok(),
                other => {
                    eprintln!("no function {other}");
                    return ExitCode::from(2);
                }
            };
            assert!(ok, "the function ended the program");
            best = best.min(start.elapsed().as_secs_f64());
        }
        line += &format!("  {t} threads {:8.1} ms", best * 1000.0);
    }
    println!("{line}");
    ExitCode::SUCCESS
}
