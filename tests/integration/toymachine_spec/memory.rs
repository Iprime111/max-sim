use isa_core::{
    BranchOutcome, ExecutionError, InstructionKind, MemoryAccess, MemoryError,
    Register::{R2, R3},
};
use sim::SimError;

use super::{CDATA, CODE, DATA, HALT, MEM, SMC, machine, rrri};

#[tokio::test]
async fn applies_read_write_execute_permissions_to_every_ram_segment() {
    let sim = machine(&[HALT]).await;
    let mut context = sim.context();
    let mut memory = context.memory_mut();

    for (address, initial, writable, instruction) in [
        (CODE, 0xc000, false, Some(HALT)),
        (CDATA, 0x1234, false, None),
        (SMC, 0, true, Some(0)),
        (DATA, 0x5678, true, None),
        (MEM, 0, true, None),
    ] {
        assert_eq!(memory.load_u16(address), Ok(initial));
        let fetch = match instruction {
            Some(word) => Ok(word),
            None => Err(MemoryError::AccessDenied {
                address,
                access: MemoryAccess::execute(address, 4),
            }),
        };
        assert_eq!(memory.fetch_instruction(address), fetch);

        if writable {
            assert_eq!(memory.store_u16(address, 0xbeef), Ok(()));
            assert_eq!(memory.load_u16(address), Ok(0xbeef));
        } else {
            assert_eq!(
                memory.store_u16(address, 0xbeef),
                Err(MemoryError::AccessDenied {
                    address,
                    access: MemoryAccess::write(address, 2),
                })
            );
            assert_eq!(memory.load_u16(address), Ok(initial));
        }
    }
}

#[tokio::test]
async fn protects_bytes_0_through_3_and_reserves_peripheral_addresses() {
    let sim = machine(&[HALT]).await;
    let mut context = sim.context();
    let mut memory = context.memory_mut();
    for address in 0..CODE {
        assert_eq!(
            memory.load_u16(address),
            Err(MemoryError::AccessDenied {
                address,
                access: MemoryAccess::read(address, 2),
            })
        );
        assert_eq!(
            memory.store_u16(address, 0xabcd),
            Err(MemoryError::AccessDenied {
                address,
                access: MemoryAccess::write(address, 2),
            })
        );
    }
    assert_eq!(
        memory.fetch_instruction(0),
        Err(MemoryError::AccessDenied {
            address: 0,
            access: MemoryAccess::execute(0, 4),
        })
    );
    for address in [0xf000, 0xfffc] {
        assert_eq!(
            memory.fetch_instruction(address),
            Err(MemoryError::PeripheralUnavailable(address))
        );
    }
    for address in [0xf000, 0xffff] {
        assert_eq!(
            memory.load_u16(address),
            Err(MemoryError::PeripheralUnavailable(address))
        );
        assert_eq!(
            memory.store_u16(address, 0xabcd),
            Err(MemoryError::PeripheralUnavailable(address))
        );
    }
}

#[tokio::test]
async fn checks_every_byte_of_a_multi_byte_access_before_writing() {
    let sim = machine(&[HALT]).await;
    let mut context = sim.context();
    let mut memory = context.memory_mut();
    assert_eq!(memory.store_u16(MEM - 1, 0x1234), Ok(()));
    assert_eq!(memory.load_u16(MEM - 1), Ok(0x1234));

    assert_eq!(memory.store_u16(0xeffe, 0x5678), Ok(()));
    assert_eq!(
        memory.store_u16(0xefff, 0xabcd),
        Err(MemoryError::PeripheralUnavailable(0xf000))
    );
    assert_eq!(
        memory.load_u16(0xefff),
        Err(MemoryError::PeripheralUnavailable(0xf000))
    );
    assert_eq!(memory.load_u16(0xeffe), Ok(0x5678));
}

#[tokio::test]
async fn ld_and_st_sum_all_address_operands_wrap_and_use_big_endian_words() {
    let code = [
        rrri(0x0, 1, 0, 0, 0xffff),
        rrri(0x0, 2, 0, 0, 3),
        rrri(0x0, 3, 0, 0, 0xabcd),
        rrri(0xe, 3, 1, 2, DATA - 1), // ST at DATA + 1 after wrapping
        rrri(0xd, 2, 0, 0, DATA),     // Read initial byte and first stored byte
        rrri(0xd, 3, 0, 0, DATA + 2), // Read second stored byte and following zero byte
        HALT,
    ];
    let mut sim = machine(&code).await;
    sim.sim().unwrap();
    let context = sim.context();
    assert_eq!(context.hart().read_register(R2), 0x56ab);
    assert_eq!(context.hart().read_register(R3), 0xcd00);
}

#[tokio::test]
async fn executes_code_written_by_the_program_in_smc() {
    let code = [
        rrri(0x0, 1, 0, 0, 0xc200),
        rrri(0xe, 1, 0, 0, SMC),
        rrri(0x0, 1, 0, 0, 0x0001),
        rrri(0xe, 1, 0, 0, SMC + 2),
        rrri(0xc, 0, 0, 0, SMC),
    ];
    let mut sim = machine(&code).await;
    for _ in code {
        assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Continue);
    }
    let context = sim.context();
    assert_eq!(context.hart().pc(), SMC);
    assert_eq!(context.memory().fetch_instruction(SMC), Ok(0xc200_0001));
    assert_eq!(sim.sim_step().unwrap(), BranchOutcome::Halt);
    assert_eq!(context.hart().read_register(R2), SMC + 4);
}

#[tokio::test]
async fn reports_denied_instruction_fetch_and_data_access() {
    for (word, kind, access, address) in [
        (
            rrri(0xd, 2, 0, 0, 2),
            InstructionKind::Ld,
            MemoryAccess::read(2, 2),
            2,
        ),
        (
            rrri(0xe, 2, 0, 0, CDATA),
            InstructionKind::St,
            MemoryAccess::write(CDATA, 2),
            CDATA,
        ),
    ] {
        let mut sim = machine(&[word]).await;
        assert!(matches!(
            sim.sim(),
            Err(SimError::Execute {
                pc: CODE,
                kind: actual_kind,
                source: ExecutionError::Memory(source),
            }) if actual_kind == kind && source == MemoryError::AccessDenied { address, access }
        ));
    }

    let mut sim = machine(&[rrri(0xc, 0, 0, 0, DATA)]).await;
    assert!(matches!(
        sim.sim(),
        Err(SimError::Fetch { pc: DATA, source })
            if source == MemoryError::AccessDenied {
                address: DATA,
                access: MemoryAccess::execute(DATA, 4),
            }
    ));
}
