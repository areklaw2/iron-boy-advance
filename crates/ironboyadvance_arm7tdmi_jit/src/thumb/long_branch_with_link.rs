use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuAction,
    cpu::{LR, PC},
    memory::MemoryInterface,
    thumb::LongBranchWithLink,
};
use ironboyadvance_common::{bits::SignExtend, memory::AccessPattern};

use crate::{
    Compile,
    emit::{emit_action, emit_call, emit_immediate_32, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for LongBranchWithLink {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        emit_read_register::<I>(assembler, PC as u32, 20, register_cache);

        match self.high() {
            true => {
                let offset = (self.offset() as u32) << 1;

                emit_read_register::<I>(assembler, LR as u32, 21, register_cache);
                dynasm! { assembler
                    ; .arch aarch64
                    ; and w21, w21, #0xfffffffe
                    ; add w21, w21, #offset
                }
                emit_write_register::<I>(assembler, PC as u32, 21, register_cache);

                dynasm! { assembler
                    ; .arch aarch64
                    ; sub w20, w20, #2
                    ; orr w20, w20, #1
                }
                emit_write_register::<I>(assembler, LR as u32, 20, register_cache);

                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::pipeline_flush::<I> as *const ());
                emit_action(assembler, CpuAction::PipelineFlush);
            }
            false => {
                let offset = self.offset().sign_extend(11) << 12;
                emit_immediate_32(assembler, 10, offset as u32);
                dynasm! { assembler
                    ; .arch aarch64
                    ; add w20, w20, w10
                }
                emit_write_register::<I>(assembler, LR as u32, 20, register_cache);
                emit_action(
                    assembler,
                    CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
                );
            }
        }
    }

    fn ends_block(&self) -> bool {
        self.high()
    }

    fn registers_read(&self) -> u16 {
        match self.high() {
            true => 1 << LR,
            false => 0,
        }
    }

    fn registers_written(&self) -> u16 {
        1 << LR
    }
}
