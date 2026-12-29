use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, cpu::SP, memory::MemoryInterface, thumb::AddOffsetToSp};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_load_register, emit_store_register},
};

impl Compile for AddOffsetToSp {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>) {
        let offset = (self.offset() * 4) as u32;

        emit_load_register::<I>(assembler, SP as u32, 20);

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

        emit_store_register::<I>(assembler, SP as u32, 20);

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
