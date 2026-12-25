use std::{array, error::Error};

use ironboyadvance_arm7tdmi::{
    CpuMode, CpuState, ExecutionStrategy,
    arm::ArmInstruction,
    cpu::{Arm7tdmiCpu, CpuSnapshot},
    memory::MemoryInterface,
    psr::ProgramStatusRegister,
    trace::MemoryAccess,
};
use ironboyadvance_arm7tdmi_interpreter::Interpreter;
use ironboyadvance_arm7tdmi_jit::{Compile, JitCompiler, JitInterface, decode_arm, decode_thumb};
use ironboyadvance_common::{
    memory::{AccessPattern, AccessWidth, SystemMemoryAccess},
    save_state::SaveState,
};

use crate::snapshot::assert_snapshots_match;

const INSTRUCTIONS_BASE: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
struct SimpleBus {
    instructions: Vec<u8>,
    data: Vec<u8>,
    access_log: Vec<MemoryAccess>,
    block_exit_flags: u8,
}

impl SimpleBus {
    fn new(bytes: &[u8]) -> Self {
        Self {
            instructions: bytes.to_vec(),
            data: (0..=255).collect(),
            access_log: vec![],
            block_exit_flags: 0,
        }
    }

    fn instruction_16(&self, address: u32) -> Option<u32> {
        let offset = (address & !1).checked_sub(INSTRUCTIONS_BASE)? as usize;
        let bytes = self.instructions.get(offset..)?.first_chunk::<2>()?;
        Some(u16::from_le_bytes(*bytes) as u32)
    }

    fn instruction_32(&self, address: u32) -> Option<u32> {
        let offset = (address & !3).checked_sub(INSTRUCTIONS_BASE)? as usize;
        let bytes = self.instructions.get(offset..)?.first_chunk::<4>()?;
        Some(u32::from_le_bytes(*bytes))
    }
}

impl MemoryInterface for SimpleBus {
    fn load_8(&mut self, address: u32, access_pattern: u8) -> u32 {
        let value = self.read_8(address) as u32;
        let memory_access = MemoryAccess::read(address, value, AccessWidth::Byte, access_pattern);
        self.access_log.push(memory_access);
        value
    }

    fn load_16(&mut self, address: u32, access_pattern: u8) -> u32 {
        let value = match AccessPattern::Instruction.is_set(access_pattern) {
            true => self.instruction_16(address).unwrap_or(0),
            false => self.read_16(address & !1) as u32,
        };
        let memory_access = MemoryAccess::read(address, value, AccessWidth::HalfWord, access_pattern);
        self.access_log.push(memory_access);
        value
    }

    fn load_32(&mut self, address: u32, access_pattern: u8) -> u32 {
        let value = match AccessPattern::Instruction.is_set(access_pattern) {
            true => self.instruction_32(address).unwrap_or(0),
            false => self.read_32(address & !3),
        };
        let memory_access = MemoryAccess::read(address, value, AccessWidth::Word, access_pattern);
        self.access_log.push(memory_access);
        value
    }

    fn store_8(&mut self, address: u32, value: u8, access_pattern: u8) {
        self.write_8(address, value);
        let memory_access = MemoryAccess::write(address, value as u32, AccessWidth::Byte, access_pattern);
        self.access_log.push(memory_access);
    }

    fn store_16(&mut self, address: u32, value: u16, access_pattern: u8) {
        self.write_16(address & !1, value);
        let memory_access = MemoryAccess::write(address, value as u32, AccessWidth::HalfWord, access_pattern);
        self.access_log.push(memory_access);
    }

    fn store_32(&mut self, address: u32, value: u32, access_pattern: u8) {
        self.write_32(address & !3, value);
        let memory_access = MemoryAccess::write(address, value, AccessWidth::Word, access_pattern);
        self.access_log.push(memory_access);
    }

    fn idle_cycle(&mut self) {
        let previous = *self.access_log.last().expect("access log starts with an access");
        self.access_log.push(MemoryAccess::idle(previous))
    }

    fn halted(&self) -> bool {
        false
    }

    fn elapsed_cycles(&self) -> usize {
        0
    }
}

impl JitInterface for SimpleBus {
    fn peek_16(&mut self, address: u32) -> Option<u32> {
        self.instruction_16(address)
    }

    fn peek_32(&mut self, address: u32) -> Option<u32> {
        self.instruction_32(address)
    }

    fn watch_memory_range(&mut self, _address: u32, _length: u32) {}

    fn take_overwritten_addresses(&mut self) -> Vec<u32> {
        vec![]
    }

    fn unmirrored_address(&self, address: u32) -> u32 {
        address
    }

    fn block_exit_flags_offset() -> usize {
        std::mem::offset_of!(Self, block_exit_flags)
    }
}

impl SystemMemoryAccess for SimpleBus {
    type Address = u32;

    fn read_8(&self, address: u32) -> u8 {
        self.data[(address & 0xFF) as usize]
    }

    fn write_8(&mut self, address: u32, value: u8) {
        self.data[(address & 0xFF) as usize] = value;
    }
}

const MAX_INSTRUCTIONS: usize = 32;
const STARTING_STATE_BYTES: usize = 43 * size_of::<u32>();
const VALID_MODES: [CpuMode; 7] = [
    CpuMode::User,
    CpuMode::Fiq,
    CpuMode::Irq,
    CpuMode::Supervisor,
    CpuMode::Abort,
    CpuMode::Undefined,
    CpuMode::System,
];

