use crate::files::Output;
use mcschemora::{
    Result,
    model::Schematic,
    render::{self, View, glb, png},
};

#[derive(clap::Args)]
pub struct Args {
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=4096), help = "Square PNG size in pixels (default 1024)")]
    size: Option<u32>,
    #[arg(
        long,
        allow_negative_numbers = true,
        help = "PNG camera degrees from south toward east (default 45)"
    )]
    azimuth: Option<f64>,
    #[arg(
        long,
        allow_negative_numbers = true,
        help = "PNG camera degrees above the horizon (default 35.26)"
    )]
    elevation: Option<f64>,
    #[arg(long, help = "Use a transparent PNG background instead of white")]
    transparent: bool,
}

impl Args {
    pub fn render(&self, scene: &Schematic, dest: &Output) -> Result<()> {
        let extension = dest
            .output
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let (bytes, diagnostics) = match extension.as_str() {
            "png" => {
                let options = png::Options {
                    size: [self.size.unwrap_or(1024); 2],
                    view: match (self.azimuth, self.elevation) {
                        (None, None) => View::Isometric,
                        (azimuth, elevation) => View::angles(
                            azimuth.unwrap_or(45.),
                            elevation.unwrap_or((1. / 3f64.sqrt()).asin().to_degrees()),
                        )?,
                    },
                    transparent: self.transparent,
                    ..Default::default()
                };
                render::encode(scene, Default::default(), |s| png::encode(s, &options))?
            }
            "glb" => {
                if self.size.is_some()
                    || self.azimuth.is_some()
                    || self.elevation.is_some()
                    || self.transparent
                {
                    return Err("Camera, size and background options require PNG output".into());
                }
                render::encode(scene, Default::default(), glb::encode)?
            }
            _ => return Err("Render output must end in .png or .glb".into()),
        };
        for message in diagnostics {
            eprintln!("Warning: {message}");
        }
        dest.save(&bytes)
    }
}
