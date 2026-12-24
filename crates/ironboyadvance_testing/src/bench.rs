use std::{error::Error, time::Instant};

use ironboyadvance::{Console, ExecutionMode, InputRecording, KEYPAD_IDLE, RECORDING_UNIX_SECONDS, boot};
use ironboyadvance_gba::{CYCLES_PER_FRAME, FPS};

use crate::TempDirectory;

pub fn bench(
    mode: ExecutionMode,
    rom_buffer: &[u8],
    bios_buffer: &[u8],
    recording: &InputRecording,
) -> Result<(), Box<dyn Error>> {
    let directory = TempDirectory::new()?;
    let rom_path = directory.path().join("program.gba");
    let mut system = boot(
        Console::Gba,
        &rom_path.to_string_lossy(),
        rom_buffer.to_vec(),
        bios_buffer.to_vec(),
        RECORDING_UNIX_SECONDS,
        mode,
    )?;

    let mut changes = recording.changes().iter().peekable();
    let mut buttons = KEYPAD_IDLE;
    let mut overshoot = 0;

    let start = Instant::now();
    for frame in 0..recording.frames() {
        while let Some(&(_, changed_buttons)) = changes.next_if(|&&(change_frame, _)| change_frame <= frame) {
            buttons = changed_buttons;
        }
        system.handle_pressed_buttons(buttons);
        overshoot = system.run(CYCLES_PER_FRAME, overshoot);
        system.clear_audio_buffer();
    }
    let elapsed = start.elapsed();

    let frames = recording.frames();
    let fps = frames as f64 / elapsed.as_secs_f64();
    println!(
        "{mode:?}: {frames} frames in {} ms: {fps:.1} fps ({:.2}x realtime)",
        elapsed.as_millis(),
        fps / f64::from(FPS)
    );

    Ok(())
}
