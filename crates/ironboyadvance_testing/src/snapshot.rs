use ironboyadvance_arm7tdmi::cpu::CpuSnapshot;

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
