mod trace;

use std::{error::Error, path::PathBuf, process::ExitCode};

use bin_loader::BinaryReader;
use clap::Parser;
use isa_core::Register;
use sim::{Events, Sim};

#[derive(Parser)]
struct Cli {
    /// Path to the binary to execute.
    #[arg(short, long, value_name = "PATH")]
    bin: PathBuf,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if let Err(error) = run().await {
        eprintln!("Error: {error}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

async fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let binary = BinaryReader::from_path(cli.bin).await?.load().await?;

    let mut events = Events::new();
    events.before_instr_exec(trace::before_instr_exec);
    events.after_instr_exec(trace::after_instr_exec);
    events.before_rw_access(trace::before_rw_access);
    events.after_rw_access(trace::after_rw_access);

    let mut sim = Sim::new(&binary, events)?;
    sim.sim()?;

    println!("\nREGDUMP:");
    let context = sim.context();
    Register::iter().for_each(|reg| {
        let name = format!("{reg:?}");
        println!("{name:>3}: {:#06x}", context.hart().read_register(reg));
    });

    Ok(())
}
