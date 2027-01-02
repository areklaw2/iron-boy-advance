use crate::{
    CACHEABLE_REGISTERS, Compile, CompiledBlock, FRAME_ENDED_BIT, HALTED_BIT, INTERRUPT_PENDING_BIT, IRQ_DISABLE_BIT,
    JitInterface, MAX_BLOCK_INSTRUCTIONS, OVERWRITE_PENDING_BIT,
    emit::{
        CPSR_REGISTER,
        cpsr::{emit_load_cpsr, emit_store_cpsr},
        emit_call, emit_epilogue, emit_immediate_32, emit_prologue, emit_store_all_dirty_registers,
    },
    guest,
    register_cache::RegisterCache,
};
use dynasmrt::{Assembler, DynasmApi, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{
    CpuState,
    cpu::Arm7tdmiCpu,
    memory::MemoryInterface,
    thumb::{
        AddOffsetToSp, AddSubtract, AluOperations, ConditionalBranch, HiRegisterOperationsBranchExchange, LoadAddress,
        LoadStoreHalfword, LoadStoreImmediateOffset, LoadStoreRegisterOffset, LoadStoreSignExtendedByteHalfword,
        LongBranchWithLink, MoveCompareAddSubtractImmediate, MoveShiftedRegister, MultipleLoadStore, PcRelativeLoad,
        PushPopRegisters, SoftwareInterrupt, SpRelativeLoadStore, ThumbInstruction, UnconditionalBranch, Undefined,
    },
};

mod add_offset_to_sp;
mod add_subtract;
mod alu_operations;
mod conditional_branch;
mod hi_register_operations_branch_exchange;
mod load_address;
mod load_store_halfword;
mod load_store_immediate_offset;
mod load_store_register_offset;
mod load_store_sign_extended_byte_halfword;
mod long_branch_with_link;
mod move_compare_add_subtract_immediate;
mod move_shifted_register;
mod multiple_load_store;
mod pc_relative_load;
mod push_pop_registers;
mod software_interrupt;
mod sp_relative_load_store;
mod unconditional_branch;
mod undefined;

fn inner_instruction(instruction: &ThumbInstruction) -> &dyn Compile {
    match instruction {
        ThumbInstruction::MoveShiftedRegister(i) => i,
        ThumbInstruction::AddSubtract(i) => i,
        ThumbInstruction::MoveCompareAddSubtractImmediate(i) => i,
        ThumbInstruction::AluOperations(i) => i,
        ThumbInstruction::HiRegisterOperationsBranchExchange(i) => i,
        ThumbInstruction::PcRelativeLoad(i) => i,
        ThumbInstruction::LoadStoreRegisterOffset(i) => i,
        ThumbInstruction::LoadStoreSignExtendedByteHalfword(i) => i,
        ThumbInstruction::LoadStoreImmediateOffset(i) => i,
        ThumbInstruction::LoadStoreHalfword(i) => i,
        ThumbInstruction::SpRelativeLoadStore(i) => i,
        ThumbInstruction::LoadAddress(i) => i,
        ThumbInstruction::AddOffsetToSp(i) => i,
        ThumbInstruction::PushPopRegisters(i) => i,
        ThumbInstruction::MultipleLoadStore(i) => i,
        ThumbInstruction::ConditionalBranch(i) => i,
        ThumbInstruction::SoftwareInterrupt(i) => i,
        ThumbInstruction::UnconditionalBranch(i) => i,
        ThumbInstruction::LongBranchWithLink(i) => i,
        ThumbInstruction::Undefined(i) => i,
    }
}

impl Compile for ThumbInstruction {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache) {
        match self {
            Self::MoveShiftedRegister(i) => i.compile::<I>(assembler, register_cache),
            Self::AddSubtract(i) => i.compile::<I>(assembler, register_cache),
            Self::MoveCompareAddSubtractImmediate(i) => i.compile::<I>(assembler, register_cache),
            Self::AluOperations(i) => i.compile::<I>(assembler, register_cache),
            Self::HiRegisterOperationsBranchExchange(i) => i.compile::<I>(assembler, register_cache),
            Self::PcRelativeLoad(i) => i.compile::<I>(assembler, register_cache),
            Self::LoadStoreRegisterOffset(i) => i.compile::<I>(assembler, register_cache),
            Self::LoadStoreSignExtendedByteHalfword(i) => i.compile::<I>(assembler, register_cache),
            Self::LoadStoreImmediateOffset(i) => i.compile::<I>(assembler, register_cache),
            Self::LoadStoreHalfword(i) => i.compile::<I>(assembler, register_cache),
            Self::SpRelativeLoadStore(i) => i.compile::<I>(assembler, register_cache),
            Self::LoadAddress(i) => i.compile::<I>(assembler, register_cache),
            Self::AddOffsetToSp(i) => i.compile::<I>(assembler, register_cache),
            Self::PushPopRegisters(i) => i.compile::<I>(assembler, register_cache),
            Self::MultipleLoadStore(i) => i.compile::<I>(assembler, register_cache),
            Self::ConditionalBranch(i) => i.compile::<I>(assembler, register_cache),
            Self::SoftwareInterrupt(i) => i.compile::<I>(assembler, register_cache),
            Self::UnconditionalBranch(i) => i.compile::<I>(assembler, register_cache),
            Self::LongBranchWithLink(i) => i.compile::<I>(assembler, register_cache),
            Self::Undefined(i) => i.compile::<I>(assembler, register_cache),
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
}

#[allow(clippy::useless_conversion)]
pub(crate) fn compile_thumb_block<I: MemoryInterface + JitInterface>(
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
        let instruction = decode_thumb(encoding as u16);
        instructions.push((encoding, instruction));

        if instruction.ends_block() || instructions.len() == MAX_BLOCK_INSTRUCTIONS {
            break;
        }

        let next_address = address.wrapping_add(2);
        if cpu.bus().unmirrored_address(next_address) != next_address {
            break;
        }

        let Some(next_encoding) = cpu.bus_mut().peek_16(next_address) else {
            break;
        };

        address = next_address;
        encoding = next_encoding;
    }

    let instruction_count = instructions.len();
    let trailing_encodings = [2, 4].map(|offset| cpu.bus_mut().peek_16(address.wrapping_add(offset)).unwrap_or(0));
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
        let fetch_address = start_address.wrapping_add(fetch_index as u32 * 2);
        emit_immediate_32(assembler, 1, fetch_address);
        emit_immediate_32(assembler, 2, encodings[fetch_index]);
        emit_immediate_32(assembler, 4, CpuState::Thumb as u32);
        emit_call(assembler, guest::record_instruction_fetch::<I> as *const ());
    }

    let block_length = ((instruction_count + 2) * 2) as u32;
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

pub fn decode_thumb(encoding: u16) -> ThumbInstruction {
    if encoding & 0xF800 < 0x1800 {
        ThumbInstruction::MoveShiftedRegister(MoveShiftedRegister::new(encoding))
    } else if encoding & 0xF800 == 0x1800 {
        ThumbInstruction::AddSubtract(AddSubtract::new(encoding))
    } else if encoding & 0xE000 == 0x2000 {
        ThumbInstruction::MoveCompareAddSubtractImmediate(MoveCompareAddSubtractImmediate::new(encoding))
    } else if encoding & 0xFC00 == 0x4000 {
        ThumbInstruction::AluOperations(AluOperations::new(encoding))
    } else if encoding & 0xFC00 == 0x4400 {
        ThumbInstruction::HiRegisterOperationsBranchExchange(HiRegisterOperationsBranchExchange::new(encoding))
    } else if encoding & 0xF800 == 0x4800 {
        ThumbInstruction::PcRelativeLoad(PcRelativeLoad::new(encoding))
    } else if encoding & 0xF200 == 0x5000 {
        ThumbInstruction::LoadStoreRegisterOffset(LoadStoreRegisterOffset::new(encoding))
    } else if encoding & 0xF200 == 0x5200 {
        ThumbInstruction::LoadStoreSignExtendedByteHalfword(LoadStoreSignExtendedByteHalfword::new(encoding))
    } else if encoding & 0xE000 == 0x6000 {
        ThumbInstruction::LoadStoreImmediateOffset(LoadStoreImmediateOffset::new(encoding))
    } else if encoding & 0xF000 == 0x8000 {
        ThumbInstruction::LoadStoreHalfword(LoadStoreHalfword::new(encoding))
    } else if encoding & 0xF000 == 0x9000 {
        ThumbInstruction::SpRelativeLoadStore(SpRelativeLoadStore::new(encoding))
    } else if encoding & 0xF000 == 0xA000 {
        ThumbInstruction::LoadAddress(LoadAddress::new(encoding))
    } else if encoding & 0xFF00 == 0xB000 {
        ThumbInstruction::AddOffsetToSp(AddOffsetToSp::new(encoding))
    } else if encoding & 0xF600 == 0xB400 {
        ThumbInstruction::PushPopRegisters(PushPopRegisters::new(encoding))
    } else if encoding & 0xF000 == 0xC000 {
        ThumbInstruction::MultipleLoadStore(MultipleLoadStore::new(encoding))
    } else if encoding & 0xFF00 < 0xDF00 {
        ThumbInstruction::ConditionalBranch(ConditionalBranch::new(encoding))
    } else if encoding & 0xFF00 == 0xDF00 {
        ThumbInstruction::SoftwareInterrupt(SoftwareInterrupt::new(encoding))
    } else if encoding & 0xF800 == 0xE000 {
        ThumbInstruction::UnconditionalBranch(UnconditionalBranch::new(encoding))
    } else if encoding & 0xF000 == 0xF000 {
        ThumbInstruction::LongBranchWithLink(LongBranchWithLink::new(encoding))
    } else {
        ThumbInstruction::Undefined(Undefined::new(encoding))
    }
}
