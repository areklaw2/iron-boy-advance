use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, cpu::SP, memory::MemoryInterface, thumb::AddOffsetToSp};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_read_register, emit_write_register},
    register_cache::RegisterCache,
};

impl Compile for AddOffsetToSp {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let offset = (self.offset() * 4) as u32;

        emit_read_register::<I>(assembler, SP as u32, 20, register_cache);

        match self.signed() {
            true => dynasm! { assembler
                ; .arch aarch64
                ; sub w20, w20, #offset
            },
            false => dynasm! { assembler
                ; .arch aarch64
                ; add w20, w20, #offset
            },
        }

        emit_write_register::<I>(assembler, SP as u32, 20, register_cache);

        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        1 << SP
    }

    fn registers_written(&self) -> u16 {
        1 << SP
    }
}
