use dynasmrt::{Assembler, AssemblyOffset, DynasmApi, Executor, aarch64::Aarch64Relocation};
use ironboyadvance_arm7tdmi::{CpuAction, CpuState, ExecutionStrategy, cpu::Arm7tdmiCpu, memory::MemoryInterface};
use rustc_hash::FxHashMap;
use thiserror::Error;

use crate::{
    arm::compile_arm_block,
    emit::{emit_load_register, emit_store_dirty_register},
    thumb::compile_thumb_block,
};
pub use crate::{arm::decode_arm, register_cache::RegisterCache, thumb::decode_thumb};

mod arm;
mod emit;
mod guest;
mod register_cache;
mod testing;
mod thumb;

#[derive(Error, Debug)]
pub enum JitError {
    #[error("failed to allocate JIT executable memory: {0}")]
    Alloc(#[from] std::io::Error),
}

const PIPELINE_FLUSH: u32 = 0xFFFF_FFFF;
const MAX_BLOCK_INSTRUCTIONS: usize = 32;
const MAX_CODE_BUFFER_SIZE: usize = 16 * 1024 * 1024;
const CACHEABLE_REGISTERS: u16 = 0x7FFF;
const BANKED_REGISTERS: u16 = 0x7F00;

pub const OVERWRITE_PENDING_BIT: u32 = 0;
pub const HALTED_BIT: u32 = 1;
pub const FRAME_ENDED_BIT: u32 = 2;
pub const INTERRUPT_PENDING_BIT: u32 = 3;

const IRQ_DISABLE_BIT: u32 = 7;

#[derive(Debug, Clone, Copy)]
pub(crate) struct CompiledBlock {
    offset: AssemblyOffset,
    end_address: u32,
}

fn registers_iter(mask: u16) -> impl Iterator<Item = u32> {
    (0..15).filter(move |register| mask & (1 << *register) != 0)
}

pub trait Compile {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>, register_cache: &RegisterCache)
    where
        Self: Sized;

    fn ends_block(&self) -> bool;

    fn registers_read(&self) -> u16;

    fn registers_written(&self) -> u16;

    fn registers_accessed_by_helper(&self) -> u16 {
        0
    }

    fn always_runs(&self) -> bool {
        true
    }

    fn update_register_cache<I: MemoryInterface>(
        &self,
        assembler: &mut Assembler<Aarch64Relocation>,
        register_cache: &mut RegisterCache,
        remaining_instructions: &[(u32, Self)],
    ) where
        Self: Sized,
    {
        let helper_registers = self.registers_accessed_by_helper();
        for guest_register in registers_iter(helper_registers) {
            emit_store_dirty_register::<I>(assembler, guest_register, register_cache);
            register_cache.remove(guest_register);
        }

        let registers_to_cache = (self.registers_read() | self.registers_written()) & !helper_registers;
        for guest_register in registers_iter(registers_to_cache) {
            if register_cache.host_register(guest_register).is_some() {
                continue;
            }

            if register_cache.is_full() {
                let register_to_evict = registers_iter(!registers_to_cache)
                    .filter(|register| register_cache.host_register(*register).is_some())
                    .min_by_key(|register| {
                        remaining_instructions
                            .iter()
                            .filter(|(_, instruction)| {
                                (instruction.registers_read() | instruction.registers_written()) & (1 << *register) != 0
                            })
                            .count()
                    });

                if let Some(register) = register_to_evict {
                    emit_store_dirty_register::<I>(assembler, register, register_cache);
                    register_cache.remove(register);
                }
            }

            let Some(host_register) = register_cache.add(guest_register) else {
                continue;
            };
            if self.registers_read() & (1 << guest_register) != 0 || !self.always_runs() {
                emit_load_register::<I>(assembler, guest_register, host_register);
            }
        }

        let dirty_registers = self.registers_written() & !helper_registers;
        for guest_register in registers_iter(dirty_registers) {
            register_cache.mark_dirty(guest_register);
        }
    }
}

pub trait JitInterface {
    fn peek_16(&mut self, address: u32) -> Option<u32>;

    fn peek_32(&mut self, address: u32) -> Option<u32>;

    fn watch_memory_range(&mut self, address: u32, length: u32);

    fn take_overwritten_addresses(&mut self) -> Vec<u32>;

    fn block_exit_flags_offset() -> usize;

    fn unmirrored_address(&self, address: u32) -> u32;

    fn record_instruction_fetch(&mut self, address: u32, encoding: u32, access_pattern: u8, cpu_state: CpuState);
}

pub struct JitCompiler {
    assembler: Assembler<Aarch64Relocation>,
    executor: Executor,
    blocks: FxHashMap<(u32, CpuState), CompiledBlock>,
    buffer_start: Option<*const u8>,
    compiled_with_tracing: bool,
}

