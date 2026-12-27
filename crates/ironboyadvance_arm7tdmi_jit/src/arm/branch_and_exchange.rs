use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, arm::BranchAndExchange, cpu::PC, memory::MemoryInterface};

use crate::{Compile, emit_action, emit_call, emit_register, emit_set_register, emit_set_state, guest};

impl Compile for BranchAndExchange {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>) {
        let rn = self.rn() as u32;

        emit_register::<I>(assembler, rn, 20);
        emit_set_state::<I>(assembler, 20);

        dynasm! { assembler
            ; .arch aarch64
            ; and w20, w20, #0xfffffffe
        }
        emit_set_register::<I>(assembler, PC as u32, 20);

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
