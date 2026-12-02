use crate::{Hart, Memory};

pub struct SimContext<'a> {
    hart: &'a mut Hart,
    memory: &'a mut Memory,
}

impl<'a> SimContext<'a> {
    pub fn new(hart: &'a mut Hart, memory: &'a mut Memory) -> SimContext<'a> {
        Self { hart, memory }
    }

    pub fn hart(&self) -> &Hart {
        self.hart
    }

    pub fn memory(&self) -> &Memory {
        self.memory
    }

    pub fn hart_mut(&mut self) -> &mut Hart {
        self.hart
    }

    pub fn memory_mut(&mut self) -> &mut Memory {
        self.memory
    }
}
