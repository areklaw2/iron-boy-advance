use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuAction, DataProcessingOpcode, arm::DataProcessing, barrel_shifter::ShiftBy, cpu::PC, memory::MemoryInterface,
};

use ironboyadvance_common::memory::AccessPattern;

use crate::{
    BANKED_REGISTERS, Compile,
    emit::{
        CARRY_REGISTER,
        cpsr::{
            emit_load_carry, emit_load_cpsr, emit_load_flags, emit_store_cpsr, emit_store_flags_nzc, emit_store_flags_nzcv,
        },
        emit_action, emit_call, emit_immediate_32, emit_read_register, emit_write_register,
        shift::{emit_immediate_shift, emit_register_shift},
    },
    guest,
    register_cache::RegisterCache,
};

impl Compile for DataProcessing {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        use DataProcessingOpcode::*;
        let rn = self.rn() as u32;
        let rm = self.rm() as u32;
        let rd = self.rd() as u32;
        let rs = self.rs() as u32;
        let opcode = self.opcode();
        let is_immediate = self.is_immediate();
        let immediate = self.immediate();
        let rotate = 2 * self.rotate();
        let shift_by = self.shift_by();
        let shift_type = self.shift_type();
        let shift_amount = self.shift_amount();
        let set_flags = self.sets_flags();

        let needs_carry = set_flags && matches!(opcode, AND | EOR | TST | TEQ | ORR | MOV | BIC | MVN);

        emit_read_register::<I>(assembler, rn, 20, register_cache);

        match (is_immediate, shift_by) {
            (true, _) => match needs_carry {
                false => {
                    emit_immediate_32(assembler, 11, immediate.rotate_right(rotate));
                }
                true if rotate == 0 => {
                    emit_load_carry(assembler, CARRY_REGISTER);
                    emit_immediate_32(assembler, 11, immediate);
                }
                true => {
                    let value = immediate.rotate_right(rotate);
                    let carry = value >> 31;
                    emit_immediate_32(assembler, 11, value);
                    emit_immediate_32(assembler, CARRY_REGISTER, carry);
                }
            },
            (false, ShiftBy::Immediate) => {
                emit_read_register::<I>(assembler, rm, 21, register_cache);
                emit_immediate_shift(assembler, shift_type, 21, shift_amount, 11, needs_carry);
            }
            (false, ShiftBy::Register) => {
                if rn as usize == PC {
                    dynasm! { assembler ; .arch aarch64 ; add w20, w20, #4 }
                }
                emit_read_register::<I>(assembler, rm, 21, register_cache);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::idle_cycle::<I> as *const ());
                emit_read_register::<I>(assembler, rs, 22, register_cache);
                if rm as usize == PC {
                    dynasm! { assembler ; .arch aarch64 ; add w21, w21, #4 }
                }

                emit_register_shift(assembler, shift_type, 21, 22, 11, needs_carry);
            }
        }

        if matches!(opcode, ADC | SBC | RSC) {
            emit_load_flags(assembler);
        }

        match opcode {
            ADD | CMN => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; adds w0, w20, w11),
                false => dynasm!(assembler ; .arch aarch64 ; add w0, w20, w11),
            },
            SUB | CMP => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; subs w0, w20, w11),
                false => dynasm!(assembler ; .arch aarch64 ; sub w0, w20, w11),
            },
            RSB => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; subs w0, w11, w20),
                false => dynasm!(assembler ; .arch aarch64 ; sub w0, w11, w20),
            },
            ADC => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; adcs w0, w20, w11),
                false => dynasm!(assembler ; .arch aarch64 ; adc w0, w20, w11),
            },
            SBC => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; sbcs w0, w20, w11),
                false => dynasm!(assembler ; .arch aarch64 ; sbc w0, w20, w11),
            },
            RSC => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; sbcs w0, w11, w20),
                false => dynasm!(assembler ; .arch aarch64 ; sbc w0, w11, w20),
            },
            AND | TST => dynasm!(assembler ; .arch aarch64 ; and w0, w20, w11),
            EOR | TEQ => dynasm!(assembler ; .arch aarch64 ; eor w0, w20, w11),
            ORR => dynasm!(assembler ; .arch aarch64 ; orr w0, w20, w11),
            BIC => dynasm!(assembler ; .arch aarch64 ; bic w0, w20, w11),
            MOV => dynasm!(assembler ; .arch aarch64 ; mov w0, w11),
            MVN => dynasm!(assembler ; .arch aarch64 ; mvn w0, w11),
        }

        if set_flags {
            match opcode {
                ADD | SUB | RSB | CMP | CMN | ADC | SBC | RSC => emit_store_flags_nzcv(assembler),
                AND | EOR | TST | TEQ | ORR | MOV | BIC | MVN => {
                    dynasm!(assembler ; .arch aarch64 ; tst w0, w0);
                    emit_store_flags_nzc(assembler);
                }
            }
        }

        dynasm! { assembler
            ; .arch aarch64
            ; mov w20, w0
        }

        if set_flags && rd as usize == PC {
            dynasm! { assembler
                ; .arch aarch64
                ; mov x0, x19
            }
            emit_store_cpsr::<I>(assembler);
            emit_call(assembler, guest::set_cpsr_to_spsr::<I> as *const ());
            emit_load_cpsr::<I>(assembler);
        }

        if !matches!(opcode, TST | TEQ | CMP | CMN) {
            emit_write_register::<I>(assembler, rd, 20, register_cache);
        }

        match !matches!(opcode, TST | TEQ | CMP | CMN) && rd as usize == PC {
            true => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::pipeline_flush::<I> as *const ());
                emit_action(assembler, CpuAction::PipelineFlush);
            }
            false => match (is_immediate, shift_by) {
                (true, _) => emit_action(
                    assembler,
                    CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
                ),
                (false, ShiftBy::Immediate) => emit_action(
                    assembler,
                    CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
                ),
                (false, ShiftBy::Register) => emit_action(
                    assembler,
                    CpuAction::Advance(AccessPattern::Instruction | AccessPattern::NonSequential),
                ),
            },
        }
    }

    fn ends_block(&self) -> bool {
        self.rd() as usize == PC
    }

    fn registers_read(&self) -> u16 {
        use DataProcessingOpcode::*;
        let mut registers = 0;
        if !matches!(self.opcode(), MOV | MVN) {
            registers |= 1 << self.rn() as usize;
        }
        if !self.is_immediate() {
            registers |= 1 << self.rm() as usize;
        }
        if !self.is_immediate() && matches!(self.shift_by(), ShiftBy::Register) {
            registers |= 1 << self.rs() as usize;
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        use DataProcessingOpcode::*;
        match self.opcode() {
            TST | TEQ | CMP | CMN => 0,
            _ => 1 << self.rd() as usize,
        }
    }

    fn registers_accessed_by_helper(&self) -> u16 {
        match self.sets_flags() && self.rd() as usize == PC {
            true => BANKED_REGISTERS,
            false => 0,
        }
    }
}
