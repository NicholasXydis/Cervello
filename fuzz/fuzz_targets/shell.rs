#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = cervello_guard::shell::split(text);
        let _ = cervello_guard::shell::split_nested(text, 0);
    }
});
