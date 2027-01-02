use crate::{
    CACHEABLE_REGISTERS, Compile, CompiledBlock, FRAME_ENDED_BIT, HALTED_BIT, INTERRUPT_PENDING_BIT, IRQ_DISABLE_BIT,
    JitInterface, MAX_BLOCK_INSTRUCTIONS, OVERWRITE_PENDING_BIT,
    emit::{
        CPSR_REGISTER,
        cpsr::{emit_is_condition, emit_load_cpsr, emit_store_cpsr},
        emit_action, emit_call, emit_epilogue, emit_immediate_32, emit_prologue, emit_store_all_dirty_registers,
    },
    guest,
    register_cache::RegisterCache,
};
use dynasmrt::{Assembler, DynasmApi, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    Condition, CpuAction, CpuState,
    arm::{
        ArmInstruction, BlockDataTransfer, BranchAndBranchWithLink, BranchAndExchange, DataProcessing,
        HalfwordAndSignedDataTransfer, Multiply, MultiplyLong, PsrTransfer, SingleDataSwap, SingleDataTransfer,
        SoftwareInterrupt, Undefined,
    },
    cpu::Arm7tdmiCpu,
    memory::MemoryInterface,
};
use ironboyadvance_common::{bits::BitOps, memory::AccessPattern};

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

#[allow(clippy::useless_conversion)]
pub(crate) fn compile_arm_block<I: MemoryInterface + JitInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    cpu: &mut Arm7tdmiCpu<I>,
    address: u32,
    first_encoding: u32,
) -> CompiledBlock {
    let start = assembler.offset();
    emit_prologue(assembler);
    emit_load_cpsr::<I>(assembler);

    let start_address = address;
    let mut address = address;
    let mut encoding = first_encoding;
    let mut instructions = vec![];

    loop {
        let instruction = decode_arm(encoding);
        instructions.push((encoding, instruction));

        if instruction.ends_block() || instructions.len() == MAX_BLOCK_INSTRUCTIONS {
            break;
        }

        let next_address = address.wrapping_add(4);
        if cpu.bus().unmirrored_address(next_address) != next_address {
            break;
        }

        let Some(next_encoding) = cpu.bus_mut().peek_32(next_address) else {
            break;
        };

        address = next_address;
        encoding = next_encoding;
    }

    let instruction_count = instructions.len();
    let trailing_encodings = [4, 8].map(|offset| cpu.bus_mut().peek_32(address.wrapping_add(offset)).unwrap_or(0));
    let encodings: Vec<u32> = instructions
        .iter()
        .map(|(encoding, _)| *encoding)
        .chain(trailing_encodings)
        .collect();

    let mut register_cache = RegisterCache::default();
    for (i, (encoding, instruction)) in instructions.iter().enumerate() {
        if cpu.tracer().is_some() {
            emit_store_cpsr::<I>(assembler);
            emit_store_all_dirty_registers::<I>(assembler, &register_cache);
            dynasm! { assembler
                ; .arch aarch64
                ; mov x0, x19
            }
            emit_immediate_32(assembler, 1, *encoding);
            emit_call(assembler, guest::record_trace_line::<I> as *const ());
        }

        instruction.update_register_cache::<I>(assembler, &mut register_cache, &instructions[i + 1..]);
        instruction.compile::<I>(assembler, &register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; mov w20, w0
        }

        if i + 1 == instruction_count {
            break;
        }

        let exit_flags_offset = (Arm7tdmiCpu::<I>::bus_offset() + I::block_exit_flags_offset()) as u32;
        dynasm! { assembler
            ; .arch aarch64
            ; ldrb w0, [x19, #exit_flags_offset]
            ; tst w0, #1 << OVERWRITE_PENDING_BIT | 1 << HALTED_BIT | 1 << FRAME_ENDED_BIT
            ; b.ne >store_and_exit
            ; tbz w0, #INTERRUPT_PENDING_BIT, >continue_block
            ; tbnz W(CPSR_REGISTER), #IRQ_DISABLE_BIT, >continue_block
            ; store_and_exit:
        }
        emit_store_all_dirty_registers::<I>(assembler, &register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; b >block_exit
            ; continue_block:
            ; mov x0, x19
            ; mov w3, w20
        }
        let fetch_index = i + 3;
        let fetch_address = start_address.wrapping_add(fetch_index as u32 * 4);
        emit_immediate_32(assembler, 1, fetch_address);
        emit_immediate_32(assembler, 2, encodings[fetch_index]);
        emit_immediate_32(assembler, 4, CpuState::Arm as u32);
        emit_call(assembler, guest::record_instruction_fetch::<I> as *const ());
    }

    let block_length = ((instruction_count + 2) * 4) as u32;
    cpu.bus_mut().watch_memory_range(start_address, block_length);

    emit_store_all_dirty_registers::<I>(assembler, &register_cache);
    dynasm! { assembler
        ; .arch aarch64
        ; block_exit:
        ; mov w0, w20
    }
    emit_store_cpsr::<I>(assembler);
    emit_epilogue(assembler);

    assembler.commit().expect("failed to commit compiled code");

    CompiledBlock {
        offset: start,
        end_address: start_address.wrapping_add(block_length),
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
