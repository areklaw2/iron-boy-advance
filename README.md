# Iron Boy Advance

Iron Boy Advance is a Game Boy Advance emulator, written in Rust.

On the aarch64 architecture it runs games with a JIT compiler (dynamic recompiler) that translates the GBA's ARM7TDMI code to native code; other architectures run the interpreter.

## Features

- [ ] Game Boy Advance Components
  - [x] CPU (ARM7TDMI)
  - [x] Memory
  - [ ] Hardware
    - [x] LCD
    - [x] Sound
    - [x] Timers
    - [x] DMA Transfers
    - [ ] Communication Ports
      - [ ] Same computer Link Cable support
    - [x] Keypad
    - [x] Interrupts
    - [x] System Control
    - [x] Cartridges
      - [x] Real-time clock support
    - [x] Bios
      - [x] Ability to load External BIOS
- [x] Game Boy/ Game Boy Color support
- [x] Just-in-time (JIT) compilation
- [x] Scheduler based game Loop
- [ ] UI
  - [ ] Desktop frontend
    - [ ] Settings
    - [ ] Graphics Views
      - [ ] Palette Viewer
      - [ ] Sprite Viewer
      - [ ] Tile Viewer
      - [ ] Map Viewer
    - [ ] Audio Channel Visualizer
    - [ ] Debugger
    - [x] Screenshots
  - [ ] WASM frontend
  - [x] Drag and drop file loading
  - [ ] Game savestates
  - [x] Pausing
  - [x] Game Controller input

## Usage

### Building and Running

