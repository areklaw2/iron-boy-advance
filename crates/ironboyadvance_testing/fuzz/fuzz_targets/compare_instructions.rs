#![no_main]

use ironboyadvance_testing::{TestCase, compare_instructions};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Some(test_case) = TestCase::from_bytes(bytes) {
        compare_instructions(&test_case).expect("failed to create the JIT");
    }
});
