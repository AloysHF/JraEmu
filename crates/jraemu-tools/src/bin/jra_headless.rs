//! Deterministic headless harness: load a package/directory, boot, run frames,
//! and capture a screenshot. Guest program execution is not implemented; the
//! tool reports that honestly via the machine's boot result.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use jraemu_core::{JraMachine, JraPackage};

#[derive(Parser, Debug)]
#[command(name = "jra_headless", about = "Headless JRA machine harness")]
struct Args {
    /// A `.jra` package or an installed application directory
    #[arg(value_name = "PATH")]
    path: PathBuf,

    /// Number of frames to run
    #[arg(long, default_value_t = 60)]
    frames: u64,

    /// Instruction budget per frame
    #[arg(long, default_value_t = 5_000_000)]
    instruction_limit: u64,

    /// Write a PNG screenshot of the presented frame
    #[arg(short = 'S', long)]
    screenshot: Option<PathBuf>,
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

    match machine.boot(args.instruction_limit) {
        Ok(()) => {
            for _ in 0..args.frames {
                machine.run_frame(args.instruction_limit)?;
            }
            println!("ran {} frames", machine.frame());
        }
        Err(e) => {
            // Honest reporting: do not fabricate guest execution. We still
            // render a deterministic boot frame for visual inspection.
            println!("boot: {e}");
            machine.render_boot_frame();
        }
    }

    if let Some(path) = &args.screenshot {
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
