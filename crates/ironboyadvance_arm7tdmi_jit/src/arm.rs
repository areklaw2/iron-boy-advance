use crate::{
    CACHEABLE_REGISTERS, Compile, JitInterface,
    block::BlockInstruction,
    emit::{cpsr::emit_is_condition, emit_action},
    register_cache::RegisterCache,
};
use dynasmrt::{Assembler, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    Condition, CpuAction, CpuState,
    arm::{
        ArmInstruction, BlockDataTransfer, BranchAndBranchWithLink, BranchAndExchange, DataProcessing,
        HalfwordAndSignedDataTransfer, Multiply, MultiplyLong, PsrTransfer, SingleDataSwap, SingleDataTransfer,
        SoftwareInterrupt, Undefined,
    },
    memory::MemoryInterface,
};
use ironboyadvance_common::{
    bits::{BitOps, SignExtend},
    memory::AccessPattern,
};

mod block_data_transfer;
mod branch_and_branch_with_link;
mod branch_and_exchange;
mod data_processing;
mod halfword_and_signed_data_transfer;
mod multiply;
mod multiply_long;
mod psr_transfer;
mod single_data_swap;
mod single_data_transfer;
mod software_interrupt;
mod undefined;

fn inner_instruction(instruction: &ArmInstruction) -> &dyn Compile {
    match instruction {
        ArmInstruction::DataProcessing(i) => i,
        ArmInstruction::PsrTransfer(i) => i,
        ArmInstruction::Multiply(i) => i,
        ArmInstruction::MultiplyLong(i) => i,
        ArmInstruction::SingleDataSwap(i) => i,
        ArmInstruction::BranchAndExchange(i) => i,
        ArmInstruction::HalfwordAndSignedDataTransfer(i) => i,
        ArmInstruction::SingleDataTransfer(i) => i,
        ArmInstruction::Undefined(i) => i,
        ArmInstruction::BlockDataTransfer(i) => i,
        ArmInstruction::BranchAndBranchWithLink(i) => i,
        ArmInstruction::SoftwareInterrupt(i) => i,
        ArmInstruction::CoprocessorDataOperation(i) => i,
        ArmInstruction::CoprocessorDataTransfer(i) => i,
        ArmInstruction::CoprocessorRegisterTransfer(i) => i,
    }
}

impl Compile for ArmInstruction {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        let condition = self.cond();

        let condition_skipped = assembler.new_dynamic_label();
        if condition != Condition::AL {
            emit_is_condition(assembler, ((condition as u32) ^ 1).into(), condition_skipped);
        }

        match self {
            Self::DataProcessing(i) => i.compile::<I>(assembler, register_cache),
            Self::PsrTransfer(i) => i.compile::<I>(assembler, register_cache),
            Self::Multiply(i) => i.compile::<I>(assembler, register_cache),
            Self::MultiplyLong(i) => i.compile::<I>(assembler, register_cache),
            Self::SingleDataSwap(i) => i.compile::<I>(assembler, register_cache),
            Self::BranchAndExchange(i) => i.compile::<I>(assembler, register_cache),
            Self::HalfwordAndSignedDataTransfer(i) => i.compile::<I>(assembler, register_cache),
            Self::SingleDataTransfer(i) => i.compile::<I>(assembler, register_cache),
            Self::Undefined(i) => i.compile::<I>(assembler, register_cache),
            Self::BlockDataTransfer(i) => i.compile::<I>(assembler, register_cache),
            Self::BranchAndBranchWithLink(i) => i.compile::<I>(assembler, register_cache),
            Self::SoftwareInterrupt(i) => i.compile::<I>(assembler, register_cache),
            Self::CoprocessorDataOperation(i) => i.compile::<I>(assembler, register_cache),
            Self::CoprocessorDataTransfer(i) => i.compile::<I>(assembler, register_cache),
            Self::CoprocessorRegisterTransfer(i) => i.compile::<I>(assembler, register_cache),
        }

