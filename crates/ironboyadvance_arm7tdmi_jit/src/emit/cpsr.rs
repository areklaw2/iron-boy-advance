use dynasmrt::{Assembler, DynamicLabel, DynasmApi, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{Condition, cpu::Arm7tdmiCpu, memory::MemoryInterface};

use crate::emit::{CARRY_REGISTER, CPSR_REGISTER};

const NZCV: u32 = 0x5A10;

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_load_cpsr<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr W(CPSR_REGISTER), [x19, #cpsr_offset]
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_cpsr<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; str W(CPSR_REGISTER), [x19, #cpsr_offset]
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_load_carry(assembler: &mut Assembler<Aarch64Relocation>, destination: u8) {
    dynasm! { assembler
        ; .arch aarch64
        ; ubfx W(destination), W(CPSR_REGISTER), #29, #1
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_load_flags(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; and w1, W(CPSR_REGISTER), #0xF000_0000
        ; msr #NZCV, x1
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_flags_nzcv(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #28
        ; bfi W(CPSR_REGISTER), w1, #28, #4
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_flags_nzc(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #30
        ; bfi W(CPSR_REGISTER), w1, #30, #2
        ; bfi W(CPSR_REGISTER), W(CARRY_REGISTER), #29, #1
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_flags_nz(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #30
        ; bfi W(CPSR_REGISTER), w1, #30, #2
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_state<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>, target: u8) {
    dynasm! { assembler
        ; .arch aarch64
        ; bfi W(CPSR_REGISTER), W(target), #5, #1
    }
    emit_store_cpsr::<I>(assembler);
}

pub(crate) fn emit_is_condition(assembler: &mut Assembler<Aarch64Relocation>, condition: Condition, label: DynamicLabel) {
    use Condition::*;
    emit_load_flags(assembler);

    match condition {
        EQ => dynasm!(assembler ; .arch aarch64 ; b.eq => label),
        NE => dynasm!(assembler ; .arch aarch64 ; b.ne => label),
        CS => dynasm!(assembler ; .arch aarch64 ; b.cs => label),
        CC => dynasm!(assembler ; .arch aarch64 ; b.cc => label),
        MI => dynasm!(assembler ; .arch aarch64 ; b.mi => label),
        PL => dynasm!(assembler ; .arch aarch64 ; b.pl => label),
        VS => dynasm!(assembler ; .arch aarch64 ; b.vs => label),
        VC => dynasm!(assembler ; .arch aarch64 ; b.vc => label),
        HI => dynasm!(assembler ; .arch aarch64 ; b.hi => label),
        LS => dynasm!(assembler ; .arch aarch64 ; b.ls => label),
        GE => dynasm!(assembler ; .arch aarch64 ; b.ge => label),
        LT => dynasm!(assembler ; .arch aarch64 ; b.lt => label),
        GT => dynasm!(assembler ; .arch aarch64 ; b.gt => label),
        LE => dynasm!(assembler ; .arch aarch64 ; b.le => label),
        AL => dynasm!(assembler ; .arch aarch64 ; b => label),
        NV => {}
    }
}