You need a Rust toolchain with edition 2024 support. The commands below use [just](https://github.com/casey/just).

```sh
just run
just run-rom path/to/game
just run-bios path/to/bios path/to/game
just run-release path/to/bios path/to/game
```

`run-release` is an optimized build. The others are development builds and run slower.

A ROM can also be dropped onto the window.

| Option          | Short | Description                                                                                                         |
| --------------- | ----- | ------------------------------------------------------------------------------------------------------------------- |
| `--rom <path>`  | `-r`  | ROM to load (GBA, GBC or GB)                                                                                        |
| `--bios <path>` | `-b`  | External BIOS, remembered for next time                                                                             |
| `--interpreter` | `-i`  | Use the interpreter instead of the JIT, which is the default on aarch64. Other platforms always use the interpreter |
| `--debug`       | `-d`  | Also log debug messages                                                                                             |

Without an external BIOS only the Divide and Square Root BIOS calls are stubbed, so most GBA games need one.

Warnings and errors are written to `ironboyadvance.log` in the working directory. Save files are written next to the ROM and screenshots to `screenshots/`.

### Controls

| Game Boy | Keyboard   |
| -------- | ---------- |
| D-pad    | Arrow keys |
| A        | X          |
| B        | Z          |
| L        | A          |
| R        | S          |
| Start    | Enter      |
| Select   | Backspace  |

| Action     | Key     |
| ---------- | ------- |
| Pause      | Cmd + P |
| Reset      | Cmd + R |
| Show FPS   | F3      |
| Screenshot | F4      |
| Quit       | Escape  |

Game controllers are also supported.

### Development Commands

| Command                                  | Description                                                                                |
| ---------------------------------------- | ------------------------------------------------------------------------------------------ |
| `just bench <bios> <rom>`                | Print the fps of the interpreter and the JIT                                               |
| `just compare <bios> <rom>`              | Run the interpreter and the JIT side by side and stop at the first mismatch (aarch64 only) |
| `just fuzz`                              | Compare the interpreter and the JIT on random instructions (aarch64 only)                  |
| `just record-inputs <bios> <rom> <name>` | Play a game and save the button presses to `input_recordings/<name>.txt`                   |
| `just profile <bios> <rom>`              | Profile the emulator                                                                       |

`bench` and `compare` only work with GBA games. They press A and Start on their own, add `--inputs input_recordings/<name>.txt` to replay a recording instead.

`profile` needs [samply](https://github.com/mstange/samply), and `fuzz` needs nightly Rust and [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz).

## Testing

The test ROMs and test data are git submodules:

```sh
git submodule update --init
cargo test --workspace
```

### GBA

- [ARM7TDMI Single Step Test](https://github.com/SingleStepTests/ARM7TDMI) :white_check_mark:
- [gba-tests](https://github.com/jsmolka/gba-tests)
  - arm :white_check_mark:
  - thumb :white_check_mark:
  - bios :white_check_mark:
  - ppu :white_check_mark:
  - nes :white_check_mark:
  - memory :white_check_mark:
  - unsafe :white_check_mark:
- [arm-wrestler](https://github.com/destoer/armwrestler-gba-fixed) :white_check_mark:

### GB/GBC

- [SM83 Single Step Test](https://github.com/SingleStepTests/sm83) :white_check_mark:
- [gb-test-roms](https://github.com/retrio/gb-test-roms)
  - cpu instrs | :white_check_mark:
  - instr timing | :white_check_mark:
  - mem timing | :white_check_mark:
  - mem timing 2 | :white_check_mark:
  - interrupt_time | :white_check_mark:
  - dmg sound | :white_check_mark:
  - cgb sound | :white_check_mark:
  - oam bug | :x:
  - halt bug | :white_check_mark:

## Acknowledgements and Sources

### Docs

- [GBATEK](https://problemkaputt.de/gbatek.htm) - The meat and potatoes, an amazing, essential piece of documentation.
- [TONC](https://gbadev.net/tonc/foreword.html) - Helped a lot with the component implementations and I had a lot of fun running the demos.

### Emulators

- [NanoBoyAdvance](https://codeberg.org/nba-emu/NanoBoyAdvance) - An awesome project, it really helped me get a lot of the concepts of gba emulation, especially when I was stuck.
- [mgba](https://github.com/mgba-emu/mgba) - I've been a fan of this project since I knew what an emulator was; it's so awesome.
- [rustboyadvance-ng](https://github.com/michelhe/rustboyadvance-ng) - The first emulator written in rust I ever came across and it inspired me to start making an emulator.
- [melonDS](https://github.com/melonDS-emu/melonDS) - Helped me understand how to structure my JIT and what features I should add.
- [GameRoy](https://github.com/Rodrigodd/gameroy) - Gave me ideas on how to use my interpreter to verify my JIT.

### Test Suites

- [SingleStepTests/ARM7TDMI](https://github.com/SingleStepTests/ARM7TDMI) - This project was so helpful it gave me a great feedback loop when I was working on the CPU.
- [GBA Tests](https://github.com/jsmolka/gba-tests) - An essential test suite.
- [armwrestler-gba-fixed](https://github.com/destoer/armwrestler-gba-fixed) - 🦾 I was so happy when I got this to pass.

### Blogs

- [Gregory Gaines' blog](https://www.gregorygaines.com/) - Super helpful posts on decomposing the ARM7TDMI instruction set and scheduler based game loops.
- [RadDad772's blog](https://raddad772.github.io/) - Great posts about the PPU that really helped TONC click for me.
- [jsgroth's blog](https://jsgroth.dev/blog/) - Cool posts that helped me improve the sound quality of my emulator.
- [Rodrigodd's blog](https://rodrigodd.github.io/) - The posts on writing a BF JIT and the GameRoy JIT are how I took the first step.

### Libraries

- [bitfields-rs](https://github.com/gregorygaines/bitfields-rs) - A crate created by Gregory Gaines (a really awesome dude) that helped me streamline my code.
- [dynasm-rs](https://github.com/CensoredUsername/dynasm-rs) - Generates all of the machine code for the JIT.

### GB/GBC Sources

[IronBoy Acknowledgements and Sources](https://github.com/areklaw2/iron-boy#acknowledgements-and-sources)

## License

Iron Boy Advance is licensed under the terms of the GNU General Public License (GPL) 3.0 or any later version. See [LICENSE](LICENSE) for details.

Copyright (C) 2026 Aza Walker
