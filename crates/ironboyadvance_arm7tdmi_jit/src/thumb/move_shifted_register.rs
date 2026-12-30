use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, barrel_shifter::ShiftType, memory::MemoryInterface, thumb::MoveShiftedRegister};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{cpsr::emit_store_flags_nzc, emit_action, emit_read_register, emit_write_register, shift::emit_immediate_shift},
    register_cache::RegisterCache,
};

impl Compile for MoveShiftedRegister {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rd = self.rd() as u32;
        let rs = self.rs() as u32;
        let offset = self.offset() as u32;
        let shift_type = ShiftType::from(self.opcode());

        emit_read_register::<I>(assembler, rs, 20, register_cache);
        emit_immediate_shift::<I>(assembler, shift_type, 20, offset, 21, true);
        dynasm!(assembler ; .arch aarch64 ; tst w21, w21);
        emit_store_flags_nzc::<I>(assembler);
        emit_write_register::<I>(assembler, rd, 21, register_cache);

        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        1 << self.rs() as usize
    }

    fn registers_written(&self) -> u16 {
        1 << self.rd() as usize
    }
}
