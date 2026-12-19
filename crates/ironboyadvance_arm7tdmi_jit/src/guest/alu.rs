use ironboyadvance_arm7tdmi::{alu, cpu::Arm7tdmiCpu, memory::MemoryInterface};

pub unsafe extern "C" fn sub<I: MemoryInterface>(
    cpu: *mut Arm7tdmiCpu<I>,
    set_flags: u32,
    operand1: u32,
    operand2: u32,
) -> u32 {
    let cpu = unsafe { &mut *cpu };
    alu::sub(cpu, set_flags != 0, operand1, operand2)
}

pub unsafe extern "C" fn add<I: MemoryInterface>(
    cpu: *mut Arm7tdmiCpu<I>,
    set_flags: u32,
    operand1: u32,
    operand2: u32,
) -> u32 {
    let cpu = unsafe { &mut *cpu };
    alu::add(cpu, set_flags != 0, operand1, operand2)
}

pub unsafe extern "C" fn cmp<I: MemoryInterface>(
    cpu: *mut Arm7tdmiCpu<I>,
    set_flags: u32,
    operand1: u32,
    operand2: u32,
) -> u32 {
    let cpu = unsafe { &mut *cpu };
    alu::cmp(cpu, set_flags != 0, operand1, operand2)
}

pub unsafe extern "C" fn mov<I: MemoryInterface>(
    cpu: *mut Arm7tdmiCpu<I>,
    set_flags: u32,
    operand2: u32,
    carry: u32,
) -> u32 {
    let cpu = unsafe { &mut *cpu };
    alu::mov(cpu, set_flags != 0, operand2, carry != 0)
}
