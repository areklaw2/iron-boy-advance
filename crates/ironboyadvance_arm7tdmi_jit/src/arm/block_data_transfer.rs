use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuAction, arm::BlockDataTransfer, cpu::PC, memory::MemoryInterface};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    BANKED_REGISTERS, Compile,
    emit::{
        cpsr::{emit_load_cpsr, emit_store_cpsr},
        emit_action, emit_call, emit_read_register, emit_write_register,
    },
    guest,
    register_cache::RegisterCache,
};

impl Compile for BlockDataTransfer {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let rn = self.rn() as u32;

        let is_empty_list = self.register_list() == 0;
        let register_list: u16 = if is_empty_list { 1 << PC } else { self.register_list() };
        let transfer_pc = (register_list >> PC) & 1 == 1;
        let transfer_bytes = if is_empty_list { 64 } else { register_list.count_ones() * 4 };

        let load = self.load();
        let load_psr_force_user = self.load_psr_force_user();
        let switch_mode = load_psr_force_user && (!load || !transfer_pc);

        let add = self.add();
        let mut pre_index = self.pre_index();
        let write_back = self.write_back();

        emit_read_register::<I>(assembler, rn, 20, register_cache);

        dynasm! { assembler
            ; .arch aarch64
            ; mov w21, w20
        }

        if switch_mode {
            dynasm! { assembler
                ; .arch aarch64
                ; mov x0, x19
            }
            emit_store_cpsr::<I>(assembler);
            emit_call(assembler, guest::enter_user_mode::<I> as *const ());
            emit_load_cpsr::<I>(assembler);
            dynasm! { assembler
                ; .arch aarch64
                ; mov w22, w0
            }
        }

        if !add {
            pre_index = !pre_index;
            dynasm! { assembler
                ; .arch aarch64
                ; sub w20, w20, #transfer_bytes
                ; sub w21, w21, #transfer_bytes
            }
        } else {
            dynasm! { assembler
                ; .arch aarch64
                ; add w21, w21, #transfer_bytes
            }
        }

        let mut access_pattern = AccessPattern::NonSequential as u32;
        let mut action = CpuAction::Advance(AccessPattern::Instruction | AccessPattern::NonSequential);
        let mut flush = false;
        match load {
            true => {
                for (i, register) in (0..16).filter(|&r| (register_list >> r) & 1 == 1).enumerate() {
                    if pre_index {
                        dynasm! { assembler
                            ; .arch aarch64
                            ; add w20, w20, #4
                        }
                    }

                    dynasm! { assembler
                        ; .arch aarch64
                        ; mov x0, x19
                        ; mov w1, w20
                        ; mov w2, #access_pattern
                    }
                    emit_call(assembler, guest::load_32::<I> as *const ());
                    dynasm! { assembler
                        ; .arch aarch64
                        ; mov w11, w0
                    }

                    if write_back && i == 0 {
                        if rn as usize == PC && !transfer_pc {
                            flush = true;
                        }
                        emit_write_register::<I>(assembler, rn, 21, register_cache);
                    }

                    emit_write_register::<I>(assembler, register, 11, register_cache);

                    if !pre_index {
                        dynasm! { assembler
                            ; .arch aarch64
                            ; add w20, w20, #4
                        }
                    }

                    access_pattern = AccessPattern::Sequential as u32;
                }

                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::idle_cycle::<I> as *const ());

                if transfer_pc {
                    if load_psr_force_user {
                        dynasm! { assembler
                            ; .arch aarch64
                            ; mov x0, x19
                        }
                        emit_store_cpsr::<I>(assembler);
                        emit_call(assembler, guest::set_cpsr_to_spsr::<I> as *const ());
                        emit_load_cpsr::<I>(assembler);
                    }

                    dynasm! { assembler
                        ; .arch aarch64
                        ; mov x0, x19
                    }
                    emit_call(assembler, guest::pipeline_flush::<I> as *const ());
                    action = CpuAction::PipelineFlush;
                }
            }
            false => {
                for (i, register) in (0..16).filter(|&r| (register_list >> r) & 1 == 1).enumerate() {
                    if pre_index {
                        dynasm! { assembler
                            ; .arch aarch64
                            ; add w20, w20, #4
                        }
                    }
                    emit_read_register::<I>(assembler, register, 11, register_cache);

                    if register as usize == PC {
                        match write_back && rn as usize == PC {
                            true => {}
                            false => dynasm! { assembler
                                ; .arch aarch64
                                ; add w11, w11, #4
                            },
                        }
                    }

                    dynasm! { assembler
                        ; .arch aarch64
                        ; mov x0, x19
                        ; mov w1, w20
                        ; mov w2, w11
                        ; mov w3, #access_pattern
                    }
                    emit_call(assembler, guest::store_32::<I> as *const ());
                    if write_back && i == 0 {
                        if rn as usize == PC {
                            flush = true;
                        }
                        emit_write_register::<I>(assembler, rn, 21, register_cache);
                    }

                    if !pre_index {
                        dynasm! { assembler
                            ; .arch aarch64
                            ; add w20, w20, #4
                        }
                    }

                    access_pattern = AccessPattern::Sequential as u32;
                }
            }
        }

        if flush {
            dynasm! { assembler
                ; .arch aarch64
                ; mov x0, x19
            }
            emit_call(assembler, guest::pipeline_flush::<I> as *const ());
            action = CpuAction::PipelineFlush;
        }

        if switch_mode {
            dynasm! { assembler
                ; .arch aarch64
                ; mov x0, x19
                ; mov w1, w22
            }
            emit_store_cpsr::<I>(assembler);
            emit_call(assembler, guest::set_cpsr_mode::<I> as *const ());
            emit_load_cpsr::<I>(assembler);
        }

        emit_action(assembler, action);
    }

    fn ends_block(&self) -> bool {
        let transfer_pc = self.register_list() == 0 || (self.register_list() >> PC) & 1 == 1;
        (self.load() && transfer_pc) || (self.write_back() && self.rn() as usize == PC)
    }

    fn registers_read(&self) -> u16 {
        let mut registers = 1 << self.rn() as usize;
        if !self.load() {
            registers |= self.register_list();
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        let mut registers = 0;
        if self.load() {
            registers |= self.register_list();
        }
        if self.write_back() {
            registers |= 1 << self.rn() as usize;
        }
        registers
    }

    fn registers_accessed_by_helper(&self) -> u16 {
        match self.load_psr_force_user() {
            true => BANKED_REGISTERS,
            false => 0,
        }
    }
}
