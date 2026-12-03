use enum_iter::EnumIter;

use crate::Address;

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter)]
pub enum Register {
    R0,
    R1,
    R2,
    R3,
    R4,
    R5,
    R6,
    R7,
    R8,
    R9,
    R10,
    R11,
    R12,
    R13,
    R14,
    R15,
}

#[derive(Debug)]
pub struct Hart {
    registers: [u16; 16],
    pub(crate) pc: Address,
}

impl Hart {
    pub const ENTRY_POINT: Address = 0x04;

    pub const fn new() -> Self {
        Self {
            registers: [0; 16],
            pc: Self::ENTRY_POINT,
        }
    }

    pub fn read_register(&self, register: Register) -> u16 {
        self.registers[register as usize]
    }

    pub fn write_register(&mut self, register: Register, value: u16) {
        if register != Register::R0 {
            self.registers[register as usize] = value;
        }
    }

    pub fn pc(&self) -> Address {
        self.pc
    }
}

impl Default for Hart {
    fn default() -> Self {
        Self::new()
    }
}
