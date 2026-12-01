use crate::{BranchOutcome, Comparison, ExecutionError, InstructionSet, RawInstruction, Register};

type Handler = fn(
    &mut InstructionSet<'_>,
    Register,
    Register,
    Register,
    u16,
) -> Result<BranchOutcome, ExecutionError>;

#[derive(Debug, Clone, Copy)]
pub struct Instruction {
    handler: Handler,
    rd: Register,
    rs1: Register,
    rs2: Register,
    imm: u16,
}

impl Instruction {
    pub fn execute(&self, isa: &mut InstructionSet<'_>) -> Result<BranchOutcome, ExecutionError> {
        (self.handler)(isa, self.rd, self.rs1, self.rs2, self.imm)
    }
}

pub struct InstructionDecoder;

impl InstructionDecoder {
    pub fn decode(raw: RawInstruction) -> Instruction {
        Instruction {
            handler: HANDLERS[(raw >> 28) as usize],
            rd: REGISTERS[((raw >> 24) & 0xf) as usize],
            rs1: REGISTERS[((raw >> 20) & 0xf) as usize],
            rs2: REGISTERS[((raw >> 16) & 0xf) as usize],
            imm: raw as u16,
        }
    }
}

const REGISTERS: [Register; 16] = {
    use Register::*;
    [
        R0, R1, R2, R3, R4, R5, R6, R7, R8, R9, R10, R11, R12, R13, R14, R15,
    ]
};

const COMPARISONS: [Comparison; 12] = {
    use Comparison::*;
    [Eq, Ne, Bn, Bs, Ls, Gt, Ge, Le, Bl, Ab, Be, Ae]
};

const HANDLERS: [Handler; 16] = [
    |isa, rd, rs1, rs2, imm| {
        isa.add(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.sub(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.mul(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.modu(rd, rs1, rs2, imm)?;
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.div(rd, rs1, rs2, imm)?;
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.divu(rd, rs1, rs2, imm)?;
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.ornot(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.and(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.lsl(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.lsr(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.asr(rd, rs1, rs2, imm);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        let condition = COMPARISONS
            .get(usize::from(imm))
            .copied()
            .ok_or(ExecutionError::InvalidComparison(imm))?;
        isa.cmp(rd, rs1, rs2, condition);
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| Ok(isa.brn(rd, rs1, rs2, imm)),
    |isa, rd, rs1, rs2, imm| {
        isa.ld(rd, rs1, rs2, imm)?;
        Ok(BranchOutcome::Continue)
    },
    |isa, rd, rs1, rs2, imm| {
        isa.st(rd, rs1, rs2, imm)?;
        Ok(BranchOutcome::Continue)
    },
    |_, _, _, _, _| Err(ExecutionError::InvalidOpcode(0xf)),
];
