use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuAction, MovCmpAddSubImmediateOpcode, memory::MemoryInterface, thumb::MoveCompareAddSubtractImmediate,
};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{
        cpsr::{emit_store_flags_nz, emit_store_flags_nzcv},
        emit_action, emit_read_register, emit_write_register,
    },
    register_cache::RegisterCache,
};

impl Compile for MoveCompareAddSubtractImmediate {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        use MovCmpAddSubImmediateOpcode::*;
        let rd = self.rd() as u32;
        let offset = self.offset() as u32;
        let opcode: MovCmpAddSubImmediateOpcode = self.opcode().into();

        emit_read_register::<I>(assembler, rd, 20, register_cache);

        match opcode {
            MOV => dynasm!(assembler ; .arch aarch64 ; mov w0, #offset ; tst w0, w0),
            CMP => dynasm!(assembler ; .arch aarch64 ; cmp w20, #offset),
            ADD => dynasm!(assembler ; .arch aarch64 ; adds w0, w20, #offset),
            SUB => dynasm!(assembler ; .arch aarch64 ; subs w0, w20, #offset),
        }

        match opcode {
            MOV => emit_store_flags_nz::<I>(assembler),
            CMP | ADD | SUB => emit_store_flags_nzcv::<I>(assembler),
        }

        if opcode != CMP {
            emit_write_register::<I>(assembler, rd, 0, register_cache);
        }

        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        let opcode: MovCmpAddSubImmediateOpcode = self.opcode().into();
        match opcode {
            MovCmpAddSubImmediateOpcode::MOV => 0,
            _ => 1 << self.rd() as usize,
        }
    }

    fn registers_written(&self) -> u16 {
        let opcode: MovCmpAddSubImmediateOpcode = self.opcode().into();
        match opcode {
            MovCmpAddSubImmediateOpcode::CMP => 0,
            _ => 1 << self.rd() as usize,
        }
    }
}
