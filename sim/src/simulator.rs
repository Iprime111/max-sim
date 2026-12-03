use std::{cell::RefCell, rc::Rc};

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
    context: SimContext,
    events: Rc<RefCell<Events>>,
    isa: InstructionSet,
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

        let mut memory = Memory::default();

        for (section, permissions) in mapped_sections.into_iter().rev() {
            if section.vaddr() == 0 && section.size() == 0 {
                continue;
            }
            
            memory
                .load_section(section, permissions)
                .map_err(SimError::Load)?;
        }

        let context = SimContext::new(Hart::new(), memory);
        
        Ok(Self {
            context: context.clone(),
            events: Rc::new(RefCell::new(events)),
            isa: InstructionSet::new(context.clone()),
            halted: false,
        }
        .register_memory_callbacks())
    }

    pub fn context(&self) -> SimContext {
        self.context.clone()
    }

    pub fn sim(&mut self) -> Result<(), SimError> {
        while self.sim_step()? == BranchOutcome::Continue {}

        Ok(())
    }

    pub fn sim_step(&mut self) -> Result<BranchOutcome, SimError> {
        if self.halted {
            return Ok(BranchOutcome::Halt);
        }
        
        let pc = self.context.hart().pc();
        let raw_insn = self
            .context
            .memory()
            .fetch_instruction(pc)
            .map_err(|source| SimError::Fetch { pc, source })?;

        let decoded_insn = InstructionDecoder::decode(raw_insn);

        if let Some(cb) = &self.events.borrow().before_instr_exec {
            (*cb)(decoded_insn.clone(), self.context.clone());
        }

        let outcome = decoded_insn
            .execute(&mut self.isa)
            .map_err(|source| SimError::Execute {
                pc,
                kind: decoded_insn.kind(),
                source,
            })?;

        if let Some(cb) = &self.events.borrow().after_instr_exec {
            (*cb)(decoded_insn.clone(), self.context.clone());
        }
        
        self.halted = outcome == BranchOutcome::Halt;
        Ok(outcome)
    }

    fn register_memory_callbacks(mut self) -> Self {
        {
            let context_clone = self.context.clone();
            let events_clone = self.events.clone();

            self.context
                .memory_mut()
                .set_before_rw_access(Some(Box::new(move |access| {
                    if let Some(cb) =  &events_clone.borrow().before_rw_access {
                        (*cb)(access, context_clone.clone());
                    }
                })));
        }

        {
            let context_clone = self.context.clone();
            let events_clone = self.events.clone();

            self.context
                .memory_mut()
                .set_after_rw_access(Some(Box::new(move |access| {
                    if let Some(cb) = &events_clone.borrow().after_rw_access {
                        (*cb)(access, context_clone.clone());
                    }
                })));
        }

        self
    }
}