impl JitCompiler {
    pub fn new() -> Result<Self, JitError> {
        let assembler = Assembler::<Aarch64Relocation>::new()?;
        let executor = assembler.reader();
        Ok(Self {
            assembler,
            executor,
            blocks: FxHashMap::default(),
            buffer_start: None,
            compiled_with_tracing: false,
        })
    }

    fn run<I: MemoryInterface + JitInterface>(&mut self, cpu: &mut Arm7tdmiCpu<I>, block: CompiledBlock) -> CpuAction {
        let start = self.buffer_start.expect("block run before any code was compiled");
        let run_block: extern "C" fn(*mut Arm7tdmiCpu<I>) -> u32 = unsafe { std::mem::transmute(start.add(block.offset.0)) };
        let action = run_block(cpu as *mut _);

        match action {
            PIPELINE_FLUSH => CpuAction::PipelineFlush,
            access => CpuAction::Advance(access as u8),
        }
    }

    fn invalidate_overwritten_blocks<I: MemoryInterface + JitInterface>(&mut self, cpu: &mut Arm7tdmiCpu<I>) {
        for address in cpu.bus_mut().take_overwritten_addresses() {
            for index in 0..MAX_BLOCK_INSTRUCTIONS as u32 + 2 {
                let start_address = (address & !3).wrapping_sub(index * 4);
                let key = (start_address, CpuState::Arm);
                if let Some(block) = self.blocks.get(&key)
                    && address < block.end_address
                {
                    self.blocks.remove(&key);
                }
            }

            for index in 0..MAX_BLOCK_INSTRUCTIONS as u32 + 2 {
                let start_address = (address & !1).wrapping_sub(index * 2);
                let key = (start_address, CpuState::Thumb);
                if let Some(block) = self.blocks.get(&key)
                    && address < block.end_address
                {
                    self.blocks.remove(&key);
                }
            }
        }
    }

    pub fn flush_cache(&mut self) {
        self.blocks.clear();
    }

    fn reset(&mut self) {
        self.assembler = Assembler::<Aarch64Relocation>::new().expect("failed to allocate JIT executable memory");
        self.executor = self.assembler.reader();
        self.buffer_start = None;
    }
}

impl Default for JitCompiler {
    fn default() -> Self {
        Self::new().expect("failed to allocate JIT executable memory")
    }
}

impl<I: MemoryInterface + JitInterface> ExecutionStrategy<I> for JitCompiler {
    fn cycle(&mut self, cpu: &mut Arm7tdmiCpu<I>) {
        self.invalidate_overwritten_blocks(cpu);

        if self.assembler.offset().0 >= MAX_CODE_BUFFER_SIZE {
            self.flush_cache();
            self.reset();
        }

        let tracing = cpu.tracer().is_some();
        if tracing != self.compiled_with_tracing {
            self.flush_cache();
            self.compiled_with_tracing = tracing;
        }

        let pc = cpu.pc() & !0x1;
        let cpu_state = cpu.cpsr().state();

        match cpu_state {
            CpuState::Arm => {
                let pipeline = *cpu.pipeline();
                let encoding = pipeline[0];
                let next_access_pattern = *cpu.next_access_pattern();
                let next = cpu.fetch_arm_instruction(pc, next_access_pattern);
                cpu.set_pipeline([pipeline[1], next]);

                let start_address = cpu.bus().unmirrored_address(pc.wrapping_sub(8));
                let block = *self.blocks.entry((start_address, cpu_state)).or_insert_with(|| {
                    let block = compile_arm_block::<I>(&mut self.assembler, cpu, start_address, encoding);
                    self.buffer_start = Some(self.executor.lock().ptr(AssemblyOffset(0)));
                    block
                });

                match self.run(cpu, block) {
                    CpuAction::Advance(access_pattern) => {
                        cpu.advance_pc_arm();
                        cpu.set_next_access_pattern(access_pattern);
                    }
                    CpuAction::PipelineFlush => {}
                };
            }
            CpuState::Thumb => {
                let pipeline = *cpu.pipeline();
                let encoding = pipeline[0];
                let next_access_pattern = *cpu.next_access_pattern();
                let next = cpu.fetch_thumb_instruction(pc, next_access_pattern);
                cpu.set_pipeline([pipeline[1], next]);

                let start_address = cpu.bus().unmirrored_address(pc.wrapping_sub(4));
                let block = *self.blocks.entry((start_address, cpu_state)).or_insert_with(|| {
                    let block = compile_thumb_block(&mut self.assembler, cpu, start_address, encoding);
                    self.buffer_start = Some(self.executor.lock().ptr(AssemblyOffset(0)));
                    block
                });

                match self.run(cpu, block) {
                    CpuAction::Advance(access_pattern) => {
                        cpu.advance_pc_thumb();
                        cpu.set_next_access_pattern(access_pattern);
                    }
                    CpuAction::PipelineFlush => {}
                };
            }
        }
    }
}
