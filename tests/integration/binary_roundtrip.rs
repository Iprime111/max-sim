use std::{
    cell::Cell,
    env,
    error::Error,
    fs,
    path::PathBuf,
    process,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

use bin_loader::{
    BinaryReader, BinarySections, BinaryWriter, CodeSection, DataSection, LoadedBinary,
    UninitializedSection,
};
use isa_core::{
    BranchOutcome, Instruction,
    InstructionKind::{Add, Brn},
    Register::{R0, R1},
};
use sim::{Events, Sim};

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[tokio::test]
async fn writes_loads_and_executes_binary() -> Result<(), Box<dyn Error>> {
    let instructions = [
        Instruction::new(Add, R1, R0, R0, 40),
        Instruction::new(Add, R1, R1, R0, 2),
        // A taken branch to an unaligned target halts the machine.
        Instruction::new(Brn, R0, R0, R0, 1),
    ];

    let binary = LoadedBinary::new(BinarySections::new(
        CodeSection::from_instructions(&instructions),
        DataSection::from_bytes(0x1000, &[]),
        UninitializedSection::new(0x2000, 0),
        DataSection::from_bytes(0x3000, &[]),
        UninitializedSection::new(0x4000, 0),
        DataSection::from_bytes(0, &[]),
    ));

    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = env::temp_dir().join(format!("max-sim-{}-{timestamp}.toy", process::id()));

    {
        let file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .await?;
        
        BinaryWriter::new(file).save(&binary).await?;
    }
    
    let temp_file = TempFile(path);
    let loaded = BinaryReader::from_path(&temp_file.0).await?.load().await?;

    let result = Rc::new(Cell::new(0));
    let observed_register = Rc::clone(&result);
    
    let mut events = Events::new();
    events.after_instr_exec(move |_, context| {
        observed_register.set(context.hart().read_register(R1));
    });
    
    let mut sim = Sim::new(&loaded, events)?;

    assert_eq!(sim.sim_step()?, BranchOutcome::Continue);
    assert_eq!(result.get(), 40);
    assert_eq!(sim.sim_step()?, BranchOutcome::Continue);
    assert_eq!(result.get(), 42);
    assert_eq!(sim.sim_step()?, BranchOutcome::Halt);
    assert_eq!(result.get(), 42);
    
    Ok(())
}
