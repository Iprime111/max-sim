use isa_core::{
    BranchOutcome::{Continue, Halt},
    ExecutionError, InstructionKind, Register,
    Register::{R1, R2, R3, R4, R5, R15},
};
use sim::SimError;

use super::{CODE, HALT, machine, rrri};

#[tokio::test]
async fn rrri_addresses_all_registers_and_ignores_writes_to_r0() {
    let mut code: Vec<_> = (0..16)
        .map(|rd| rrri(0x0, rd, 0, 0, 0x8000 + u16::from(rd)))
        .collect();
    // Both source nibbles and all 16 immediate bits participate in the ADD.
    code.extend([0x0cfe_5678, HALT]); // ADD r12, r15, r14, 0x5678

    let mut sim = machine(&code).await;
    sim.sim().unwrap();
    let context = sim.context();
    let hart = context.hart();
    let expected = [
        0, 0x8001, 0x8002, 0x8003, 0x8004, 0x8005, 0x8006, 0x8007, 0x8008, 0x8009, 0x800a, 0x800b,
        0x568d, 0x800d, 0x800e, 0x800f,
    ];
    assert_eq!(
        Register::iter()
            .map(|reg| hart.read_register(reg))
            .collect::<Vec<_>>(),
        expected
    );
}

#[tokio::test]
async fn arithmetic_logic_and_shifts_use_or_and_wrap_at_the_documented_width() {
    let cases = [
        ("ADD overflow", 0x0, 0xfffc, 0x0005, 0x0003, 0x0003),
        ("SUB underflow", 0x1, 0x0003, 0x0005, 0x0003, 0xfffc),
        ("MUL signed", 0x2, 0xfffd, 0x0005, 0x0003, 0xffeb),
        ("MUL overflow", 0x2, 0x8001, 0x0003, 0x0001, 0x8003),
        ("MODU", 0x3, 0xfffc, 0x0005, 0x0003, 0x0005),
        ("DIV signed", 0x4, 0xfff1, 0x0005, 0x0003, 0xfffe),
        ("DIV overflow", 0x4, 0x8000, 0xfff0, 0x000f, 0x8000),
        ("DIVU", 0x5, 0xfffc, 0x0005, 0x0003, 0x2491),
        ("ORNOT", 0x6, 0x0002, 0x0005, 0x0003, 0xfffa),
        ("AND", 0x7, 0x00fb, 0x0005, 0x0003, 0x0003),
        ("LSL", 0x8, 0x8001, 0x0013, 0x0021, 0x0008),
        ("LSR", 0x9, 0x8001, 0x0013, 0x0021, 0x1000),
        ("ASR", 0xa, 0x8001, 0x0013, 0x0021, 0xf000),
        ("LSL by 16", 0x8, 0x8001, 0x0010, 0x0000, 0x8001),
    ];
    for (name, opcode, lhs, rhs, imm, expected) in cases {
        let code = [
            rrri(0x0, 1, 0, 0, lhs),
            rrri(0x0, 2, 0, 0, rhs),
            rrri(opcode, 15, 1, 2, imm),
            HALT,
        ];
        let mut sim = machine(&code).await;
        sim.sim().unwrap();
        assert_eq!(sim.context().hart().read_register(R15), expected, "{name}");
    }
}

#[tokio::test]
async fn cmp_implements_all_predicates_and_writes_zero_for_true() {
    // EQ NE BN BS LS GT GE LE BL AB BE AE, in code order.
    let cases = [
        (0x8001, 0x0001, [1, 0, 1, 0, 0, 1, 1, 0, 1, 0, 1, 0]),
        (0x0002, 0x8001, [1, 0, 0, 1, 1, 0, 0, 1, 0, 1, 0, 1]),
        (0x8001, 0x8001, [0, 1, 1, 0, 1, 1, 0, 0, 1, 1, 0, 0]),
    ];
    for (lhs, rhs, expected) in cases {
        let mut code = vec![rrri(0x0, 1, 0, 0, lhs), rrri(0x0, 2, 0, 0, rhs)];
        code.extend((0..12).map(|cc| rrri(0xb, 3 + cc, 1, 2, u16::from(cc))));
        code.push(HALT);
        let mut sim = machine(&code).await;
        sim.sim().unwrap();
        let context = sim.context();
        let hart = context.hart();
        for (cc, register) in Register::iter().skip(3).take(12).enumerate() {
            assert_eq!(
                hart.read_register(register),
                expected[cc],
                "CMP {cc:#x}, lhs={lhs:#06x}, rhs={rhs:#06x}"
            );
        }
    }
}

#[tokio::test]
async fn brn_links_falls_through_jumps_or_halts() {
    let code = [
        rrri(0x0, 1, 0, 0, 1),    // 0x04
        rrri(0xc, 2, 1, 0, 1),    // 0x08: fall through despite unaligned target
        rrri(0x0, 3, 0, 0, 0x18), // 0x0c
        rrri(0xc, 4, 0, 3, 0x0c), // 0x10: jump to 0x18 | 0x0c
        0xf000_0000,              // 0x14: skipped
        0xf000_0000,              // 0x18: skipped
        rrri(0xc, 5, 0, 0, 1),    // 0x1c: halt
    ];
    let mut sim = machine(&code).await;
    let context = sim.context();

    assert_eq!(sim.sim_step().unwrap(), Continue);
    assert_eq!(context.hart().read_register(R1), 1);
    assert_eq!(sim.sim_step().unwrap(), Continue);
    assert_eq!(context.hart().read_register(R2), 0x000c);
    assert_eq!(context.hart().pc(), 0x000c);
    assert_eq!(sim.sim_step().unwrap(), Continue);
    assert_eq!(context.hart().read_register(R3), 0x0018);
    assert_eq!(sim.sim_step().unwrap(), Continue);
    assert_eq!(context.hart().read_register(R4), 0x0014);
    assert_eq!(context.hart().pc(), 0x001c);
    assert_eq!(sim.sim_step().unwrap(), Halt);
    assert_eq!(context.hart().read_register(R5), 0x0020);
    assert_eq!(sim.sim_step().unwrap(), Halt);
}

#[tokio::test]
async fn reports_reserved_opcode_and_comparison_codes_at_the_faulting_pc() {
    let cases = [
        (
            0xf123_4567,
            InstructionKind::Reserved,
            ExecutionError::InvalidOpcode(0xf),
        ),
        (
            0xb123_000c,
            InstructionKind::Cmp,
            ExecutionError::InvalidComparison(0x000c),
        ),
        (
            0xb123_ffff,
            InstructionKind::Cmp,
            ExecutionError::InvalidComparison(0xffff),
        ),
    ];
    for (word, kind, expected) in cases {
        let mut sim = machine(&[word, HALT]).await;
        let error = sim.sim().unwrap_err();
        let message = error.to_string();
        assert!(message.contains("0x0004") && message.contains(&expected.to_string()));
        assert!(matches!(
            error,
            SimError::Execute { pc: CODE, kind: actual_kind, source }
                if actual_kind == kind && source == expected
        ));
    }
}
