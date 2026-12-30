use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{memory::MemoryInterface, thumb::SoftwareInterrupt};

use crate::{
    CACHEABLE_REGISTERS, Compile,
    emit::{
        cpsr::{emit_load_cpsr, emit_store_cpsr},
        emit_call,
    },
    guest,
    register_cache::RegisterCache,
};

impl Compile for SoftwareInterrupt {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, _register_cache: &RegisterCache) {
        let function = self.offset() as u32;
        dynasm! { assembler
            ; .arch aarch64
            ; mov x0, x19
            ; movz w1, #function
        }
        emit_store_cpsr::<I>(assembler);
        emit_call(assembler, guest::software_interrupt::<I> as *const ());
        emit_load_cpsr::<I>(assembler);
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

    fn registers_accessed_by_helper(&self) -> u16 {
        CACHEABLE_REGISTERS
    }
}
