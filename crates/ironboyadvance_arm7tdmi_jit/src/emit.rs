use dynasmrt::{Assembler, AssemblyOffset, DynasmApi, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, CpuState, cpu::Arm7tdmiCpu, memory::MemoryInterface};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    FRAME_ENDED_BIT, HALTED_BIT, INTERRUPT_PENDING_BIT, IRQ_DISABLE_BIT, JitInterface, OVERWRITE_PENDING_BIT, guest,
    register_cache::RegisterCache,
};

pub(crate) mod cpsr;
pub(crate) mod shift;

pub(crate) const CARRY_REGISTER: u8 = 8;
pub(crate) const CPSR_REGISTER: u8 = 28;

pub(crate) fn emit_prologue(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; stp x24, x23, [sp, #-96]!
        ; stp x22, x21, [sp, #16]
        ; stp x20, x19, [sp, #32]
        ; str x30, [sp, #48]
        ; stp x26, x25, [sp, #64]
        ; stp x28, x27, [sp, #80]
        ; mov x19, x0
    }
}

pub(crate) fn emit_epilogue(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; ldp x28, x27, [sp, #80]
        ; ldp x26, x25, [sp, #64]
        ; ldr x30, [sp, #48]
        ; ldp x20, x19, [sp, #32]
        ; ldp x22, x21, [sp, #16]
        ; ldp x24, x23, [sp], #96
        ; ret
    }
}

pub(crate) fn emit_exit_check<I: MemoryInterface + JitInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let exit_flags_offset = (Arm7tdmiCpu::<I>::bus_offset() + I::block_exit_flags_offset()) as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldrb w0, [x19, #exit_flags_offset]
        ; tst w0, #1 << OVERWRITE_PENDING_BIT | 1 << HALTED_BIT | 1 << FRAME_ENDED_BIT
        ; b.ne >leave
        ; tbz w0, #INTERRUPT_PENDING_BIT, >stay
        ; tbnz W(CPSR_REGISTER), #IRQ_DISABLE_BIT, >stay
        ; leave:
    }
}

pub(crate) fn emit_link_entry<I: MemoryInterface + JitInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    fetch_address: u32,
    encoding: u32,
    cpu_state: CpuState,
) -> AssemblyOffset {
    dynasm! { assembler
        ; .arch aarch64
        ; b >block_start
    }
    let link_entry = assembler.offset();
    emit_immediate_32(assembler, 3, (AccessPattern::Instruction | AccessPattern::Sequential) as u32);
    let fetch = guest::record_instruction_fetch::<I> as *const ();
    emit_instruction_fetch(assembler, fetch, fetch_address, encoding, cpu_state);
    dynasm! { assembler
        ; .arch aarch64
        ; block_start:
    }
    link_entry
}

pub(crate) fn emit_instruction_fetch(
    assembler: &mut Assembler<Aarch64Relocation>,
    fetch: *const (),
    address: u32,
    encoding: u32,
    cpu_state: CpuState,
) {
    dynasm! { assembler
        ; .arch aarch64
        ; mov x0, x19
    }
    emit_immediate_32(assembler, 1, address);
    emit_immediate_32(assembler, 2, encoding);
    emit_immediate_32(assembler, 4, cpu_state as u32);
    emit_call(assembler, fetch);
}

pub(crate) fn emit_call(assembler: &mut Assembler<Aarch64Relocation>, target: *const ()) {
    let address = target as usize;

    let byte_0 = (address & 0xFFFF) as u32;
    let byte_1 = ((address >> 16) & 0xFFFF) as u32;
    let byte_2 = ((address >> 32) & 0xFFFF) as u32;
    let byte_3 = ((address >> 48) & 0xFFFF) as u32;
    // move address into x9 and then jump
    dynasm! { assembler
        ; .arch aarch64
        ; movz x9, #byte_0
        ; movk x9, #byte_1, lsl #16
        ; movk x9, #byte_2, lsl #32
        ; movk x9, #byte_3, lsl #48
        ; blr x9 // jump to the address
    }
}

pub(crate) fn emit_action(assembler: &mut Assembler<Aarch64Relocation>, action: CpuAction) {
    match action {
        CpuAction::PipelineFlush => dynasm! { assembler
            ; .arch aarch64
            ; movn w0, #0
        },
        CpuAction::Advance(access) => dynasm! { assembler
            ; .arch aarch64
            ; mov w0, #access as u32
        },
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_immediate_32(assembler: &mut Assembler<Aarch64Relocation>, register: u8, value: u32) {
    let low = value & 0xFFFF;
    let high = (value >> 16) & 0xFFFF;
    dynasm! { assembler
        ; .arch aarch64
        ; movz W(register), #low
        ; movk W(register), #high, lsl #16
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_read_register<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    guest_register: u32,
    destination: u8,
    register_cache: &RegisterCache,
) {
    match register_cache.host_register(guest_register) {
        Some(host_register) => dynasm! { assembler
            ; .arch aarch64
            ; mov W(destination), W(host_register)
        },
        None => emit_load_register::<I>(assembler, guest_register, destination),
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_load_register<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    guest_register: u32,
    destination: u8,
) {
    let offset = Arm7tdmiCpu::<I>::general_register_offset(guest_register as usize) as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr W(destination), [x19, #offset]
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_write_register<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    guest_register: u32,
    source: u8,
    register_cache: &RegisterCache,
) {
    match register_cache.host_register(guest_register) {
        Some(host_register) => dynasm! { assembler
            ; .arch aarch64
            ; mov W(host_register), W(source)
        },
        None => emit_store_register::<I>(assembler, guest_register, source),
    }
}

pub(crate) fn emit_store_dirty_register<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    guest_register: u32,
    register_cache: &RegisterCache,
) {
    if let Some(host_register) = register_cache.dirty_host_register(guest_register) {
        emit_store_register::<I>(assembler, guest_register, host_register);
    }
}

pub(crate) fn emit_store_all_dirty_registers<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    register_cache: &RegisterCache,
) {
    for guest_register in 0..15 {
        emit_store_dirty_register::<I>(assembler, guest_register, register_cache);
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_register<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    guest_register: u32,
    source: u8,
) {
    let offset = Arm7tdmiCpu::<I>::general_register_offset(guest_register as usize) as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; str W(source), [x19, #offset]
    }
}