fn valid_mode(bits: u32) -> CpuMode {
    VALID_MODES[(bits & 0x1F) as usize % VALID_MODES.len()]
}

fn psr_with_valid_mode(bits: u32) -> u32 {
    let mut psr = ProgramStatusRegister::from_bits_with_defaults(bits);
    psr.set_mode(valid_mode(bits));
    psr.into_bits()
}

fn with_valid_mode(encoding: u32) -> u32 {
    match decode_arm(encoding) {
        ArmInstruction::PsrTransfer(transfer)
            if !transfer.is_mrs() && !transfer.is_spsr() && transfer.psr_mask() & 0xFF != 0 =>
        {
            (encoding & !0xFFF) | 1 << 25 | valid_mode(encoding) as u32
        }
        _ => encoding,
    }
}

fn arm_instructions(bytes: &[u8]) -> Vec<u8> {
    let words = bytes.as_chunks::<4>().0;
    let encodings: Vec<u32> = words
        .iter()
        .take(MAX_INSTRUCTIONS)
        .map(|chunk| with_valid_mode(u32::from_le_bytes(*chunk)))
        .collect();

    let mut instructions = vec![];
    for (i, encoding) in encodings.iter().enumerate() {
        let end = i + 1 == encodings.len();
        if end || !decode_arm(*encoding).ends_block() {
            instructions.extend(encoding.to_le_bytes());
        }
    }
    instructions
}

fn thumb_instructions(bytes: &[u8]) -> Vec<u8> {
    let halfwords = bytes.as_chunks::<2>().0;
    let encodings: Vec<u16> = halfwords
        .iter()
        .take(MAX_INSTRUCTIONS)
        .map(|chunk| u16::from_le_bytes(*chunk))
        .collect();

    let mut instructions = vec![];
    for (i, encoding) in encodings.iter().enumerate() {
        let end = i + 1 == encodings.len();
        if end || !decode_thumb(*encoding).ends_block() {
            instructions.extend(encoding.to_le_bytes());
        }
    }
    instructions
}

#[derive(Debug, Clone)]
pub struct TestCase {
    pub starting_state: CpuSnapshot,
    pub instructions: Vec<u8>,
}

impl TestCase {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (state_bytes, instruction_bytes) = bytes.split_at_checked(STARTING_STATE_BYTES)?;

        let mut state_words = state_bytes.as_chunks::<4>().0.iter().map(|chunk| u32::from_le_bytes(*chunk));
        let mut next_word = || state_words.next().expect("starting_state read more words than available");

        let mut starting_state = CpuSnapshot::default();
        starting_state.set_cpsr(psr_with_valid_mode(next_word()));
        starting_state.general_registers_mut()[..15].fill_with(&mut next_word);
        starting_state.set_banked_registers_usr(array::from_fn(|_| next_word()));
        starting_state.set_banked_registers_fiq(array::from_fn(|_| next_word()));
        starting_state.set_banked_registers_svc(array::from_fn(|_| next_word()));
        starting_state.set_banked_registers_abt(array::from_fn(|_| next_word()));
        starting_state.set_banked_registers_irq(array::from_fn(|_| next_word()));
        starting_state.set_banked_registers_und(array::from_fn(|_| next_word()));
        starting_state.set_spsrs(array::from_fn(|_| psr_with_valid_mode(next_word())));

        let cpsr = ProgramStatusRegister::from_bits_with_defaults(*starting_state.cpsr());
        let instructions = match cpsr.state() {
            CpuState::Arm => arm_instructions(instruction_bytes),
            CpuState::Thumb => thumb_instructions(instruction_bytes),
        };

        if instructions.is_empty() {
            return None;
        }

        Some(Self {
            starting_state,
            instructions,
        })
    }
}

pub fn compare_instructions(test_case: &TestCase) -> Result<CpuSnapshot, Box<dyn Error>> {
    let mut interpreter_cpu = Arm7tdmiCpu::new(SimpleBus::new(&test_case.instructions), true);
    interpreter_cpu.load_state(test_case.starting_state);
    interpreter_cpu.set_pc(INSTRUCTIONS_BASE);
    interpreter_cpu.pipeline_flush();

    let mut interpreter = Interpreter::new();

    let mut jit_cpu = Arm7tdmiCpu::new(SimpleBus::new(&test_case.instructions), true);
    jit_cpu.load_state(test_case.starting_state);
    jit_cpu.set_pc(INSTRUCTIONS_BASE);
    jit_cpu.pipeline_flush();

    let mut jit = JitCompiler::new()?;

    jit.cycle(&mut jit_cpu);
    while interpreter_cpu.bus().access_log.len() < jit_cpu.bus().access_log.len() {
        interpreter.cycle(&mut interpreter_cpu);
    }

    let interpreter_state = interpreter_cpu.save_state();
    let jit_state = jit_cpu.save_state();

    assert_snapshots_match(&interpreter_state, &jit_state, 0);

    assert_eq!(interpreter_cpu.bus().data, jit_cpu.bus().data, "data differs");

    assert_eq!(
        interpreter_cpu.bus().access_log.len(),
        jit_cpu.bus().access_log.len(),
        "access log lengths differ, interpreter overshot"
    );
    for i in 0..interpreter_cpu.bus().access_log.len() {
        assert_eq!(
            interpreter_cpu.bus().access_log[i],
            jit_cpu.bus().access_log[i],
            "access logs differ at position {i}"
        );
    }

    Ok(jit_state)
}
