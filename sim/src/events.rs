use isa_core::{Instruction, MemoryAccess, SimContext};

pub type SimCallback<T> = Box<dyn Fn(T, SimContext<'_>) -> ()>;
type OptSimCallback<T> = Option<SimCallback<T>>;

#[derive(Default)]
pub struct Events {
    pub(crate) before_rw_access: OptSimCallback<MemoryAccess>,
    pub(crate) after_rw_access: OptSimCallback<MemoryAccess>,

    pub(crate) before_instr_exec: OptSimCallback<Instruction>,
    pub(crate) after_instr_exec: OptSimCallback<Instruction>,
}

impl Events {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn before_rw_access(mut self, cb: SimCallback<MemoryAccess>) -> Self {
        self.before_rw_access = Some(cb);
        self
    }

    pub fn after_rw_access(mut self, cb: SimCallback<MemoryAccess>) -> Self {
        self.after_rw_access = Some(cb);
        self
    }

    pub fn before_instr_exec(mut self, cb: SimCallback<Instruction>) -> Self {
        self.before_instr_exec = Some(cb);
        self
    }

    pub fn after_instr_exec(mut self, cb: SimCallback<Instruction>) -> Self {
        self.after_instr_exec = Some(cb);
        self
    }
}