        if condition != Condition::AL {
            dynasm! { assembler
                ; .arch aarch64
                ; b >condition_done
                ; => condition_skipped
            }
            emit_action(
                assembler,
                CpuAction::Advance(AccessPattern::Instruction | AccessPattern::Sequential),
            );
            dynasm! { assembler
                ; .arch aarch64
                ; condition_done:
            }
        }
    }

    fn ends_block(&self) -> bool {
        inner_instruction(self).ends_block()
    }

    fn registers_read(&self) -> u16 {
        inner_instruction(self).registers_read() & CACHEABLE_REGISTERS
    }

    fn registers_written(&self) -> u16 {
        inner_instruction(self).registers_written() & CACHEABLE_REGISTERS
    }

    fn registers_accessed_by_helper(&self) -> u16 {
        inner_instruction(self).registers_accessed_by_helper()
    }

    fn always_runs(&self) -> bool {
        self.cond() == Condition::AL
    }
}

impl BlockInstruction for ArmInstruction {
    const CPU_STATE: CpuState = CpuState::Arm;
    const SIZE: u32 = 4;

    fn decode(encoding: u32) -> Self {
        decode_arm(encoding)
    }

    fn peek<I: JitInterface>(bus: &mut I, address: u32) -> Option<u32> {
        bus.peek_32(address)
    }

    fn branch_target(instructions: &[(u32, Self)], address: u32) -> Option<u32> {
        match instructions {
            [.., (_, Self::BranchAndBranchWithLink(branch))] => {
                let offset = (branch.offset().sign_extend(24) << 2) as u32;
                Some(address.wrapping_add(8).wrapping_add(offset))
            }
            _ => None,
        }
    }

    fn can_continue(&self) -> bool {
        let branches = matches!(self, Self::BranchAndBranchWithLink(_) | Self::BranchAndExchange(_));
        !self.ends_block() || (branches && !self.always_runs())
    }
}

pub fn decode_arm(encoding: u32) -> ArmInstruction {
    let pattern = encoding & 0x0FFFFFFF;
    let set_flags = pattern.bit(20);
    let opcode = pattern.bits(21..=24);
    let test_opcode = (0b1000..=0b1011).contains(&opcode);
    match pattern.bits(26..=27) {
        0b00 => {
            if pattern.bit(25) {
                match !set_flags && test_opcode {
                    true => ArmInstruction::PsrTransfer(PsrTransfer::new(encoding)),
                    false => ArmInstruction::DataProcessing(DataProcessing::new(encoding)),
                }
            } else if pattern & 0x0FF000F0 == 0x01200010 {
                ArmInstruction::BranchAndExchange(BranchAndExchange::new(encoding))
            } else if pattern & 0x010000F0 == 0x00000090 {
                match pattern.bit(23) {
                    true => ArmInstruction::MultiplyLong(MultiplyLong::new(encoding)),
                    false => ArmInstruction::Multiply(Multiply::new(encoding)),
                }
            } else if pattern & 0x010000F0 == 0x01000090 {
                ArmInstruction::SingleDataSwap(SingleDataSwap::new(encoding))
            } else if pattern & 0x000000F0 == 0x000000B0 || pattern & 0x000000D0 == 0x000000D0 {
                ArmInstruction::HalfwordAndSignedDataTransfer(HalfwordAndSignedDataTransfer::new(encoding))
            } else {
                match !set_flags && test_opcode {
                    true => ArmInstruction::PsrTransfer(PsrTransfer::new(encoding)),
                    false => ArmInstruction::DataProcessing(DataProcessing::new(encoding)),
                }
            }
        }
        0b01 => match pattern & 0x02000010 == 0x02000010 {
            true => ArmInstruction::Undefined(Undefined::new(encoding)),
            false => ArmInstruction::SingleDataTransfer(SingleDataTransfer::new(encoding)),
        },
        0b10 => match pattern.bit(25) {
            true => ArmInstruction::BranchAndBranchWithLink(BranchAndBranchWithLink::new(encoding)),
            false => ArmInstruction::BlockDataTransfer(BlockDataTransfer::new(encoding)),
        },
        0b11 => match pattern.bit(25) {
            true => match pattern.bit(24) {
                true => ArmInstruction::SoftwareInterrupt(SoftwareInterrupt::new(encoding)),
                false => match pattern.bit(4) {
                    true => ArmInstruction::CoprocessorRegisterTransfer(Undefined::new(encoding)),
                    false => ArmInstruction::CoprocessorDataOperation(Undefined::new(encoding)),
                },
            },
            false => ArmInstruction::CoprocessorDataTransfer(Undefined::new(encoding)),
        },
        _ => ArmInstruction::Undefined(Undefined::new(encoding)),
    }
}
