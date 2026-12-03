use enum_iter::EnumIter;

use crate::{BranchOutcome, Comparison, ExecutionError, InstructionSet, RawInstruction, Register};

pub const INSN_SIZE: usize = size_of::<RawInstruction>();

const OPCODE_SHIFT: u32 = 28;
const RD_SHIFT: u32 = 24;
const RS1_SHIFT: u32 = 20;
const RS2_SHIFT: u32 = 16;
const REGISTER_MASK: RawInstruction = 0xf;

type Handler = fn(
    &mut InstructionSet,
    Register,
    Register,
    Register,
    u16,
) -> Result<BranchOutcome, ExecutionError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter)]
pub enum InstructionKind {
    Add,
    Sub,
    Mul,
    Modu,
    Div,
    Divu,
    OrNot,
    And,
    Lsl,
    Lsr,
    Asr,
    Cmp,
    Brn,
    Ld,
    St,
    Reserved,
}

impl InstructionKind {
    fn opcode(self) -> usize {
        // A little bit slow but still O(1) due to OPCODES constant size
        // I'm too lazy to make additional arrays
        OPCODES
            .iter()
            .position(|&(opcode_kind, _)| opcode_kind == self)
            .expect("every instruction kind has an opcode")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Instruction {
    kind: InstructionKind,
    handler: Handler,
    rd: Register,
    rs1: Register,
    rs2: Register,
    imm: u16,
}

impl Instruction {
    pub fn new(
        kind: InstructionKind,
        rd: Register,
        rs1: Register,
        rs2: Register,
        imm: u16,
    ) -> Self {
        let (_, handler) = OPCODES[kind.opcode()];
        Self {
            kind,
            handler,
            rd,
            rs1,
            rs2,
            imm,
        }
    }

    pub fn kind(&self) -> InstructionKind {
        self.kind
    }

    pub fn execute(&self, isa: &mut InstructionSet) -> Result<BranchOutcome, ExecutionError> {
        (self.handler)(isa, self.rd, self.rs1, self.rs2, self.imm)
    }
}

pub struct InstructionDecoder;

impl InstructionDecoder {
    pub fn decode(raw: RawInstruction) -> Instruction {
        let (kind, handler) = OPCODES[(raw >> OPCODE_SHIFT) as usize];
        Instruction {
            kind,
            handler,
            rd: REGISTERS[((raw >> RD_SHIFT) & REGISTER_MASK) as usize],
            rs1: REGISTERS[((raw >> RS1_SHIFT) & REGISTER_MASK) as usize],
            rs2: REGISTERS[((raw >> RS2_SHIFT) & REGISTER_MASK) as usize],
            imm: raw as u16,
        }
    }
}

pub struct InstructionEncoder;

impl InstructionEncoder {
    pub fn encode_instruction(instruction: &Instruction) -> RawInstruction {
        Self::encode(
            instruction.kind,
            instruction.rd,
            instruction.rs1,
            instruction.rs2,
            instruction.imm,
        )
    }

    pub fn encode(
        kind: InstructionKind,
        rd: Register,
        rs1: Register,
        rs2: Register,
        imm: u16,
    ) -> RawInstruction {
        let opcode = kind.opcode() as RawInstruction;
        (opcode << OPCODE_SHIFT)
            | ((rd as RawInstruction) << RD_SHIFT)
            | ((rs1 as RawInstruction) << RS1_SHIFT)
            | ((rs2 as RawInstruction) << RS2_SHIFT)
            | RawInstruction::from(imm)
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

const OPCODES: [(InstructionKind, Handler); 16] = {
    use InstructionKind::*;
    [
        (Add, |isa, rd, rs1, rs2, imm| {
            isa.add(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (Sub, |isa, rd, rs1, rs2, imm| {
            isa.sub(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (Mul, |isa, rd, rs1, rs2, imm| {
            isa.mul(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (Modu, |isa, rd, rs1, rs2, imm| {
            isa.modu(rd, rs1, rs2, imm)?;
            Ok(BranchOutcome::Continue)
        }),
        (Div, |isa, rd, rs1, rs2, imm| {
            isa.div(rd, rs1, rs2, imm)?;
            Ok(BranchOutcome::Continue)
        }),
        (Divu, |isa, rd, rs1, rs2, imm| {
            isa.divu(rd, rs1, rs2, imm)?;
            Ok(BranchOutcome::Continue)
        }),
        (OrNot, |isa, rd, rs1, rs2, imm| {
            isa.ornot(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (And, |isa, rd, rs1, rs2, imm| {
            isa.and(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (Lsl, |isa, rd, rs1, rs2, imm| {
            isa.lsl(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (Lsr, |isa, rd, rs1, rs2, imm| {
            isa.lsr(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (Asr, |isa, rd, rs1, rs2, imm| {
            isa.asr(rd, rs1, rs2, imm);
            Ok(BranchOutcome::Continue)
        }),
        (Cmp, |isa, rd, rs1, rs2, imm| {
            let condition = COMPARISONS
                .get(usize::from(imm))
                .copied()
                .ok_or(ExecutionError::InvalidComparison(imm))?;
            isa.cmp(rd, rs1, rs2, condition);
            Ok(BranchOutcome::Continue)
        }),
        (Brn, |isa, rd, rs1, rs2, imm| Ok(isa.brn(rd, rs1, rs2, imm))),
        (Ld, |isa, rd, rs1, rs2, imm| {
            isa.ld(rd, rs1, rs2, imm)?;
            Ok(BranchOutcome::Continue)
        }),
        (St, |isa, rd, rs1, rs2, imm| {
            isa.st(rd, rs1, rs2, imm)?;
            Ok(BranchOutcome::Continue)
        }),
        (Reserved, |_, _, _, _, _| {
            Err(ExecutionError::InvalidOpcode(0xf))
        }),
    ]
};
