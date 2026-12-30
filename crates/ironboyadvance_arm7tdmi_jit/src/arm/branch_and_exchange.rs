use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, arm::BranchAndExchange, cpu::PC, memory::MemoryInterface};

use crate::{
    Compile,
    emit::{cpsr::emit_store_state, emit_action, emit_call, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for BranchAndExchange {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rn = self.rn() as u32;

        emit_read_register::<I>(assembler, rn, 20, register_cache);
        emit_store_state::<I>(assembler, 20);

        dynasm! { assembler
            ; .arch aarch64
            ; and w20, w20, #0xfffffffe
        }
        emit_write_register::<I>(assembler, PC as u32, 20, register_cache);

        dynasm! { assembler
            ; .arch aarch64
            ; mov x0, x19
        }
        emit_call(assembler, guest::pipeline_flush::<I> as *const ());
        emit_action(assembler, CpuAction::PipelineFlush);
    }

    fn ends_block(&self) -> bool {
        true
    }

    fn registers_read(&self) -> u16 {
        1 << self.rn() as usize
    }

    fn registers_written(&self) -> u16 {
        0
    }
}
