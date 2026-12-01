use thiserror::Error;

use crate::{Address, Hart, Memory, MemoryError, RawInstruction, Register};

const INSTRUCTION_SIZE: Address = size_of::<RawInstruction>() as Address;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Eq,
    Ne,
    Bn,
    Bs,
    Ls,
    Gt,
    Ge,
    Le,
    Bl,
    Ab,
    Be,
    Ae,
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchOutcome {
    Continue,
    Halt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ExecutionError {
    #[error("division by zero")]
    DivisionByZero,
    #[error(transparent)]
    Memory(#[from] MemoryError),
    #[error("invalid instruction opcode {0:#x}")]
    InvalidOpcode(u8),
    #[error("invalid comparison code {0:#06x}")]
    InvalidComparison(u16),
}

pub struct InstructionSet<'a> {
    hart: &'a mut Hart,
    memory: &'a mut Memory,
}

impl<'a> InstructionSet<'a> {
    pub fn new(hart: &'a mut Hart, memory: &'a mut Memory) -> Self {
        Self { hart, memory }
    }

    pub fn add(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let value = self
            .hart
            .read_register(rs1)
            .wrapping_add(self.operand(rs2, imm));
        self.write_result(rd, value);
    }

    pub fn sub(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let value = self
            .hart
            .read_register(rs1)
            .wrapping_sub(self.operand(rs2, imm));
        self.write_result(rd, value);
    }

    pub fn mul(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let lhs = self.hart.read_register(rs1) as i16;
        let rhs = self.operand(rs2, imm) as i16;
        self.write_result(rd, lhs.wrapping_mul(rhs) as u16);
    }

    pub fn modu(
        &mut self,
        rd: Register,
        rs1: Register,
        rs2: Register,
        imm: u16,
    ) -> Result<(), ExecutionError> {
        let lhs = self.hart.read_register(rs1);
        let value = lhs
            .checked_rem(self.operand(rs2, imm))
            .ok_or(ExecutionError::DivisionByZero)?;
        self.write_result(rd, value);
        Ok(())
    }

    pub fn div(
        &mut self,
        rd: Register,
        rs1: Register,
        rs2: Register,
        imm: u16,
    ) -> Result<(), ExecutionError> {
        let lhs = self.hart.read_register(rs1) as i16;
        let rhs = self.operand(rs2, imm) as i16;
        if rhs == 0 {
            return Err(ExecutionError::DivisionByZero);
        }
        self.write_result(rd, lhs.wrapping_div(rhs) as u16);
        Ok(())
    }

    pub fn divu(
        &mut self,
        rd: Register,
        rs1: Register,
        rs2: Register,
        imm: u16,
    ) -> Result<(), ExecutionError> {
        let lhs = self.hart.read_register(rs1);
        let value = lhs
            .checked_div(self.operand(rs2, imm))
            .ok_or(ExecutionError::DivisionByZero)?;
        self.write_result(rd, value);
        Ok(())
    }

    pub fn ornot(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        self.write_result(rd, self.hart.read_register(rs1) | !self.operand(rs2, imm));
    }

    pub fn and(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        self.write_result(rd, self.hart.read_register(rs1) & self.operand(rs2, imm));
    }

    pub fn lsl(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let shift = self.operand(rs2, imm) % 16;
        self.write_result(rd, self.hart.read_register(rs1) << shift);
    }

    pub fn lsr(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let shift = self.operand(rs2, imm) % 16;
        self.write_result(rd, self.hart.read_register(rs1) >> shift);
    }

    pub fn asr(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let shift = self.operand(rs2, imm) % 16;
        let lhs = self.hart.read_register(rs1) as i16;
        self.write_result(rd, (lhs >> shift) as u16);
    }

    pub fn cmp(&mut self, rd: Register, rs1: Register, rs2: Register, condition: Comparison) {
        let lhs = self.hart.read_register(rs1);
        let rhs = self.hart.read_register(rs2);
        let predicate = match condition {
            Comparison::Eq => lhs == rhs,
            Comparison::Ne => lhs != rhs,
            Comparison::Bn => lhs & rhs == 0,
            Comparison::Bs => lhs & rhs != 0,
            Comparison::Ls => (lhs as i16) < (rhs as i16),
            Comparison::Gt => (lhs as i16) > (rhs as i16),
            Comparison::Ge => (lhs as i16) >= (rhs as i16),
            Comparison::Le => (lhs as i16) <= (rhs as i16),
            Comparison::Bl => lhs < rhs,
            Comparison::Ab => lhs > rhs,
            Comparison::Be => lhs <= rhs,
            Comparison::Ae => lhs >= rhs,
        };
        self.write_result(rd, u16::from(!predicate));
    }

    pub fn brn(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) -> BranchOutcome {
        let next_pc = self.next_pc();
        // The link is written before reading the branch operands, as in the ISA pseudocode
        self.hart.write_register(rd, next_pc);

        if self.hart.read_register(rs1) != 0 {
            self.hart.pc = next_pc;
        } else {
            let target = self.operand(rs2, imm);
            if !target.is_multiple_of(INSTRUCTION_SIZE) {
                return BranchOutcome::Halt;
            }
            self.hart.pc = target;
        }
        BranchOutcome::Continue
    }

    pub fn ld(
        &mut self,
        rd: Register,
        rs1: Register,
        rs2: Register,
        imm: u16,
    ) -> Result<(), ExecutionError> {
        let address = self.memory_address(rs1, rs2, imm);
        let value = self.memory.load_u16(address)?;
        self.write_result(rd, value);
        Ok(())
    }

    pub fn st(
        &mut self,
        rd: Register,
        rs1: Register,
        rs2: Register,
        imm: u16,
    ) -> Result<(), ExecutionError> {
        let address = self.memory_address(rs1, rs2, imm);
        let value = self.hart.read_register(rd);
        self.memory.store_u16(address, value)?;
        self.hart.pc = self.next_pc();
        Ok(())
    }

    fn operand(&self, register: Register, imm: u16) -> u16 {
        self.hart.read_register(register) | imm
    }

    fn next_pc(&self) -> Address {
        self.hart.pc.wrapping_add(INSTRUCTION_SIZE)
    }

    fn write_result(&mut self, register: Register, value: u16) {
        self.hart.write_register(register, value);
        self.hart.pc = self.next_pc();
    }

    fn memory_address(&self, rs1: Register, rs2: Register, imm: u16) -> Address {
        self.hart
            .read_register(rs1)
            .wrapping_add(self.hart.read_register(rs2))
            .wrapping_add(imm)
    }
}
