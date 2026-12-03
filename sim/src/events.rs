use isa_core::{Instruction, MemoryAccess, SimContext};

type SimCallbackBoxed<T> = Box<dyn Fn(T, SimContext) -> ()>;
type OptSimCallback<T> = Option<SimCallbackBoxed<T>>;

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

    pub fn before_rw_access(&mut self, cb: impl Fn(MemoryAccess, SimContext) -> () + 'static) {
        self.before_rw_access = Some(Box::new(cb));
    }

    pub fn after_rw_access(&mut self, cb: impl Fn(MemoryAccess, SimContext) -> () + 'static) {
        self.after_rw_access = Some(Box::new(cb));
    }

    pub fn before_instr_exec(&mut self, cb: impl Fn(Instruction, SimContext) -> () + 'static) {
        self.before_instr_exec = Some(Box::new(cb));
    }

    pub fn after_instr_exec(&mut self, cb: impl Fn(Instruction, SimContext) -> () + 'static) {
        self.after_instr_exec = Some(Box::new(cb));
    }
}
