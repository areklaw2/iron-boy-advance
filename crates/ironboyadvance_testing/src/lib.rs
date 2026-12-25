mod bench;
#[cfg(target_arch = "aarch64")]
mod compare_instructions;
#[cfg(target_arch = "aarch64")]
mod compare_rom;
#[cfg(target_arch = "aarch64")]
mod reporting;
mod run_options;
mod temp_directory;

pub use bench::bench;
#[cfg(target_arch = "aarch64")]
pub use compare_instructions::{TestCase, compare_instructions};
#[cfg(target_arch = "aarch64")]
pub use compare_rom::compare_rom;
pub use run_options::{LoadedRun, RunOptions};
pub use temp_directory::TempDirectory;
