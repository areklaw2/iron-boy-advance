use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, memory::MemoryInterface, thumb::AddSubtract};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{cpsr::emit_store_flags_nzcv, emit_action, emit_immediate_32, emit_read_register, emit_write_register},
    register_cache::RegisterCache,
};

impl Compile for AddSubtract {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rd = self.rd() as u32;
        let rs = self.rs() as u32;
        let rn = self.rn() as u32;

        emit_read_register::<I>(assembler, rs, 20, register_cache);

        match self.is_immediate() {
            true => emit_immediate_32(assembler, 21, self.offset() as u32),
            false => emit_read_register::<I>(assembler, rn, 21, register_cache),
        }

        match self.opcode() {
            true => dynasm!(assembler ; .arch aarch64 ; subs w0, w20, w21),
            false => dynasm!(assembler ; .arch aarch64 ; adds w0, w20, w21),
        }
        emit_store_flags_nzcv::<I>(assembler);
        emit_write_register::<I>(assembler, rd, 0, register_cache);
        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        let mut registers = 1 << self.rs() as usize;
        if !self.is_immediate() {
            registers |= 1 << self.rn() as usize;
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        1 << self.rd() as usize
    }
}
