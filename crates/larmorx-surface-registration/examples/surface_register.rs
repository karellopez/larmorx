// SPDX-License-Identifier: Apache-2.0
//! The registration on GIFTI files, for the test bench (`validation/investigations/
//! surface-registration/`): `surface_register <person's sphere> <its map> <reference's sphere>
//! <its map> <output sphere> [--name value ...]`. It prints what each stage did.

use std::path::Path;

use larmorx_surface_registration::cli::warnings;
use larmorx_surface_registration::energy::Price;
use larmorx_surface_registration::metric::measure;
use larmorx_surface_registration::register::{Input, Options, Stage, register};
use larmorx_surface_registration::rotation::{Search, matrix, turn};
use larmorx_surface_registration::surface::{Surface, read_map};

fn numbers(text: &str) -> Vec<f64> {
    text.split(',')
        .map(|v| v.parse().unwrap_or_else(|_| panic!("not a number: {v}")))
        .collect()
}

fn list(v: &[f64]) -> String {
    v.iter()
        .map(|v| format!("{v:.4}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sphere, map, to, to_map, out, rest @ ..] = &args[..] else {
        return Err("surface_register <sphere> <map> <reference sphere> <map> <output>".into());
    };
    let mut o = Options::default();
    let mut structure = "CortexLeft".to_owned();
    let price = o.stages[0].price;
    let (mut shape, mut area, mut steep) = (vec![price.shape], vec![price.area], vec![price.steep]);
    let (mut levels, mut steps) = (vec![3.0, 4.0, 5.0, 6.0], vec![30.0]);
    let mut weight = None;
    let mut turned = Vec::new();
    let mut sign = 1.0;
    let mut reference_weight = None;
    let (mut cortex, mut average) = (None, None);
    // more maps: the person's, the reference's
    let mut more: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    for pair in rest.chunks(2) {
        let [name, value] = pair else {
            return Err(format!("{} takes a value", pair[0]).into());
        };
        match name.as_str() {
            "--threads" => o.n_threads = value.parse()?,
            "--structure" => structure = value.clone(),
            "--levels" => levels = numbers(value),
            "--shape" => shape = numbers(value),
            "--area" => area = numbers(value),
            "--steep" => steep = numbers(value),
            "--steps" => steps = numbers(value),
            "--enough" => o.enough = value.parse()?,
            "--tolerance" => o.tolerance = value.parse()?,
            "--iterations" => o.iterations = value.parse()?,
            "--maps" => {
                let (a, b) = value
                    .split_once(',')
                    .ok_or("--maps <person's>,<reference's>")?;
                more.push((read_map(Path::new(a))?, read_map(Path::new(b))?));
            }
            "--importance" => o.importance = numbers(value),
            "--together" => o.together = value.parse()?,
            "--narrow" => o.narrow = value.parse()?,
            "--from" => o.from = numbers(value).iter().map(|&v| v as usize).collect(),
            // the price begins from the cortex's own measure: the person's cortex, the average person's
            // measure (six single-precision numbers a vertex), how much and on which mesh
            "--cortex" => cortex = Some(Surface::read(Path::new(value))?),
            "--reference-measure" => {
                let bytes = std::fs::read(value)?;
                let numbers = bytes.as_chunks::<4>().0.iter();
                let numbers: Vec<f64> = numbers.map(|b| f32::from_le_bytes(*b).into()).collect();
                average = Some(numbers.as_chunks::<6>().0.to_vec());
            }
            "--cortex-measure" => {
                let v = numbers(value);
                o.cortex = (v[0], v[1] as usize);
            }
            "--slack" => o.slack = value.parse()?,
            "--flatten" => o.flatten = Some(value.parse()?),
            // the person's sphere as if it had arrived turned: a quaternion, or a matrix's rows
            "--turn" => turned = numbers(value),
            // how much the reference's vertices count
            "--reference-weight" => reference_weight = Some(read_map(Path::new(value))?),
            // the first map times this
            "--sign" => sign = value.parse()?,
            "--weight" => weight = Some(read_map(Path::new(value))?),
            "--rotation" => {
                o.rotation = match numbers(value)[..] {
                    [within, starts, level, ref around @ ..] => Some(Search {
                        within,
                        starts: starts as usize,
                        level: level as usize,
                        steps: 30,
                        around: around.to_vec(),
                    }),
                    _ => None,
                }
            }
            _ => return Err(format!("unknown option {name}").into()),
        }
    }
    let pick = |v: &[f64], i: usize| v[i.min(v.len() - 1)];
    o.stages = (0..levels.len())
        .map(|i| Stage {
            level: levels[i] as usize,
            price: Price {
                shape: pick(&shape, i),
                area: pick(&area, i),
                steep: pick(&steep, i),
            },
            steps: pick(&steps, i) as usize,
        })
        .collect();
    let read = |p: &String| Surface::read(Path::new(p));
    let (mut person, reference) = (read(sphere)?, read(to)?);
    let by = match turned[..] {
        [w, x, y, z] => Some(matrix([x, y, z].map(|v| v / (1.0 + w)))),
        [a, b, c, d, e, f, g, h, i] => Some([[a, b, c], [d, e, f], [g, h, i]]),
        _ => None,
    };
    if let Some(m) = by {
        person.points.iter_mut().for_each(|p| *p = turn(&m, *p));
    }
    let (mut a, b) = (read_map(Path::new(map))?, read_map(Path::new(to_map))?);
    a.iter_mut().for_each(|v| *v *= sign);
    let own = cortex
        .as_ref()
        .map(|c: &Surface| measure(&person.points, &c.points, &c.faces));
    let clock = std::time::Instant::now();
    let mut done = register(
        &Input {
            sphere: &person,
            maps: std::iter::once(&a[..])
                .chain(more.iter().map(|m| &m.0[..]))
                .collect(),
            weight: weight.as_deref(),
            measure: own.as_deref(),
        },
        &Input {
            sphere: &reference,
            maps: std::iter::once(&b[..])
                .chain(more.iter().map(|m| &m.1[..]))
                .collect(),
            weight: reference_weight.as_deref(),
            measure: average.as_deref(),
        },
        &o,
    )?;
    let seconds = clock.elapsed().as_secs_f64();
    println!("rotation correlation {:.4}", done.rotated);
    let s = &done.searched;
    println!("search seconds {:.3}", s.seconds);
    // its correlation, the energy it comes to, the rotation there row by row
    let tried = s.tried.iter().map(|t| {
        let m = t.rotation.as_flattened().iter().map(f64::to_string);
        let m = m.collect::<Vec<_>>().join(" ");
        format!("{:.4} {:.5} {m}", t.correlation, t.energy)
    });
    println!("tried {}", tried.collect::<Vec<_>>().join(", "));
    for around in &s.around {
        println!("around {}", list(around));
    }
    for r in &done.reports {
        println!(
            "level {} correlation {} -> {} maps {:.5} -> {:.5} price {:.5} -> {:.5} steps {} iterations {} seconds {:.3}",
            r.level,
            list(&r.before.correlations),
            list(&r.after.correlations),
            r.before.maps,
            r.after.maps,
            r.before.price,
            r.after.price,
            r.steps,
            r.iterations,
            r.seconds
        );
    }
    print!(
        "ambiguity {:.3}\n{}",
        done.ambiguity.unwrap_or(f64::NAN),
        warnings(&done)
    );
    let u = done.untangled;
    println!("turned over {} moved {} left {}", u.found, u.moved, u.left);
    println!("seconds {seconds:.3}");
    done.sphere.structure = structure;
    done.sphere.write_sphere(Path::new(out))?;
    Ok(())
}
