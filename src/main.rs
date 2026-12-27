#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod color;
mod decode;
mod export;
#[cfg(any(feature = "gui", all(target_os = "macos", feature = "apple-gui")))]
mod gui;
mod hardware;

use anyhow::{bail, ensure, Context, Result};
use decode::analyze;
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Options {
    pub interval: u8,
    pub subsample: bool,
    pub gpu: bool,
    pub legacy: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            interval: 1,
            subsample: true,
            gpu: false,
            legacy: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Sample {
    pub time: f64,
    pub peak: f64,
    pub avg: f64,
    pub r709: f64,
    pub rp3: f64,
    pub r2020: f64,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub filename: String,
    pub decoder: String,
    pub options: Options,
    #[serde(rename = "totalDuration")]
    pub total_duration: f64,
    pub results: Vec<Sample>,
    pub stats: color::Stats,
    pub warnings: Vec<String>,
    pub ffmpeg: String,
    pub dimensions: [u32; 2],
    pub range: String,
}

const USAGE:&str="hdr-lumex-2 [VIDEO]\nhdr-lumex-2 --analyze VIDEO [--interval 0|1|2] [--full] [--gpu] [--legacy] [--html OUTPUT] [--png OUTPUT] [--json OUTPUT]";

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let arg = args.next();
    if arg.as_deref() == Some("--help".as_ref()) {
        println!("{USAGE}");
        return Ok(());
    }
    if arg.as_deref() != Some("--analyze".as_ref()) {
        ensure!(args.next().is_none(), "{USAGE}");
        #[cfg(any(feature = "gui", all(target_os = "macos", feature = "apple-gui")))]
        return gui::run(arg.map(PathBuf::from));
        #[cfg(not(any(feature = "gui", all(target_os = "macos", feature = "apple-gui"))))]
        bail!("{USAGE}");
    }
    let path = PathBuf::from(args.next().context(USAGE)?);
    let mut options = Options::default();
    let mut html = None;
    let mut png = None;
    let mut json = None;
    while let Some(opt) = args.next() {
        match opt.to_str().context(USAGE)? {
            "--interval" => {
                options.interval = args
                    .next()
                    .context(USAGE)?
                    .to_str()
                    .context(USAGE)?
                    .parse()?
            }
            "--full" => options.subsample = false,
            "--gpu" => options.gpu = true,
            "--legacy" => options.legacy = true,
            "--html" => html = Some(PathBuf::from(args.next().context(USAGE)?)),
            "--png" => png = Some(PathBuf::from(args.next().context(USAGE)?)),
            "--json" => json = Some(PathBuf::from(args.next().context(USAGE)?)),
            _ => bail!("{USAGE}"),
        }
    }
    let report = analyze(&path, options, &AtomicBool::new(false), |_, _| {})?;
    if let Some(file) = html {
        export::html(&file, &report)?;
    }
    if let Some(file) = png {
        export::png(&file, &report)?;
    }
    if let Some(file) = json {
        let mut out = std::io::BufWriter::new(create(&file)?);
        serde_json::to_writer_pretty(&mut out, &report)?;
        std::io::Write::flush(&mut out)?;
    } else {
        println!("{}", serde_json::to_string(&report)?);
    }
    Ok(())
}

// Refuse collisions, including symlinks to the input media.
fn create(path: &Path) -> Result<std::fs::File> {
    std::fs::File::create_new(path)
        .with_context(|| format!("Choose a new, writable output file ({})", path.display()))
}
