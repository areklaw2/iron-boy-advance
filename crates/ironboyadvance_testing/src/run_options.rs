use std::{error::Error, fs};

use clap::Parser;
use ironboyadvance::{InputRecording, KEYPAD_IDLE, KeypadButton};

const DEFAULT_FRAMES: usize = 3600;
const FRAMES_BETWEEN_PRESSES: usize = 30;
const FRAMES_HELD: usize = 10;
const A_PRESSED: u16 = KEYPAD_IDLE & !(1 << KeypadButton::A as u16);
const START_PRESSED: u16 = KEYPAD_IDLE & !(1 << KeypadButton::Start as u16);

pub struct LoadedRun {
    pub rom_buffer: Vec<u8>,
    pub bios_buffer: Vec<u8>,
    pub recording: InputRecording,
}

#[derive(Parser)]
pub struct RunOptions {
    bios: String,
    rom: String,
    #[arg(long)]
    inputs: Option<String>,
}

fn default_recording() -> InputRecording {
    let changes = (0..DEFAULT_FRAMES)
        .step_by(FRAMES_BETWEEN_PRESSES)
        .zip([A_PRESSED, START_PRESSED].into_iter().cycle())
        .flat_map(|(frame, buttons)| [(frame, buttons), (frame + FRAMES_HELD, KEYPAD_IDLE)])
        .collect();

    InputRecording::new(changes, DEFAULT_FRAMES)
}

impl RunOptions {
    pub fn load(self) -> Result<LoadedRun, Box<dyn Error>> {
        let bios_buffer = fs::read(self.bios)?;
        let rom_buffer = fs::read(self.rom)?;
        let recording = match self.inputs {
            Some(path) => InputRecording::parse(&fs::read_to_string(path)?)?,
            None => default_recording(),
        };
        recording.verify(&rom_buffer, &bios_buffer)?;

        Ok(LoadedRun {
            rom_buffer,
            bios_buffer,
            recording,
        })
    }
}
