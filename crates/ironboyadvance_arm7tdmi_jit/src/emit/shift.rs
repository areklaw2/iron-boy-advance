use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{barrel_shifter::ShiftType, memory::MemoryInterface};

use crate::emit::{CARRY_REGISTER, cpsr::emit_load_carry, emit_immediate_32};

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_immediate_shift<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    shift_type: ShiftType,
    value_register: u8,
    amount: u32,
    destination: u8,
    needs_carry: bool,
) {
    use ShiftType::*;
    let value_register = match needs_carry && value_register == destination {
        true => {
            dynasm!(assembler ; .arch aarch64 ; mov w2, W(value_register));
            2
        }
        false => value_register,
    };

    let carry_bit = match (shift_type, amount) {
        (LSL, 0) => {
            dynasm!(assembler ; .arch aarch64 ; mov W(destination), W(value_register));
            None
        }
        (LSL, _) => {
            dynasm!(assembler ; .arch aarch64 ; lsl W(destination), W(value_register), #amount);
            Some(32 - amount)
        }
        (LSR, 0) => {
            emit_immediate_32(assembler, destination, 0);
            Some(31)
        }
        (LSR, _) => {
            dynasm!(assembler ; .arch aarch64 ; lsr W(destination), W(value_register), #amount);
            Some(amount - 1)
        }
        (ASR, 0) => {
            dynasm!(assembler ; .arch aarch64 ; asr W(destination), W(value_register), #31);
            Some(31)
        }
        (ASR, _) => {
            dynasm!(assembler ; .arch aarch64 ; asr W(destination), W(value_register), #amount);
            Some(amount - 1)
        }
        (ROR, 0) => {
            // RRX: (value >> 1) | (cpsr_carry << 31)
            emit_load_carry::<I>(assembler, 1);
            dynasm!(assembler ; .arch aarch64 ; extr W(destination), w1, W(value_register), #1);
            Some(0)
        }
        (ROR, _) => {
            dynasm!(assembler ; .arch aarch64 ; ror W(destination), W(value_register), #amount);
            Some(amount - 1)
        }
    };

    if needs_carry {
        match carry_bit {
            Some(bit) => dynasm!(assembler ; .arch aarch64 ; ubfm W(CARRY_REGISTER), W(value_register), #bit, #bit),
            None => emit_load_carry::<I>(assembler, CARRY_REGISTER),
        }
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn emit_register_shift<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    shift_type: ShiftType,
    value_register: u8,
    amount_register: u8,
    destination: u8,
    needs_carry: bool,
) {
    use ShiftType::*;
    dynasm! { assembler
        ; .arch aarch64
        ; and w1, W(amount_register), #0xff
        ; mov w3, #63
        ; cmp w1, #63
        ; csel w3, w1, w3, ls
    }
    match shift_type {
        LSL => dynasm! { assembler
            ; .arch aarch64
            ; lslv x4, X(value_register), x3
            ; mov W(destination), w4
            ; ubfx x5, x4, #32, #1
        },
        LSR => dynasm! { assembler
            ; .arch aarch64
            ; lsl x4, X(value_register), #1
            ; lsrv x4, x4, x3
            ; ubfx X(destination), x4, #1, #32
            ; and w5, w4, #1
        },
        ASR => dynasm! { assembler
            ; .arch aarch64
            ; sxtw x4, W(value_register)
            ; lsl x4, x4, #1
            ; asrv x4, x4, x3
            ; ubfx X(destination), x4, #1, #32
            ; and w5, w4, #1
        },
        ROR => dynasm! { assembler
            ; .arch aarch64
            ; rorv W(destination), W(value_register), w1
            ; lsr w5, W(destination), #31
        },
    }

    if needs_carry {
        emit_load_carry::<I>(assembler, 2);
        dynasm! { assembler
            ; .arch aarch64
            ; cmp w1, #0
            ; csel W(CARRY_REGISTER), w2, w5, eq
        }
    }
}
