use ironboyadvance_arm7tdmi::{CpuState, alu, cpu::Arm7tdmiCpu, memory::MemoryInterface};

use crate::{JitInterface, PIPELINE_FLUSH};

pub unsafe extern "C" fn pipeline_flush<I: MemoryInterface>(cpu: *mut Arm7tdmiCpu<I>) {
    let cpu = unsafe { &mut *cpu };
    cpu.pipeline_flush();
}

pub unsafe extern "C" fn idle_cycle<I: MemoryInterface>(cpu: *mut Arm7tdmiCpu<I>) {
    let cpu = unsafe { &mut *cpu };
    cpu.idle_cycle();
}

pub unsafe extern "C" fn multiplier_array_cycles<I: MemoryInterface>(cpu: *mut Arm7tdmiCpu<I>, operand: u32) {
    let cpu = unsafe { &mut *cpu };
    let multiplier_cycles = alu::multiplier_array_cycles(operand);
    for _ in 0..multiplier_cycles {
        cpu.idle_cycle();
    }
}

pub unsafe extern "C" fn advance_and_record_instruction_fetch<I: MemoryInterface + JitInterface>(
    cpu: *mut Arm7tdmiCpu<I>,
    address: u32,
    encoding: u32,
    access_pattern: u32,
    cpu_state: u32,
) {
    let cpu = unsafe { &mut *cpu };
    match CpuState::from_bits(cpu_state as u8) {
        CpuState::Arm => cpu.advance_pc_arm(),
        CpuState::Thumb => cpu.advance_pc_thumb(),
    }
    unsafe { record_instruction_fetch::<I>(cpu, address, encoding, access_pattern, cpu_state) }
}

pub unsafe extern "C" fn record_instruction_fetch<I: MemoryInterface + JitInterface>(
    cpu: *mut Arm7tdmiCpu<I>,
    address: u32,
    encoding: u32,
    access_pattern: u32,
    cpu_state: u32,
) {
    let cpu = unsafe { &mut *cpu };
    let pipeline = *cpu.pipeline();
    cpu.set_next_access_pattern(access_pattern as u8);
    cpu.bus_mut()
        .record_instruction_fetch(address, encoding, access_pattern as u8, CpuState::from_bits(cpu_state as u8));
    cpu.set_pipeline([pipeline[1], encoding]);
}

pub unsafe extern "C" fn record_linked_instruction_fetch<I: MemoryInterface + JitInterface>(
    cpu: *mut Arm7tdmiCpu<I>,
    address: u32,
    encoding: u32,
    action: u32,
    cpu_state: u32,
) {
    match action {
        PIPELINE_FLUSH => {
            let access_pattern = unsafe { *(*cpu).next_access_pattern() } as u32;
            unsafe { record_instruction_fetch::<I>(cpu, address, encoding, access_pattern, cpu_state) }
        }
        access_pattern => unsafe {
            advance_and_record_instruction_fetch::<I>(cpu, address, encoding, access_pattern, cpu_state)
        },
    }
}
