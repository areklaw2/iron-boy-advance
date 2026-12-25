use ironboyadvance_arm7tdmi::{
    CpuState, Dissasemble,
    cpu::{Arm7tdmiCpu, CpuSnapshot, PC},
    testing::TestBus,
};
use ironboyadvance_arm7tdmi_jit::{decode_arm, decode_thumb};
use ironboyadvance_common::save_state::SaveState;

pub(crate) fn describe_instruction(snapshot: &CpuSnapshot, encoding: u32) -> String {
    let mut cpu = Arm7tdmiCpu::new(TestBus::default(), false);
    cpu.load_state(*snapshot);

    let program_counter = snapshot.general_registers()[PC];
    match cpu.cpsr().state() {
        CpuState::Arm => {
            let address = program_counter.wrapping_sub(8);
            let instruction = decode_arm(encoding).disassemble(&mut cpu);
            format!("{address:#010X} ARM   {encoding:08X} {instruction}")
        }
        CpuState::Thumb => {
            let address = program_counter.wrapping_sub(4);
            let instruction = decode_thumb(encoding as u16).disassemble(&mut cpu);
            format!("{address:#010X} THUMB {encoding:04X}     {instruction}")
        }
    }
}

pub(crate) fn assert_snapshots_match(interpreter: &CpuSnapshot, jit: &CpuSnapshot, position: usize) {
    assert_eq!(
        interpreter.general_registers(),
        jit.general_registers(),
        "general_registers differs at position {position}"
    );
    assert_eq!(interpreter.cpsr(), jit.cpsr(), "cpsr differs at position {position}");
    assert_eq!(interpreter.spsrs(), jit.spsrs(), "spsrs differs at position {position}");
    assert_eq!(
        interpreter.banked_registers_usr(),
        jit.banked_registers_usr(),
        "banked_registers_usr differs at position {position}"
    );
    assert_eq!(
        interpreter.banked_registers_fiq(),
        jit.banked_registers_fiq(),
        "banked_registers_fiq differs at position {position}"
    );
    assert_eq!(
        interpreter.banked_registers_svc(),
        jit.banked_registers_svc(),
        "banked_registers_svc differs at position {position}"
    );
    assert_eq!(
        interpreter.banked_registers_abt(),
        jit.banked_registers_abt(),
        "banked_registers_abt differs at position {position}"
    );
    assert_eq!(
        interpreter.banked_registers_irq(),
        jit.banked_registers_irq(),
        "banked_registers_irq differs at position {position}"
    );
    assert_eq!(
        interpreter.banked_registers_und(),
        jit.banked_registers_und(),
        "banked_registers_und differs at position {position}"
    );
    assert_eq!(
        interpreter.pipeline(),
        jit.pipeline(),
        "pipeline differs at position {position}"
    );
    assert_eq!(
        interpreter.next_access_pattern(),
        jit.next_access_pattern(),
        "next_access_pattern differs at position {position}"
    );
}
