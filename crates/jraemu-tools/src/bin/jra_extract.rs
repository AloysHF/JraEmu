//! Extract a `.jra` package into a directory.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use jraemu_core::JraPackage;

#[derive(Parser, Debug)]
#[command(name = "jra_extract", about = "Extract a JRA distribution package")]
struct Args {
    /// Input `.jra` package
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Output directory
    #[arg(value_name = "OUTPUT")]
    output: PathBuf,
}

fn main() -> Result<()> {
    env_logger::init();
    let args = Args::parse();
    let pkg = JraPackage::from_path(&args.input).context("failed to open package")?;
    let count = pkg
        .extract_to(&args.output)
        .context("failed to extract package")?;
    println!("extracted {count} files to {}", args.output.display());
    Ok(())
}
