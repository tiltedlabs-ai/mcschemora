use mcschemora::{Result, catalog::MinecraftData, formats, model::Schematic, nbt};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tempfile::NamedTempFile;

pub fn format(path: &Path, explicit: Option<&str>) -> Result<String> {
    let name = explicit
        .or_else(|| path.extension()?.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let name = if name == "wiki" { "blueprint" } else { &name };
    if !formats::FORMATS.contains(&name) {
        return Err(format!(
            "{}: expected one of {}",
            path.display(),
            formats::FORMATS.join(", ")
        ));
    }
    Ok(name.to_owned())
}

pub async fn load(
    path: &Path,
    format: &str,
    data: MinecraftData,
    options: &formats::ImportOptions,
) -> Result<Schematic> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(nbt::MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let scene = formats::decode(&bytes, format, Arc::new(data), options)
        .await
        .map_err(|e| format!("{}: {e}", path.display()))?;
    for message in scene.notices.iter().chain(&scene.import_diagnostics) {
        eprintln!("Warning: {message}");
    }
    Ok(scene)
}

#[derive(clap::Args)]
pub struct Output {
    pub output: PathBuf,
    #[arg(long, help = "Replace an existing output file")]
    force: bool,
}

impl Output {
    pub fn check(&self, input: &Path) -> Result<()> {
        if fs::symlink_metadata(&self.output).is_ok() {
            if !self.force {
                return Err(format!(
                    "{} already exists. Use --force to replace it",
                    self.output.display()
                ));
            }
            if let (Ok(a), Ok(b)) = (input.canonicalize(), self.output.canonicalize())
                && a == b
            {
                return Err("Choose an output path different from the input".into());
            }
        }
        Ok(())
    }

    pub fn save(&self, bytes: &[u8]) -> Result<()> {
        let write = || -> std::io::Result<()> {
            let mut file = NamedTempFile::new_in(self.output.parent().unwrap_or(Path::new(".")))?;
            file.write_all(bytes)?;
            if self.force {
                file.persist(&self.output)?;
            } else {
                file.persist_noclobber(&self.output)?;
            }
            Ok(())
        };
        write().map_err(|e| format!("{}: {e}", self.output.display()))
    }
}
