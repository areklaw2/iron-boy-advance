use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, cpu::PC, memory::MemoryInterface, thumb::PcRelativeLoad};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_call, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for PcRelativeLoad {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let offset = (self.offset() << 2) as u32;
        let rd = self.rd() as u32;
        emit_read_register::<I>(assembler, PC as u32, 20, register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; and w1, w20, #0xfffffffd
            ; add w1, w1, #offset
            ; mov x0, x19
            ; mov w2, #0
        }
        emit_call(assembler, guest::load_32::<I> as *const ());
        emit_write_register::<I>(assembler, rd, 0, register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; mov x0, x19
        }
        emit_call(assembler, guest::idle_cycle::<I> as *const ());
        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::NonSequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        0
    }

    fn registers_written(&self) -> u16 {
        1 << self.rd() as usize
    }
}
