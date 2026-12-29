use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, memory::MemoryInterface, thumb::LoadStoreSignExtendedByteHalfword};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_call, emit_load_register, emit_store_register},
    guest,
};

impl Compile for LoadStoreSignExtendedByteHalfword {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>) {
        let ro = self.ro() as u32;
        let rb = self.rb() as u32;
        let rd = self.rd() as u32;
        let signed = self.signed();
        let halfword = self.halfword();

        emit_load_register::<I>(assembler, ro, 20);
        emit_load_register::<I>(assembler, rb, 21);
        dynasm! { assembler
            ; .arch aarch64
            ; add w20, w20, w21
        }

        match (signed, halfword) {
            (false, false) => {
                emit_load_register::<I>(assembler, rd, 2);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w3, #0
                }
                emit_call(assembler, guest::store_16::<I> as *const ());
            }
            (false, true) => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, #0
                }
                emit_call(assembler, guest::load_rotated_16::<I> as *const ());
                emit_store_register::<I>(assembler, rd, 0);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::idle_cycle::<I> as *const ());
            }
            (true, false) => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, #0
                }
                emit_call(assembler, guest::load_signed_8::<I> as *const ());
                emit_store_register::<I>(assembler, rd, 0);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::idle_cycle::<I> as *const ());
            }
            (true, true) => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, #0
                }
                emit_call(assembler, guest::load_signed_16::<I> as *const ());
                emit_store_register::<I>(assembler, rd, 0);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::idle_cycle::<I> as *const ());
            }
        }

        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::NonSequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        let mut registers = 1 << self.ro() as usize | 1 << self.rb() as usize;
        if !self.signed() && !self.halfword() {
            registers |= 1 << self.rd() as usize;
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        match !self.signed() && !self.halfword() {
            true => 0,
            false => 1 << self.rd() as usize,
        }
    }
}
