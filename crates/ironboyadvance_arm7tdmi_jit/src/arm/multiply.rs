use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, arm::Multiply, cpu::PC, memory::MemoryInterface};

use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{cpsr::emit_store_flags_nz, emit_action, emit_call, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for Multiply {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rm = self.rm() as u32;
        let rd = self.rd() as u32;
        let rs = self.rs() as u32;
        let rn = self.rn() as u32;

        emit_read_register::<I>(assembler, rm, 20, register_cache);
        if rm as usize == PC {
            dynasm! { assembler ; .arch aarch64 ; add w20, w20, #4 }
        }

        emit_read_register::<I>(assembler, rs, 21, register_cache);
        if rs as usize == PC {
            dynasm! { assembler ; .arch aarch64 ; add w21, w21, #4 }
        }

        dynasm! { assembler
            ; .arch aarch64
            ; mul w20, w20, w21 // actual multiply
            ; mov x0, x19
            ; mov w1, w21
        }
        emit_call(assembler, guest::multiplier_array_cycles::<I> as *const ());

        if self.accumulate() {
            emit_read_register::<I>(assembler, rn, 22, register_cache);
            if rn as usize == PC {
                dynasm! { assembler ; .arch aarch64 ; add w22, w22, #4 }
            }

            dynasm! { assembler
                ; .arch aarch64
                ; add w20, w20, w22 // add the accumulator
                ; mov x0, x19
            }
            emit_call(assembler, guest::idle_cycle::<I> as *const ());
        }

        if self.sets_flags() {
            dynasm!(assembler ; .arch aarch64 ; tst w20, w20);
            emit_store_flags_nz::<I>(assembler);
        }

        emit_write_register::<I>(assembler, rd, 20, register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; mov x0, x19
        }

        match rd as usize == PC {
            true => {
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
        let mut registers = 1 << self.rm() as usize | 1 << self.rs() as usize;
        if self.accumulate() {
            registers |= 1 << self.rn() as usize;
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        1 << self.rd() as usize
    }
}
