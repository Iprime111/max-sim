use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

use crate::{Hart, Memory};

#[derive(Clone)]
pub struct SimContext {
    hart: Rc<RefCell<Hart>>,
    memory: Rc<RefCell<Memory>>,
}

impl SimContext {
    pub fn new(hart: Hart, memory: Memory) -> SimContext {
        Self {
            hart: Rc::new(RefCell::new(hart)),
            memory: Rc::new(RefCell::new(memory)),
        }
    }

    pub fn hart(&self) -> Ref<'_, Hart> {
        self.hart.borrow()
    }

    pub fn memory(&self) -> Ref<'_, Memory> {
        self.memory.borrow()
    }

    pub fn hart_mut(&mut self) -> RefMut<'_, Hart> {
        self.hart.borrow_mut()
    }

    pub fn memory_mut(&mut self) -> RefMut<'_, Memory> {
        self.memory.borrow_mut()
    }
}
