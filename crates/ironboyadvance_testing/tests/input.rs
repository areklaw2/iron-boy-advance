mod common;

const PROGRAM: &[u8] = include_bytes!("roms/input.bin");

mod rom_output {
    use super::{
        PROGRAM,
        common::{Headless, rom::build_rom},
    };
    use ironboyadvance::{ExecutionMode, KEYPAD_IDLE};

    const PRESSED_RESULT: u32 = 0x0300_0100;
    const RELEASED_RESULT: u32 = 0x0300_0104;
    const START_BIT: u16 = 1 << 3;

    fn run_results(mode: ExecutionMode) -> [[u32; 2]; 3] {
        let mut headless = Headless::from_rom(build_rom(PROGRAM), mode);
        let mut run_with = |buttons: u16| {
            headless.set_buttons(buttons);
            headless.run_frame();
            [PRESSED_RESULT, RELEASED_RESULT].map(|address| headless.read_word(address))
        };

        [KEYPAD_IDLE, KEYPAD_IDLE & !START_BIT, KEYPAD_IDLE].map(&mut run_with)
    }

    const EXPECTED_RESULTS: [[u32; 2]; 3] = [[0, 0], [START_BIT as u32, 0], [START_BIT as u32, 1]];

    #[test]
    fn interpreter_sees_buttons() {
        assert_eq!(run_results(ExecutionMode::Interpreter), EXPECTED_RESULTS);
    }

    #[cfg(target_arch = "aarch64")]
    #[test]
    fn jit_sees_buttons() {
        assert_eq!(run_results(ExecutionMode::Jit), EXPECTED_RESULTS);
    }
}

#[cfg(target_arch = "aarch64")]
mod trace_compare {
    use super::{PROGRAM, common::rom::build_rom};
    use ironboyadvance_gba::CYCLES_PER_FRAME;
    use ironboyadvance_testing::compare_rom;

    const TRACED_FRAMES: usize = 2;
    const RELEASE_SEEN_REGISTER: usize = 2;
    const RELEASE_SEEN: u32 = 1;
    const BUTTON_INPUTS: [(usize, u16); 10] = [
        (50_000, 0x03F7),
        (90_000, 0x03FF),
        (150_000, 0x03FE),
        (190_000, 0x03FF),
        (250_000, 0x03FD),
        (290_000, 0x03FF),
        (350_000, 0x03BF),
        (390_000, 0x03FF),
        (450_000, 0x037F),
        (490_000, 0x03FF),
    ];

    #[test]
    fn interpreter_and_jit_lines_match() {
        let last_line = compare_rom(
            build_rom(PROGRAM),
            Vec::new(),
            &BUTTON_INPUTS,
            TRACED_FRAMES * CYCLES_PER_FRAME,
        )
        .expect("failed to compare");
        assert_eq!(
            last_line.cpu_snapshot().general_registers()[RELEASE_SEEN_REGISTER],
            RELEASE_SEEN,
            "the rom did not see a press and a release"
        );
    }
}
