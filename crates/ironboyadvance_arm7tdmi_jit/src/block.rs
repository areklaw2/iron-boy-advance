use dynasmrt::{Assembler, AssemblyOffset, DynasmApi, DynasmLabelApi, aarch64::Aarch64Relocation, dynasm};
use ironboyadvance_arm7tdmi::{CpuState, cpu::Arm7tdmiCpu, memory::MemoryInterface};

use crate::{
    Compile, JitInterface, MAX_BLOCK_INSTRUCTIONS,
    emit::{
        cpsr::{emit_load_cpsr, emit_store_cpsr},
        emit_call, emit_epilogue, emit_exit_check, emit_immediate_32, emit_instruction_fetch, emit_link_entry,
        emit_prologue, emit_store_all_dirty_registers,
    },
    guest,
    register_cache::RegisterCache,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct LinkExit {
    pub(crate) target_address: u32,
    pub(crate) jump_offset: AssemblyOffset,
    pub(crate) block_exit: AssemblyOffset,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CompiledBlock {
    pub(crate) offset: AssemblyOffset,
    pub(crate) link_entry: AssemblyOffset,
    pub(crate) link_exits: [Option<LinkExit>; 2],
    pub(crate) end_address: u32,
}

pub(crate) trait BlockInstruction: Compile + Copy {
    const CPU_STATE: CpuState;
    const SIZE: u32;

    fn decode(encoding: u32) -> Self;

    fn peek<I: JitInterface>(bus: &mut I, address: u32) -> Option<u32>;

    fn branch_target(instructions: &[(u32, Self)], address: u32) -> Option<u32>;

    fn can_continue(&self) -> bool;
}

#[allow(clippy::useless_conversion)]
pub(crate) fn compile_block<I: MemoryInterface + JitInterface, B: BlockInstruction>(
    assembler: &mut Assembler<Aarch64Relocation>,
    cpu: &mut Arm7tdmiCpu<I>,
    start_address: u32,
    first_encoding: u32,
) -> CompiledBlock {
    let start = assembler.offset();
    emit_prologue(assembler);
    emit_load_cpsr::<I>(assembler);

    let mut address = start_address;
    let mut encoding = first_encoding;
    let mut instructions = vec![];

    loop {
        let instruction = B::decode(encoding);
        instructions.push((encoding, instruction));

        if instruction.ends_block() || instructions.len() == MAX_BLOCK_INSTRUCTIONS {
            break;
        }

        let next_address = address.wrapping_add(B::SIZE);
        if cpu.bus().unmirrored_address(next_address) != next_address {
            break;
        }

        let Some(next_encoding) = B::peek(cpu.bus_mut(), next_address) else {
            break;
        };

        address = next_address;
        encoding = next_encoding;
    }

    let instruction_count = instructions.len();
    let trailing_encodings =
        [B::SIZE, 2 * B::SIZE].map(|offset| B::peek(cpu.bus_mut(), address.wrapping_add(offset)).unwrap_or(0));
    let encodings: Vec<u32> = instructions
        .iter()
        .map(|(encoding, _)| *encoding)
        .chain(trailing_encodings)
        .collect();

    let link_entry = emit_link_entry::<I>(assembler, start_address.wrapping_add(2 * B::SIZE), encodings[2], B::CPU_STATE);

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

        emit_exit_check::<I>(assembler);
        emit_store_all_dirty_registers::<I>(assembler, &register_cache);
        dynasm! { assembler
            ; .arch aarch64
            ; b >block_exit
            ; stay:
            ; mov w3, w20
        }
        let fetch = guest::advance_and_record_instruction_fetch::<I> as *const ();
        let fetch_index = i + 3;
        let fetch_address = start_address.wrapping_add(fetch_index as u32 * B::SIZE);
        emit_instruction_fetch(assembler, fetch, fetch_address, encodings[fetch_index], B::CPU_STATE);
    }

    let block_length = (instruction_count as u32 + 2) * B::SIZE;
    cpu.bus_mut().watch_memory_range(start_address, block_length);

    emit_store_all_dirty_registers::<I>(assembler, &register_cache);

    let branch_target = B::branch_target(&instructions, address).map(|target| cpu.bus().unmirrored_address(target));
    let next_address = instructions
        .last()
        .filter(|(_, instruction)| instruction.can_continue())
        .map(|_| address.wrapping_add(B::SIZE))
        .filter(|next_address| cpu.bus().unmirrored_address(*next_address) == *next_address);
    let targets =
        [branch_target, next_address].map(|target| target.filter(|target| B::peek(cpu.bus_mut(), *target).is_some()));

    let mut link_exits = [None; 2];
    if targets.iter().any(Option::is_some) {
        emit_exit_check::<I>(assembler);
        dynasm! { assembler
            ; .arch aarch64
            ; b >block_exit
            ; stay:
            ; cmn w20, #1
            ; b.ne >not_taken
        }
        let branch_jump = assembler.offset();
        dynasm! { assembler
            ; .arch aarch64
            ; b >block_exit
            ; not_taken:
        }
        let next_jump = assembler.offset();
        dynasm! { assembler
            ; .arch aarch64
            ; b >block_exit
        }
        let block_exit = assembler.offset();

        for (i, jump_offset) in [branch_jump, next_jump].into_iter().enumerate() {
            link_exits[i] = targets[i].map(|target_address| LinkExit {
                target_address,
                jump_offset,
                block_exit,
            });
        }
    }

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
        link_entry,
        link_exits,
        end_address: start_address.wrapping_add(block_length),
    }
}
