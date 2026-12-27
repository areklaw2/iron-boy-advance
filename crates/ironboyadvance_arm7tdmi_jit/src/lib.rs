use dynasmrt::{
    Assembler, AssemblyOffset, DynamicLabel, DynasmApi, DynasmLabelApi, Executor, aarch64::Aarch64Relocation, dynasm,
};
use ironboyadvance_arm7tdmi::{
    Condition, CpuAction, CpuState, ExecutionStrategy, barrel_shifter::ShiftType, cpu::Arm7tdmiCpu, memory::MemoryInterface,
};
use rustc_hash::FxHashMap;
use thiserror::Error;

use crate::{arm::compile_arm_block, thumb::compile_thumb_block};
pub use crate::{arm::decode_arm, thumb::decode_thumb};

mod arm;
mod guest;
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
pub const INTERRUPT_PENDING_BIT: u32 = 2;
const IRQ_DISABLE_BIT: u32 = 7;
const NZCV: u32 = 0x5A10;

#[derive(Debug, Clone, Copy)]
pub(crate) struct CompiledBlock {
    offset: AssemblyOffset,
    end_address: u32,
}

pub trait Compile {
    fn compile<I: MemoryInterface>(&self, assembler: &mut Assembler<Aarch64Relocation>)
    where
        Self: Sized;

    fn ends_block(&self) -> bool;
    fn registers_read(&self) -> u16;
    fn registers_written(&self) -> u16;
    fn registers_uncached(&self) -> u16 {
        0
    }
}

pub trait JitInterface {
    fn peek_16(&mut self, address: u32) -> Option<u32>;

    fn peek_32(&mut self, address: u32) -> Option<u32>;

    fn watch_memory_range(&mut self, address: u32, length: u32);

    fn take_overwritten_addresses(&mut self) -> Vec<u32>;

    fn block_exit_flags_offset() -> usize;

    fn unmirrored_address(&self, address: u32) -> u32;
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
            for index in 0..MAX_BLOCK_INSTRUCTIONS as u32 {
                let start_address = (address & !3).wrapping_sub(index * 4);
                let key = (start_address, CpuState::Arm);
                if let Some(block) = self.blocks.get(&key)
                    && address < block.end_address
                {
                    self.blocks.remove(&key);
                }
            }

