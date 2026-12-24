const ENTRY_BRANCH_TO_PROGRAM: u32 = 0xEA00002E;
const HEADER_SIZE: usize = 0xC0;
const HEADER_CHECKSUM_START: usize = 0xA0;
const HEADER_CHECKSUM_END: usize = 0xBC;
const HEADER_CHECKSUM_OFFSET: usize = 0xBD;
const HEADER_CHECKSUM_BIAS: u8 = 0x19;
const MINIMUM_ROM_SIZE: usize = 0x1000;

pub fn build_rom(program: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; HEADER_SIZE];
    rom[0..4].copy_from_slice(&ENTRY_BRANCH_TO_PROGRAM.to_le_bytes());

    let mut checksum = 0u8;
    for byte in &rom[HEADER_CHECKSUM_START..=HEADER_CHECKSUM_END] {
        checksum = checksum.wrapping_sub(*byte);
    }
    rom[HEADER_CHECKSUM_OFFSET] = checksum.wrapping_sub(HEADER_CHECKSUM_BIAS);

    rom.extend_from_slice(program);
    rom.resize(rom.len().max(MINIMUM_ROM_SIZE), 0);
    rom
}
