use std::path::Path;

use bin_loader::{
    BinarySections, BinaryWriter, BinaryWriterError, CodeSection, DataSection, LoadedBinary,
    UninitializedSection,
};
use isa_core::{
    Address, Instruction,
    InstructionKind::{Add, Brn, Ld, Mul, St},
    Register::{R0, R1, R2},
};

const DATA_ADDRESS: Address = 0x3000;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), BinaryWriterError> {
    let output_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    // A branch to an unaligned target halts the machine.
    let halt = Instruction::new(Brn, R0, R0, R0, 1);

    let programs: [(&str, &[Instruction]); 3] = [
        (
            "add.toy",
            &[
                Instruction::new(Add, R1, R0, R0, 40),
                Instruction::new(Add, R1, R1, R0, 2),
                halt,
            ],
        ),
        (
            "multiply.toy",
            &[
                Instruction::new(Add, R1, R0, R0, 6),
                Instruction::new(Mul, R2, R1, R0, 7),
                halt,
            ],
        ),
        (
            "store_load.toy",
            &[
                Instruction::new(Add, R1, R0, R0, 42),
                Instruction::new(St, R1, R0, R0, DATA_ADDRESS),
                Instruction::new(Ld, R2, R0, R0, DATA_ADDRESS),
                halt,
            ],
        ),
    ];

    for (filename, instructions) in programs {
        let binary = LoadedBinary::new(BinarySections::new(
            CodeSection::from_instructions(instructions),
            DataSection::from_bytes(0x1000, &[]),
            UninitializedSection::new(0x2000, 0),
            DataSection::from_bytes(DATA_ADDRESS, &[]),
            UninitializedSection::new(0x4000, 0),
            DataSection::from_bytes(0, &[]),
        ));
        BinaryWriter::from_path(output_dir.join(filename))
            .await?
            .save(&binary)
            .await?;
    }

    Ok(())
}
