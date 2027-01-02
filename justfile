run *flags:
  cargo run --bin IronBoyAdvance -- {{flags}}

run-rom rom *flags:
  cargo run --bin IronBoyAdvance -- --rom "{{rom}}" {{flags}}

run-bios bios rom *flags:
  cargo run --bin IronBoyAdvance -- --bios {{bios}} --rom "{{rom}}" {{flags}}

run-release bios rom *flags:
  cargo run --release --bin IronBoyAdvance -- --bios {{bios}} --rom "{{rom}}" {{flags}}

profile bios rom *flags:
  cargo build --release --bin IronBoyAdvance
  samply record ./target/release/IronBoyAdvance --bios {{bios}} --rom "{{rom}}" {{flags}}

profile-dev bios rom *flags:
  cargo build --profile profiling --bin IronBoyAdvance
  samply record ./target/profiling/IronBoyAdvance --bios {{bios}} --rom "{{rom}}" {{flags}}

assemble-self-modifying-test:
  ./scripts/assemble_arm.sh crates/ironboyadvance_testing/tests/roms/self_modifying.s crates/ironboyadvance_testing/tests/roms/self_modifying.bin

assemble-input-test:
  ./scripts/assemble_arm.sh crates/ironboyadvance_testing/tests/roms/input.s crates/ironboyadvance_testing/tests/roms/input.bin

record-inputs bios rom name:
  cargo run --release --bin IronBoyAdvance -- --bios "{{bios}}" --rom "{{rom}}" --record-inputs "input_recordings/{{name}}.txt"

compare bios rom *flags:
  cargo run --release -p ironboyadvance_testing --bin compare -- "{{bios}}" "{{rom}}" {{flags}}

bench bios rom *flags:
  cargo run --release -p ironboyadvance_testing --bin bench -- "{{bios}}" "{{rom}}" {{flags}}

profile-bench bios rom *flags:
  cargo build --release -p ironboyadvance_testing --bin bench
  samply record ./target/release/bench "{{bios}}" "{{rom}}" {{flags}}

fuzz *flags:
  cargo +nightly fuzz run --fuzz-dir crates/ironboyadvance_testing/fuzz compare_instructions -- -max_len=301 -len_control=0 {{flags}}
