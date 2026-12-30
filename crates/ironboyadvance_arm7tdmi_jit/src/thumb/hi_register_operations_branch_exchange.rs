use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuAction, HiRegOpsBxOpcode, cpu::PC, memory::MemoryInterface, thumb::HiRegisterOperationsBranchExchange,
};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{
        cpsr::{emit_store_flags_nzcv, emit_store_state},
        emit_action, emit_call, emit_read_register, emit_write_register,
    },
    guest,
    register_cache::RegisterCache,
};

impl Compile for HiRegisterOperationsBranchExchange {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        use HiRegOpsBxOpcode::*;
        let opcode: HiRegOpsBxOpcode = self.opcode().into();

        let destination = match self.h1() {
            true => self.hd() as u32 + 8,
            false => self.rd() as u32,
        };
        emit_read_register::<I>(assembler, destination, 20, register_cache);

        let source = match self.h2() {
            true => self.hs() as u32 + 8,
            false => self.rs() as u32,
        };
        emit_read_register::<I>(assembler, source, 21, register_cache);
        if source as usize == PC {
            dynasm! { assembler
                ; .arch aarch64
                ; and w21, w21, #0xfffffffe
            }
        }

        match opcode {
            ADD => dynasm!(assembler ; .arch aarch64 ; add w21, w20, w21),
            CMP => {
                dynasm!(assembler ; .arch aarch64 ; cmp w20, w21);
                emit_store_flags_nzcv::<I>(assembler);
            }
            MOV => {}
            BX => emit_store_state::<I>(assembler, 21),
        }

        let advance = CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential);
        match (opcode, destination as usize) {
            (CMP, _) => emit_action(assembler, advance),
            (BX, _) | (ADD | MOV, PC) => {
                dynasm!(assembler ; .arch aarch64 ; and w21, w21, #0xfffffffe);
                emit_write_register::<I>(assembler, PC as u32, 21, register_cache);
                dynasm!(assembler ; .arch aarch64 ; mov x0, x19);
                emit_call(assembler, guest::pipeline_flush::<I> as *const ());
                emit_action(assembler, CpuAction::PipelineFlush);
            }
            (ADD | MOV, _) => {
                emit_write_register::<I>(assembler, destination, 21, register_cache);
                emit_action(assembler, advance);
            }
        }
    }

    fn ends_block(&self) -> bool {
        let opcode: HiRegOpsBxOpcode = self.opcode().into();
        if opcode == HiRegOpsBxOpcode::BX {
            return true;
        }

        let destination = match self.h1() {
            true => self.hd() as usize + 8,
            false => self.rd() as usize,
        };
        destination == PC
    }

    fn registers_read(&self) -> u16 {
        use HiRegOpsBxOpcode::*;
        let opcode: HiRegOpsBxOpcode = self.opcode().into();
        let destination = match self.h1() {
            true => self.hd() as usize + 8,
            false => self.rd() as usize,
        };
        let source = match self.h2() {
            true => self.hs() as usize + 8,
            false => self.rs() as usize,
        };
        match opcode {
            ADD | CMP => 1 << destination | 1 << source,
            MOV | BX => 1 << source,
        }
    }

    fn registers_written(&self) -> u16 {
        use HiRegOpsBxOpcode::*;
        let opcode: HiRegOpsBxOpcode = self.opcode().into();
        let destination = match self.h1() {
            true => self.hd() as usize + 8,
            false => self.rd() as usize,
        };
        match opcode {
            ADD | MOV => 1 << destination,
            CMP | BX => 0,
        }
    }
}
