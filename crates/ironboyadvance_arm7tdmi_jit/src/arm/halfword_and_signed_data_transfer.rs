use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, arm::HalfwordAndSignedDataTransfer, cpu::PC, memory::MemoryInterface};

use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{emit_action, emit_call, emit_immediate_32, emit_read_register, emit_write_register},
    guest,
    register_cache::RegisterCache,
};

impl Compile for HalfwordAndSignedDataTransfer {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rd = self.rd() as u32;
        let rn = self.rn() as u32;
        let rm = self.rm() as u32;
        let pre_index = self.pre_index();
        let load = self.load();
        let updates_base = self.write_back() || !pre_index;
        let s = self.signed();
        let h = self.halfword();

        emit_read_register::<I>(assembler, rn, 20, register_cache);

        match self.is_immediate() {
            true => emit_immediate_32(assembler, 21, self.immediate_hi() << 4 | self.immediate_lo()),
            false => emit_read_register::<I>(assembler, rm, 21, register_cache),
        }

        if !self.add() {
            dynasm! { assembler
                ; .arch aarch64
                ; neg w21, w21
            }
        }

        if pre_index {
            dynasm! { assembler
                ; .arch aarch64
                ; add w20, w20, w21
            }
        }

        let mut flush = false;
        match load {
            true => {
                let load_function = match (s, h) {
                    (false, false) => None,
                    (false, true) => Some(guest::load_rotated_16::<I> as *const ()),
                    (true, false) => Some(guest::load_signed_8::<I> as *const ()),
                    (true, true) => Some(guest::load_signed_16::<I> as *const ()),
                };

                if let Some(load_function) = load_function {
                    dynasm! { assembler
                        ; .arch aarch64
                        ; mov x0, x19
                        ; mov w1, w20
                        ; mov w2, #0
                    }
                    emit_call(assembler, load_function);
                    dynasm! { assembler
                        ; .arch aarch64
                        ; mov w22, w0
                    }

                    if updates_base {
                        flush = rn != rd && rn as usize == PC;
                        emit_write_back::<I>(assembler, rn, flush, register_cache);
                    }

                    dynasm! { assembler
                        ; .arch aarch64
                        ; mov x0, x19
                    }
                    emit_call(assembler, guest::idle_cycle::<I> as *const ());
                    emit_write_register::<I>(assembler, rd, 22, register_cache);
                }
            }
            false => {
                emit_read_register::<I>(assembler, rd, 22, register_cache);
                if rd as usize == PC {
                    dynasm! { assembler
                        ; .arch aarch64
                        ; add w22, w22, #4
                    }
                }

                match (s, h) {
                    (false, false) => {}
                    (false, true) => {
                        dynasm! { assembler
                            ; .arch aarch64
                            ; mov x0, x19
                            ; mov w1, w20
                            ; mov w2, w22
                            ; mov w3, #0
                        }
                        emit_call(assembler, guest::store_16::<I> as *const ());

                        if updates_base {
                            flush = rn as usize == PC;
                            emit_write_back::<I>(assembler, rn, flush, register_cache);
                        }
                    }
                    (true, _) => {
                        dynasm! { assembler
                            ; .arch aarch64
                            ; mov x0, x19
                        }
                        emit_call(assembler, guest::idle_cycle::<I> as *const ());

                        if updates_base {
                            flush = rn as usize == PC;
                            emit_write_back::<I>(assembler, rn, flush, register_cache);
                        }
                    }
                }
            }
        }

        match flush || load && rd as usize == PC {
            true => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::pipeline_flush::<I> as *const ());
                emit_action(assembler, CpuAction::PipelineFlush);
            }
            false => emit_action(
                assembler,
                CpuAction::Advance(AccessPattern::Instruction | AccessPattern::NonSequential),
            ),
        }
    }

    fn ends_block(&self) -> bool {
        let updates_base = self.write_back() || !self.pre_index();
        (updates_base && self.rn() as usize == PC) || (self.load() && self.rd() as usize == PC)
    }

    fn registers_read(&self) -> u16 {
        let mut registers = 1 << self.rn() as usize;
        if !self.is_immediate() {
            registers |= 1 << self.rm() as usize;
        }
        if !self.load() {
            registers |= 1 << self.rd() as usize;
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        let mut registers = 0;
        if self.load() {
            registers |= 1 << self.rd() as usize;
        }
        if self.write_back() || !self.pre_index() {
            registers |= 1 << self.rn() as usize;
        }
        registers
    }
}

fn emit_write_back<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    rn: u32,
    flush_follows: bool,
    register_cache: &RegisterCache,
) {
    if flush_follows {
        dynasm! { assembler
            ; .arch aarch64
            ; add w21, w21, #4
        }
    }

    emit_read_register::<I>(assembler, rn, 20, register_cache);
    dynasm! { assembler
        ; .arch aarch64
        ; add w20, w20, w21
    }
    emit_write_register::<I>(assembler, rn, 20, register_cache);
}
