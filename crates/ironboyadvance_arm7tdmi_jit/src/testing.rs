use ironboyadvance_arm7tdmi::{CpuState, testing::TestBus};

use crate::JitInterface;

impl JitInterface for TestBus {
    fn peek_16(&mut self, _address: u32) -> Option<u32> {
        None
    }

    fn peek_32(&mut self, _address: u32) -> Option<u32> {
        None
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

    fn record_instruction_fetch(&mut self, _address: u32, _encoding: u32, _access_pattern: u8, _cpu_state: CpuState) {}
}
