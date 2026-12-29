use dynasmrt::{Assembler, DynamicLabel, DynasmApi, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{Condition, cpu::Arm7tdmiCpu, memory::MemoryInterface};

use crate::emit::CARRY_REGISTER;

const NZCV: u32 = 0x5A10;

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_load_carry<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>, destination: u8) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr W(destination), [x19, #cpsr_offset]
        ; ubfx W(destination), W(destination), #29, #1
    }
}

pub(crate) fn emit_load_flags<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr w1, [x19, #cpsr_offset]
        ; and w1, w1, #0xF000_0000
        ; msr #NZCV, x1
    }
}

pub(crate) fn emit_store_flags_nzcv<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #24
        ; strb w1, [x19, #cpsr_offset + 3]
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_flags_nzc<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #24
        ; ldrb w2, [x19, #cpsr_offset + 3]
        ; and w2, w2, #0x10
        ; orr w1, w1, w2
        ; orr w1, w1, W(CARRY_REGISTER), lsl #5
        ; strb w1, [x19, #cpsr_offset + 3]
    }
}

pub(crate) fn emit_store_flags_nz<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #24
        ; ldrb w2, [x19, #cpsr_offset + 3]
        ; and w2, w2, #0x30
        ; orr w1, w1, w2
        ; strb w1, [x19, #cpsr_offset + 3]
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_store_state<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>, target: u8) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr w1, [x19, #cpsr_offset]
        ; bfi w1, W(target), #5, #1
        ; str w1, [x19, #cpsr_offset]
    }
}

pub(crate) fn emit_is_condition<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    condition: Condition,
    label: DynamicLabel,
) {
    use Condition::*;
    emit_load_flags::<I>(assembler);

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
