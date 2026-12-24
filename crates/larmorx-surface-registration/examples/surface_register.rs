// SPDX-License-Identifier: Apache-2.0
//! The registration on GIFTI files, for the test bench (`validation/investigations/
//! surface-registration/`): `surface_register <person's sphere> <its map> <reference's sphere>
//! <its map> <output sphere> [--name value ...]`. It prints what each stage did.

use std::path::Path;

use larmorx_surface_registration::energy::Price;
use larmorx_surface_registration::register::{Input, Options, Stage, register};
use larmorx_surface_registration::rotation::Search;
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
    let (mut levels, mut steps) = (vec![2.0, 3.0, 4.0, 5.0, 6.0], vec![30.0]);
    let mut weight = None;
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
            "--flatten" => o.flatten = Some(value.parse()?),
            "--weight" => weight = Some(read_map(Path::new(value))?),
            "--rotation" => {
                o.rotation = match numbers(value)[..] {
                    [reach, apart, starts] => Some(Search {
                        reach,
                        apart,
                        starts: starts as usize,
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
    let (person, reference) = (read(sphere)?, read(to)?);
    let (a, b) = (read_map(Path::new(map))?, read_map(Path::new(to_map))?);
    let clock = std::time::Instant::now();
    let mut done = register(
        &Input {
            sphere: &person,
            maps: std::iter::once(&a[..])
                .chain(more.iter().map(|m| &m.0[..]))
                .collect(),
            weight: weight.as_deref(),
        },
        &Input {
            sphere: &reference,
            maps: std::iter::once(&b[..])
                .chain(more.iter().map(|m| &m.1[..]))
                .collect(),
            weight: None,
        },
        &o,
    )?;
    let seconds = clock.elapsed().as_secs_f64();
    println!("rotation correlation {:.4}", done.rotated);
    let starts = done.starts.iter().map(|s| format!("{:.4} {:.5}", s.0, s.1));
    println!("starts {}", starts.collect::<Vec<_>>().join(", "));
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
    let u = done.untangled;
    println!("turned over {} moved {} left {}", u.found, u.moved, u.left);
    println!("seconds {seconds:.3}");
    done.sphere.structure = structure;
    done.sphere.write_sphere(Path::new(out))?;
    Ok(())
}
