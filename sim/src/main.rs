mod simulator;

use std::{error::Error, path::PathBuf};

use bin_loader::BinaryReader;
use clap::Parser;
use simulator::Sim;

#[derive(Parser)]
struct Cli {
    /// Path to the binary to execute.
    #[arg(short, long, value_name = "PATH")]
    bin: PathBuf,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let binary = BinaryReader::from_path(cli.bin).await?.load().await?;
    let mut sim = Sim::new(&binary)?;
    sim.sim()?;
    Ok(())
}
