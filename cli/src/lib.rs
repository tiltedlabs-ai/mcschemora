mod files;
mod render;
mod reports;

use clap::{Parser, Subcommand};
use files::Output;
use mcschemora::{Result, catalog::MinecraftData, formats};
use std::{ffi::OsString, path::PathBuf};

#[derive(Parser)]
#[command(name = "mcschemora", version, about = "Minecraft schematic toolkit")]
struct Cli {
    #[arg(long, global = true, help = "Use cached Minecraft data only")]
    offline: bool,
    #[arg(long, global = true, help = "Override the Minecraft data cache")]
    cache_dir: Option<PathBuf>,
    #[arg(long, global = true, help = "Override the input format")]
    from: Option<String>,
    #[arg(long, global = true, help = "Java version for Wiki blueprint input")]
    input_version: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Convert between schematic formats and Minecraft versions")]
    Convert {
        input: PathBuf,
        #[command(flatten)]
        dest: Output,

        #[arg(long, help = "Override the output format")]
        to: Option<String>,
        #[arg(long, help = "Target Minecraft version")]
        version: Option<String>,
        #[arg(long, help = "Combine regions for a single-region format")]
        flatten: bool,
        #[arg(long, help = "Accept information loss during export")]
        allow_loss: bool,
    },
    #[command(about = "Render a PNG image or GLB model")]
    Render {
        input: PathBuf,
        #[command(flatten)]
        dest: Output,
        #[command(flatten)]
        options: render::Args,
    },
    #[command(about = "Summarize a schematic or print its full inspection report")]
    Inspect {
        input: PathBuf,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "List construction items or raw recipe ingredients")]
    Materials {
        input: PathBuf,
        #[arg(long)]
        ingredients: bool,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Check for game-rule violations")]
    Validate {
        input: PathBuf,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Repair supported block states and validate a separate copy")]
    Repair {
        input: PathBuf,
        #[command(flatten)]
        dest: Output,
    },
}

pub fn run(args: impl IntoIterator<Item = OsString>) -> u8 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            return error.exit_code() as u8;
        }
    };
    match pollster::block_on(cli.execute()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("Error: {error}");
            1
        }
    }
}

impl Cli {
    async fn execute(self) -> Result<u8> {
        let data = MinecraftData::new(self.cache_dir, self.offline)?;
        let input = match &self.command {
            Command::Convert { input, dest, .. }
            | Command::Render { input, dest, .. }
            | Command::Repair { input, dest } => {
                dest.check(input)?;
                input
            }
            Command::Inspect { input, .. }
            | Command::Validate { input, .. }
            | Command::Materials { input, .. } => input,
        };
        let format = files::format(input, self.from.as_deref())?;
        let options = formats::ImportOptions {
            version: self.input_version,
            ..Default::default()
        };
        let mut scene = files::load(input, &format, data, &options).await?;
        match self.command {
            Command::Convert {
                dest,
                to,
                version,
                flatten,
                allow_loss,
                ..
            } => {
                let target = files::format(&dest.output, to.as_deref())?;
                dest.save(
                    &formats::encode(&scene, &target, version.as_deref(), allow_loss, flatten)
                        .await?,
                )?;
            }
            Command::Render { dest, options, .. } => options.render(&scene, &dest)?,
            Command::Inspect { json, .. } => reports::inspect(&scene, json)?,
            Command::Materials {
                ingredients, json, ..
            } => {
                let report = scene.material_cost().await?;
                if ingredients {
                    reports::materials(&report.raw_materials, json)?;
                } else {
                    reports::materials(&report.items, json)?;
                }
            }
            Command::Validate { json, .. } => return reports::validate(&scene, json),
            Command::Repair { dest, .. } => {
                if files::format(&dest.output, None)? != format {
                    return Err("Repair requires the same input and output format".into());
                }
                let report = scene.repair(None)?;
                for message in report.skipped {
                    eprintln!("Skipped: {message}");
                }
                let code = reports::validate(&scene, false)?;
                dest.save(&formats::encode(&scene, &format, None, false, false).await?)?;
                eprintln!(
                    "Saved {} changes to {}",
                    report.changes.len(),
                    dest.output.display()
                );
                return Ok(code);
            }
        }
        Ok(0)
    }
}
