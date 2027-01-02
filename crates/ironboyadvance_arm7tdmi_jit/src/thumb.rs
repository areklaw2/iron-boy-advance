use crate::{CACHEABLE_REGISTERS, Compile, JitInterface, block::BlockInstruction, register_cache::RegisterCache};
use dynasmrt::{Assembler, aarch64::Aarch64Relocation};
use ironboyadvance_arm7tdmi::{
    CpuState,
    memory::MemoryInterface,
    thumb::{
        AddOffsetToSp, AddSubtract, AluOperations, ConditionalBranch, HiRegisterOperationsBranchExchange, LoadAddress,
        LoadStoreHalfword, LoadStoreImmediateOffset, LoadStoreRegisterOffset, LoadStoreSignExtendedByteHalfword,
        LongBranchWithLink, MoveCompareAddSubtractImmediate, MoveShiftedRegister, MultipleLoadStore, PcRelativeLoad,
        PushPopRegisters, SoftwareInterrupt, SpRelativeLoadStore, ThumbInstruction, UnconditionalBranch, Undefined,
    },
};
use ironboyadvance_common::bits::SignExtend;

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

impl BlockInstruction for ThumbInstruction {
    const CPU_STATE: CpuState = CpuState::Thumb;
    const SIZE: u32 = 2;

    fn decode(encoding: u32) -> Self {
        decode_thumb(encoding as u16)
    }

    fn peek<I: JitInterface>(bus: &mut I, address: u32) -> Option<u32> {
        bus.peek_16(address)
    }

    fn branch_target(instructions: &[(u32, Self)], address: u32) -> Option<u32> {
        let offset = match instructions {
            [.., (_, Self::UnconditionalBranch(branch))] => (branch.offset().sign_extend(11) << 1) as u32,
            [.., (_, Self::ConditionalBranch(branch))] => (branch.offset().sign_extend(8) << 1) as u32,
            [
                ..,
                (_, Self::LongBranchWithLink(first)),
                (_, Self::LongBranchWithLink(second)),
            ] if !first.high() && second.high() => {
                let high = (first.offset().sign_extend(11) << 12) as u32;
                let low = (second.offset() as u32) << 1;
                high.wrapping_add(low).wrapping_sub(2)
            }
            _ => return None,
        };
        Some(address.wrapping_add(4).wrapping_add(offset))
    }

    fn can_continue(&self) -> bool {
        !self.ends_block() || matches!(self, Self::ConditionalBranch(_))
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
