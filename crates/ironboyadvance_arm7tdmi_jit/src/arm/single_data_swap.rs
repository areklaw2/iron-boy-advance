use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, arm::SingleDataSwap, cpu::PC, memory::MemoryInterface};

use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_call, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for SingleDataSwap {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rd = self.rd() as u32;
        let rn = self.rn() as u32;
        let rm = self.rm() as u32;

        emit_read_register::<I>(assembler, rn, 20, register_cache);
        if rn as usize == PC {
            dynasm! { assembler
               ; .arch aarch64
               ; add w20, w20, #4
            }
        }

        emit_read_register::<I>(assembler, rm, 21, register_cache);
        if rm as usize == PC {
            dynasm! { assembler
               ; .arch aarch64
               ; add w21, w21, #4
            }
        }

        match self.byte() {
            true => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, #0
                }
                emit_call(assembler, guest::load_8::<I> as *const ());
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov w22, w0
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, w21
                    ; mov w3, #8
                }
                emit_call(assembler, guest::store_8::<I> as *const ());
            }
            false => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, #0
                }
                emit_call(assembler, guest::load_rotated_32::<I> as *const ());
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov w22, w0
                    ; mov x0, x19
                    ; mov w1, w20
                    ; mov w2, w21
                    ; mov w3, #8
                }
                emit_call(assembler, guest::store_32::<I> as *const ());
            }
        }

        dynasm! { assembler
            ; .arch aarch64
            ; mov x0, x19
        }
        emit_call(assembler, guest::idle_cycle::<I> as *const ());
        emit_write_register::<I>(assembler, rd, 22, register_cache);

        match rd as usize == PC {
            true => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::pipeline_flush::<I> as *const ());
                emit_action(assembler, CpuAction::PipelineFlush);
            }
            false => emit_action(
                assembler,
                CpuAction::Advance(AccessPattern::Instruction | AccessPattern::NonSequential),
            ),
        }
    }

    fn ends_block(&self) -> bool {
        self.rd() as usize == PC
    }

    fn registers_read(&self) -> u16 {
        1 << self.rn() as usize | 1 << self.rm() as usize
    }

    fn registers_written(&self) -> u16 {
        1 << self.rd() as usize
    }
}
