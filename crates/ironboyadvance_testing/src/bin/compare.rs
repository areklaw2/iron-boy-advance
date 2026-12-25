use std::error::Error;

#[cfg(target_arch = "aarch64")]
fn main() -> Result<(), Box<dyn Error>> {
    use clap::Parser;
    use ironboyadvance_gba::CYCLES_PER_FRAME;
    use ironboyadvance_testing::{LoadedRun, RunOptions, compare_rom};

    let LoadedRun {
        rom_buffer,
        bios_buffer,
        recording,
    } = RunOptions::parse().load()?;

    let button_inputs: Vec<(usize, u16)> = recording
        .changes()
        .iter()
        .map(|&(frame, buttons)| (frame * CYCLES_PER_FRAME, buttons))
        .collect();

    compare_rom(rom_buffer, bios_buffer, &button_inputs, recording.frames() * CYCLES_PER_FRAME)?;
    println!("passed: no mismatch in {} frames", recording.frames());

    Ok(())
}

#[cfg(not(target_arch = "aarch64"))]
fn main() -> Result<(), Box<dyn Error>> {
    Err(ironboyadvance::BootError::JitUnsupported.into())
}
