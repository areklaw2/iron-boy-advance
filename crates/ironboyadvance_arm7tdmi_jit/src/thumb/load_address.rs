use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuAction,
    cpu::{PC, SP},
    memory::MemoryInterface,
    thumb::LoadAddress,
};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_load_register, emit_store_register},
};

impl Compile for LoadAddress {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>) {
        let rd = self.rd() as u32;
        let offset = (self.offset() * 4) as u32;

        match self.sp() {
            true => emit_load_register::<I>(assembler, SP as u32, 20),
            false => {
                emit_load_register::<I>(assembler, PC as u32, 20);
                dynasm! { assembler
                    ; .arch aarch64
                    ; and w20, w20, #0xfffffffd
                }
            }
        }

        dynasm! { assembler
            ; .arch aarch64
            ; add w20, w20, #offset
        }
        emit_store_register::<I>(assembler, rd, 20);

        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        match self.sp() {
            true => 1 << SP,
            false => 0,
        }
    }

    fn registers_written(&self) -> u16 {
        1 << self.rd() as usize
    }
}
