use thiserror::Error;

use crate::{Address, MemoryError, RawInstruction, Register, sim_context::SimContext};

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

pub struct InstructionSet {
    context: SimContext,
}

impl<'a> InstructionSet {
    pub fn new(context: SimContext) -> Self {
        Self { context }
    }

    pub fn add(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let value = self
            .context
            .hart()
            .read_register(rs1)
            .wrapping_add(self.operand(rs2, imm));
        self.write_result(rd, value);
    }

    pub fn sub(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let value = self
            .context
            .hart()
            .read_register(rs1)
            .wrapping_sub(self.operand(rs2, imm));
        self.write_result(rd, value);
    }

    pub fn mul(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let lhs = self.context.hart().read_register(rs1) as i16;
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
        let lhs = self.context.hart().read_register(rs1);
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
        let lhs = self.context.hart().read_register(rs1) as i16;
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
        let lhs = self.context.hart().read_register(rs1);
        let value = lhs
            .checked_div(self.operand(rs2, imm))
            .ok_or(ExecutionError::DivisionByZero)?;
        self.write_result(rd, value);
        Ok(())
    }

    pub fn ornot(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let value = self.context.hart().read_register(rs1) | !self.operand(rs2, imm);
        self.write_result(rd, value);
    }

    pub fn and(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let value = self.context.hart().read_register(rs1) & self.operand(rs2, imm);
        self.write_result(rd, value);
    }

    pub fn lsl(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let shift = self.operand(rs2, imm) % 16;
        let val = self.context.hart().read_register(rs1) << shift;
        self.write_result(rd, val);
    }

    pub fn lsr(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let shift = self.operand(rs2, imm) % 16;
        let val = self.context.hart().read_register(rs1) >> shift;
        self.write_result(rd, val);
    }

    pub fn asr(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) {
        let shift = self.operand(rs2, imm) % 16;
        let lhs = self.context.hart().read_register(rs1) as i16;
        self.write_result(rd, (lhs >> shift) as u16);
    }

    pub fn cmp(&mut self, rd: Register, rs1: Register, rs2: Register, condition: Comparison) {
        let predicate = {
            let hart = self.context.hart();
            let lhs = hart.read_register(rs1);
            let rhs = hart.read_register(rs2);
            match condition {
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
            }
        };
        
        self.write_result(rd, u16::from(!predicate));
    }

    pub fn brn(&mut self, rd: Register, rs1: Register, rs2: Register, imm: u16) -> BranchOutcome {
        let next_pc = self.next_pc();
        // The link is written before reading the branch operands, as in the ISA pseudocode
        self.context.hart_mut().write_register(rd, next_pc);

        if self.context.hart().read_register(rs1) != 0 {
            self.context.hart_mut().pc = next_pc;
        } else {
            let target = self.operand(rs2, imm);
            if !target.is_multiple_of(INSTRUCTION_SIZE) {
                return BranchOutcome::Halt;
            }
            self.context.hart_mut().pc = target;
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
        let value = self.context.memory().load_u16(address)?;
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
        let value = self.context.hart().read_register(rd);
        self.context.memory_mut().store_u16(address, value)?;
        self.context.hart_mut().pc = self.next_pc();
        Ok(())
    }

    fn operand(&self, register: Register, imm: u16) -> u16 {
        self.context.hart().read_register(register) | imm
    }

    fn next_pc(&self) -> Address {
        self.context.hart().pc.wrapping_add(INSTRUCTION_SIZE)
    }

    fn write_result(&mut self, register: Register, value: u16) {
        self.context.hart_mut().write_register(register, value);
        self.context.hart_mut().pc = self.next_pc();
    }

    fn memory_address(&self, rs1: Register, rs2: Register, imm: u16) -> Address {
        let hart = self.context.hart();
        hart.read_register(rs1)
            .wrapping_add(hart.read_register(rs2))
            .wrapping_add(imm)
    }
}
