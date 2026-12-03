use isa_core::{Instruction, MemoryAccess, SimContext};

pub(super) fn before_instr_exec(instruction: Instruction, context: SimContext) {
    let pc = context.hart().pc();
    let kind = instruction.kind();
    println!("instr before pc={pc:#06x} {kind:?}");
}

pub(super) fn after_instr_exec(instruction: Instruction, context: SimContext) {
    let pc = context.hart().pc();
    let kind = instruction.kind();
    println!("instr after pc={pc:#06x} {kind:?}");
}

pub(super) fn before_rw_access(access: MemoryAccess, context: SimContext) {
    print_memory_access("before", access, &context);
}

pub(super) fn after_rw_access(access: MemoryAccess, context: SimContext) {
    print_memory_access("after", access, &context);
}

fn print_memory_access(phase: &str, access: MemoryAccess, context: &SimContext) {
    let (operation, params) = match access {
        MemoryAccess::Read(params) => ("read", params),
        MemoryAccess::Write(params) => ("write", params),
        MemoryAccess::Execute(params) => ("execute", params),
    };
    let pc = context.hart().pc();
    let addr = params.addr();
    let width = params.width();
    println!("mem {phase} pc={pc:#06x} {operation} addr={addr:#06x} bytes={width:#06x}");
}
