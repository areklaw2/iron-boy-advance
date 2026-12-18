use dynasmrt::{Assembler, DynasmApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuAction, MovCmpAddSubImmediateOpcode, cpu::Arm7tdmiCpu, memory::MemoryInterface,
    thumb::MoveCompareAddSubtractImmediate,
};
use ironboyadvance_common::memory::AccessPattern;

use crate::{Compile, NZCV, emit_action, emit_register, emit_set_register};

impl Compile for MoveCompareAddSubtractImmediate {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>) {
        use MovCmpAddSubImmediateOpcode::*;
        let rd = self.rd() as u32;
        let offset = self.offset() as u32;
        let opcode: MovCmpAddSubImmediateOpcode = self.opcode().into();

        emit_register::<I>(assembler, rd, 20);
        let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;

        match opcode {
            MOV => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; mov w0, #offset
                    ; tst w0, w0
                    ; mrs x1, NZCV
                    ; lsr w1, w1, #24
                    ; ldrb w2, [x19, #cpsr_offset + 3]
                    ; and w2, w2, #0x30
                    ; orr w1, w1, w2
                    ; strb w1, [x19, #cpsr_offset + 3]
                }
            }
            CMP => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; cmp w20, #offset
                    ; mrs x1, NZCV
                    ; lsr w1, w1, #24
                    ; strb w1, [x19, #cpsr_offset + 3]
                }
            }
            ADD => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; adds w0, w20, #offset
                    ; mrs x1, NZCV
                    ; lsr w1, w1, #24
                    ; strb w1, [x19, #cpsr_offset + 3]
                }
            }
            SUB => {
                dynasm! { assembler
                    ; .arch aarch64
                    ; subs w0, w20, #offset
                    ; mrs x1, NZCV
                    ; lsr w1, w1, #24
                    ; strb w1, [x19, #cpsr_offset + 3]
                }
            }
        }

        if opcode != CMP {
            emit_set_register::<I>(assembler, rd, 0);
        }

        emit_action(
            assembler,
            CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
        );
    }

    fn ends_block(&self) -> bool {
        false
    }
}
