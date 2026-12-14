use mcschemora::{Result, model::Schematic};
use std::io::{self, Write};

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, value).map_err(|e| e.to_string())?;
    writeln!(out).map_err(|e| e.to_string())
}

pub fn inspect(scene: &Schematic, json: bool) -> Result<()> {
    let report = scene.inspect()?;
    if json {
        return print_json(&report);
    }
    let blocks: u64 = report
        .blocks
        .iter()
        .filter(|(id, _)| {
            !matches!(
                id.as_str(),
                "minecraft:air" | "minecraft:void_air" | "minecraft:cave_air"
            )
        })
        .map(|(_, count)| count)
        .sum();
    println!("Edition:  {}", report.edition);
    println!("Version:  {}", report.version);
    println!("Blocks:   {blocks}");
    println!("Entities: {}", report.entity_count);
    println!("Regions:  {}", report.regions.len());
    for (name, [x, y, z]) in report.regions {
        println!("  {name}  {x} × {y} × {z}");
    }
    for diagnostic in report.diagnostics {
        eprintln!("{}: {}", diagnostic.path, diagnostic.message);
    }
    Ok(())
}

pub fn materials<T: serde::Serialize + std::fmt::Display>(
    items: &std::collections::BTreeMap<String, T>,
    json: bool,
) -> Result<()> {
    if json {
        return print_json(items);
    }
    for (id, count) in items {
        println!("{count:>10}  {id}");
    }
    Ok(())
}

pub fn validate(scene: &Schematic, json: bool) -> Result<u8> {
    let report = scene.validate();
    if json {
        print_json(&report)?;
    } else {
        for (label, messages) in [
            ("Error", &report.errors),
            ("Warning", &report.warnings),
            ("Unknown", &report.unknown),
        ] {
            for message in messages {
                println!("{label}: {message}");
            }
        }
        println!(
            "{} errors, {} warnings, {} unknown",
            report.errors.len(),
            report.warnings.len(),
            report.unknown.len()
        );
    }
    Ok(u8::from(!report.errors.is_empty()))
}
