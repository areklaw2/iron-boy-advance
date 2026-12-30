use dynasmrt::{Assembler, DynasmApi, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, arm::PsrTransfer, cpu::PC, memory::MemoryInterface};

use ironboyadvance_common::memory::AccessPattern;

use crate::{
    BANKED_REGISTERS, Compile,
    emit::{
        CPSR_REGISTER,
        cpsr::{emit_load_cpsr, emit_store_cpsr},
        emit_action, emit_call, emit_immediate_32, emit_read_register, emit_write_register,
    },
    guest,
    register_cache::RegisterCache,
};

impl Compile for PsrTransfer {
    #[allow(clippy::useless_conversion)]
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rd = self.rd() as u32;
        let rm = self.rm() as u32;
        let is_spsr = self.is_spsr();
        let mask = self.psr_mask();
        let rotate = self.rotate() * 2;
        let immediate = self.immediate();

        match self.is_mrs() {
            true => {
                match is_spsr {
                    false => dynasm!(assembler ; .arch aarch64 ; mov w0, W(CPSR_REGISTER)),
                    true => {
                        dynasm!(assembler ; .arch aarch64 ; mov x0, x19);
                        emit_store_cpsr::<I>(assembler);
                        emit_call(assembler, guest::spsr::<I> as *const ());
                    }
                }
                emit_write_register::<I>(assembler, rd, 0, register_cache);
            }
            false => {
                let forces_mode_bit = !is_spsr && mask & 0xFF != 0;
                match self.is_immediate() {
                    true => {
                        let mut operand = immediate.rotate_right(rotate);
                        if forces_mode_bit {
                            operand |= 0x10;
                        }
                        emit_immediate_32(assembler, 20, operand);
                    }
                    false => {
                        emit_read_register::<I>(assembler, rm, 20, register_cache);
                        if forces_mode_bit {
                            dynasm! { assembler
                                ; .arch aarch64
                                ; orr w20, w20, #0x10
                            }
                        }
                    }
                }

                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                match is_spsr {
                    false => {
                        emit_immediate_32(assembler, 21, mask);
                        emit_immediate_32(assembler, 22, mask & 0xFF000000);
                        emit_call(assembler, guest::cpsr_mode::<I> as *const ());
                        dynasm! { assembler
                            ; .arch aarch64
                            ; cmp w0, #16 // User Mode
                            ; csel w21, w22, w21, eq
                            ; bic w0, W(CPSR_REGISTER), w21
                            ; and w1, w20, w21
                            ; orr w1, w0, w1
                            ; mov x0, x19
                        }
                        emit_call(assembler, guest::set_cpsr::<I> as *const ());
                        emit_load_cpsr::<I>(assembler);
                    }
                    true => {
                        emit_immediate_32(assembler, 21, mask);
                        emit_call(assembler, guest::cpsr_mode::<I> as *const ());
                        dynasm! { assembler
                            ; .arch aarch64
                            ; cmp w0, #16
                            ; b.eq >skip
                            ; cmp w0, #31
                            ; b.eq >skip
                            ; mov x0, x19
                        }
                        emit_store_cpsr::<I>(assembler);
                        emit_call(assembler, guest::spsr::<I> as *const ());
                        dynasm! { assembler
                            ; .arch aarch64
                            ; bic w0, w0, w21
                            ; and w1, w20, w21
                            ; orr w1, w0, w1
                            ; mov x0, x19
                        }
                        emit_call(assembler, guest::set_spsr::<I> as *const ());
                        dynasm! { assembler
                            ; .arch aarch64
                            ; skip:
                        }
                    }
                }
            }
        }

        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
    }

    fn ends_block(&self) -> bool {
        self.is_mrs() && self.rd() as usize == PC
    }

    fn registers_read(&self) -> u16 {
        match self.is_mrs() || self.is_immediate() {
            true => 0,
            false => 1 << self.rm() as usize,
        }
    }

    fn registers_written(&self) -> u16 {
        match self.is_mrs() {
            true => 1 << self.rd() as usize,
            false => 0,
        }
    }

    fn registers_accessed_by_helper(&self) -> u16 {
        match self.is_mrs() || self.is_spsr() {
            true => 0,
            false => BANKED_REGISTERS,
        }
    }
}
