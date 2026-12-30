use dynasmrt::{Assembler, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    AluOperationsOpcode, CpuAction, barrel_shifter::ShiftType, memory::MemoryInterface, thumb::AluOperations,
};
use ironboyadvance_common::memory::AccessPattern;

use crate::{
    Compile,
    emit::{
        cpsr::{emit_load_flags, emit_store_flags_nz, emit_store_flags_nzc, emit_store_flags_nzcv},
        emit_action, emit_call, emit_read_register, emit_write_register,
        shift::emit_register_shift,
    },
    guest,
    register_cache::RegisterCache,
};

impl Compile for AluOperations {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        use AluOperationsOpcode::*;
        let rd = self.rd() as u32;
        let rs = self.rs() as u32;
        let opcode: AluOperationsOpcode = self.opcode().into();

        emit_read_register::<I>(assembler, rd, 20, register_cache);
        emit_read_register::<I>(assembler, rs, 21, register_cache);

        if matches!(opcode, LSL | LSR | ASR | ROR) {
            dynasm!(assembler ; .arch aarch64 ; mov x0, x19);
            emit_call(assembler, guest::idle_cycle::<I> as *const ());
        }

        match opcode {
            AND | TST => dynasm!(assembler ; .arch aarch64 ; and w20, w20, w21),
            EOR => dynasm!(assembler ; .arch aarch64 ; eor w20, w20, w21),
            ORR => dynasm!(assembler ; .arch aarch64 ; orr w20, w20, w21),
            BIC => dynasm!(assembler ; .arch aarch64 ; bic w20, w20, w21),
            MVN => dynasm!(assembler ; .arch aarch64 ; mvn w20, w21),
            CMP => dynasm!(assembler ; .arch aarch64 ; subs w20, w20, w21),
            CMN => dynasm!(assembler ; .arch aarch64 ; adds w20, w20, w21),
            NEG => dynasm!(assembler ; .arch aarch64 ; negs w20, w21),
            ADC => {
                emit_load_flags::<I>(assembler);
                dynasm!(assembler ; .arch aarch64 ; adcs w20, w20, w21);
            }
            SBC => {
                emit_load_flags::<I>(assembler);
                dynasm!(assembler ; .arch aarch64 ; sbcs w20, w20, w21);
            }
            LSL => emit_register_shift::<I>(assembler, ShiftType::LSL, 20, 21, 20, true),
            LSR => emit_register_shift::<I>(assembler, ShiftType::LSR, 20, 21, 20, true),
            ASR => emit_register_shift::<I>(assembler, ShiftType::ASR, 20, 21, 20, true),
            ROR => emit_register_shift::<I>(assembler, ShiftType::ROR, 20, 21, 20, true),
            MUL => {
                dynasm!(assembler ; .arch aarch64 ; mov x0, x19 ; mov w1, w20);
                emit_call(assembler, guest::multiplier_array_cycles::<I> as *const ());
                dynasm!(assembler ; .arch aarch64 ; mul w20, w20, w21);
            }
        }

        match opcode {
            ADC | SBC | NEG | CMP | CMN => emit_store_flags_nzcv::<I>(assembler),
            LSL | LSR | ASR | ROR => {
                dynasm!(assembler ; .arch aarch64 ; tst w20, w20);
                emit_store_flags_nzc::<I>(assembler);
            }
            AND | EOR | TST | ORR | BIC | MVN | MUL => {
                dynasm!(assembler ; .arch aarch64 ; tst w20, w20);
                emit_store_flags_nz::<I>(assembler);
            }
        }

        if !matches!(opcode, TST | CMP | CMN) {
            emit_write_register::<I>(assembler, rd, 20, register_cache);
        }

        let access = match opcode {
            LSL | LSR | ASR | ROR | MUL => AccessPattern::Instruction | AccessPattern::NonSequential,
            _ => AccessPattern::Instruction | AccessPattern::Sequential,
        };
        emit_action(assembler, CpuAction::Advance(access));
    }

    fn ends_block(&self) -> bool {
        false
    }

    fn registers_read(&self) -> u16 {
        use AluOperationsOpcode::*;
        let opcode: AluOperationsOpcode = self.opcode().into();
        let mut registers = 1 << self.rs() as usize;
        if !matches!(opcode, NEG | MVN) {
            registers |= 1 << self.rd() as usize;
        }
        registers
    }

    fn registers_written(&self) -> u16 {
        use AluOperationsOpcode::*;
        let opcode: AluOperationsOpcode = self.opcode().into();
        match opcode {
            TST | CMP | CMN => 0,
            _ => 1 << self.rd() as usize,
        }
    }
}
