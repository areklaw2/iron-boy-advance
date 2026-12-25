#![cfg(target_arch = "aarch64")]

use ironboyadvance_arm7tdmi::cpu::CpuSnapshot;
use ironboyadvance_testing::{TestCase, compare_instructions};

const MOVS_ADDS_STR: [u8; 6] = [0x05, 0x20, 0x01, 0x30, 0x08, 0x60];

#[test]
fn mov_add_str_runs_as_one_block() {
    let mut starting_state = CpuSnapshot::default();
    starting_state.general_registers_mut()[1] = 0x0300_0000;
    starting_state.set_cpsr(0x3F);

    let test_case = TestCase {
        starting_state,
        instructions: MOVS_ADDS_STR.to_vec(),
        exit_block_after_access: None,
    };
    let block_states = compare_instructions(&test_case).expect("failed to create the JIT");

    assert_eq!(block_states.len(), 1);
    assert_eq!(block_states[0].general_registers()[0], 6);
    assert_eq!(block_states[0].general_registers()[15], 0x0800_000A);
}

#[test]
fn from_bytes_builds_the_same_test_case() {
    let mut bytes = vec![0; 172];
    bytes[0] = 0x26;
    bytes[11] = 0x03;
    bytes.push(0);
    bytes.extend(MOVS_ADDS_STR);

    let test_case = TestCase::from_bytes(&bytes).expect("input holds a starting state and instructions");

    assert_eq!(test_case.instructions, MOVS_ADDS_STR);
    assert_eq!(*test_case.starting_state.cpsr(), 0x3F);
    assert_eq!(test_case.starting_state.general_registers()[1], 0x0300_0000);

    let block_states = compare_instructions(&test_case).expect("failed to create the JIT");

    assert_eq!(block_states.len(), 1);
    assert_eq!(block_states[0].general_registers()[0], 6);
    assert_eq!(block_states[0].general_registers()[15], 0x0800_000A);
}

#[test]
fn forced_exit_splits_the_block() {
    let mut starting_state = CpuSnapshot::default();
    starting_state.general_registers_mut()[1] = 0x0300_0000;
    starting_state.set_cpsr(0x3F);

    let test_case = TestCase {
        starting_state,
        instructions: MOVS_ADDS_STR.to_vec(),
        exit_block_after_access: Some(1),
    };
    let block_states = compare_instructions(&test_case).expect("failed to create the JIT");

    assert_eq!(block_states.len(), 2);
    assert_eq!(block_states[0].general_registers()[0], 5);
    assert_eq!(block_states[0].general_registers()[15], 0x0800_0006);
    assert_eq!(block_states[1].general_registers()[0], 6);
    assert_eq!(block_states[1].general_registers()[15], 0x0800_000A);
}
