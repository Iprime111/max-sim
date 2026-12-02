use bin_loader::LoadedBinary;
use isa_core::{
    Address, BranchOutcome, ExecutionError, Hart, InstructionDecoder, InstructionKind,
    InstructionSet, Memory, MemoryError, Permissions, Section, SimContext,
};
use thiserror::Error;

use crate::Events;

const READ: Permissions = Permissions {
    read: true,
    write: false,
    execute: false,
};
const READ_EXECUTE: Permissions = Permissions {
    execute: true,
    ..READ
};
const READ_WRITE: Permissions = Permissions {
    write: true,
    ..READ
};
const READ_WRITE_EXECUTE: Permissions = Permissions {
    execute: true,
    ..READ_WRITE
};

#[derive(Debug, Error)]
pub enum SimError {
    #[error("could not load a section into memory: {0}")]
    Load(#[source] MemoryError),
    #[error("could not fetch an instruction at {pc:#06x}: {source}")]
    Fetch { pc: Address, source: MemoryError },
    #[error("could not execute {kind:?} at {pc:#06x}: {source}")]
    Execute {
        pc: Address,
        kind: InstructionKind,
        source: ExecutionError,
    },
}

pub struct Sim {
    hart: Hart,
    memory: Memory,
    halted: bool,
}

impl Sim {
    pub fn new(binary: &LoadedBinary, events: Events) -> Result<Self, SimError> {
        let sections = binary.sections();
        let mapped_sections: [(&dyn Section<Data = u8>, Permissions); 5] = [
            (sections.code(), READ_EXECUTE),
            (sections.cdata(), READ),
            (sections.smc(), READ_WRITE_EXECUTE),
            (sections.data(), READ_WRITE),
            (sections.mem(), READ_WRITE),
        ];

        let mut memory = Memory::default(); // Empty callbacks for now
        for (section, permissions) in mapped_sections.into_iter().rev() {
            if section.vaddr() == 0 && section.size() == 0 {
                continue;
            }
            memory
                .load_section(section, permissions)
                .map_err(SimError::Load)?;
        }

        Ok(Self {
            hart: Hart::new(),
            memory,
            halted: false,
        })
    }

    pub fn sim(&mut self) -> Result<(), SimError> {
        while self.sim_step()? == BranchOutcome::Continue {}

        Ok(())
    }

    pub fn sim_step(&mut self) -> Result<BranchOutcome, SimError> {
        if self.halted {
            return Ok(BranchOutcome::Halt);
        }

        let pc = self.hart.pc();
        let raw_insn = self
            .memory
            .fetch_instruction(pc)
            .map_err(|source| SimError::Fetch { pc, source })?;

        let decoded_insn = InstructionDecoder::decode(raw_insn);
        let context = SimContext::new(&mut self.hart, &mut self.memory);
        let mut isa = InstructionSet::new(context);

        let outcome = decoded_insn
            .execute(&mut isa)
            .map_err(|source| SimError::Execute {
                pc,
                kind: decoded_insn.kind(),
                source,
            })?;

        self.halted = outcome == BranchOutcome::Halt;
        Ok(outcome)
    }
}