            for index in 0..MAX_BLOCK_INSTRUCTIONS as u32 {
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

fn emit_prologue(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; stp x24, x23, [sp, #-64]!
        ; stp x22, x21, [sp, #16]
        ; stp x20, x19, [sp, #32]
        ; str x30, [sp, #48]
        ; mov x19, x0
    }
}

fn emit_epilogue(assembler: &mut Assembler<Aarch64Relocation>) {
    dynasm! { assembler
        ; .arch aarch64
        ; ldr x30, [sp, #48]
        ; ldp x20, x19, [sp, #32]
        ; ldp x22, x21, [sp, #16]
        ; ldp x24, x23, [sp], #64
        ; ret
    }
}

fn emit_call(assembler: &mut Assembler<Aarch64Relocation>, target: *const ()) {
    let address = target as usize;

    let byte_0 = (address & 0xFFFF) as u32;
    let byte_1 = ((address >> 16) & 0xFFFF) as u32;
    let byte_2 = ((address >> 32) & 0xFFFF) as u32;
    let byte_3 = ((address >> 48) & 0xFFFF) as u32;
    // move address into x9 and then jump
    dynasm! { assembler
        ; .arch aarch64
        ; movz x9, #byte_0
        ; movk x9, #byte_1, lsl #16
        ; movk x9, #byte_2, lsl #32
        ; movk x9, #byte_3, lsl #48
        ; blr x9 // jump to the address
    }
}

fn emit_action(assembler: &mut Assembler<Aarch64Relocation>, action: CpuAction) {
    match action {
        CpuAction::PipelineFlush => dynasm! { assembler
            ; .arch aarch64
            ; movn w0, #0
        },
        CpuAction::Advance(access) => dynasm! { assembler
            ; .arch aarch64
            ; mov w0, #access as u32
        },
    }
}

#[allow(clippy::useless_conversion)]
fn emit_immediate_32(assembler: &mut Assembler<Aarch64Relocation>, register: u8, value: u32) {
    let low = value & 0xFFFF;
    let high = (value >> 16) & 0xFFFF;
    dynasm! { assembler
        ; .arch aarch64
        ; movz W(register), #low
        ; movk W(register), #high, lsl #16
    }
}

#[allow(clippy::useless_conversion)]
fn emit_register<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>, guest_register: u32, destination: u8) {
    let offset = Arm7tdmiCpu::<I>::general_register_offset(guest_register as usize) as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr W(destination), [x19, #offset]
    }
}

#[allow(clippy::useless_conversion)]
fn emit_set_register<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>, guest_register: u32, source: u8) {
    let offset = Arm7tdmiCpu::<I>::general_register_offset(guest_register as usize) as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; str W(source), [x19, #offset]
    }
}

#[allow(clippy::useless_conversion)]
fn emit_cpsr_carry<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>, destination: u8) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr W(destination), [x19, #cpsr_offset]
        ; ubfx W(destination), W(destination), #29, #1
    }
}

fn emit_load_flags<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr w1, [x19, #cpsr_offset]
        ; and w1, w1, #0xF000_0000
        ; msr #NZCV, x1
    }
}

fn emit_store_flags_nzcv<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #24
        ; strb w1, [x19, #cpsr_offset + 3]
    }
}

fn emit_store_flags_nzc<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #24
        ; ldrb w2, [x19, #cpsr_offset + 3]
        ; and w2, w2, #0x10
        ; orr w1, w1, w2
        ; orr w1, w1, w8, lsl #5
        ; strb w1, [x19, #cpsr_offset + 3]
    }
}

fn emit_store_flags_nz<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; mrs x1, #NZCV
        ; lsr w1, w1, #24
        ; ldrb w2, [x19, #cpsr_offset + 3]
        ; and w2, w2, #0x30
        ; orr w1, w1, w2
        ; strb w1, [x19, #cpsr_offset + 3]
    }
}

#[allow(clippy::useless_conversion)]
fn emit_set_state<I: MemoryInterface>(assembler: &mut Assembler<Aarch64Relocation>, target: u8) {
    let cpsr_offset = Arm7tdmiCpu::<I>::cpsr_offset() as u32;
    dynasm! { assembler
        ; .arch aarch64
        ; ldr w1, [x19, #cpsr_offset]
        ; bfi w1, W(target), #5, #1
        ; str w1, [x19, #cpsr_offset]
    }
}

#[allow(clippy::useless_conversion)]
fn emit_immediate_shift<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    shift_type: ShiftType,
    value: u8,
    amount: u32,
    destination: u8,
    needs_carry: bool,
) {
    use ShiftType::*;
    if needs_carry {
        match (shift_type, amount) {
            (LSL, 0) => emit_cpsr_carry::<I>(assembler, 8),
            (LSL, _) => dynasm!(assembler ; .arch aarch64 ; ubfm w8, W(value), #32 - amount, #32 - amount),
            (LSR | ASR, 0) => dynasm!(assembler ; .arch aarch64 ; ubfm w8, W(value), #31, #31),
            (ROR, 0) => dynasm!(assembler ; .arch aarch64 ; ubfm w8, W(value), #0, #0),
            (LSR | ASR | ROR, _) => dynasm!(assembler ; .arch aarch64 ; ubfm w8, W(value), #amount - 1, #amount - 1),
        }
    }

    match (shift_type, amount) {
        (LSL, 0) => dynasm!(assembler ; .arch aarch64 ; mov W(destination), W(value)),
        (LSL, _) => dynasm!(assembler ; .arch aarch64 ; lsl W(destination), W(value), #amount),
        (LSR, 0) => emit_immediate_32(assembler, destination, 0),
        (LSR, _) => dynasm!(assembler ; .arch aarch64 ; lsr W(destination), W(value), #amount),
        (ASR, 0) => dynasm!(assembler ; .arch aarch64 ; asr W(destination), W(value), #31),
        (ASR, _) => dynasm!(assembler ; .arch aarch64 ; asr W(destination), W(value), #amount),
        (ROR, 0) => {
            // RRX: (value >> 1) | (cpsr_carry << 31)
            emit_cpsr_carry::<I>(assembler, 1);
            dynasm!(assembler ; .arch aarch64 ; extr W(destination), w1, W(value), #1);
        }
        (ROR, _) => dynasm!(assembler ; .arch aarch64 ; ror W(destination), W(value), #amount),
    }
}

#[allow(clippy::useless_conversion)]
fn emit_register_shift<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    shift_type: ShiftType,
    value: u8,
    amount: u8,
    destination: u8,
    needs_carry: bool,
) {
    use ShiftType::*;
    dynasm! { assembler
        ; .arch aarch64
        ; and w1, W(amount), #0xff
        ; mov w3, #63
        ; cmp w1, #63
        ; csel w3, w1, w3, ls
    }
    match shift_type {
        LSL => dynasm! { assembler
            ; .arch aarch64
            ; lslv x4, X(value), x3
            ; mov W(destination), w4
            ; ubfx x5, x4, #32, #1
        },
        LSR => dynasm! { assembler
            ; .arch aarch64
            ; lsl x4, X(value), #1
            ; lsrv x4, x4, x3
            ; ubfx X(destination), x4, #1, #32
            ; and w5, w4, #1
        },
        ASR => dynasm! { assembler
            ; .arch aarch64
            ; sxtw x4, W(value)
            ; lsl x4, x4, #1
            ; asrv x4, x4, x3
            ; ubfx X(destination), x4, #1, #32
            ; and w5, w4, #1
        },
        ROR => dynasm! { assembler
            ; .arch aarch64
            ; rorv W(destination), W(value), w1
            ; lsr w5, W(destination), #31
        },
    }

    if needs_carry {
        emit_cpsr_carry::<I>(assembler, 2);
        dynasm! { assembler
            ; .arch aarch64
            ; cmp w1, #0
            ; csel w8, w2, w5, eq
        }
    }
}

fn emit_is_condition<I: MemoryInterface>(
    assembler: &mut Assembler<Aarch64Relocation>,
    condition: Condition,
    label: DynamicLabel,
) {
    use Condition::*;
    emit_load_flags::<I>(assembler);

    match condition {
        EQ => dynasm!(assembler ; .arch aarch64 ; b.eq => label),
        NE => dynasm!(assembler ; .arch aarch64 ; b.ne => label),
        CS => dynasm!(assembler ; .arch aarch64 ; b.cs => label),
        CC => dynasm!(assembler ; .arch aarch64 ; b.cc => label),
        MI => dynasm!(assembler ; .arch aarch64 ; b.mi => label),
        PL => dynasm!(assembler ; .arch aarch64 ; b.pl => label),
        VS => dynasm!(assembler ; .arch aarch64 ; b.vs => label),
        VC => dynasm!(assembler ; .arch aarch64 ; b.vc => label),
        HI => dynasm!(assembler ; .arch aarch64 ; b.hi => label),
        LS => dynasm!(assembler ; .arch aarch64 ; b.ls => label),
        GE => dynasm!(assembler ; .arch aarch64 ; b.ge => label),
        LT => dynasm!(assembler ; .arch aarch64 ; b.lt => label),
        GT => dynasm!(assembler ; .arch aarch64 ; b.gt => label),
        LE => dynasm!(assembler ; .arch aarch64 ; b.le => label),
        AL => dynasm!(assembler ; .arch aarch64 ; b => label),
        NV => {}
    }
}
