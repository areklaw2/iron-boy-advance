use dynasmrt::{Assembler, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, cpu::PC, memory::MemoryInterface, thumb::ConditionalBranch};
use ironboyadvance_common::{bits::SignExtend, memory::AccessPattern};

use crate::{
    Compile,
    emit::{cpsr::emit_is_condition, emit_action, emit_call, emit_immediate_32, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for ConditionalBranch {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let condition = self.cond();
        let offset = (self.offset().sign_extend(8) << 1) as u32;

        let branch = assembler.new_dynamic_label();
        emit_is_condition::<I>(assembler, condition, branch);
        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
        dynasm! { assembler
            ; .arch aarch64
            ; b >end
            ; => branch
        }

        emit_read_register::<I>(assembler, PC as u32, 20, register_cache);

        emit_immediate_32(assembler, 10, offset);
        dynasm! { assembler
            ; .arch aarch64
            ; add w20, w20, w10
        }
        emit_write_register::<I>(assembler, PC as u32, 20, register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; mov x0, x19
        }
        emit_call(assembler, guest::pipeline_flush::<I> as *const ());
        emit_action(assembler, CpuAction::PipelineFlush);
        dynasm! { assembler
            ; .arch aarch64
            ; end:
        }
    }

    fn ends_block(&self) -> bool {
        true
    }

    fn registers_read(&self) -> u16 {
        0
    }

    fn registers_written(&self) -> u16 {
        0
    }
}
