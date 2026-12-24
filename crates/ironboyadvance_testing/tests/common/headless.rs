use std::fs;

use ironboyadvance::{ExecutionMode, RECORDING_UNIX_SECONDS, System, SystemInfo, boot, detect_console, system_info};
use ironboyadvance_testing::TempDirectory;

use super::files::repo_path;

const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

const LUMINANCE_RAMP: &[u8] = b"@%#*+=-:. ";

pub fn luminance(pixel: u32) -> u32 {
    let red = (pixel >> 16) & 0xFF;
    let green = (pixel >> 8) & 0xFF;
    let blue = pixel & 0xFF;
    (red * 54 + green * 183 + blue * 19) >> 8
}

pub struct Headless {
    system: Box<dyn System>,
    info: SystemInfo,
    overshoot: usize,
    _directory: TempDirectory,
}

impl Headless {
    pub fn load(relative_path: &str) -> Headless {
        Headless::load_with(relative_path, ExecutionMode::Interpreter)
    }

    pub fn load_with(relative_path: &str, mode: ExecutionMode) -> Headless {
        let path = repo_path(relative_path);
        let rom = fs::read(&path).unwrap_or_else(|error| panic!("failed to read {path:?}: {error}"));
        Headless::from_rom(rom, mode)
    }

    pub fn from_rom(rom: Vec<u8>, mode: ExecutionMode) -> Headless {
        let directory = TempDirectory::new().expect("failed to create temp directory");
        let path = directory.path().join("program.rom");
        let kind = detect_console(&rom).expect("unrecognized rom format");

        let system = boot(kind, &path.to_string_lossy(), rom, Vec::new(), RECORDING_UNIX_SECONDS, mode)
            .unwrap_or_else(|error| panic!("failed to boot rom: {error}"));

        Headless {
            system,
            info: system_info(kind),
            overshoot: 0,
            _directory: directory,
        }
    }

    pub fn run_frame(&mut self) {
        self.overshoot = self.system.run(self.info.cycles_per_frame, self.overshoot);
        self.system.clear_audio_buffer();
    }

    pub fn run_frames(&mut self, frames: usize) {
        for _ in 0..frames {
            self.run_frame();
        }
    }

    pub fn frame_buffer(&self) -> &[u32] {
        self.system.frame_buffer()
    }

    pub fn read_memory(&self, address: u32) -> u8 {
        self.system.read_memory(address)
    }

    pub fn read_word(&self, address: u32) -> u32 {
        let bytes = [0, 1, 2, 3].map(|offset| self.read_memory(address + offset));
        u32::from_le_bytes(bytes)
    }

    pub fn set_buttons(&mut self, buttons: u16) {
        self.system.handle_pressed_buttons(buttons);
    }

    pub fn serial_text(&self) -> String {
        String::from_utf8_lossy(self.system.serial_output()).into_owned()
    }

    pub fn frame_hash(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for pixel in self.system.frame_buffer() {
            for byte in pixel.to_le_bytes() {
                hash ^= byte as u64;
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        hash
    }

    pub fn frame_ascii(&self) -> String {
        let frame_buffer = self.system.frame_buffer();
        let mut rendered = String::new();

        let viewport = self.info.viewport;

        for y in (0..viewport.height).step_by(2) {
            for x in 0..viewport.width {
                let pixel = frame_buffer[y * viewport.width + x];
                let index = luminance(pixel) as usize * (LUMINANCE_RAMP.len() - 1) / 0xFF;
                rendered.push(LUMINANCE_RAMP[index] as char);
            }
            rendered.push('\n');
        }

        rendered
    }
}
