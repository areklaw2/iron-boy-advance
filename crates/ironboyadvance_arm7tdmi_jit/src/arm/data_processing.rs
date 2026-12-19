use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuAction, DataProcessingOpcode,
    arm::DataProcessing,
    barrel_shifter::{ShiftBy, ShiftType},
    cpu::PC,
    memory::MemoryInterface,
};

use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile, emit_action, emit_call, emit_cpsr_carry, emit_immediate_32, emit_load_flags, emit_register,
    emit_register_shift, emit_set_register, emit_store_flags_nzc, emit_store_flags_nzcv, guest,
};

impl Compile for DataProcessing {
    #[allow(clippy::useless_conversion)]
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>) {
        use DataProcessingOpcode::*;
        let rn = self.rn() as u32;
        let rm = self.rm() as u32;
        let rd = self.rd() as u32;
        let rs = self.rs() as u32;
        let opcode = self.opcode();
        let is_immediate = self.is_immediate();
        let immediate = self.immediate();
        let rotate = 2 * self.rotate();
        let shift_by = self.shift_by();
        let shift_type = self.shift_type();
        let shift_amount = self.shift_amount();
        let set_flags = self.sets_flags();

        let needs_carry = set_flags && matches!(opcode, AND | EOR | TST | TEQ | ORR | MOV | BIC | MVN);

        emit_register::<I>(assembler, rn, 20);

        match (is_immediate, shift_by) {
            (true, _) => match needs_carry {
                false => {
                    emit_immediate_32(assembler, 23, immediate.rotate_right(rotate));
                }
                true if rotate == 0 => {
                    emit_cpsr_carry::<I>(assembler, 24);
                    emit_immediate_32(assembler, 23, immediate);
                }
                true => {
                    let value = immediate.rotate_right(rotate);
                    let carry = value >> 31;
                    emit_immediate_32(assembler, 23, value);
                    emit_immediate_32(assembler, 24, carry);
                }
            },
            (false, ShiftBy::Immediate) => {
                use ShiftType::*;
                emit_register::<I>(assembler, rm, 21);
                match shift_type {
                    LSL => match shift_amount {
                        0 => {
                            if needs_carry {
                                emit_cpsr_carry::<I>(assembler, 24);
                            }
                            dynasm! { assembler
                                ; .arch aarch64
                                ; mov w23, w21
                            }
                        }
                        _ => {
                            if needs_carry {
                                let lsb = 32 - shift_amount;
                                #[allow(clippy::eq_op, clippy::absurd_extreme_comparisons)]
                                {
                                    dynasm! { assembler
                                        ; .arch aarch64
                                        ; ubfx w24, w21, #lsb, #1
                                    }
                                }
                            }
                            dynasm! { assembler
                                ; .arch aarch64
                                ; lsl w23, w21, #shift_amount
                            }
                        }
                    },
                    LSR => match shift_amount {
                        0 => {
                            if needs_carry {
                                dynasm! { assembler
                                    ; .arch aarch64
                                    ; ubfx w24, w21, #31, #1
                                }
                            }
                            emit_immediate_32(assembler, 23, 0);
                        }
                        _ => {
                            if needs_carry {
                                let lsb = shift_amount - 1;
                                #[allow(clippy::eq_op, clippy::absurd_extreme_comparisons)]
                                {
                                    dynasm! { assembler
                                        ; .arch aarch64
                                        ; ubfx w24, w21, #lsb, #1
                                    }
                                }
                            }
                            dynasm! { assembler
                                ; .arch aarch64
                                ; lsr w23, w21, #shift_amount
                            }
                        }
                    },
                    ASR => match shift_amount {
                        0 => {
                            if needs_carry {
                                dynasm! { assembler
                                    ; .arch aarch64
                                    ; ubfx w24, w21, #31, #1
                                }
                            }
                            dynasm! { assembler
                                ; .arch aarch64
                                ; asr w23, w21, #31
                            }
                        }
                        _ => {
                            if needs_carry {
                                let lsb = shift_amount - 1;
                                #[allow(clippy::eq_op, clippy::absurd_extreme_comparisons)]
                                {
                                    dynasm! { assembler
                                        ; .arch aarch64
                                        ; ubfx w24, w21, #lsb, #1
                                    }
                                }
                            }
                            dynasm! { assembler
                                ; .arch aarch64
                                ; asr w23, w21, #shift_amount
                            }
                        }
                    },
                    ROR => match shift_amount {
                        0 => {
                            // RRX: operand2 = (rm >> 1) | (cpsr_carry << 31), carry = rm & 1
                            emit_cpsr_carry::<I>(assembler, 1);
                            if needs_carry {
                                dynasm! { assembler
                                    ; .arch aarch64
                                    ; ubfx w24, w21, #0, #1
                                }
                            }
                            dynasm! { assembler
                                ; .arch aarch64
                                ; extr w23, w1, w21, #1
                            }
                        }
                        _ => {
                            dynasm! { assembler
                                ; .arch aarch64
                                ; ror w23, w21, #shift_amount
                            }
                            if needs_carry {
                                dynasm! { assembler
                                    ; .arch aarch64
                                    ; lsr w24, w23, #31
                                }
                            }
                        }
                    },
                }
            }
            (false, ShiftBy::Register) => {
                if rn as usize == PC {
                    dynasm! { assembler ; .arch aarch64 ; add w20, w20, #4 }
                }
                emit_register::<I>(assembler, rm, 21);
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::idle_cycle::<I> as *const ());
                emit_register::<I>(assembler, rs, 22);
                if rm as usize == PC {
                    dynasm! { assembler ; .arch aarch64 ; add w21, w21, #4 }
                }

                emit_register_shift::<I>(assembler, shift_type, 21, 22, 23, needs_carry);
            }
        }

        if matches!(opcode, ADC | SBC | RSC) {
            emit_load_flags::<I>(assembler);
        }

        match opcode {
            ADD | CMN => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; adds w0, w20, w23),
                false => dynasm!(assembler ; .arch aarch64 ; add w0, w20, w23),
            },
            SUB | CMP => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; subs w0, w20, w23),
                false => dynasm!(assembler ; .arch aarch64 ; sub w0, w20, w23),
            },
            RSB => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; subs w0, w23, w20),
                false => dynasm!(assembler ; .arch aarch64 ; sub w0, w23, w20),
            },
            ADC => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; adcs w0, w20, w23),
                false => dynasm!(assembler ; .arch aarch64 ; adc w0, w20, w23),
            },
            SBC => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; sbcs w0, w20, w23),
                false => dynasm!(assembler ; .arch aarch64 ; sbc w0, w20, w23),
            },
            RSC => match set_flags {
                true => dynasm!(assembler ; .arch aarch64 ; sbcs w0, w23, w20),
                false => dynasm!(assembler ; .arch aarch64 ; sbc w0, w23, w20),
            },
            AND | TST => dynasm!(assembler ; .arch aarch64 ; and w0, w20, w23),
            EOR | TEQ => dynasm!(assembler ; .arch aarch64 ; eor w0, w20, w23),
            ORR => dynasm!(assembler ; .arch aarch64 ; orr w0, w20, w23),
            BIC => dynasm!(assembler ; .arch aarch64 ; bic w0, w20, w23),
            MOV => dynasm!(assembler ; .arch aarch64 ; mov w0, w23),
            MVN => dynasm!(assembler ; .arch aarch64 ; mvn w0, w23),
        }

        if set_flags {
            match opcode {
                ADD | SUB | RSB | CMP | CMN | ADC | SBC | RSC => emit_store_flags_nzcv::<I>(assembler),
                AND | EOR | TST | TEQ | ORR | MOV | BIC | MVN => {
                    dynasm!(assembler ; .arch aarch64 ; tst w0, w0);
                    emit_store_flags_nzc::<I>(assembler);
                }
            }
        }

        dynasm! { assembler
            ; .arch aarch64
            ; mov w20, w0
        }

        if set_flags && rd as usize == PC {
            dynasm! { assembler
                ; .arch aarch64
                ; mov x0, x19
            }
            emit_call(assembler, guest::set_cpsr_to_spsr::<I> as *const ())
        }

        if !matches!(opcode, TST | TEQ | CMP | CMN) {
            emit_set_register::<I>(assembler, rd, 20);
        }

        match !matches!(opcode, TST | TEQ | CMP | CMN) && rd as usize == PC {
            true => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov x0, x19
                }
                emit_call(assembler, guest::pipeline_flush::<I> as *const ());
                emit_action(assembler, CpuAction::PipelineFlush);
            }
            false => match (is_immediate, shift_by) {
                (true, _) => emit_action(
                    assembler,
                    CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
                ),
                (false, ShiftBy::Immediate) => emit_action(
                    assembler,
                    CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
                ),
                (false, ShiftBy::Register) => emit_action(
                    assembler,
                    CpuAction::Advance(AccessPattern::Instruction | AccessPattern::NonSequential),
                ),
            },
        }
    }

    fn ends_block(&self) -> bool {
        self.rd() as usize == PC
    }
}
