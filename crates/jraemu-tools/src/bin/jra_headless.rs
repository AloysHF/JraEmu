//! Run a guest headlessly and capture its presented framebuffer.
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use jraemu_core::{JraKey, JraMachine, JraPackage};

#[derive(Parser, Debug)]
#[command(name = "jra_headless", about = "Headless JRA machine harness")]
struct Args {
    /// A `.jra` package or an installed application directory
    #[arg(value_name = "PATH")]
    path: PathBuf,

    /// Register an installed directory as a StartApplet target (repeatable)
    #[arg(long, value_name = "DIR")]
    applet: Vec<PathBuf>,

    /// Number of frames to run
    #[arg(long, default_value_t = 60)]
    frames: u64,

    /// Shared budget for boot, then a fresh budget per frame
    #[arg(long, default_value_t = jraemu_core::DEFAULT_INSTRUCTION_LIMIT)]
    instruction_limit: u64,

    /// Write a PNG screenshot of the presented frame
    #[arg(short = 'S', long)]
    screenshot: Option<PathBuf>,

    /// Schedule a key press at a frame, e.g. `5:ok` (released on the next frame)
    #[arg(long = "press", value_name = "FRAME:KEY")]
    press: Vec<String>,
}

impl Args {
    fn load(&self) -> Result<JraMachine> {
        let mut machine = JraMachine::new();
        if self.path.is_dir() {
            machine
                .load_directory(&self.path)
                .with_context(|| format!("loading {}", self.path.display()))?;
        } else {
            let pkg = JraPackage::from_path(&self.path)?;
            machine
                .load_package(&pkg)
                .with_context(|| format!("loading {}", self.path.display()))?;
        }
        for path in &self.applet {
            let mut target = JraMachine::new();
            target
                .load_directory(path)
                .with_context(|| format!("loading applet {}", path.display()))?;
            machine.register_applet(target)?;
        }
        Ok(machine)
    }
}

fn main() -> Result<()> {
    env_logger::init();
    let args = Args::parse();
    let mut machine = args.load()?;

    println!(
        "loaded: name={:?} state={:?}",
        machine.name,
        machine.state()
    );

    let mut presses = Vec::new();
    for spec in &args.press {
        let (frame, name) = spec
            .split_once(':')
            .with_context(|| format!("expected FRAME:KEY, got {spec}"))?;
        let frame: u64 = frame
            .parse()
            .with_context(|| format!("bad frame in {spec}"))?;
        let key = JraKey::from_name(name).with_context(|| format!("invalid key in {spec}"))?;
        presses.push((frame, key));
    }
    machine.boot(args.instruction_limit)?;
    for i in 0..args.frames {
        for &(frame, key) in &presses {
            if frame == i {
                machine.input.set(key, true);
            } else if frame + 1 == i {
                machine.input.set(key, false);
            }
        }
        machine.run_frame(args.instruction_limit)?;
    }
    println!(
        "ran {} frames, {} display updates",
        machine.frame(),
        machine.presentations()
    );

    if let Some(path) = &args.screenshot {
        anyhow::ensure!(
            machine.presentations() > 0,
            "guest has not presented a frame"
        );
        let pixels = machine.frame_pixels();
        let (w, h) = (
            machine.screen.resolution.width as u32,
            machine.screen.resolution.height as u32,
        );
        let mut buf = Vec::with_capacity(pixels.len() * 3);
        for px in &pixels {
            buf.push((px >> 16) as u8);
            buf.push((px >> 8) as u8);
            buf.push(*px as u8);
        }
        image::save_buffer(path, &buf, w, h, image::ExtendedColorType::Rgb8)
            .with_context(|| format!("writing screenshot {}", path.display()))?;
        println!("screenshot: {}", path.display());
    }

    Ok(())
}
