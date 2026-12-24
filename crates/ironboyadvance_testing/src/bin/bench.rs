use std::error::Error;

use clap::Parser;
use ironboyadvance::ExecutionMode;
use ironboyadvance_testing::{LoadedRun, RunOptions, bench};

fn main() -> Result<(), Box<dyn Error>> {
    let LoadedRun {
        rom_buffer,
        bios_buffer,
        recording,
    } = RunOptions::parse().load()?;

    bench(ExecutionMode::Interpreter, &rom_buffer, &bios_buffer, &recording)?;
    #[cfg(target_arch = "aarch64")]
    bench(ExecutionMode::Jit, &rom_buffer, &bios_buffer, &recording)?;

    Ok(())
}
