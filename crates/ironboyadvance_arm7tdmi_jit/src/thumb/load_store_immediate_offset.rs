use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, memory::MemoryInterface, thumb::LoadStoreImmediateOffset};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_call, emit_immediate_32, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for LoadStoreImmediateOffset {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let immediate = if self.byte() { self.offset() } else { self.offset() * 4 };
        let rb = self.rb() as u32;
        let rd = self.rd() as u32;
        let byte = self.byte();
        let load = self.load();

        emit_immediate_32(assembler, 20, immediate as u32);
        emit_read_register::<I>(assembler, rb, 21, register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; add w20, w20, w21
        }

        match (load, byte) {
            (false, false) => {
                emit_read_register::<I>(assembler, rd, 2, register_cache);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w3, #0
                }
                emit_call(assembler, guest::store_32::<I> as *const ());
            }
            (false, true) => {
                emit_read_register::<I>(assembler, rd, 2, register_cache);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w3, #0
                }
                emit_call(assembler, guest::store_8::<I> as *const ());
            }
            (true, false) => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, #0
                }
                emit_call(assembler, guest::load_rotated_32::<I> as *const ());
                emit_write_register::<I>(assembler, rd, 0, register_cache);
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
                emit_call(assembler, guest::load_8::<I> as *const ());
                emit_write_register::<I>(assembler, rd, 0, register_cache);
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
        let mut registers = 1 << self.rb() as usize;
        if !self.load() {
            registers |= 1 << self.rd() as usize;
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        match self.load() {
            true => 1 << self.rd() as usize,
            false => 0,
        }
    }
}
